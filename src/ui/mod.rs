//! The window. One screen for each moment: `home` outside a draft, `find` to look a champion up, `draft` while
//! banning and picking, `build` once you're locked in and during the game, and `settings`.

mod build;
#[cfg(feature = "dev")]
mod demo;
mod draft;
mod find;
mod home;
mod kit;
mod lane;
pub mod looks;
mod past;
mod player;
mod runes;
mod settings;
mod shelf;
mod tip;

use crate::counter::Page;
use crate::engine::{Draft, Engine, KEPT, Look, Phase, Settings, Step, View, Way};
use crate::otel::span;
use crate::styles::Style;
use crate::update::Update;
use crate::words::{self, Told, What};
use crate::duels::{self, Answer};
use crate::{panel, play, riot, statics};
use kit::*;
use rune::{App, AppSpec, CpuFirst, Cx, El, Image, ImageCache, Key, KeyEvent, LineCap, Pixels, Shape, PointerButton, Titlebar, Tx, WakeKey, Waker, col, el, row};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// What the marks over the game go by.
pub fn over(s: &Settings) -> crate::overlay::Want { crate::overlay::Want { size: s.hud, marks: s.marks } }

const RETRY_SECS: [f64; 3] = [5.0, 15.0, 60.0];
const RETRY_WAKE: WakeKey = WakeKey::new(1);
/// Every wake looks at all of these, so each has one time of its own: without that they add up.
const LANE_WAKE: WakeKey = WakeKey::new(2);
const BEAT_WAKE: WakeKey = WakeKey::new(3);
const HANG_WAKE: WakeKey = WakeKey::new(4);
const ARM_WAKE: WakeKey = WakeKey::new(5);
const SHEET_WAKE: WakeKey = WakeKey::new(6);
/// What stayed away can be asked for again after this long, if a screen still wants it.
const AGAIN_SECS: f64 = 60.0;
/// The art is most of the screen, and a pick doesn't last much longer than a minute.
const ART_AGAIN_SECS: f64 = 10.0;
/// How many times the lane plays before it stands still.
const PLAY_LOOPS: f32 = 3.0;
/// How often it's drawn in a second, and in a large window, where each drawing takes twice the work.
const FRAMES: [f64; 2] = [24.0, 20.0];
/// How long one drawing may spend decoding saved icons before the rest wait for the background.
const ICON_TIME: Duration = Duration::from_millis(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen { Home, Find, Past, Draft, Build, Settings, Player }

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Delete { #[default] Idle, Confirm, Done(bool) }

struct Retry { done: u8, due: f64 }

enum Loaded { Icon(String, Option<Image>), Art(i64, Option<Pixels>), Thumb((i64, bool), Option<Pixels>), Told(What, Vec<(What, Told)>), Update(Update) }

enum Missing { Icon(String), Art(i64), Thumb((i64, bool)), Told(What) }

/// What's worth a moment of the window: you lock in, whoever you're up against shows up, or someone else picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment { Lock, Foe, Pick }

impl Moment { /** How many seconds it takes. */ fn takes(self) -> f64 { match self { Moment::Lock => runes::lit_from(9), Moment::Foe => 0.85, Moment::Pick => 0.4 } } }

/// How both teams stood before the last pick, each with its five places, who had the outline, and who has just locked in.
#[derive(Default)]
struct Rows { theirs: [i64; 5], ours: [i64; 5], ring: i64, fresh: Vec<i64> }

/// Where you were before you opened something, for going back to it: whom you had looked up and against whom, what was typed, and how far down the page was.
#[derive(Clone)]
struct Place { up: Option<(View, i64)>, find: Option<String>, lane: &'static str, top: f32, past: Option<past::Past> }

const STEPS_BACK: usize = 30;

/// Where locking in is after `t` seconds, and when it next looks different: only then is it drawn. First the light on you, then rune by rune.
fn locking(t: f64) -> (f64, f64) {
    let all = [0.0, 0.16].into_iter().chain((0..=9).map(runes::lit_from));
    all.fold((0.0, Moment::Lock.takes()), |(at, next), x| if x <= t { (x, next) } else { (at, next.min(x)) })
}

/// How brightly you're lit by then, from 2 down to 0.
fn lit_up(t: f32) -> u8 { if t < 0.16 { 2 } else if t < 0.32 { 1 } else { 0 } }

/// One that's going on: when it was asked for, and when it began, as an enemy waits for their art.
struct Happening { what: Moment, asked: Option<f64>, began: Option<f64> }

/// Drawing the window is most of what opening it costs, and news comes in bursts: League says five things as it
/// connects. The last of them is shown once it's been quiet this long, or this long after the first.
const QUIET: Duration = Duration::from_millis(30);
const MOST: Duration = Duration::from_millis(100);
/// Pictures that are read or fetched in the background are shown together, if they're all here within this long.
const PATIENCE: f64 = 0.15;
/// When they aren't, they're being downloaded, and what came is shown this often.
const TRICKLE: f64 = 0.5;

/// Passes on the last of every burst. It waits here and not in the window, as a window that has rested draws all of
/// itself when it's woken, whatever for.
pub fn gather<T: Send + 'static>(show: impl Fn(T) + Send + Sync + 'static) -> impl Fn(T) + Send + Sync + 'static {
    let (show, held) = (Arc::new(show), Arc::new(Mutex::new((None, Instant::now()))));
    move |v| {
        let mut h = held.lock().unwrap_or_else(|p| p.into_inner());
        let first = h.0.is_none();
        *h = (Some(v), Instant::now());
        if !first { return }
        let (show, held, most) = (show.clone(), held.clone(), h.1 + MOST);
        std::thread::spawn(move || loop {
            let mut h = held.lock().unwrap_or_else(|p| p.into_inner());
            let left = (h.1 + QUIET).min(most).saturating_duration_since(Instant::now());
            if left.is_zero() { let v = h.0.take(); drop(h); if let Some(v) = v { show(v) } return }
            drop(h);
            std::thread::sleep(left);
        });
    }
}

/// A champion's art as it's kept, all of it: enough for the widest window, and 1.3 MB.
const ART: (i32, i32) = (768, 432);
/// The same for the small pictures, and for those in a large window.
const THUMB: [(i32, i32); 2] = [(320, 180), (512, 288)];
/// How many of those are kept once they're off the screen, up to 0.6 MB each: the first screen's dozen and one champion looked up from there.
const THUMBS: usize = 20;
/// How many icons are kept as they came. What's drawn is `sized`, so they're only for a window of another size.
const ICONS: usize = 200;

pub struct State {
    view: View,
    settings: Settings,
    pub engine: Option<Arc<Engine>>,
    /// The one that looks champions up. While one of those is shown, what the first engine says waits in `under`.
    pub book: Option<Arc<Engine>>,
    under: Option<View>,
    /// Whom the champion looked up is against; 0 is nobody.
    against: i64,
    /// Asked for and not here yet: the champion, against whom, and the place to come back to unless it's shown in the place of another.
    next: Option<(i64, i64, Option<Place>)>,
    /// The way back, the last step last.
    trail: Vec<Place>,
    /// How far down this page is.
    scrolled: f32,
    /// Held for its icon, which goes when this drops.
    pub tray: Option<rune::Tray>,
    /// `None` is asked for and not here yet, with the last drawing it was wanted in.
    icons: RefCell<HashMap<String, (Option<Image>, u64)>>,
    /// The same as they're drawn, by how many pixels wide, with the last drawing each was used in.
    sized: RefCell<HashMap<shelf::Key, (Pixels, u64)>>,
    /// Those the last windows left, read when the first icon is drawn.
    shelf: std::cell::OnceCell<shelf::Shelf>,
    /// The icons on disk were this patch's when this window read them. Older ones aren't kept for the next.
    of_now: Cell<bool>,
    /// Icons a screen wanted to draw for the first time; the next frame loads them.
    wanted: RefCell<Vec<String>>,
    /// The art of the few champions on screen, by skin, in the order it was asked for. And the colours of its light.
    art: RefCell<Vec<(i64, Option<Pixels>)>>,
    tones: RefCell<HashMap<i64, looks::Tones>>,
    /// The colour each picture throws on what's near it: a skin's art, and under `-champion` its face.
    hues: RefCell<HashMap<i64, Option<rune::Color>>>,
    /// The sign that the import worked, which draws itself without the rest of the window.
    hex: rune::LiveShape,
    /// The small pictures, by skin and whether it's the larger size, with the last drawing each was in, and those a screen wants for the first time.
    thumbs: RefCell<HashMap<(i64, bool), (Option<Pixels>, u64)>>,
    drawing: Cell<u64>,
    /// The news count at the last `turn()`, so hover/scroll frames don't age out memoised screens' pictures.
    turned: Cell<u64>,
    wanted_thumbs: RefCell<Vec<(i64, bool)>>,
    /// What things do, as Riot tells it. `None` is asked for and not here yet.
    told: RefCell<HashMap<What, Option<Arc<Told>>>>,
    /// How many pictures are on their way, those that came, since when they're waited for, and that it took too long.
    coming: Arc<AtomicUsize>,
    came: Vec<Loaded>,
    waiting: Option<f64>,
    slow: Arc<AtomicBool>,
    /// The window knows that something came while it's slow, and has set itself a time to show it.
    rung: Arc<AtomicBool>,
    /// What the mouse is on.
    tip: Option<tip::Tip>,
    /// Goes up with everything new to show, apart from the lane moving.
    news: u64,
    /// What the last run of the view set. Rune gives the window's size divided by it.
    zoom: Cell<f32>,
    /// How large the window is, in points.
    size: Cell<(f32, f32)>,
    retries: HashMap<String, Retry>,
    /// What couldn't be fetched, and until when it's left alone.
    missing: Vec<(f64, Missing)>,
    /// The skins whose art didn't come the last time, also while it's asked for again.
    artless: Vec<i64>,
    cache: Option<Arc<ImageCache>>,
    waker: Option<Waker>,
    tx: mpsc::Sender<Loaded>,
    rx: mpsc::Receiver<Loaded>,
    settings_open: bool,
    /// League runs in full screen, so nothing can be shown over it.
    covered: bool,
    /// League's scoreboard is on a key we can't see held, so nothing that waits for it shows.
    odd_key: bool,
    /// Whether switching League to Borderless worked, once asked for.
    uncovered: Option<bool>,
    boot: bool,
    /// The part of Settings that's open, and how large League draws its HUD.
    part: settings::Part,
    usual_size: f32,
    /// The newer version that's out.
    update: Option<String>,
    /// How far getting it is, and whether that was asked for during champ select, so it can't wait for the end of it.
    updating: Update,
    hurry: bool,
    /// Whether the report was copied, once asked for.
    reported: Option<bool>,
    delete: Delete,
    /// The row to say who your lane opponent is, and the one to change your lane.
    ask_lane: bool,
    /// How often the light has run over the search between games.
    gleam: u32,
    /// How much of this drawing's time went into icons read at once.
    icon_time: Cell<Duration>,
    /// What's typed to find a champion; `None` while you aren't looking for one. And the lane listed there.
    find: Option<String>,
    find_lane: &'static str,
    /// The enemy whose scouting shows in the hero while in game; 0 is your own laner.
    scout_view: i64,
    /// The Last games filter on a player page: the profile's name and the champion; ("", 0) for none.
    player_filter: (String, i64),
    /// All your games, while they're open.
    past: Option<past::Past>,
    /// The drawer with everyone else for your lane: open, shut again, or never opened in this draft.
    drawer: Option<bool>,
    /// Whom you chose here to ban or pick, 0 for nobody. And the ban or lock-in that asks whether you mean it, and until when.
    aim: i64,
    arm: Option<draft::Aim>,
    until: Instant,
    /// The runes of your own build are being changed, its name as it's typed, and its bin asks whether you mean it, also until then.
    edit: bool,
    naming: Option<String>,
    sure: bool,
    /// Since when that part of the screen is as it is.
    since: Instant,
    /// The last one you showed in League that you wanted, and whom you were about to ban when you no longer could.
    wish: i64,
    missed: Option<(i64, crate::draft::Snag)>,
    /// What to do in the last lane looked at, and which of them is acted out.
    duel: RefCell<((i64, i64), Arc<[Answer]>)>,
    answer: usize,
    /// The lane and answer that's playing, since when, and how far the loop is. None stands still.
    playing: (Option<((i64, i64), usize)>, f64),
    loop_at: Option<f32>,
    /// How wide that lane was drawn, and how far from its sides the champions stand.
    stage: Cell<(f32, f32)>,
    /// The moment that's going on, and how many seconds into it this drawing is.
    moment: Option<Happening>,
    beat: Option<(Moment, f32)>,
    was: Rows,
    /// There's news that isn't drawn yet, as its art is being read.
    held: bool,
    looks: RefCell<looks::Looks>,
    laid: RefCell<looks::Laid>,
    /// Pixels to a point, and whether Windows is asked to keep things still, as of the last run of the view.
    px: Cell<f32>,
    /// How wide the window's own three buttons are.
    buttons: Cell<f32>,
    /// The page is scrolled down.
    moved: bool,
    /// There's more of it below the window.
    more: bool,
    calm: Cell<bool>,
    /// While your game runs: whether another page is drawn up over it, as of the last run of the view. `None` without a game.
    up: Cell<Option<bool>>,
    /// Since when that page is on its way, the game and the page as they were last built, and whether the mouse is on the strip.
    slid: Cell<Option<Instant>>,
    built: Cell<[u64; 2]>,
    hot: bool,
    /// A made-up draft, and where the next one comes in from its thread.
    pub demo: Option<(Draft, Step)>,
    drawn: (mpsc::Sender<(Draft, Step)>, mpsc::Receiver<(Draft, Step)>),
}

impl State {
    fn new() -> State {
        let (tx, rx) = mpsc::channel();
        State {
            view: View::default(), settings: Settings::load(), engine: None, book: None, under: None, against: 0, next: None, trail: vec![], scrolled: 0.0, tray: None, icons: RefCell::default(), sized: RefCell::default(), shelf: Default::default(), of_now: Cell::default(), wanted: RefCell::default(), art: RefCell::default(), tones: RefCell::default(), hues: RefCell::default(), hex: rune::LiveShape::new(hexagon(CLOSES)), thumbs: RefCell::default(), drawing: Cell::default(), turned: Cell::new(u64::MAX), wanted_thumbs: RefCell::default(), told: RefCell::default(), coming: Arc::default(), came: vec![], waiting: None, slow: Arc::default(), rung: Arc::default(), tip: None, news: 0, retries: HashMap::new(), missing: vec![], artless: vec![], cache: None, waker: None,
            tx, rx, settings_open: false, covered: !rune::is_headless() && crate::overlay::covered(), odd_key: false, uncovered: None, boot: false, part: Default::default(), usual_size: 1.0, update: crate::update::known(&statics::dir()), updating: Update::No, hurry: false, reported: None, delete: Delete::Idle, ask_lane: false, gleam: 0, icon_time: Cell::new(Duration::ZERO), find: None, find_lane: "mid", scout_view: 0, player_filter: (String::new(), 0), past: None, drawer: None, aim: 0, arm: None, until: Instant::now(), edit: false, naming: None, sure: false, since: Instant::now(), wish: 0, missed: None,
            duel: RefCell::new(((0, 0), Arc::new([]))), answer: 0, playing: (None, 0.0), loop_at: None, stage: Cell::default(), moment: None, beat: None, was: Rows::default(), held: false, looks: RefCell::default(), laid: RefCell::default(), px: Cell::new(1.0), buttons: Cell::new(138.0), moved: false, more: false, calm: Cell::new(false), up: Cell::new(None), slid: Cell::new(None), built: Cell::default(), hot: false, zoom: Cell::new(1.0), size: Cell::new((0.0, 0.0)), demo: None, drawn: mpsc::channel(),
        }
    }

    fn screen(&self) -> Screen {
        let (v, b) = (&self.view, self.base());
        if self.settings_open { Screen::Settings }
        else if v.statics.is_none() { Screen::Home }
        // A player page is the first engine's, and on top of a champion that's looked up too.
        else if b.profile.is_some() || b.profile_loading || b.profile_miss.is_some() { Screen::Player }
        else if self.find.is_some() { Screen::Find }
        else if v.look != Look::No { Screen::Build }
        else if v.phase != Phase::Select { if self.past.is_some() { Screen::Past } else { Screen::Home } }
        // ARAM deals the champions out, so there's nothing to pick there.
        else if v.pick.champion > 0 && (v.pick.locked || v.mode != "ranked") { Screen::Build }
        else { Screen::Draft }
    }

    /// What's going on in League, also while a champion is looked up on top of it.
    fn base(&self) -> &View { self.under.as_ref().unwrap_or(&self.view) }

    /// While your game runs, whether another page is over it. `None` when there's no build of a game to go back to.
    fn over_game(&self) -> Option<bool> {
        let b = self.base();
        (b.phase == Phase::Game && b.look != Look::No && b.pick.champion > 0 && b.statics.is_some()).then(|| self.screen() != Screen::Build || self.under.is_some())
    }

    /// Whether that page is on its way up or down, also when the view hasn't seen it yet.
    fn sliding(&self) -> bool { self.slid.get().is_some_and(|t| t.elapsed().as_secs_f32() < SHEET) || matches!((self.up.get(), self.over_game()), (Some(a), Some(b)) if a != b) && !self.calm.get() }

    /// Back to your game at once, from however many pages on top of it.
    fn to_game(&mut self, tx: &mut Tx) {
        self.disarm();
        if let Some(e) = &self.engine { e.close_profile() }
        // The engine says so too, a moment later.
        let b = self.under.as_mut().unwrap_or(&mut self.view);
        (b.profile, b.profile_loading, b.profile_miss, b.asked) = (None, false, None, None);
        let top = self.trail.first().map(|p| p.top);
        self.close();
        (self.settings_open, self.hot, self.tip, self.since, self.news) = (false, false, None, Instant::now(), self.news + 1);
        if let Some(top) = top { (self.scrolled, self.moved) = (top, top > 8.0); tx.scroll_to_instant(self.page(), 0.0, top) }
    }

    /// The engine this screen is from.
    fn at(&self) -> Option<&Arc<Engine>> { if self.under.is_some() { self.book.as_ref() } else { self.engine.as_ref() } }

    /// News from the engine. True when there's nothing to draw for it now: it isn't about what's shown, or it's drawn
    /// in a moment, together with its art. Reading that takes 15 ms, and without it the whole window would be drawn twice.
    pub fn told_of(&mut self, v: View) -> bool {
        let _sp = span("ui.told_of");
        let news = self.news;
        self.show(v);
        self.news == news || self.waits_for_art()
    }

    /// News of the champion that's looked up. It opens once there's something to show, so nothing flashes by before.
    pub fn read(&mut self, v: View) -> bool {
        let (champion, foe) = self.next.as_ref().map_or((self.view.pick.champion, self.against), |n| (n.0, n.1));
        let about = if foe > 0 { v.advice.enemies.contains(&foe) } else { v.advice.enemies.is_empty() };
        if v.look != Look::Browse || v.pick.champion != champion || !about || self.next.is_none() && self.under.is_none() { return true }
        if let Some((_, _, from)) = self.next.take() {
            if let Some(p) = from { self.step(p) }
            (self.find, self.settings_open, self.against, self.answer, self.ask_lane) = (None, false, foe, 0, false);
            self.past = None;
        }
        if self.under.is_none() { self.under = Some(self.view.clone()) }
        self.put(v);
        self.waits_for_art()
    }

    fn waits_for_art(&mut self) -> bool {
        let foe = self.lane().map_or(0, |l| l.1 * 1000);
        for skin in [self.on_top(), foe] { if skin > 0 && !matches!(self.screen(), Screen::Find | Screen::Past) { self.art(skin); } }
        let coming: Vec<i64> = self.art.borrow().iter().filter(|a| a.1.is_none() && self.soon(a.0)).map(|a| a.0).collect();
        // What has to be downloaded isn't waited for.
        self.held = !coming.is_empty() && coming.iter().all(|c| self.paths(*c).is_some_and(|p| statics::has_icon(&p[0])));
        self.held
    }

    fn enemy(&self) -> i64 { self.view.advice.versus.as_ref().map_or(0, |v| v.enemy) }

    /// You and the enemy whose lane is at the top of this screen.
    fn lane(&self) -> Option<(i64, i64)> {
        let me = match self.screen() { Screen::Build if self.view.mode == "ranked" => self.view.pick.champion, _ => 0 };
        (me > 0 && self.enemy() > 0).then(|| (me, self.enemy()))
    }

    /// How many seconds into this moment it is, while it's going on.
    fn beat(&self, m: Moment) -> Option<f32> { self.beat.filter(|b| b.0 == m).map(|b| b.1) }

    /// The champion you play most, in the skin you wear; 0 while nobody's known.
    fn yours(&self) -> i64 { self.view.statics.as_ref().and(self.view.ready.first()).map_or(0, |r| self.worn(r.0)) }

    /// The skin you have on, or else the one you last took into a game with this champion.
    fn worn(&self, champion: i64) -> i64 {
        let p = &self.view.pick;
        if p.champion == champion && p.skin / 1000 == champion { return p.skin }
        self.view.you.me.skins.get(&champion).copied().unwrap_or(champion * 1000)
    }

    fn answers(&self, me: i64, foe: i64) -> Arc<[Answer]> {
        let mut d = self.duel.borrow_mut();
        if d.0 != (me, foe) { *d = ((me, foe), duels::answers(me, foe).into()) }
        d.1.clone()
    }

    /// How long pictures wait for each other.
    fn patience(&self) -> f64 { if self.slow.load(SeqCst) { TRICKLE } else { PATIENCE } }

    /// Whether the pictures that came are shown now: all of them at once, or what there is when it takes long.
    fn hang(&mut self, clock: f64, coming: bool, tx: &mut Tx) -> bool {
        let slow = self.slow.load(SeqCst);
        let nothing = self.came.is_empty() && (!coming || slow);
        if !nothing {
            let until = *self.waiting.get_or_insert(clock) + self.patience();
            if coming && clock < until { tx.wake_at_key(HANG_WAKE, until); return false }
        }
        self.waiting = None;
        self.slow.store(coming, SeqCst);
        if nothing { return false }
        for n in std::mem::take(&mut self.came) {
            match n {
                Loaded::Icon(path, i) => { self.icons.get_mut().insert(path, (i, self.drawing.get())); }
                Loaded::Art(c, art) => {
                    self.artless.retain(|a| *a != c);
                    if art.is_none() { self.artless.push(c) }
                    if let Some(a) = self.art.get_mut().iter_mut().find(|a| a.0 == c) { a.1 = art }
                }
                Loaded::Thumb(k, art) => if let Some(t) = self.thumbs.get_mut().get_mut(&k) { t.0 = art },
                Loaded::Told(..) | Loaded::Update(_) => {}
            }
        }
        true
    }

    /// Whether something has to stand in for a skin's art: it couldn't be had. While it's on its way nothing does, however long it takes.
    fn artless(&self, skin: i64) -> bool { rune::is_headless() || self.artless.contains(&skin) }

    /// Whether a skin's art may still be here in a moment, so the news can wait for it.
    fn soon(&self, skin: i64) -> bool { self.coming.load(SeqCst) > 0 && !self.slow.load(SeqCst) && !self.missing.iter().any(|m| matches!(m.1, Missing::Art(c) if c == skin)) }

    /// What a thread brings a picture with. Only the last one on its way wakes the window, and when it takes long the first of each round.
    fn bring(&self) -> Option<impl Fn(Loaded) + Clone + Send + 'static> {
        let (waker, tx, coming, slow, rung) = (self.waker.clone()?, self.tx.clone(), self.coming.clone(), self.slow.clone(), self.rung.clone());
        Some(move |n| { let _ = tx.send(n); if coming.fetch_sub(1, SeqCst) == 1 || slow.load(SeqCst) && !rung.swap(true, SeqCst) { waker() } })
    }

    pub fn show(&mut self, v: View) {
        let (old, phase) = (&self.base().pick, self.base().phase);
        let locked = v.pick.locked != old.locked || v.phase != phase;
        let moved = locked || v.pick.champion != old.champion;
        if moved { self.ask_lane = false }
        if locked { self.drawer = None }
        let quiet = |p: Phase| matches!(p, Phase::NoClient | Phase::Idle);
        // That it was switched stays to be read when League's client opens.
        if v.phase != phase { (self.covered, self.uncovered) = (self.is_covered(), self.uncovered.filter(|ok| *ok && quiet(phase) && quiet(v.phase))) }
        if quiet(v.phase) && self.settings.show && !rune::is_headless() && self.demo.is_none() && crate::overlay::uncover_once() { (self.covered, self.uncovered) = (self.is_covered(), Some(true)) }
        // A draft begins, or you hover another champion in League, lock in or are dealt one: that's what you want to see now.
        if moved && (phase == Phase::Select || matches!(v.phase, Phase::Select | Phase::Game)) { self.close() }
        if v.phase == Phase::Select && phase != Phase::Select { self.settings_open = false }
        let recent = !Arc::ptr_eq(&v.recent, &self.view.recent);
        if recent && self.past.is_some() {
            let games = Arc::new(self.past_games(&v.recent));
            if let Some(p) = &mut self.past { p.games = games; }
        }
        if self.under.is_none() {
            let had = build::went_in(self).is_some();
            self.put(v);
            if !had && build::went_in(self).is_some() { self.close_hex() }
            return
        }
        // The rest waits until you're back from the champion you're looking up. Only this is on its screen too, and a player page on top of it.
        let player = |v: &View| (v.profile.as_ref().map(Arc::as_ptr), v.profile_loading, v.profile_miss.clone(), v.asked.clone());
        let turned = player(&v) != player(self.base());
        let new = turned || !Arc::ptr_eq(&v.ready, &self.view.ready) || v.advice.bench != self.base().advice.bench;
        (self.view.ready, self.view.added, self.view.you, self.view.recent) = (v.ready.clone(), v.added, v.you.clone(), v.recent.clone());
        if new { self.news += 1 }
        if turned { self.tip = None }
        self.under = Some(v);
        self.install();
    }

    /// Draw this from now on.
    fn put(&mut self, v: View) {
        let lane = self.lane();
        let about = |s: &State| (s.screen(), s.view.pick.champion, s.enemy());
        let before = about(self);
        let of = (v.pick.champion, v.position.as_str()) == (self.view.pick.champion, self.view.position.as_str());
        if !of || v.play.own().is_none() { (self.edit, self.naming, self.sure) = (false, None, false) }
        let was_locked = self.view.pick.locked;
        let picking = |v: &View| v.phase == Phase::Select && v.mode == "ranked";
        let was = picking(&self.view);
        let (old, new) = (&self.view.advice, &v.advice);
        let fresh: Vec<i64> = new.enemies.iter().filter(|c| !old.enemies.contains(c)).chain(new.sure.iter().filter(|c| !old.sure.contains(c))).copied().collect();
        let picks = was && picking(&v) && (!fresh.is_empty() || !new.enemies.is_empty() && new.enemies != old.enemies);
        if picks { self.was = Rows { theirs: lane::theirs(self), ours: draft::ours(self), ring: lane::ringed(self), fresh } }
        let (could, hovered) = (draft::aim(self), self.view.pick.champion);
        self.view = v;
        // The scouting view of another enemy lasts only while the game runs.
        if self.view.phase != Phase::Game { self.scout_view = 0 }
        // A champion looked up is on top of the draft, which is where it was once that's closed.
        if self.view.look == Look::No { self.follow(could, hovered) }
        // League says something about once a second; a card being read stays unless it's about something else now.
        if about(self) != before { self.tip = None }
        if self.lane() != lane { self.answer = 0 }
        if was && picking(&self.view) {
            let locked = !was_locked && self.view.pick.locked;
            let what = if locked { Some(Moment::Lock) } else if before.0 == Screen::Build && lane.is_none() && self.lane().is_some() { Some(Moment::Foe) }
                // The larger ones aren't cut short by it.
                else if picks && self.moment.as_ref().is_none_or(|m| m.what == Moment::Pick) { Some(Moment::Pick) } else { None };
            if let Some(what) = what { self.moment = Some(Happening { what, asked: None, began: None }) }
        } else { self.moment = None }
        // Only the first screen, ARAM and a champion you look up have small pictures.
        if matches!(self.screen(), Screen::Draft | Screen::Build) && self.view.mode == "ranked" && self.view.look != Look::Browse { self.thumbs.get_mut().clear() }
        self.news += 1;
        self.install();
    }

    /// Closes the sign of a finished import, once.
    fn close_hex(&self) {
        const STEPS: u32 = 14;
        if rune::is_headless() || self.calm.get() { return }
        let hex = self.hex.clone();
        hex.set(hexagon(0.0));
        std::thread::spawn(move || for i in 1..=STEPS { std::thread::sleep(Duration::from_secs_f32(CLOSES / STEPS as f32)); hex.set(hexagon(CLOSES * i as f32 / STEPS as f32)); });
    }

    /// Download it, away from the window. What's here already goes in now, whatever League is doing.
    fn get_update(&mut self) {
        if self.demo.is_some() || crate::win::test() { return }
        if matches!(self.updating, Update::Ready(_)) { self.hurry = true; return self.install() }
        let Some(waker) = self.waker.clone() else { return };
        (self.updating, self.hurry, self.news) = (Update::Getting(0), self.base().phase == Phase::Select, self.news + 1);
        let (web, tx) = (self.web(), self.tx.clone());
        std::thread::spawn(move || {
            let say = |u| { let _ = tx.send(Loaded::Update(u)); waker() };
            say(crate::update::get(&web, |n| say(Update::Getting(n))).map_or(Update::Failed, Update::Ready))
        });
    }

    /// Whether what was downloaded waits: Locket never closes by itself while you pick or as a game starts.
    fn holds(&self) -> bool { !self.hurry && matches!(self.base().phase, Phase::Select | Phase::Game) }

    /// The website went back to an older Locket.
    fn goes_back(&self) -> bool { self.update.as_deref().is_some_and(crate::update::older) }

    /// Put the new Locket in this one's place, which closes this one.
    fn install(&mut self) {
        if !matches!(self.updating, Update::Ready(_)) || self.holds() { return }
        let (Update::Ready(new), Some(waker)) = (std::mem::replace(&mut self.updating, Update::Installing), self.waker.clone()) else { return };
        let (tx, back) = (self.tx.clone(), self.goes_back());
        std::thread::spawn(move || { let ran = crate::update::install(&statics::dir(), &new, back); let _ = tx.send(Loaded::Update(if back && ran { Update::No } else { Update::Failed })); waker() });
    }

    /// Look for a champion with this typed. It starts in the lane you're in now, or the one you play most.
    fn type_in(&mut self, t: String) {
        self.disarm();
        if self.find.is_none() {
            let v = self.base();
            let lane = if v.phase == Phase::Select && !draft::here(v).is_empty() { draft::here(v) } else { v.ready.first().map_or("", |r| r.1.as_str()) };
            let lane = LANES.iter().find(|l| l.0 == lane).map_or(self.find_lane, |l| l.0);
            self.step(self.place());
            self.find_lane = lane;
        }
        (self.find, self.tip, self.next) = (Some(t), None, None);
        self.news += 1;
    }

    fn place(&self) -> Place { Place { up: self.under.as_ref().map(|_| (self.view.clone(), self.against)), find: self.find.clone(), lane: self.find_lane, top: self.scrolled, past: self.past.clone() } }

    /// This window's games: every one kept when there's an engine, else the newest few shown.
    fn past_games(&self, recent: &Arc<Vec<crate::history::Game>>) -> Vec<crate::history::Game> {
        match (&self.engine, self.demo.is_none()) { (Some(e), true) => e.games(), _ => (**recent).clone() }
    }

    /// All your games, from the top, with nothing chosen.
    fn see_past(&mut self) {
        self.disarm();
        self.step(self.place());
        let games = self.past_games(&self.view.recent);
        (self.find, self.next, self.tip) = (None, None, None);
        self.past = Some(past::Past { games: Arc::new(games), filter: Default::default(), shown: 30, open: None });
        self.news += 1;
    }

    /// On from this place to another.
    fn step(&mut self, from: Place) {
        if self.trail.len() >= STEPS_BACK { self.trail.remove(0); }
        self.trail.push(from);
        (self.scrolled, self.moved) = (0.0, false);
    }

    /// A window near the size of a screen takes long to draw.
    fn large(&self) -> bool { let (w, h) = self.size.get(); w * h > 1_100_000.0 }

    /// The page this screen scrolls. Each one opened is new, so it starts at its top.
    fn page(&self) -> String { format!("body-{}-{:?}", self.trail.len(), self.screen()) }

    /// Look a champion up in this lane, by itself or against `foe`. It's on top of what's going on, which goes on under it.
    fn browse(&mut self, champion: i64, lane: &str, foe: i64) { let from = self.place(); self.ask(champion, lane, foe, Some(from)) }

    fn ask(&mut self, champion: i64, lane: &str, foe: i64, from: Option<Place>) {
        self.disarm();
        self.next = Some((champion, foe, from));
        let (Some(book), Some(e)) = (&self.book, &self.engine) else { return };
        let v = self.base();
        // In a draft, whoever is there to choose from is really there.
        let foes = if v.phase == Phase::Select { v.advice.enemies.clone() } else { vec![] };
        book.look_up(e, champion, lane, foe, foes);
    }

    /// The same with a champion on the bench. From one to the next is no step, and yours is what's going on.
    fn peek(&mut self, champion: i64) {
        if champion == self.base().pick.champion { return self.close() }
        if self.under.is_none() { return self.browse(champion, "", 0) }
        if champion != self.view.pick.champion { self.ask(champion, "", 0, None) }
    }

    /// Close everything on top of what's going on.
    fn close(&mut self) {
        (self.next, self.find, self.past) = (None, None, None);
        self.trail.clear();
        self.down();
    }

    /// Away from the champion that's looked up.
    fn down(&mut self) {
        let Some(v) = self.under.take() else { return };
        self.put(v);
        self.answer = 0;
        if let Some(b) = &self.book { b.leave() }
    }

    /// The lane a champion opens in from the find screen: the lane you play them in, else their main one.
    fn found_lane(v: &View, typed: bool, tab: &str, champion: i64) -> String {
        if !typed { return tab.into() }
        v.ready.iter().find(|r| r.0 == champion).map(|r| r.1.clone()).unwrap_or_else(|| {
            crate::draft::main_lane(v.lanes.as_deref(), champion).map_or_else(String::new, |l| crate::draft::LANES[l].into())
        })
    }

    /// The same from the search: a typed name in the lane you play them in, else their main one;
    /// a card in a lane tab in that lane.
    fn open(&mut self, champion: i64) {
        let typed = self.find.as_deref().is_some_and(|t| !t.is_empty());
        let lane = Self::found_lane(&self.view, typed, self.find_lane, champion);
        self.browse(champion, &lane, 0)
    }

    /// The same from "You play": in the lane you play them.
    fn open_mine(&mut self, champion: i64) {
        let lane = Self::found_lane(&self.view, true, self.find_lane, champion);
        self.browse(champion, &lane, 0)
    }

    /// Whether a champion is looked up by itself.
    fn solo(&self) -> bool { self.view.look == Look::Browse && self.view.advice.enemies.is_empty() }

    /// Whether the champion being looked up is one of yours in this lane. `None` until its lane is known.
    fn is_mine(&self) -> Option<bool> {
        let v = &self.view;
        (v.look == Look::Browse && v.mode == "ranked" && v.pick.champion > 0 && !v.position.is_empty()).then(|| v.ready.iter().any(|r| r.0 == v.pick.champion && r.1 == v.position))
    }

    /// It becomes one of yours in this lane, or is no longer. Both engines go by that.
    fn keep(&mut self, on: bool) {
        if let Some(b) = self.at() { b.keep(on) }
        if self.under.is_some() && let Some(e) = &self.engine { e.yours_changed() }
    }

    /// The champion being looked up, against somebody else.
    fn look_into(&mut self, foe: i64) {
        let (me, lane) = (self.view.pick.champion, self.view.position.clone());
        self.browse(me, &lane, foe);
    }

    /// Buy another item in the place of one.
    fn swap(&mut self, from: i64, to: i64) {
        self.tip = None;
        self.news += 1;
        match self.at().cloned() { Some(e) => e.set_item(from, to), None => self.view.swaps.push((from, to)) }
    }

    fn is_covered(&self) -> bool { !rune::is_headless() && self.demo.is_none() && crate::overlay::covered() }

    /// League was switched to full screen or out of it, in its own settings.
    pub fn covers(&mut self, covered: bool) { if self.demo.is_none() && self.covered != covered { (self.covered, self.news) = (covered, self.news + 1) } }

    fn can_uncover(&self) -> bool { self.covered && matches!(self.base().phase,Phase::NoClient | Phase::Idle) && self.uncovered.is_none() }

    fn uncover(&mut self) {
        self.uncovered = Some(self.demo.is_none() && self.base().phase != Phase::Game && crate::overlay::uncover());
        self.covered = self.is_covered();
    }

    fn open_settings(&mut self) {
        self.disarm();
        (self.settings_open, self.boot, self.delete, self.reported, self.covered) = (true, crate::win::starts_with_windows(), Delete::Idle, None, self.is_covered());
        (self.usual_size, self.odd_key) = if rune::is_headless() || self.demo.is_some() { (1.0, false) } else { (crate::overlay::usual_size(), crate::overlay::odd_key()) };
    }

    pub fn newer(&mut self, version: String) { (self.update, self.news) = (Some(version), self.news + 1) }

    /// Copy what's needed to find a problem and open the page to paste it in. The player reads it before it goes anywhere.
    fn report(&mut self, tx: &mut Tx) {
        if crate::win::test() { self.reported = Some(true); return }
        tx.copy_then(crate::report::text(self.base(),&self.settings, self.update.as_deref()), |s: &mut State, done, _| s.reported = Some(done.is_ok()));
        open(tx, "report");
    }

    /// One step larger or smaller than now. Back at League's own size it follows that again.
    fn resize_marks(&mut self, by: f32) {
        self.settings.hud = resized(self.settings.hud, self.usual_size, by);
        self.push_settings();
    }

    fn push_settings(&mut self) { self.news += 1; crate::overlay::tune(over(&self.settings)); match &self.engine { Some(e) => e.set_settings(self.settings), None => self.settings.save() } }

    fn set_lane(&mut self, lane: &'static str) {
        (self.ask_lane, self.news) = (false, self.news + 1);
        match self.at().cloned() { Some(e) => e.set_position(lane), None => self.view.position = lane.into() }
    }

    fn choose_enemy(&mut self, champion: i64) {
        if self.under.is_some() { self.against = champion }
        if let Some(e) = self.at() { e.set_enemy(champion) }
    }

    /// Whom a choice of runes is for: this screen, and the draft too when you're looking at the champion you hover there.
    fn choosers(&self) -> Vec<Arc<Engine>> {
        let too = self.same_under() && self.base().phase == Phase::Select && !self.base().pick.locked;
        self.at().into_iter().chain(self.engine.as_ref().filter(|_| too)).cloned().collect()
    }

    /// The champion that's looked up is the one under it, in the same lane.
    fn same_under(&self) -> bool {
        let (v, b) = (&self.view, self.base());
        self.under.is_some() && (v.pick.champion, &v.position, &v.mode) == (b.pick.champion, &b.position, &b.mode)
    }

    /// Whether deleting your build also takes it off what's under this screen: a build that's gone can't stay on there, also once you're locked in. In the game you still play it.
    fn drops_under(&self) -> bool { let b = self.base(); self.same_under() && (b.phase == Phase::Select || b.look == Look::Lobby) }

    fn apply_page(&mut self, page: Option<Page>) {
        self.view.choose(page.clone().map_or(Way::Usual, Way::Page));
        (self.tip, self.edit, self.sure) = (None, false, false);
        self.news += 1;
        for e in self.choosers() { e.set_page(page.clone()) }
    }

    fn apply_style(&mut self, style: Option<Style>) {
        self.view.choose(style.clone().map_or(Way::Usual, Way::Style));
        (self.tip, self.edit, self.sure) = (None, false, false);
        self.news += 1;
        for e in self.choosers() { e.set_style(style.clone()) }
    }

    /// The first, second or third way to play, as with the buttons over the runes.
    fn choose_slot(&mut self, n: usize) -> bool {
        let (ways, pages) = (ways(&self.view), alt_pages(&self.view));
        if let Some((style, _)) = ways.get(n) { self.apply_style(style.clone()); return true }
        if !ways.is_empty() || n > pages.len() { return false }
        self.apply_page(n.checked_sub(1).map(|i| pages[i].clone()));
        true
    }

    /// Back to where this screen was opened from, as it was left.
    fn back(&mut self, tx: &mut Tx) {
        if self.arm.is_some() || self.sure { return self.disarm() }
        // Whatever this brings back was only just there.
        self.since = Instant::now();
        (self.next, self.news) = (None, self.news + 1);
        // A player page closes back to what's behind it.
        if self.screen() == Screen::Player {
            if let Some(e) = &self.engine { e.close_profile(); }
            return;
        }
        if self.screen() == Screen::Draft && self.drawer == Some(true) { self.drawer = Some(false); return }
        if self.settings_open { self.settings_open = false; return }
        let Some(p) = self.trail.pop() else {
            if self.under.is_none() && self.find.is_none() && self.view.look == Look::Lobby && let Some(e) = &self.engine { e.leave() }
            return self.close()
        };
        (self.find, self.find_lane, self.tip, self.ask_lane) = (p.find, p.lane, None, false);
        self.past = p.past;
        match p.up {
            Some((v, foe)) => {
                (self.against, self.answer) = (foe, 0);
                let v = View { ready: self.view.ready.clone(), added: self.view.added, ..v };
                self.put(v.clone());
                if let Some(b) = &self.book { b.reopen(v, foe) }
            }
            None => self.down(),
        }
        (self.scrolled, self.moved) = (p.top, p.top > 8.0);
        tx.scroll_to_instant(self.page(), 0.0, p.top);
    }

    /// An icon, or `None` until it's there. What's on disk is decoded at once while that's cheap, so a saved picture costs no second drawing; what has to be downloaded, or comes after that (no new one is started after ICON_TIME), waits.
    fn image(&self, path: String) -> Option<Image> {
        let stamp = self.drawing.get();
        if let Some(i) = self.icons.borrow_mut().get_mut(&path) { i.1 = stamp; return i.0.clone() }
        let now = if rune::is_headless() || self.icon_time.get() < ICON_TIME {
            let at = Instant::now();
            let now = ours(&path).unwrap_or_else(|| statics::saved_icon(&path)).and_then(|bytes| decode(self.cache.as_ref()?, &path, Some(bytes)));
            self.icon_time.set(self.icon_time.get() + at.elapsed());
            now
        } else { None };
        let mut all = self.icons.borrow_mut();
        // Those still on their way stay, or they'd be asked for twice; of the rest the oldest go first.
        evict(&mut all, ICONS, stamp, |i| i.is_none());
        all.insert(path.clone(), (now.clone(), stamp));
        drop(all);
        if now.is_none() {
            self.coming.fetch_add(1, SeqCst);
            self.wanted.borrow_mut().push(path);
            if let Some(w) = &self.waker { w() }
        }
        now
    }

    /// An icon in the size it's drawn at, in pixels, or with 0 in its own.
    fn sized(&self, path: String, px: u32) -> Option<Pixels> {
        let key = (path, px);
        let stamp = self.drawing.get();
        if let Some(p) = self.sized.borrow_mut().get_mut(&key) { p.1 = stamp; return Some(p.0.clone()) }
        let _sp = span("ui.new_icon");
        let kept = if rune::is_headless() { None } else { self.shelf.get_or_init(|| {
            let _sp = span("ui.load_icons");
            self.of_now.set(self.view.statics.as_ref().is_some_and(|s| statics::icons_are_of(&s.version)));
            shelf::Shelf::load(&statics::dir().join(SHELF))
        }).get(&(statics::icon_name(&key.0), px)) };
        let p = match kept {
            Some(p) => p,
            None => {
                let img = self.image(key.0.clone())?;
                // As it comes when it's already the size it's drawn at; otherwise made once, not copied on every drawing.
                if px == 0 { img.pixels().clone() } else {
                    match lane::raw(img.pixels(), |(w, h, raw)| if w == px && h == px { None } else { Some(looks::sized((w, h, raw), px, px, 256)) })? {
                        Some(p) => Pixels::from_rgba(p.w, p.h, p.rgba),
                        None => img.pixels().clone(),
                    }
                }
            }
        };
        let mut all = self.sized.borrow_mut();
        // A window being resized goes through a few sizes; the oldest go first.
        evict(&mut all, 600, stamp, |_| false);
        all.insert(key, (p.clone(), stamp));
        Some(p)
    }

    /// The icons of this window for the next one. The ones in the exe can change with it, so they stay out.
    fn keep_icons(&self) {
        let _sp = span("ui.keep_icons");
        let used: HashMap<_, _> = self.sized.borrow().iter().filter(|(k, _)| !k.0.starts_with("riot/")).map(|(k, (p, _))| ((statics::icon_name(&k.0), k.1), p.clone())).collect();
        if let Some(s) = self.shelf.get().filter(|_| self.of_now.get()) { s.save(&statics::dir().join(SHELF), &used) }
    }

    /// The art of a champion in one of its skins, or `None` until it's there.
    fn art(&self, skin: i64) -> Option<Pixels> {
        if let Some(a) = self.art.borrow().iter().find(|a| a.0 == skin) { return a.1.clone() }
        let paths = self.paths(skin)?;
        let mut all = self.art.borrow_mut();
        // Over a game there are two on the page and two in the strip.
        if all.len() >= if self.up.get() == Some(true) { 4 } else { 3 } { all.remove(0); }
        if rune::is_headless() { all.push((skin, picture(&paths, ART, statics::saved_icon))); return all.last()?.1.clone() }
        all.push((skin, None));
        let (bring, web) = (self.bring()?, self.web());
        self.coming.fetch_add(1, SeqCst);
        std::thread::spawn(move || bring(Loaded::Art(skin, picture(&paths, ART, |p| statics::icon(&web, p)))));
        if let Some(w) = &self.waker { w() } // It's only waited for so long.
        None
    }

    /// Where a skin's art is, and that of the champion as it comes, for a skin Riot has none of.
    fn paths(&self, skin: i64) -> Option<[String; 2]> { let st = self.view.statics.as_ref()?; Some([st.art(skin)?, st.art(skin / 1000 * 1000)?]) }

    /// The colours an art throws on the page, once it's there.
    fn tones(&self, skin: i64) -> Option<looks::Tones> {
        if skin <= 0 { return None }
        if let Some(t) = self.tones.borrow().get(&skin) { return Some(*t) }
        let art = self.art.borrow().iter().find(|a| a.0 == skin)?.1.clone()?;
        let _sp = span("ui.tones");
        let t = lane::raw(&art, looks::tones)?;
        self.tones.borrow_mut().insert(skin, t);
        Some(t)
    }

    /// The colour of a skin's art, once that's here. With a size it's that of the champion's face as it's drawn there.
    fn hue(&self, skin: i64, z: f32) -> Option<rune::Color> {
        if skin <= 0 { return None }
        let key = if z > 0.0 { -(skin / 1000) } else { skin };
        if let Some(h) = self.hues.borrow().get(&key) { return *h }
        let from = if z > 0.0 { self.sized(self.view.statics.as_ref()?.champion_icon(skin / 1000)?, pixels(self, z))? } else {
            let art = self.art.borrow().iter().find(|a| a.0 == skin).and_then(|a| a.1.clone());
            art.or_else(|| { let t = self.thumbs.borrow(); [true, false].iter().find_map(|l| t.get(&(skin, *l))?.0.clone()) })?
        };
        let _sp = span("ui.hue");
        let h = lane::raw(&from, looks::accent)?.map(|(chroma, hue)| rune::oklch(0.76, chroma, hue));
        self.hues.borrow_mut().insert(key, h);
        h
    }

    /// The skin at the top of this screen, which gives everything on it its colour.
    fn on_top(&self) -> i64 {
        match self.screen() { Screen::Home => home::on_top(self), Screen::Draft => draft::on_top(self), Screen::Build => self.worn(self.view.pick.champion), Screen::Player => player::on_top(self), Screen::Find | Screen::Settings | Screen::Past => self.yours() }
    }

    /// A new drawing begins. Looking up one champion after another leaves their small pictures behind: with too many, those the last drawing didn't have go.
    fn turn(&self) {
        let last = self.drawing.replace(self.drawing.get().wrapping_add(1));
        let mut all = self.thumbs.borrow_mut();
        if all.len() > THUMBS { all.retain(|_, t| t.1 == last) }
    }

    /// The art again, for a small picture. There can be a dozen, so they're read apart and a few at a time.
    fn thumb(&self, skin: i64, large: bool) -> Option<Pixels> {
        if let Some(t) = self.thumbs.borrow_mut().get_mut(&(skin, large)) { t.1 = self.drawing.get(); return t.0.clone() }
        let now = if rune::is_headless() { picture(&self.paths(skin)?, THUMB[large as usize], statics::saved_icon) } else { None };
        self.thumbs.borrow_mut().insert((skin, large), (now.clone(), self.drawing.get()));
        if now.is_none() && !rune::is_headless() {
            self.coming.fetch_add(1, SeqCst);
            self.wanted_thumbs.borrow_mut().push((skin, large));
            if let Some(w) = &self.waker { w() }
        }
        now
    }

    /// Whether nothing more is to be expected of a small picture for now.
    fn no_thumb(&self, skin: i64) -> bool { rune::is_headless() || self.missing.iter().any(|m| matches!(m.1, Missing::Thumb(k) if k.0 == skin)) }

    fn fetch_thumbs(&self, all: Vec<(i64, bool)>) {
        let (Some(bring), false) = (self.bring(), all.is_empty()) else { return };
        let all: Vec<_> = all.into_iter().map(|k| (k, self.paths(k.0))).collect();
        for part in all.chunks(all.len().div_ceil(4)) {
            let (part, web, bring) = (part.to_vec(), self.web(), bring.clone());
            std::thread::spawn(move || for (k, paths) in part { bring(Loaded::Thumb(k, paths.and_then(|p| picture(&p, THUMB[k.1 as usize], |p| statics::icon(&web, p))))) });
        }
    }

    fn web(&self) -> ureq::Agent { self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone()) }

    /// What something does, or `None` until it's read.
    fn told(&self, what: What) -> Option<Arc<Told>> {
        if let Some(t) = self.told.borrow().get(&what) { return t.clone() }
        let st = self.view.statics.clone()?;
        let web = self.web();
        let keep = |all: Vec<(What, Told)>| self.told.borrow_mut().extend(all.into_iter().map(|(w, t)| (w, Some(Arc::new(t)))));
        if rune::is_headless() { keep(words::tell(&web, &st, what)); return self.told.borrow().get(&what).cloned().flatten() }
        // The abilities of a champion come together.
        let all = if let What::Ability(c, _) = what { "PQWER".chars().map(|k| What::Ability(c, k)).collect() } else { vec![what] };
        self.told.borrow_mut().extend(all.into_iter().map(|w| (w, None)));
        let (waker, tx) = (self.waker.clone()?, self.tx.clone());
        std::thread::spawn(move || { let _ = tx.send(Loaded::Told(what, words::tell(&web, &st, what))); waker() });
        None
    }

    /// A part of the screen that stands still while the lane moves, so that costs only itself.
    /// The name is the element's key too, so it must not match any button's id: the first match is clicked.
    fn still(&self, name: &'static str, size: (f32, f32), build: impl FnOnce() -> El) -> El {
        // What to buy has no part in a moment, the runes only in locking in, and of that the rest has only the light. A pick is only where the enemies are.
        // The curve is invisible until 0.3 s into an enemy's arrival, so it needs no new drawing before then.
        let beat = self.beat.and_then(|(m, t)| match (name, m) {
            ("head" | "rest", Moment::Pick) => Some(t.to_bits()),
            ("top", Moment::Foe) => Some(t.max(0.3).to_bits()),
            ("top", Moment::Lock) => None,
            (_, Moment::Pick) | ("path" | "cards" | "small" | "skills" | "combos" | "words" | "versus", _) | ("runes" | "rest", Moment::Foe) => None,
            ("runes" | "rest", _) | (_, Moment::Foe) => Some(t.to_bits()),
            _ => Some(lit_up(t) as u32).filter(|l| *l > 0),
        });
        rune::memo(name, (self.news, self.ask_lane, beat, self.px.get().to_bits(), size.0.to_bits(), size.1.to_bits()), build)
    }

    /// Fetch icons off the UI thread, a few at a time.
    fn fetch_icons(&self, paths: Vec<String>) {
        let (Some(bring), Some(cache), false) = (self.bring(), &self.cache, paths.is_empty()) else { return };
        let web = self.web();
        // Riot takes about half a second for each, however small. Whoever is done takes the next, so a slow one holds up nothing.
        let (many, left) = (paths.len().min(statics::AT_ONCE), Arc::new(Mutex::new(paths.into_iter())));
        for _ in 0..many {
            let (left, web, bring, cache) = (left.clone(), web.clone(), bring.clone(), cache.clone());
            let next = move || left.lock().unwrap_or_else(|p| p.into_inner()).next();
            std::thread::spawn(move || while let Some(p) = next() { let i = decode(&cache, &p, ours(&p).unwrap_or_else(|| statics::icon(&web, &p))); bring(Loaded::Icon(p, i)) });
        }
    }

    /// A new made-up draft, drawn off the UI thread as it may have to ask OP.GG.
    pub fn draw(&self, step: Step) {
        let (Some(e), tx, waker) = (self.engine.clone(), self.drawn.0.clone(), self.waker.clone()) else { return };
        std::thread::spawn(move || if let Ok(d) = e.draw() { e.play(&d, step); let _ = tx.send((d, step)); if let Some(w) = waker { w() } });
    }
}

fn resized(hud: f32, usual: f32, by: f32) -> f32 {
    let next = ((if hud > 0.0 { hud } else { usual } + by) * 20.0).round() / 20.0;
    if (next - usual).abs() < 0.026 { 0.0 } else { next.clamp(0.5, 1.5) }
}

/// How large an icon is kept, in points. Runes are drawn smaller, and there are many.
fn icon_size(path: &str) -> f32 { if path.contains("perk-images") { 44.0 } else { 60.0 } }

/// An art read at this size: the first of these that's there.
fn picture(paths: &[String; 2], (w, h): (i32, i32), get: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Pixels> {
    let _sp = span("ui.picture");
    let one = |p: &String| crate::panel::art(&get(p)?, w, h).map(|p| Pixels::from_rgba(w as u32, h as u32, p));
    one(&paths[0]).or_else(|| (paths[0] != paths[1]).then(|| one(&paths[1])).flatten())
}

/// One of the icons that are in the exe, if the path is of those.
fn ours(path: &str) -> Option<Option<Vec<u8>>> { path.strip_prefix("riot/").map(|n| riot::icon(n).map(<[u8]>::to_vec)) }

/// An icon that's ready to draw.
fn decode(cache: &ImageCache, path: &str, bytes: Option<Vec<u8>>) -> Option<Image> {
    let _sp = span("ui.decode");
    let i = cache.load_scaled(bytes?, icon_size(path), 2.0);
    let _ = i.wait();
    Some(i)
}

fn ways(v: &View) -> Vec<(Option<Style>, Style)> { v.ways() }
fn alt_pages(v: &View) -> Vec<Page> { v.alt_pages() }

/// A picture is only handed over once it's decoded, so the cache has nothing to wake the window for.
fn setup(s: &mut State, waker: Waker) { (s.cache, s.waker) = (Some(Arc::new(ImageCache::new(Arc::new(|| {})))), Some(waker)) }

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let _sp = span("ui.poll");
    let mut changed = s.tire(clock, tx);
    // They're shown now, so whatever comes from here on rings again. Before looking what came: then none is missed.
    if s.waiting.is_none_or(|w| clock >= w + s.patience()) { s.rung.store(false, SeqCst) }
    // Asked first: then none of them can have come in between.
    let coming = s.coming.load(SeqCst) > 0;
    while let Ok(got) = s.rx.try_recv() {
        let path = match got {
            Loaded::Icon(path, Some(i)) => { s.retries.remove(&path); s.came.push(Loaded::Icon(path, Some(i))); continue }
            Loaded::Icon(path, None) => path,
            Loaded::Update(u) => { (s.updating, changed) = (u, true); s.install(); continue }
            Loaded::Art(c, art) => { if art.is_none() { s.missing.push((clock + ART_AGAIN_SECS, Missing::Art(c))) } s.came.push(Loaded::Art(c, art)); continue }
            Loaded::Thumb(k, art) => { if art.is_none() { s.missing.push((clock + AGAIN_SECS, Missing::Thumb(k))) } s.came.push(Loaded::Thumb(k, art)); continue }
            Loaded::Told(what, all) => { changed = true; if all.is_empty() { s.missing.push((clock + AGAIN_SECS, Missing::Told(what))) } s.told.get_mut().extend(all.into_iter().map(|(w, t)| (w, Some(Arc::new(t))))); continue }
        };
        let done = s.retries.get(&path).map_or(0, |r| r.done);
        match RETRY_SECS.get(done as usize) { Some(wait) => { s.retries.insert(path, Retry { done: done + 1, due: clock + wait }); } None => { s.retries.remove(&path); s.missing.push((clock + AGAIN_SECS, Missing::Icon(path))); } }
    }
    changed |= s.hang(clock, coming, tx) | forget_missing(s, clock);
    while let Ok(d) = s.drawn.1.try_recv() { (s.demo, changed) = (Some(d), true) }
    if changed { s.news += 1 }
    let mut now = s.wanted.take();
    for (p, r) in s.retries.iter_mut().filter(|(_, r)| r.due <= clock) { r.due = f64::INFINITY; s.coming.fetch_add(1, SeqCst); now.push(p.clone()) }
    s.fetch_icons(now);
    let thumbs = s.wanted_thumbs.take();
    s.fetch_thumbs(thumbs);
    // What stayed away is only worth waking up for while someone's looking.
    let missing = s.missing.iter().map(|m| m.0).filter(|_| tx.window_visible());
    match s.retries.values().map(|r| r.due).filter(|d| d.is_finite()).chain(missing).min_by(f64::total_cmp) { Some(due) => tx.wake_at_key(RETRY_WAKE, due), None => tx.cancel_wake(RETRY_WAKE) }
    // It wakes up again for the art, or when that takes too long.
    if s.held && !changed && coming { return false }
    if s.held { s.since = Instant::now() }
    let changed = std::mem::take(&mut s.held) | play(s, clock, tx) | changed;
    let sliding = s.sliding();
    // Once it's there, what was under it goes.
    let there = !sliding && s.slid.take().is_some();
    if sliding { tx.wake_at_key(SHEET_WAKE, clock + s.slid.get().map_or(SHEET, |t| (SHEET - t.elapsed().as_secs_f32()).max(0.0)) as f64 + 0.01) }
    if changed && !sliding { tx.instant() } // Rune would draw each one for most of a second more, at full speed.
    changed | there
}

/// Whatever has been left alone for long enough is unknown again, so the next screen that wants it asks for it.
fn forget_missing(s: &mut State, clock: f64) -> bool {
    let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut s.missing).into_iter().partition(|m| m.0 <= clock);
    s.missing = wait;
    for (_, m) in &due {
        match m {
            Missing::Icon(p) => { let icons = s.icons.get_mut(); if icons.get(p).is_some_and(|(i, _)| i.is_none()) { icons.remove(p); } }
            Missing::Art(c) => s.art.get_mut().retain(|a| a.0 != *c || a.1.is_some()),
            Missing::Thumb(k) => s.thumbs.get_mut().retain(|a, t| a != k || t.0.is_some()),
            // The abilities of a champion were asked for together.
            Missing::Told(what) => s.told.get_mut().retain(|w, t| t.is_some() || w != what && !matches!((w, what), (What::Ability(a, _), What::Ability(b, _)) if a == b)),
        }
    }
    !due.is_empty()
}

/// When a cache is full the oldest go first, a quarter at a time: what's on its way stays, and what the last two
/// drawings used stays unless even that fills the cache.
fn evict<K: Eq + std::hash::Hash, V>(all: &mut HashMap<K, (V, u64)>, cap: usize, now: u64, keep: impl Fn(&V) -> bool) {
    if all.len() < cap { return }
    all.retain(|_, (v, at)| keep(v) || *at >= now.saturating_sub(1));
    if all.len() < cap { return }
    let mut stamps: Vec<u64> = all.values().filter(|(v, _)| !keep(v)).map(|(_, at)| *at).collect();
    let drop = (all.len() / 4).min(stamps.len());
    if drop == 0 { return }
    let cut = *stamps.select_nth_unstable(drop - 1).1;
    let under = stamps.iter().filter(|&&t| t < cut).count();
    let mut at_cut = drop.saturating_sub(under);
    all.retain(|_, (v, at)| keep(v) || *at > cut || (*at == cut && if at_cut > 0 { at_cut -= 1; false } else { true }));
}

/// Plays the lane a few times when it's a new one or another answer is pressed, and stops at the frame that says most.
fn play(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    // A static snapshot stays at the instant its scene set; a scene with `moment` plays it through.
    if rune::is_headless() {
        if s.moment.is_none() { return false }
        let beat = std::mem::replace(&mut s.beat, None);
        s.beat = moment(s, clock, tx);
        return beat != s.beat
    }
    let beat = std::mem::replace(&mut s.beat, None);
    s.beat = moment(s, clock, tx);
    let now = s.lane().map(|l| (l, s.answer));
    let same = now == s.playing.0;
    // The lane waits until the runes are lit, and until they stand there. Somebody else's pick is nothing to it.
    let large = s.beat.is_some_and(|b| b.0 != Moment::Pick);
    // Nor while a page slides off it.
    let sliding = s.sliding();
    if now.is_some() && (now != s.playing.0 || large || sliding) { s.playing = (now, clock + if large || sliding { 0.15 } else { 0.0 }) }
    let since = clock - s.playing.1;
    let end = now.and_then(|((me, foe), i)| s.answers(me, foe).get(i).map(|a| (PLAY_LOOPS - 1.0 + play::still(a)) * play::SECONDS)).unwrap_or(0.0);
    let moving = !s.calm.get() && tx.window_visible() && since < end as f64;
    let (at, wait) = frame(since.max(0.0), FRAMES[s.large() as usize]);
    // Where nobody moves the last drawing stays.
    let stands = |from: &f32| same && now.is_some_and(|((me, foe), i)| s.answers(me, foe).get(i).is_some_and(|a| play::stands(a, *from, at, s.stage.get().0, s.stage.get().1)));
    let next = moving.then(|| s.loop_at.filter(stands).unwrap_or(at));
    // While a moment is going on that says when to look again.
    if moving && s.beat.is_none() { tx.wake_at_key(LANE_WAKE, clock + if since < 0.0 { -since } else { wait }) } else { tx.cancel_wake(LANE_WAKE) }
    let changed = next != s.loop_at || beat != s.beat;
    s.loop_at = next;
    changed
}

/// How far the moment that's going on is, in steps like the lane. An enemy comes in once their art is there, or after a second.
fn moment(s: &mut State, clock: f64, tx: &mut Tx) -> Option<(Moment, f32)> {
    let foe = s.enemy() * 1000;
    let here = rune::is_headless() || s.art.get_mut().iter().any(|a| a.0 == foe && a.1.is_some());
    let each = FRAMES[s.large() as usize];
    let m = s.moment.as_mut().filter(|_| !s.calm.get() && tx.window_visible())?;
    let asked = *m.asked.get_or_insert(clock);
    if m.what == Moment::Foe && m.began.is_none() && !here && clock < asked + 1.0 { tx.wake_at_key(BEAT_WAKE, asked + 1.0); return Some((m.what, 0.0)) }
    // It's short and small, so it gets a few more steps.
    let each = if m.what == Moment::Pick { each * 1.25 } else { each };
    let since = clock - *m.began.get_or_insert(clock);
    if since >= m.what.takes() { s.moment = None; return None }
    let (at, next) = if m.what == Moment::Lock { locking(since) } else { let step = (since * each).floor(); (step / each, (step + 1.0) / each) };
    tx.wake_at_key(BEAT_WAKE, clock + (next - since).max(0.004));
    Some((m.what, at as f32))
}

/// Where the loop is after `since` seconds, and how long that drawing lasts. It goes in steps:
/// otherwise each drawing would find the clock moved and ask for the next at once.
fn frame(since: f64, each: f64) -> (f32, f64) {
    let step = (since * each).floor();
    ((step / each) as f32 / play::SECONDS % 1.0, ((step + 1.0) / each - since).max(0.004))
}

fn key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::BrowserBack { s.back(tx); return true }
    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt { return false }
    let looking = s.screen() == Screen::Find;
    match &ev.key {
        Key::Escape => {
            // A player page opened over a running game closes back to it.
            if s.screen() == Screen::Player && s.base().profile.is_some() {
                if let Some(e) = &s.engine { e.close_profile(); }
                return true;
            }
            // Another enemy was being scouted in the hero: Esc returns to your own laner.
            if s.screen() == Screen::Build && s.base().phase == Phase::Game && s.scout_view != 0 {
                (s.scout_view, s.news) = (0, s.news + 1);
                return true;
            }
            s.back(tx); true
        }
        // A letter looks for a champion from anywhere, as it does in League's own champ select.
        Key::Text(t) if looking && t.chars().all(|c| !c.is_control()) || s.screen() != Screen::Settings && s.screen() != Screen::Player && s.view.statics.is_some() && !t.is_empty() && (t.chars().all(char::is_alphabetic) || t == "#") => {
            let mut now = s.find.clone().unwrap_or_default();
            if now.chars().count() < 24 { now += t }
            s.type_in(now);
            true
        }
        Key::Backspace if looking => { let mut now = s.find.clone().unwrap_or_default(); now.pop(); s.type_in(now); true }
        Key::Enter if s.screen() == Screen::Find && s.find.as_ref().is_some_and(|f| !f.trim().is_empty()) => {
            let typed = s.find.as_deref().unwrap_or("");
            // `Name#Tag` looks a player up; anything else finds a champion.
            if typed.contains('#') {
                if let Some(e) = &s.engine { e.lookup_player(typed); }
            } else {
                let first = s.view.statics.as_ref().and_then(|st| find::list(st, None, "", typed).first().copied());
                if let Some(c) = first { s.open(c) }
            }
            true
        }
        Key::Text(t) if s.screen() == Screen::Build => match t.as_str() { "1" => s.choose_slot(0), "2" => s.choose_slot(1), "3" => s.choose_slot(2), _ => false },
        _ => false,
    }
}

/// How high the line with the window's buttons is.
pub const BAR: f32 = 48.0;

/// Two columns and three of your last games, where the screen has room for it.
const USUAL: (f32, f32) = (980.0, 860.0);
const LEAST: (f32, f32) = (600.0, 440.0);
const SIZE: &str = "window.json";

/// As large as it was left, and never larger than the screen has room for.
fn opening(left: Option<(f32, f32)>, screen: Option<(f32, f32)>) -> (f32, f32) {
    let ((w, h), (most_w, most_h)) = (left.unwrap_or(USUAL), screen.map_or((f32::MAX, f32::MAX), |s| (s.0 - 32.0, s.1 - 32.0)));
    (w.min(most_w).max(LEAST.0), h.min(most_h).max(LEAST.1))
}

fn left_at() -> Option<(f32, f32)> { serde_json::from_str(&std::fs::read_to_string(statics::dir().join(SIZE)).ok()?).ok() }

/// Beside the icons as they were downloaded.
const SHELF: &str = "icons/ready.bin";

/// Keeps its icons and its size for the next time, unless it fills the screen: that says nothing about how large it's wanted.
pub fn leave(s: &State) {
    s.keep_icons();
    let (now, screen) = (s.size.get(), crate::win::screen());
    if now.0 < LEAST.0 || screen.is_some_and(|s| now.0 > s.0 - 8.0 || now.1 > s.1 - 8.0) || left_at() == Some(now) { return }
    let _ = crate::cache::write(&statics::dir().join(SIZE), &serde_json::json!([now.0.round(), now.1.round()]).to_string());
}

pub fn app() -> App<State> {
    // A picture without a size of its own is of the small window.
    let size = if rune::is_headless() { (640.0, 720.0) } else { opening(left_at(), crate::win::screen()) };
    App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(key),
        min_size: Some(LEAST),
        fonts: &panel::BARLOW,
        families: ("Barlow", "ui-monospace"),
        #[cfg(feature = "dev")]
        scenes: demo::SCENES,
        ..AppSpec::new("Locket", size, State::new, view)
    })
    .on_key_capture(runes::typing)
    // Without the graphics driver the window takes 40 MB instead of 104, for the same CPU.
    .cpu_first(CpuFirst::Only)
    // As long as a pick: otherwise it drops its letters and pictures after 2 s and makes them again for each one.
    .rest_after(Duration::from_secs(40))
    // The art runs to the top edge, with Windows' own three buttons on it.
    .titlebar(Titlebar::new(BAR))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut sp = span("ui.view");
    sp.set("screen", match s.screen() { Screen::Home => "home", Screen::Find => "find", Screen::Past => "past", Screen::Draft => "draft", Screen::Build => "build", Screen::Settings => "settings", Screen::Player => "player" });
    // Each drawing gets its own short while for icons read at once.
    s.icon_time.set(Duration::ZERO);
    // Only advance the picture clock when news changed, so hover/scroll frames don't age out memoised screens' pictures.
    if s.turned.replace(s.news) != s.news { s.turn(); }
    let top = s.on_top();
    // The search has no art of its own to show.
    if top > 0 && !matches!(s.screen(), Screen::Find | Screen::Past) { s.art(top); }
    wear(s.settings.theme, s.hue(top, 0.0));
    let (w, h) = cx.window_size();
    let (w, h) = (w * s.zoom.get(), h * s.zoom.get()); // It comes divided by the zoom the last run set.
    s.size.set((w, h));
    let room = Room::of(w, h);
    let screen = s.screen();
    let k = room.zoom(w, h);
    s.px.set(cx.env().scale / s.zoom.get() * k); // This too comes with the last zoom.
    s.zoom.set(k);
    cx.zoom(k);
    s.calm.set(cx.is_reduced_motion());
    cx.press_on_return();
    cx.titlebar_height(BAR * k);
    cx.caption_color(ink());
    s.buttons.set(cx.chrome_insets().trailing);
    let width = w / k;
    // Wider than this and the eye has to travel too far.
    let inner = (width - if room == Room::Small { 32.0 } else { 56.0 }).min(1560.0);
    // The top reaches both edges of the window; the rest keeps its margins.
    let st = s.view.statics.as_deref();
    let demo = if s.demo.is_some() { BAR } else { 0.0 };
    let bar = s.demo.is_some().then(|| demo_bar(s));
    // Your game stays open behind any other page, which starts under a strip of it. That's where the window's own buttons are then.
    let over = s.over_game();
    let up = over == Some(true);
    if let (Some(was), Some(now), false) = (s.up.replace(over), over, s.calm.get()) && was != now { s.slid.set(Some(Instant::now())) }
    let buttons = if s.demo.is_some() { 0.0 } else { s.buttons.get() };
    if up { s.buttons.set(0.0) }
    let whole = h / k - demo;
    let tall = whole - if up { looks::STRIP } else { 0.0 };
    let warn = notice(s, inner);
    let high = tall - if warn.is_some() { 60.0 } else { 0.0 };
    let mut drawer = None;
    let (top, body) = match (screen, st) {
        (Screen::Settings, _) => settings::view(s, width, inner, high),
        (Screen::Find, Some(st)) => (el(), find::view(s, st, room, inner)),
        (Screen::Past, Some(st)) => (el(), past::view(s, st, room, inner)),
        (Screen::Player, Some(st)) => player::view(s, st, room, width, inner),
        (Screen::Draft, Some(st)) => { let (top, body, d) = draft::view(s, st, room, width, inner, high); drawer = d; (top, body) }
        (Screen::Build, Some(st)) => build::view(s, st, room, width, inner, lane::tall(room, high)),
        _ => home::view(s, room, width, inner, high, if room == Room::Small { 232.0 } else if room == Room::Half { 236.0 } else { 240.0 }),
    };
    let body = col().w(inner).pt(if matches!(screen, Screen::Find | Screen::Past) && st.is_some() { 7.0 } else if room == Room::Small { 10.0 } else { 14.0 }).pb(14.0).children(warn).child(body);
    // The page ends where the drawer's bar starts.
    let foot = if drawer.is_some() { draft::SHUT } else { 0.0 };
    let mut page = col().w_full().h(tall).pb(foot).fill(theme().bg);
    // The top line moves the window wherever nothing on the page is to be pressed, also once the page has moved under it.
    if s.demo.is_none() { page = page.child(el().absolute(0.0, 0.0).size(width, BAR).window_drag()) }
    let card = tip::card(s, cx, width, h / k);
    // Contained: else Rune moves the page as one sheet, and then draws every picture on it pixel by pixel instead of copying it.
    let page = page.child(col().key(s.page()).w_full().grow(1.0).min_h(0.0).items_center().paint_contained_self().scroll(Default::default()).on_scroll_offset_state(|s: &mut State, at, tx| { let now = (at.offset[1] > 8.0, at.max[1] - at.offset[1] > 8.0); if now == (s.moved, s.more) { tx.live_only() } (s.moved, s.more, s.scrolled) = (now.0, now.1, at.offset[1]) })
        .child(el().absolute(0.0, 0.0).size(width, BAR).window_drag()).child(top).child(body));
    // Whatever moves under the window's buttons is only darkened behind them, as the art is.
    let page = if s.moved && s.demo.is_none() { page.children(lane::corner(s, width)) } else { page };
    // While there's more below, the page fades out there instead of ending in half a row.
    let page = if s.more { page.child(el().absolute(0.0, tall - FADE - foot).size(width, FADE).gradient(theme().bg.alpha(0.0), theme().bg)) } else { page };
    let page = if over.is_some() { stacked(s, page, up, width, whole, buttons) } else { page };
    let page = col().w_full().h_full().fill(theme().bg).children(bar).child(page);
    // It hangs under a gap that shrinks, which Rune does by itself: the page isn't built again for it.
    let page = page.children(drawer.map(|(e, out)| col().absolute(0.0, 0.0).size(width, 2.0 * h / k).child(el().w_full().animated_height(h / k - out, rune::Curve::tween(SLIDE, rune::Easing::EASE_OUT))).child(e)));
    let page = page.on_button(|s: &mut State, button: PointerButton, tx: &mut Tx| { let back = button == PointerButton::Back; if back { s.back(tx) } back });
    match card { Some(c) => page.child(c), None => page }
}

/// How many seconds the drawer takes.
const SLIDE: f32 = 0.22;
/// The same for a page over your game, and how it moves. And how far it gives way under the mouse.
const SHEET: f32 = 0.44;
const SHEET_EASE: rune::Easing = rune::Easing::cubic(0.36, 0.04, 0.12, 1.0);
const DIP_EASE: rune::Easing = rune::Easing::cubic(0.2, 0.8, 0.2, 1.0);
const DIP: f32 = 12.0;
const SHEET_ROUND: f32 = 16.0;

/// Your game and the page over it, one of which is `live`: the game, or with `up` the other. The one that's being left is shown as it last was until they've moved,
/// and then it's gone: at rest there's only the one page, and the strip.
fn stacked(s: &State, live: El, up: bool, width: f32, whole: f32, buttons: f32) -> El {
    let sliding = s.sliding();
    let mut built = s.built.get();
    built[up as usize] += 1;
    s.built.set(built);
    let mut live = Some(live);
    let mut page = |n: usize, name: &'static str| {
        let here = n == up as usize;
        let held = live.take_if(|_| here);
        (here || sliding).then(|| { let e = el().key(name).transition(rune::Transition::none()).w_full().child(rune::memo::memo_unverified(name, built[n], || held.unwrap_or_else(el))); if here { e } else { e.inert() } })
    };
    let (game, sheet) = (page(0, "game"), page(1, "sheet"));
    let high = whole - looks::STRIP;
    // It hangs under a gap that changes, like the drawer. Its shadow falls on the strip.
    let far = if up { looks::STRIP + if s.hot { DIP } else { 0.0 } } else { whole + 40.0 };
    let (secs, ease) = if sliding { (SHEET, SHEET_EASE) } else { (SLIDE, DIP_EASE) };
    let sheet = sheet.map(|e| el().size(width, high)
        .child(el().absolute(0.0, -26.0).size(width, 26.0 + SHEET_ROUND).gradient(rune::Color::BLACK.alpha(0.0), rune::Color::BLACK.alpha(0.55)))
        .child(e.h(high).clip_corners([SHEET_ROUND, SHEET_ROUND, 0.0, 0.0]))
        .child(el().absolute(SHEET_ROUND, 0.0).size(width - 2.0 * SHEET_ROUND, 1.0).fill(rune::Color::WHITE.alpha(0.12))));
    // It comes once the page is nearly there, for the game's own top to be covered by then, and goes at once.
    let fade = rune::Transition::opacity().springs(rune::SpringPair::new(rune::Spring::new(0.2, 0.0), rune::Spring::new(0.11, 0.0)));
    el().size(width, whole).children(game)
        .children(up.then(|| strip(s, width, buttons).absolute(0.0, 0.0).transition(fade).enter_delay(if sliding { 0.22 } else { 0.0 })))
        .child(col().key("over").absolute(0.0, 0.0).size(width, 2.0 * whole).child(el().key("gap").w_full().animated_height(far, rune::Curve::tween(secs, ease))).children(sheet))
}

/// While your game runs every other page is a sheet drawn up over it. A strip of the game's own art shows at the top, and a press anywhere on it lets the sheet down.
fn strip(s: &State, width: f32, buttons: f32) -> El {
    use looks::{ABOVE, STRIP};
    let b = s.base();
    let foe = b.advice.versus.as_ref().filter(|_| b.mode == "ranked").map_or(0, |v| v.enemy * 1000);
    let you = if b.pick.skin / 1000 == b.pick.champion { b.pick.skin } else { s.worn(b.pick.champion) };
    let dip = rune::Curve::tween(SLIDE, DIP_EASE);
    let down = |far: f32| if s.hot { far } else { 0.0 };
    let middle = width * if width > 1000.0 { 0.5 } else if width < 760.0 { 0.44 } else { 0.45 };
    let arrow = Shape::new().line([3.5, 6.0], [8.0, 10.5], 2.2, LineCap::Round, ink()).line([8.0, 10.5], [12.5, 6.0], 2.2, LineCap::Round, ink());
    let bg = theme().bg;
    let words = row().absolute(middle - 100.0, 0.0).size(200.0, STRIP).center().gap(7.0).offset(0.0, down(4.0)).offset_motion(dip)
        .child(label("Back to game", 17.0, 600.0, ink()).max_lines(1).text_shadow(0.0, 0.0, 14.0, bg).text_shadow(0.0, 1.0, 6.0, bg))
        .child(el().size(16.0, 16.0).offset(0.0, down(3.0)).offset_motion(dip).shape(arrow));
    button(el(), "to-game", "Back to game").size(width, STRIP).hover_brightness(1.16).on_hover_change(|s: &mut State, on, _| s.hot = on && !s.calm.get()).on_press(|s: &mut State, tx: &mut Tx| s.to_game(tx))
        .children(lane::strip(s, [you, foe], width, buttons).map(|p| p.absolute(0.0, -ABOVE).offset(0.0, down(ABOVE)).offset_motion(dip)))
        .child(words)
}

/// How high the fade at the bottom is.
const FADE: f32 = 36.0;

const COVERED: &str = "Set League to Borderless window mode so Locket can show in game";
const SWITCH: &str = "Locket can't show over full-screen League";
const SWITCHED: &str = "League will use Borderless from your next game";

/// A page of our website, in the browser.
fn open(tx: &mut Tx, page: &str) { if !crate::win::test() { let _ = tx.open_url(&format!("{}{page}", crate::update::SITE)); } }

fn use_borderless() -> El { text_button("borderless", "Use Borderless", |s, _| s.uncover()) }

/// What went wrong or can't be done, in one line under the top, `width` wide. When all is well there's nothing to say.
fn notice(s: &State, width: f32) -> Option<El> {
    let v = &s.view;
    let here = s.settings.show && matches!(s.screen(), Screen::Home | Screen::Build) && v.look != Look::Browse;
    let ask = here && s.can_uncover();
    // Not while picking: there's no time for it then.
    let newer = s.update.as_ref().filter(|_| matches!(s.screen(), Screen::Home | Screen::Build | Screen::Settings) && v.look != Look::Browse);
    let back = s.goes_back();
    // Pressed, so it comes before everything else there is to say.
    let going = newer.and(match &s.updating {
        Update::No => None,
        Update::Getting(n) => Some(format!("{}, {n}%", if back { "Getting it" } else { "Updating Locket" })),
        Update::Ready(_) if s.holds() => Some(if back { "Ready to go back" } else { "The new Locket is ready" }.into()),
        Update::Ready(_) | Update::Installing => Some(if back { "Going back" } else { "Updating Locket" }.into()),
        Update::Failed => Some(if back { "Couldn't go back" } else { "Couldn't update Locket" }.into()),
    });
    let out = newer.map(|n| if back { format!("Locket {n} works better for now") } else { format!("Locket {n} is out") });
    let missed = draft::missed(s);
    let words = match &v.note {
        _ if let Some(w) = &missed => w.clone(),
        _ if let Some(w) = &going => w.clone(),
        // An old build says so by itself, under your champion's name.
        Some((false, n)) if v.build.is_none() || build::old_age(n).is_none() => unnamed(n),
        // The rest that went well is a tick under your champion's name.
        Some((true, n)) if kept(s) && n.contains(KEPT) => KEPT.into(),
        _ if v.phase == Phase::Select && v.mode.is_empty() => "No builds for this game mode".into(),
        _ if here && s.uncovered == Some(true) => SWITCHED.into(),
        _ if let Some(w) = &out => w.clone(),
        _ if here && s.covered && v.phase != Phase::Select => if ask { SWITCH } else { COVERED }.into(),
        _ => return None,
    };
    let ours = words == SWITCH;
    let failed = going.is_some() && s.updating == Update::Failed;
    let fine = words == KEPT || going.is_some() && !failed || out.as_ref() == Some(&words);
    // Also beside a failed import: after a patch, an old copy is the likeliest reason.
    let update = matches!(s.updating, Update::Ready(_)) && s.holds() || newer.is_some() && going.is_none() && (fine && words != KEPT || matches!(&v.note, Some((false, n)) if may_be_old(n)));
    // Also beside something that went wrong: the runes don't have to wait for that.
    let again = kept(s) && words.contains(KEPT);
    let colour = if failed || !v.mode.is_empty() && !fine { bad() } else { accent() };
    // There it's as high as the window's own buttons.
    let w = width - if matches!(s.screen(), Screen::Find | Screen::Past) { s.buttons.get() } else { 0.0 };
    // How far a download is, along the foot.
    let far = if let (Some(_), Update::Getting(n)) = (&going, &s.updating) { Some((w - 2.0 * ROUND) * *n as f32 / 100.0) } else { None };
    let far = far.map(|far| el().absolute(ROUND, 44.0).size(far, 2.0).linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, colour.alpha(0.0)), (1.0, colour)]));
    Some(note(w, colour, el().size(8.0, 8.0).radius(4.0).fill(colour).shadow(0.0, 10.0, colour), label(words, 14.0, 500.0, ink()).wrap().max_lines(3).grow(1.0).min_w(0.0)).mb(14.0).children(far)
        .children((ask && ours).then(use_borderless)).children(update.then(|| text_button("update", if back { "Go back" } else { "Update" }, |s, _| s.get_update()))).children(failed.then(|| text_button("website", "Open website", |_, tx| open(tx, "")))).children(again.then(|| text_button("again", "Import again", |s, _| if let Some(e) = &s.engine { e.import_again() }))))
}

/// The same without the name of OP.GG, which says nothing to a player: "The build server" where a sentence starts, else with a small t.
fn unnamed(note: &str) -> String {
    note.split(". ").map(|s| s.strip_prefix("OP.GG").map_or_else(|| s.into(), |rest| format!("The build server{rest}")).replace("OP.GG", "the build server")).collect::<Vec<_>>().join(". ")
}

/// Whether a newer Locket could help with what went wrong. Full rune pages are for the player to sort out.
fn may_be_old(note: &str) -> bool { !note.contains("rune pages are in use") }

/// Whether an import could have left the player's own runes alone just now.
fn kept(s: &State) -> bool { s.view.phase == Phase::Select && s.view.pick.locked && s.screen() == Screen::Build }

/// Only with `--demo`: every moment of a made-up draft, without League.
fn demo_bar(s: &State) -> El {
    const STEPS: [(Step, &str); 6] = [(Step::Ban, "Ban"), (Step::Pick, "Pick"), (Step::Enemy, "Enemy"), (Step::Locked, "Locked in"), (Step::Game, "In game"), (Step::Aram, "ARAM")];
    let t = theme();
    let now = s.demo.as_ref().map(|d| d.1);
    row().w_full().h(BAR).pl(12.0).pr(s.buttons.get() + 8.0).gap(4.0).items_center().window_drag().fill(card()).border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
        .children(STEPS.map(|(step, name)| {
            let e = button(row(), name, name).h(26.0).px(8.0).radius(6.0).center().on_press(move |s: &mut State| if let (Some(d), Some(e)) = (&mut s.demo, &s.engine) { d.1 = step; e.play(&d.0, step) });
            let e = if now == Some(step) { e.fill(t.indicator) } else { e.hover_fill(t.control_off) };
            e.child(label(name, 12.0, 500.0, if now == Some(step) { t.text } else { t.text_secondary }))
        }))
        .child(el().grow(1.0))
        .child(button(row(), "again", "New matchup").help("New matchup").h(26.0).px(8.0).radius(6.0).center().fill(light()).on_press(|s: &mut State| s.draw(s.demo.as_ref().map_or(Step::Locked, |d| d.1))).child(label("New", 12.0, 600.0, t.bg)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::{Act, Board, Snag};

    #[test]
    fn the_window_opens_as_it_was_left_and_fits_the_screen() {
        assert_eq!(opening(None, Some((1920.0, 1032.0))), USUAL);
        assert_eq!(opening(None, Some((1280.0, 672.0))), (980.0, 640.0), "a laptop at 150%");
        assert_eq!(opening(Some((640.0, 720.0)), Some((1920.0, 1032.0))), (640.0, 720.0), "beside the League client");
        assert_eq!(opening(Some((1800.0, 1000.0)), Some((1536.0, 816.0))), (1504.0, 784.0), "on a smaller screen than last time");
        assert_eq!((opening(None, None), opening(Some((10.0, 10.0)), None)), (USUAL, LEAST));
    }

    #[test]
    fn a_drawing_lasts_until_the_next_one_is_due() {
        for i in 0..200 {
            let (at, wait) = frame(i as f64 * 0.0171, 24.0);
            assert!(wait <= 1.0 / 24.0 + 1e-9 && (0.0..1.0).contains(&at));
        }
        let (at, wait) = frame(1.001, 24.0);
        assert_eq!(frame(1.001 + wait * 0.9, 24.0).0, at, "drawing it doesn't ask for another");
        assert!(frame(1.001 + wait + 0.001, 24.0).0 > at);
    }

    /// Looking for a champion, with two of them known.
    fn finding() -> State {
        let mut st = statics::Statics::default();
        for (id, name) in [(103, "Ahri"), (1, "Annie")] { st.champions.insert(id, (name.into(), String::new())); }
        let mut s = State::new();
        s.show(View { phase: Phase::Idle, statics: Some(Arc::new(st)), ..View::default() });
        s.find = Some(String::new());
        s
    }

    #[test]
    fn find_opens_the_lane_you_play_or_the_tab_you_clicked() {
        let mut lanes = crate::draft::Lanes::default();
        lanes.0.insert(17, [(49, 0), (51, 0), (0, 0), (0, 0), (0, 0)]);
        lanes.0.insert(45, [(0, 0), (76, 0), (0, 0), (24, 0), (0, 0)]);
        let ready = vec![(17, "top".to_string(), None), (17, "mid".to_string(), None)];
        let v = View { ready: Arc::new(ready), lanes: Some(Arc::new(lanes)), ..View::default() };
        // A typed name takes the lane you play the champion in.
        assert_eq!(State::found_lane(&v, true, "adc", 17), "top");
        // Someone you don't play opens their main lane, not the tab behind the search.
        assert_eq!(State::found_lane(&v, true, "adc", 45), "mid");
        // A lane tab opens that lane.
        assert_eq!(State::found_lane(&v, false, "adc", 45), "adc");
        assert_eq!(State::found_lane(&v, false, "top", 17), "top");
    }

    #[test]
    fn enter_presses_what_tab_is_on_and_the_arrow_leaves_the_search() {
        let mut rt = rune::Runtime::new(finding(), view, (640.0, 720.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        let mut press = |at: &'static str| {
            rt.frame(0.0);
            rt.update(|_, tx| tx.focus(at, true));
            rt.frame(0.0);
            rt.key(KeyEvent { key: Key::Enter, mods: Default::default() });
            rt.frame(0.0);
            (rt.state.find_lane, rt.state.find.is_some())
        };
        assert_eq!(press("jungle"), ("jungle", true));
        assert_eq!(press("back"), ("jungle", false));
    }

    #[test]
    fn a_games_card_comes_back_when_the_mouse_leaves_an_item_in_its_row() {
        let mut s = finding();
        s.find = None;
        let game = crate::history::Game { id: 5, champion: 103, enemy: 1, lane: "mid".into(), items: vec![3118, 3020], cs: Some(7.0), first: Some((3118, 600)), ..Default::default() };
        s.show(View { recent: Arc::new(vec![game]), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        // Down the page until the row is there, and along it until the two items have been under the mouse.
        let mut at = |x: f32, y: f32| { rt.pointer_move(x, y); rt.frame(0.0); rt.frame(0.0); rt.state.tip.as_ref().map(|t| t.at.clone()) };
        let y = (0..100).map(|n| n as f32 * 10.0).find(|&y| at(480.0, y).is_some()).expect("the row") + 25.0;
        let mut seen: Vec<String> = (100..900).filter_map(|x| at(x as f32, y)).collect();
        seen.dedup();
        assert_eq!(seen, ["game-5", "game-5 1", "game-5", "game-5 2", "game-5"]);
        assert_eq!(at(480.0, 5.0), None);
    }

    #[test]
    fn back_from_a_matchup_goes_to_the_champion_it_was_opened_from() {
        let mut s = finding();
        s.find = None;
        s.browse(103, "mid", 0);
        assert!(s.under.is_none() && s.trail.is_empty(), "nothing changes until it's there");
        see(&mut s, 103, 0);
        assert!(s.solo());
        s.look_into(1);
        see(&mut s, 103, 1);
        assert!(!s.solo() && s.against == 1);
        s.browse(1, "mid", 0);
        see(&mut s, 1, 0);
        // Late news of the one before is nothing to this screen.
        let late = looked(&s, 103, 1);
        s.read(late);
        assert_eq!((s.view.pick.champion, s.trail.len()), (1, 3));
        let mut tx = Tx::default();
        let mut back = || { s.back(&mut tx); (s.view.pick.champion, s.against, s.under.is_some()) };
        assert_eq!([back(), back()], [(103, 1, true), (103, 0, true)]);
        back();
        assert!(s.screen() == Screen::Home && s.under.is_none() && s.trail.is_empty());
    }

    #[test]
    fn a_player_searched_over_a_looked_up_champion_shows_at_once_and_closes_back_to_it() {
        let mut s = finding();
        s.find = None;
        s.browse(103, "mid", 0);
        see(&mut s, 103, 0);
        s.type_in("Shadowstep#EUW".into());
        let (quiet, news) = (s.base().clone(), s.news);
        s.show(View { profile_loading: true, ..quiet.clone() });
        assert!(s.screen() == Screen::Player && s.news > news, "it's drawn while it's read");
        let news = s.news;
        let who = Arc::new(crate::engine::PlayerProfile { name: "Shadowstep#EUW".into(), ..Default::default() });
        s.show(View { profile: Some(who), ..quiet.clone() });
        assert!(s.screen() == Screen::Player && s.news > news, "and again once it's there");
        let news = s.news;
        s.show(quiet);
        assert!(s.screen() == Screen::Find && s.news > news);
        s.back(&mut Tx::default());
        assert_eq!((s.screen(), s.view.pick.champion), (Screen::Build, 103));
        s.back(&mut Tx::default());
        assert!(s.screen() == Screen::Home, "nothing pops up later");
    }

    /// What the second engine says about this champion, alone or against `foe`.
    fn looked(s: &State, champion: i64, foe: i64) -> View {
        let foes: Vec<i64> = Some(foe).filter(|f| *f > 0).into_iter().collect();
        let versus = foes.first().map(|&enemy| crate::matchup::Versus { enemy, matchup: None, tip: None });
        let advice = Arc::new(crate::engine::Advice { versus, enemies: foes, ..Default::default() });
        View { phase: Phase::Idle, look: Look::Browse, mode: "ranked".into(), pick: crate::lcu::Pick { champion, position: "mid".into(), ..Default::default() }, position: "mid".into(), advice, ..s.base().clone() }
    }

    fn see(s: &mut State, champion: i64, foe: i64) { let v = looked(s, champion, foe); s.read(v); }

    #[test]
    fn a_new_screen_starts_at_its_top_and_back_is_as_it_was_left() {
        let mut s = finding();
        s.find = None;
        let game = |id| crate::history::Game { id, champion: 103, enemy: 1, lane: "mid".into(), ..Default::default() };
        s.show(View { recent: Arc::new((1..=6).map(game).collect()), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (600.0, 440.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        rt.frame(0.0);
        rt.update(|s, tx| { let p = s.page(); tx.scroll_to_instant(p, 0.0, 90.0) });
        rt.frame(0.1);
        let far = |rt: &rune::Runtime<State>| (rt.scroll_offset_f64(&rt.state.page()).map_or(0.0, |o| o.1), rt.state.scrolled);
        assert_eq!(far(&rt), (90.0, 90.0));
        rt.update(|s, _| { s.browse(103, "mid", 0); see(s, 103, 0) });
        rt.frame(0.2);
        assert_eq!((rt.state.screen(), far(&rt)), (Screen::Build, (0.0, 0.0)));
        rt.update(|s, _| s.type_in("a".into()));
        rt.frame(0.3);
        assert_eq!((rt.state.screen(), far(&rt).0), (Screen::Find, 0.0));
        rt.button_down(300.0, 300.0, PointerButton::Back);
        rt.frame(0.4);
        assert_eq!(rt.state.screen(), Screen::Build, "the mouse's own button");
        rt.key(KeyEvent { key: Key::Escape, mods: Default::default() });
        rt.frame(0.5);
        rt.frame(0.6);
        assert_eq!((rt.state.screen(), far(&rt)), (Screen::Home, (90.0, 90.0)));
    }

    fn kept_games() -> Vec<crate::history::Game> {
        let game = |id, champion, enemy| crate::history::Game { id, at: 1_800_000_000 + id as u64, champion, enemy, lane: "mid".into(), won: id != 2, patch: "16.24".into(), ..Default::default() };
        vec![game(1, 103, 1), game(2, 103, 1), game(3, 1, 103)]
    }

    #[test]
    fn the_past_opens_from_home_and_back_returns_to_it() {
        let mut s = finding();
        s.find = None;
        s.show(View { recent: Arc::new(kept_games()), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        rt.frame(0.0);
        rt.click("past");
        rt.frame(0.1);
        assert_eq!(rt.state.screen(), Screen::Past);
        assert_eq!(rt.state.past.as_ref().unwrap().games.len(), 3);
        rt.click("back");
        rt.frame(0.2);
        assert_eq!((rt.state.screen(), rt.state.past.is_some()), (Screen::Home, false));
    }

    #[test]
    fn a_filter_and_a_game_row_come_back_to_the_filtered_past() {
        let mut s = finding();
        s.find = None;
        s.show(View { recent: Arc::new(kept_games()), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        rt.frame(0.0);
        rt.click("past");
        rt.frame(0.1);
        rt.click("past-me-103");
        rt.frame(0.2);
        assert_eq!(rt.state.past.as_ref().unwrap().filter.champion, 103);
        assert!(rt.find("game-3").is_none(), "only games with Ahri are listed");
        rt.click("game-1");
        rt.frame(0.3);
        assert_eq!(rt.state.next.as_ref().map(|n| (n.0, n.1)), Some((103, 1)));
        assert_eq!(rt.state.next.as_ref().unwrap().2.as_ref().unwrap().past.as_ref().unwrap().filter.champion, 103);
        rt.update(|s, _| { let v = looked(s, 103, 1); s.read(v); });
        rt.frame(0.4);
        assert_eq!((rt.state.screen(), rt.state.past.is_some()), (Screen::Build, false));
        rt.click("back");
        rt.frame(0.5);
        assert_eq!(rt.state.screen(), Screen::Past);
        assert_eq!(rt.state.past.as_ref().unwrap().filter.champion, 103);
        assert!(rt.find("game-3").is_none(), "the filter came back with it");
    }

    #[test]
    fn a_draft_starting_closes_the_past() {
        let mut s = finding();
        s.find = None;
        s.show(View { recent: Arc::new(kept_games()), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.click("past");
        rt.frame(0.1);
        assert_eq!(rt.state.screen(), Screen::Past);
        rt.update(|s, _| see_draft(s, 103, false));
        assert_eq!(rt.state.screen(), Screen::Draft);
        assert!(rt.state.past.is_none());
    }

    #[test]
    fn the_top_line_still_moves_the_window_once_the_page_has_moved_under_it() {
        let mut s = finding();
        s.find = None;
        let game = |id| crate::history::Game { id, champion: 103, enemy: 1, lane: "mid".into(), ..Default::default() };
        s.show(View { recent: Arc::new((1..=6).map(game).collect()), ..s.view.clone() });
        let mut rt = rune::Runtime::new(s, view, (600.0, 440.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        // The topmost thing there says what a press does.
        let moves = |rt: &rune::Runtime<State>, x: f32, y: f32| rt.core().window_drag_hits().iter().find(|h| h.rect[0] <= x && x < h.rect[2] && h.rect[1] <= y && y < h.rect[3]).is_some_and(|h| h.drag);
        assert!(moves(&rt, 400.0, 3.0));
        rt.update(|s, tx| { let p = s.page(); tx.scroll_to_instant(p, 0.0, 90.0) });
        rt.frame(0.1);
        rt.frame(0.2);
        assert!(rt.state.moved && moves(&rt, 5.0, 20.0), "beside the page's own things");
    }

    #[test]
    fn a_draft_starting_closes_whatever_is_open() {
        let mut s = finding();
        s.settings_open = true;
        see_draft(&mut s, 103, false);
        assert_eq!(s.screen(), Screen::Draft);
        // Settings opened during it stay.
        s.settings_open = true;
        see_draft(&mut s, 103, false);
        assert!(s.settings_open);
        s.settings_open = false;
        let open = |s: &mut State| { s.browse(1, "mid", 0); see(s, 1, 0); assert_eq!((s.screen(), s.view.pick.champion), (Screen::Build, 1)) };
        open(&mut s);
        let v = View { advice: Arc::new(crate::engine::Advice { enemies: vec![1], ..Default::default() }), ..s.base().clone() };
        assert!(s.told_of(v) && s.view.pick.champion == 1, "somebody else's pick waits");
        assert_eq!(s.base().advice.enemies, [1]);
        see_draft(&mut s, 1, false);
        assert_eq!((s.screen(), s.under.is_some(), s.trail.len()), (Screen::Draft, false, 0), "you hover another one in League");
        open(&mut s);
        see_draft(&mut s, 1, true);
        assert_eq!((s.screen(), s.under.is_some()), (Screen::Build, false), "you lock in");
    }

    fn see_draft(s: &mut State, champion: i64, locked: bool) { let v = drafting(s, locked, 0); s.show(View { pick: crate::lcu::Pick { champion, ..v.pick.clone() }, ..v }) }

    #[test]
    fn typing_looks_anyone_up_from_the_draft_and_esc_goes_back_to_it() {
        let mut s = finding();
        s.find = None;
        see_draft(&mut s, 103, false);
        s.drawer = Some(true);
        let mut tx = Tx::default();
        let mut press = |s: &mut State, k: Key| key(s, &KeyEvent { key: k, mods: Default::default() }, &mut tx);
        assert!(!press(&mut s, Key::Text("1".into())), "a number is a way to play");
        for c in ["a", "n"] { assert!(press(&mut s, Key::Text(c.into()))) }
        assert_eq!((s.screen(), s.find.as_deref(), s.find_lane, s.trail.len()), (Screen::Find, Some("an"), "mid", 1));
        press(&mut s, Key::Enter);
        see(&mut s, 1, 0);
        assert_eq!((s.screen(), s.view.pick.champion), (Screen::Build, 1));
        press(&mut s, Key::BrowserBack);
        assert_eq!((s.screen(), s.find.as_deref()), (Screen::Find, Some("an")), "with what was typed");
        press(&mut s, Key::Escape);
        assert_eq!((s.screen(), s.drawer), (Screen::Draft, Some(true)));
        press(&mut s, Key::Escape);
        assert_eq!((s.screen(), s.drawer), (Screen::Draft, Some(false)));
        s.settings_open = true;
        assert!(!press(&mut s, Key::Text("a".into())));
    }

    #[test]
    fn the_bench_shows_a_build_and_your_own_brings_yours_back() {
        let mut s = finding();
        s.find = None;
        let v = View { mode: "aram".into(), position: String::new(), ..drafting(&s, true, 0) };
        s.show(v);
        assert_eq!(s.screen(), Screen::Build);
        let peek = |s: &mut State, c| { s.peek(c); if s.next.is_some() { let v = View { mode: "aram".into(), position: String::new(), ..looked(s, c, 0) }; s.read(v); } (s.view.pick.champion, s.trail.len()) };
        assert_eq!([peek(&mut s, 1), peek(&mut s, 1), peek(&mut s, 103)], [(1, 1), (1, 1), (103, 0)]);
        assert!(s.under.is_none() && s.screen() == Screen::Build);
    }

    #[test]
    fn the_enemys_name_opens_them() {
        let mut s = finding();
        s.find = None;
        let v = drafting(&s, true, 1);
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.click("foe");
        rt.frame(0.1);
        assert_eq!(rt.state.next.as_ref().map(|n| (n.0, n.1)), Some((1, 0)));
    }

    #[test]
    fn the_longest_combo_fits_beside_what_to_buy_in_the_smallest_window() {
        let mut st = statics::Statics::default();
        st.champions.insert(92, ("Riven".into(), String::new()));
        let mut s = State::new();
        s.show(View { phase: Phase::Idle, statics: Some(Arc::new(st)), ..View::default() });
        s.find = None;
        let mut v = drafting(&s, true, 0);
        v.pick.champion = 92;
        v.build = Some(Arc::new(crate::opgg::Build { primary: vec![8010, 9111, 9104, 8299], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001], primary_style: 8000, sub_style: 8200, spells: vec![4, 14], core: vec![6692], ..Default::default() }));
        s.show(v);
        assert_eq!(crate::advice::combos::of(92)[1].steps.len(), 7);
        let mut rt = rune::Runtime::new(s, view, (640.0, 1400.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let x = |rt: &rune::Runtime<State>, j: usize, k: char| rt.find(&format!("combo 1 {j} Ability(92, {k:?})")).unwrap().0;
        let (first, last) = (x(&rt, 0, 'E'), x(&rt, 6, 'R'));
        // The left column is 303 wide and starts at 16; the middle of a step is 17 from its end.
        assert!(last - first > 180.0 && last + 17.0 <= 16.0 + 304.0, "{first} {last}");
    }

    #[test]
    fn the_memos_stay_fresh_through_the_moments() {
        let mut st = statics::Statics::default();
        for (id, name) in [(103, "Ahri"), (1, "Annie"), (157, "Yasuo")] { st.champions.insert(id, (name.into(), String::new())); }
        let mut s = State::new();
        s.show(View { phase: Phase::Idle, statics: Some(Arc::new(st)), ..View::default() });
        s.find = None;
        let mut v = drafting(&s, true, 157);
        v.build = Some(Arc::new(crate::opgg::Build {
            primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001],
            primary_style: 8100, sub_style: 8200, spells: vec![4, 14], starter: vec![1056],
            core: vec![3118, 4645, 3157], boots: vec![3020],
            skills: "QWEQQRQEQE".chars().map(String::from).collect(), ..Default::default() }));
        v.set_own(Some(crate::styles::Own { name: "Mine".into(), page: Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001], games: 300, wins: 150 }, style: None }));
        Arc::get_mut(&mut v.advice).unwrap().enemies = vec![157, 1];
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.verify_memos(rune::memo::MemoVerifyMode::STRICT);
        let steps = [Some((Moment::Foe, 0.0)), Some((Moment::Foe, 0.12)), Some((Moment::Foe, 0.4)), Some((Moment::Foe, 0.7)), None, Some((Moment::Pick, 0.0)), Some((Moment::Pick, 0.2)), None, Some((Moment::Lock, 0.0)), Some((Moment::Lock, 0.2)), Some((Moment::Lock, 0.4)), None];
        for step in steps { rt.update(|s, tx| { s.beat = step; tx.instant() }); rt.frame(0.0); }
        // Every part of the build is there, memoised, and the top and the answer can still be pressed.
        for k in ["cards", "small", "skills", "combos", "runes", "path"] { assert!(rt.find(k).is_some(), "{k} is drawn"); }
        rt.click("foe");
        rt.frame(0.0);
        assert_eq!(rt.state.next.as_ref().map(|n| (n.0, n.1)), Some((157, 0)));
        rt.state.playing.0 = Some(((103, 157), 0));
        rt.click("answer");
        rt.frame(0.0);
        assert!(rt.state.playing.0.is_none(), "the answer is still there to press");

        // Alone, with nobody in the lane: the head stands still through locking in.
        let mut alone = statics::Statics::default();
        for (id, name) in [(103, "Ahri"), (1, "Annie")] { alone.champions.insert(id, (name.into(), String::new())); }
        let mut s = State::new();
        s.show(View { phase: Phase::Idle, statics: Some(Arc::new(alone)), ..View::default() });
        s.find = None;
        let mut v = drafting(&s, true, 0);
        v.build = Some(Arc::new(crate::opgg::Build { primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001], primary_style: 8100, sub_style: 8200, spells: vec![4, 14], ..Default::default() }));
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.verify_memos(rune::memo::MemoVerifyMode::STRICT);
        for step in [Some((Moment::Lock, 0.0)), Some((Moment::Lock, 0.2)), Some((Moment::Lock, 0.4)), None] {
            rt.update(|s, tx| { s.beat = step; tx.instant() });
            rt.frame(0.0);
        }
    }

    #[test]
    fn every_screens_memos_stay_fresh_across_hovers_and_picks() {
        let mut st = statics::Statics::default();
        for (id, name) in [(103, "Ahri"), (1, "Annie"), (157, "Yasuo"), (238, "Zed")] { st.champions.insert(id, (name.into(), String::new())); }
        let st = Arc::new(st);

        // Draft (Pick + Ban) across Moment::Pick, ask_lane, and tooltip hovers.
        let mut s = State::new();
        s.show(View { phase: Phase::Idle, statics: Some(st.clone()), ..View::default() });
        let mut v = drafting(&s, false, 157);
        v.ready = Arc::new(vec![(103, "mid".into(), None), (1, "mid".into(), None)]);
        {
            let a = Arc::get_mut(&mut v.advice).unwrap();
            a.enemies = vec![157];
            a.odds = vec![crate::picks::Odds { champion: 238, chance: 0.52, matchup: None, with: None }];
        }
        s.show(v.clone());
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.verify_memos(rune::memo::MemoVerifyMode::STRICT);
        for step in [Some((Moment::Pick, 0.0)), Some((Moment::Pick, 0.15)), None, Some((Moment::Lock, 0.1)), None] {
            rt.update(|s, tx| { s.beat = step; tx.instant() });
            rt.frame(0.0);
        }
        rt.update(|s, tx| { s.ask_lane = true; tx.instant() });
        rt.frame(0.0);
        rt.click("drawer");
        rt.frame(0.0);
        // Ban screen.
        let mut ban_v = v;
        Arc::make_mut(&mut ban_v.advice).banning = true;
        rt.update(move |s, tx| { s.show(ban_v.clone()); tx.instant() });
        rt.frame(0.0);
        rt.update(|s, tx| { s.beat = Some((Moment::Lock, 0.1)); tx.instant() });
        rt.frame(0.0);

        // Home (both !known and known) across gleam hover and scroll threshold.
        let mut s = State::new();
        let mut hv = View { phase: Phase::Idle, statics: Some(st.clone()), ready: Arc::new(vec![(103, "mid".into(), None), (1, "mid".into(), None)]), ..View::default() };
        s.show(hv.clone());
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.verify_memos(rune::memo::MemoVerifyMode::STRICT);
        rt.frame(0.0);
        rt.update(|s, tx| { s.gleam += 1; tx.instant() });
        rt.frame(0.0);
        Arc::make_mut(&mut hv.you).me.name = "Player".into();
        rt.update(move |s, tx| { s.show(hv.clone()); tx.instant() });
        rt.frame(0.0);
        rt.update(|s, tx| { s.gleam += 1; s.moved = true; tx.instant() });
        rt.frame(0.0);

        // Find and Past across hover/scroll and filter clicks.
        rt.update(|s, tx| { s.type_in("ah".into()); tx.instant() });
        rt.frame(0.0);
        rt.update(|s, tx| { s.moved = false; tx.instant() });
        rt.frame(0.0);
        rt.update(|s, tx| {
            s.find = None;
            s.past = Some(past::Past { games: Arc::new(vec![crate::history::Game { id: 1, at: crate::cache::now(), champion: 103, lane: "mid".into(), enemy: 157, won: true, ..Default::default() }]), filter: Default::default(), shown: 30, open: None });
            s.news += 1;
            tx.instant();
        });
        rt.frame(0.0);
        rt.update(|s, tx| { s.moved = true; tx.instant() });
        rt.frame(0.0);
    }

    #[test]
    fn the_strip_is_only_there_during_a_game_and_one_press_goes_back_to_it_from_anywhere() {
        let mut s = finding();
        s.find = None;
        let v = drafting(&s, true, 1);
        s.show(v.clone());
        s.settings_open = true;
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("to-game").is_none(), "not in champ select");
        rt.update(move |s, _| { s.settings_open = false; s.show(View { phase: Phase::Game, look: Look::Game, ..v.clone() }) });
        rt.frame(0.1);
        assert!(rt.find("to-game").is_none(), "nor on the game itself");
        let who = Arc::new(crate::engine::PlayerProfile { name: "Shadowstep#EUW".into(), ..Default::default() });
        let player = { let who = who.clone(); move |s: &mut State| { let v = View { profile: Some(who.clone()), ..s.base().clone() }; s.show(v) } };
        let opens: [(&str, Box<dyn Fn(&mut State)>); 5] = [
            ("settings", Box::new(|s| s.open_settings())), ("search", Box::new(|s| s.type_in("a".into()))), ("a player", Box::new(player.clone())),
            ("a champion and then another", Box::new(|s| { s.browse(1, "mid", 0); see(s, 1, 0); s.browse(103, "mid", 1); see(s, 103, 1) })),
            ("a player over a champion that was searched", Box::new(move |s| { s.type_in("a".into()); s.open(1); see(s, 1, 0); player(s) })),
        ];
        for (name, open) in opens {
            rt.update(move |s, _| open(s));
            rt.frame(0.2);
            assert!(rt.state.over_game() == Some(true) && rt.find("to-game").is_some(), "{name}");
            rt.click("to-game");
            rt.frame(0.3);
            rt.frame(0.4);
            let s = &rt.state;
            assert_eq!((s.over_game(), s.screen(), s.trail.len(), s.view.pick.champion), (Some(false), Screen::Build, 0, 103), "{name}");
            assert!(s.slid.get().is_some(), "it slides off");
            s.slid.set(None);
        }
        // The game ends under it.
        rt.update(|s, _| { s.open_settings(); let v = View { phase: Phase::Idle, look: Look::No, ..s.view.clone() }; s.show(v) });
        rt.frame(0.5);
        assert!(rt.find("to-game").is_none());
    }

    #[test]
    fn what_slides_off_is_as_it_was_and_gone_once_its_there() {
        let mut s = finding();
        s.find = None;
        let v = View { phase: Phase::Game, look: Look::Game, ..drafting(&s, true, 1) };
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("foe").is_some() && rt.state.slid.get().is_none(), "nothing moves as it opens");
        rt.update(|s, _| s.open_settings());
        rt.frame(0.1);
        assert!(rt.find("foe").is_some() && rt.find("quit").is_some(), "both while it slides");
        rt.state.slid.set(None);
        rt.update(|s, _| s.news += 1);
        rt.frame(0.2);
        assert!(rt.find("foe").is_none() && rt.find("quit").is_some(), "the game isn't drawn under it");
        rt.click("to-game");
        rt.frame(0.3);
        assert!(rt.find("foe").is_some() && rt.find("quit").is_some());
        rt.state.slid.set(None);
        rt.update(|s, _| s.news += 1);
        rt.frame(0.4);
        assert!(rt.find("quit").is_none());
    }

    #[test]
    fn settings_open_from_the_build_during_a_game_and_back_goes_to_it() {
        let mut s = finding();
        s.find = None;
        let v = View { phase: Phase::Game, look: Look::Game, ..drafting(&s, true, 1) };
        s.show(v);
        for size in [(640.0, 720.0), (1920.0, 1040.0)] {
            let mut rt = rune::Runtime::new(std::mem::replace(&mut s, finding()), view, size, rune::Env::new(true, 1.0));
            rt.frame(0.0);
            rt.click("settings");
            rt.frame(0.1);
            assert_eq!(rt.state.screen(), Screen::Settings);
            rt.click("back");
            rt.frame(0.2);
            assert_eq!(rt.state.screen(), Screen::Build);
            s = rt.state;
        }
    }

    #[test]
    fn the_build_server_has_a_capital_only_where_a_sentence_starts() {
        for (note, said) in [("OP.GG is busy", "The build server is busy"), ("Couldn't reach OP.GG", "Couldn't reach the build server"), ("Runes imported. OP.GG is busy. Couldn't reach OP.GG", "Runes imported. The build server is busy. Couldn't reach the build server"), ("Spells imported", "Spells imported")] { assert_eq!(unnamed(note), said) }
    }

    #[test]
    fn an_update_is_offered_only_where_it_could_help() {
        assert!(may_be_old("Couldn't import runes: League client: Perks service down"));
        assert!(!may_be_old("Couldn't import runes: all your rune pages are in use. Delete one and Locket will use that slot from then on"));
    }

    #[test]
    fn an_update_waits_for_champ_select_to_end_unless_asked_for_there() {
        let mut s = finding();
        s.updating = Update::Ready(vec![]);
        for (phase, hurry, holds) in [(Phase::Select, false, true), (Phase::Game, false, true), (Phase::Select, true, false), (Phase::Idle, false, false), (Phase::NoClient, false, false)] {
            (s.view.phase, s.hurry) = (phase, hurry);
            assert_eq!(s.holds(), holds);
        }
        // Without a window to wake, as here, nothing is run.
        (s.view.phase, s.hurry) = (Phase::Select, false);
        s.show(s.view.clone());
        assert!(matches!(s.updating, Update::Ready(_)));
    }

    #[test]
    fn the_marks_go_back_to_leagues_own_size() {
        assert_eq!((resized(0.0, 0.83, 0.05), resized(0.9, 0.83, -0.05), resized(1.5, 1.0, 0.05)), (0.9, 0.0, 1.5));
    }

    #[test]
    fn enter_twice_on_delete_keeps_the_results() {
        let mut s = finding();
        (s.find, s.settings_open, s.part) = (None, true, settings::Part::About);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("delete", true));
        rt.frame(0.0);
        let mut enter = || { rt.key(KeyEvent { key: Key::Enter, mods: Default::default() }); rt.frame(0.0); rt.state.delete };
        assert!(enter() == Delete::Confirm);
        assert!(enter() == Delete::Idle);
    }

    #[test]
    fn a_card_stays_open_until_the_screen_is_about_something_else() {
        let mut s = finding();
        let tip = || Some(tip::Tip { at: "x".into(), note: "y".into(), ..Default::default() });
        s.tip = tip();
        s.show(s.view.clone());
        assert!(s.tip.is_some());
        let v = View { pick: crate::lcu::Pick { champion: 103, ..Default::default() }, ..s.view.clone() };
        s.show(v);
        assert!(s.tip.is_none());
    }

    /// In a ranked draft as Ahri, with this enemy in the lane or none (0).
    fn drafting(s: &State, locked: bool, foe: i64) -> View {
        let versus = (foe > 0).then(|| crate::matchup::Versus { enemy: foe, matchup: None, tip: None });
        View { phase: Phase::Select, mode: "ranked".into(), pick: crate::lcu::Pick { champion: 103, locked, position: "mid".into(), ..Default::default() }, position: "mid".into(), advice: Arc::new(crate::engine::Advice { versus, ..Default::default() }), ..s.base().clone() }
    }

    /// Your turn for this with Ahri (103) and Annie (1) to ban, or as yours to pick.
    fn turned(s: &State, act: Act, change: impl Fn(&mut Board)) -> View {
        use crate::picks::{Ban, Choice, Why};
        let mut v = View { pick: Default::default(), ..drafting(s, false, 0) };
        let a = Arc::get_mut(&mut v.advice).unwrap();
        (a.board.act, a.banning) = (Some(act), act == Act::Ban);
        change(&mut a.board);
        let b = a.board.clone();
        let all = [103, 1].into_iter().filter(|c| b.snag(act, *c, None).is_none_or(|n| !n.stops(act)));
        if a.banning { a.bans = all.map(|champion| Ban { champion, why: Why::HardFor(1) }).collect() } else { a.choices = all.map(|champion| (Choice { champion, matchup: None, blind: None }, Default::default())).collect() }
        v
    }

    fn acting(act: Act) -> rune::Runtime<State> {
        let mut s = finding();
        s.find = None;
        let v = turned(&s, act, |_| {});
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        settle(&mut rt);
        rt
    }

    /// Long enough for a press to be meant.
    fn settle(rt: &mut rune::Runtime<State>) { rt.state.since = Instant::now().checked_sub(Duration::from_secs(1)).unwrap(); rt.frame(0.01); }

    #[test]
    fn a_ban_or_lock_in_asks_first_and_a_double_click_ends_at_cancel() {
        for act in [Act::Ban, Act::Lock] {
            let mut rt = acting(act);
            assert!(rt.find("act-yes").is_none() && rt.find("declare").is_none());
            rt.click("act");
            assert_eq!(rt.state.arm.map(|a| (a.act, a.champion)), Some((act, 103)));
            rt.state.since = Instant::now();
            rt.click("act-yes");
            assert!(rt.state.arm.is_some(), "too soon to be meant");
            rt.state.since = Instant::now();
            rt.click("act");
            assert!(rt.state.arm.is_some(), "and so is a double click");
            settle(&mut rt);
            rt.click("act");
            assert!(rt.state.arm.is_none(), "Cancel stands where the first press was");
            settle(&mut rt);
            rt.click("act");
            settle(&mut rt);
            rt.click("act-yes");
            assert!(rt.state.arm.is_none() && rt.find("act").is_some(), "answered");
        }
    }

    #[test]
    fn the_question_goes_when_you_turn_away_from_it() {
        let ways: [fn(&mut State); 5] = [|s| s.back(&mut Tx::default()), |s| s.type_in("a".into()), |s| s.open_settings(), |s| s.browse(1, "mid", 0), |s| { assert!(!poll(s, 1.0, &mut Tx::default())); s.until = Instant::now(); assert!(poll(s, 6.0, &mut Tx::default())) }];
        for (n, away) in ways.into_iter().enumerate() {
            let mut rt = acting(Act::Lock);
            rt.click("act");
            assert!(rt.state.arm.is_some());
            rt.update(|s, _| away(s));
            assert!(rt.state.arm.is_none(), "{n}");
        }
    }

    #[test]
    fn a_press_as_the_turn_begins_does_nothing() {
        let mut rt = acting(Act::Declare);
        assert!(rt.find("declare").is_some() && rt.find("act").is_none());
        rt.update(|s, _| { let v = turned(s, Act::Ban, |_| {}); s.show(v) });
        assert!(rt.state.since.elapsed() < Duration::from_millis(400), "the news starts it anew");
        rt.state.since = Instant::now();
        rt.click("act");
        assert!(rt.state.arm.is_none());
        settle(&mut rt);
        rt.click("act");
        assert!(rt.state.arm.is_some());
        // A button drawn before the news says somebody else.
        let old = rt.state.arm.unwrap();
        rt.update(|s, tx| { s.disarm(); s.since = Instant::now().checked_sub(Duration::from_secs(1)).unwrap(); s.press_act(draft::Aim { champion: 1, ..old }, tx) });
        assert!(rt.state.arm.is_none());
    }

    #[test]
    fn what_happens_in_the_draft_takes_the_question_back_and_says_why() {
        let mut s = finding();
        s.find = None;
        let mut on = |act: Act, armed: bool, change: &dyn Fn(&mut Board)| {
            let v = turned(&s, act, |b| b.shown = if act == Act::Ban { 0 } else { 103 });
            s.show(v);
            s.arm = draft::aim(&s).filter(|_| armed);
            let v = turned(&s, act, change);
            s.show(v);
            let seen = (s.arm.is_some(), draft::aim(&s).map(|a| (a.champion, a.snag)), draft::missed(&s));
            s.show(View { phase: Phase::Idle, ..s.view.clone() });
            assert!(s.arm.is_none() && s.wish == 0 && s.missed.is_none() && s.aim == 0);
            seen
        };
        assert_eq!(on(Act::Ban, true, &|_| {}), (true, Some((103, None)), None), "the same news again");
        assert_eq!(on(Act::Ban, true, &|b| b.banned = vec![103]), (false, Some((1, None)), Some("Ahri is banned".into())));
        assert_eq!(on(Act::Ban, true, &|b| b.wanted = vec![103]), (false, Some((1, None)), Some("A teammate wants Ahri".into())));
        assert_eq!(on(Act::Ban, false, &|b| b.banned = vec![103]), (false, Some((1, None)), None), "you hadn't chosen them");
        assert_eq!(on(Act::Ban, true, &|b| b.aimed = vec![103]), (false, Some((1, None)), None), "a teammate has them already");
        assert_eq!(on(Act::Lock, true, &|b| (b.shown, b.banned) = (103, vec![103])), (false, Some((1, None)), Some("Ahri is banned".into())), "League can go on showing them");
        assert_eq!(on(Act::Declare, false, &|b| b.taken = vec![103]), (false, Some((1, None)), Some("Ahri is taken".into())));
        assert_eq!(on(Act::Lock, true, &|b| b.wanted = vec![103]), (false, Some((103, Some(Snag::Wanted))), None), "asked again, with that");
    }

    #[test]
    fn whom_you_choose_here_lasts_until_league_says_otherwise() {
        let mut rt = acting(Act::Ban);
        let aim = |rt: &rune::Runtime<State>| draft::aim(&rt.state).map(|a| a.champion);
        rt.click("ban-1");
        rt.frame(1.1);
        assert_eq!((aim(&rt), rt.state.next.is_none()), (Some(1), true), "the first press makes it about them");
        rt.update(|s, _| { let v = turned(s, Act::Ban, |b| b.banned = vec![9]); s.show(v) });
        assert_eq!(aim(&rt), Some(1), "somebody else's ban");
        rt.frame(1.2);
        rt.click("ban-1");
        rt.frame(1.3);
        assert!(rt.state.next.is_some(), "the second opens them");
        rt.update(|s, _| { let v = turned(s, Act::Lock, |_| {}); s.show(v) });
        assert_eq!(aim(&rt), Some(103), "a new turn");
        rt.state.aim = 103;
        rt.update(|s, _| { let mut v = turned(s, Act::Lock, |b| b.shown = 1); v.pick.champion = 1; s.show(v) });
        assert_eq!(aim(&rt), Some(1), "hovered in League");
        // Yours to look at, but nothing to do: not your turn, or not a draft with bans on this screen.
        rt.update(|s, _| { let mut v = turned(s, Act::Ban, |_| {}); Arc::get_mut(&mut v.advice).unwrap().banning = false; s.show(v) });
        assert_eq!(aim(&rt), None);
    }

    #[test]
    fn everyone_else_is_in_a_drawer_that_slides_up_and_goes_back_down() {
        let mut s = finding();
        let odds = |champion, wins| crate::picks::Odds { champion, chance: 0.5, matchup: Some(crate::matchup::Matchup::new(1000, wins, None, None)), with: None };
        let mut v = drafting(&s, false, 238);
        Arc::get_mut(&mut v.advice).unwrap().odds = vec![odds(1, 540), odds(103, 510)];
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(key);
        rt.frame(0.0);
        let shut = rt.find("drawer").expect("its bar").1;
        assert!(rt.find("else-1").is_none(), "nothing in it to press yet");
        rt.click("drawer");
        let way: Vec<f32> = (1..=40).map(|n| { rt.frame(n as f64 / 100.0); rt.find("drawer").unwrap().1 }).collect();
        assert!(way.windows(2).all(|w| w[1] <= w[0]) && way.iter().any(|y| *y < shut - 20.0 && *y > way[39] + 20.0), "from {shut}: {way:?}");
        assert_eq!(way[24], way[39], "it's there in under a quarter of a second");
        rt.click("else-1");
        rt.frame(1.0);
        assert_eq!((rt.state.next.as_ref().map(|n| (n.0, n.1)), rt.state.drawer), (Some((1, 238)), Some(true)), "into the enemy laner, and the drawer is still open after it");
        rt.key(KeyEvent { key: Key::Escape, mods: Default::default() });
        rt.frame(2.0);
        assert_eq!(rt.state.drawer, Some(false), "Esc shuts it");
        // In the next draft it starts empty again.
        let v = View { phase: Phase::Idle, ..rt.state.view.clone() };
        rt.state.show(v);
        assert_eq!(rt.state.drawer, None);
    }

    #[test]
    fn the_search_grows_from_the_middle_of_the_art_and_goes_back() {
        let at = |rt: &rune::Runtime<State>, key: &str| rt.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).rect;
        for width in [600.0, 640.0, 960.0, 1920.0] {
            let mut rt = rune::Runtime::new(State { find: None, ..finding() }, view, (width, 1000.0), rune::Env::new(true, 1.0));
            rt.on_key = Some(key);
            for _ in 0..100 { rt.frame(0.02); }
            let ([x, _, w, _], zoom) = (at(&rt, "find"), rt.state.zoom.get());
            assert!((x + w / 2.0 - width / zoom / 2.0).abs() < 1.0, "in the middle of {width}: {x}, {w}");
            assert!(x + w < at(&rt, "settings")[0], "clear of what's beside it at {width}");
            // The light runs over it once when it's pointed at, from one side to the other.
            rt.pointer_move((x + 20.0) * zoom, 20.0 * zoom);
            let light: Vec<f32> = (0..=60).map(|_| { rt.frame(0.02); at(&rt, "gleam-1")[0] }).collect();
            assert!(light[1] < x && light[60] >= x + w && light.iter().any(|l| *l > x + w * 0.3 && *l < x + w * 0.7), "{x} {w}: {light:?}");
            assert_eq!(light[50], light[60], "and then rests");
            rt.click("find");
            let way: Vec<f32> = (1..=50).map(|_| { rt.frame(0.01); at(&rt, "search")[2] }).collect();
            assert!(way[0] < (w + way[49]) / 2.0 && way.windows(2).all(|p| p[1] >= p[0] - 0.5) && way[49] > w * 1.5, "from {w}: {way:?}");
            assert_eq!(way[35], way[49], "it's there in a third of a second");
            rt.key(KeyEvent { key: Key::Escape, mods: Default::default() });
            let back: Vec<f32> = (1..=50).map(|_| { rt.frame(0.01); at(&rt, "find")[2] }).collect();
            assert!(back[0] > w * 1.1 && (back[49] - w).abs() < 1.0, "to {w}: {back:?}");
        }
    }

    #[test]
    fn locking_in_and_the_enemy_showing_up_are_moments_and_nothing_else_is() {
        let mut s = finding();
        let mut see = |locked, foe| { s.moment = None; let v = drafting(&s, locked, foe); s.show(v); s.moment.as_ref().map(|m| m.what) };
        assert_eq!([see(true, 0), see(false, 0), see(false, 1)], [None; 3], "opened in the middle of it, and hovering");
        assert_eq!([see(false, 0), see(true, 0), see(true, 0), see(true, 1), see(true, 1)], [None, Some(Moment::Lock), None, Some(Moment::Foe), None]);
        let v = View { phase: Phase::Game, look: Look::Game, ..s.view.clone() };
        s.show(v);
        assert!(s.moment.is_none(), "a game starts");
    }

    #[test]
    fn a_pick_lands_in_its_lane_and_pushes_the_others_aside() {
        let mut s = finding();
        let draft = |s: &State, enemies: &[i64], sure: &[i64]| { let mut v = drafting(s, false, 0); let a = Arc::get_mut(&mut v.advice).unwrap(); (a.enemies, a.sure, a.mates, a.beside) = (enemies.to_vec(), sure.to_vec(), vec![266, 412], [266, 0, 0, 0, 412]); v };
        let v = draft(&s, &[122, 51], &[]);
        s.show(v);
        assert!(s.moment.is_none(), "opened in the middle of it");
        let v = draft(&s, &[122, 238, 51], &[]);
        s.show(v);
        assert_eq!((s.moment.as_ref().map(|m| m.what), &s.was.theirs[..], &s.was.fresh[..]), (Some(Moment::Pick), &[122, 51, 0, 0, 0][..], &[238][..]));
        assert_eq!((lane::theirs(&s), draft::ours(&s)), ([122, 238, 51, 0, 0], [266, 0, 103, 0, 412]), "always five against five");
        s.moment = None;
        let v = draft(&s, &[122, 238, 51], &[]);
        s.show(v);
        assert!(s.moment.is_none(), "nothing new");
        let v = draft(&s, &[122, 238, 51], &[412]);
        s.show(v);
        assert_eq!((s.moment.take().map(|m| m.what), &s.was.fresh[..]), (Some(Moment::Pick), &[412][..]), "a teammate locks in what they hovered");
        // As it's drawn: Caitlyn moves from the second place to the third, and Zed is where he belongs from the start.
        let v = draft(&s, &[122, 51], &[412]);
        s.show(v);
        let v = draft(&s, &[122, 238, 51], &[412]);
        s.show(v);
        let mut rt = rune::Runtime::new(s, view, (960.0, 1000.0), rune::Env::new(true, 1.0));
        let mut at = |t: Option<f32>| { rt.update(|s, tx| { (s.beat, s.news) = (t.map(|t| (Moment::Pick, t)), s.news + 1); tx.instant() }); rt.frame(0.0); ["foe-122", "foe-238", "foe-51"].map(|k| rt.find(k).unwrap().0) };
        let (first, half, end, still) = (at(Some(0.0)), at(Some(0.08)), at(Some(0.39)), at(None));
        assert!(first[0] == still[0] && half[2] > first[2] + 2.0 && half[2] < still[2] - 2.0, "{first:?} {half:?} {still:?}");
        assert!(end.iter().zip(still).all(|(a, b)| (a - b).abs() < 0.6), "{end:?} {still:?}");
    }

    #[test]
    fn the_damage_count_changes_when_the_face_lands() {
        use lane::counted;
        assert_eq!([counted(Some(0.0), 4, 3), counted(Some(0.18), 4, 3)], [(3, 1.0); 2], "not before they're there");
        let (n, size) = counted(Some(0.2), 4, 3);
        assert!(n == 4 && size > 1.3 && counted(Some(0.3), 4, 3).1 < size, "{n} {size}");
        assert!(counted(Some(0.4), 4, 3).1 < 1.001);
        assert_eq!([counted(None, 4, 3), counted(Some(0.2), 1, 1), counted(Some(0.2), 1, 2)], [(4, 1.0), (1, 1.0), (1, 1.0)], "only the one that went up");
    }

    #[test]
    fn locking_in_is_drawn_only_when_it_looks_different() {
        let look = |t: f64| (lit_up(t as f32), runes::lit_at(t as f32));
        let mut drawn = vec![0.0];
        for i in 0..(Moment::Lock.takes() * 1000.0) as usize {
            let t = i as f64 / 1000.0;
            let (at, next) = locking(t);
            assert!(at <= t && next > t);
            // The light goes out with the next rune, a moment later than it could.
            assert!(look(at).1 == look(t).1 && look(at).0 >= look(t).0, "{t}");
            if at != drawn[drawn.len() - 1] { drawn.push(at) }
        }
        assert_eq!(drawn.len(), 11);
    }

    #[test]
    fn an_enemy_waits_for_their_art_but_not_for_long() {
        let mut s = finding();
        let v = drafting(&s, true, 1);
        s.view = v;
        let mut tx = Tx::default();
        let ask = |s: &mut State| s.moment = Some(Happening { what: Moment::Foe, asked: None, began: None });
        ask(&mut s);
        if !tx.window_visible() { return } // Nobody would see it.
        assert_eq!((moment(&mut s, 5.0, &mut tx), moment(&mut s, 5.9, &mut tx)), (Some((Moment::Foe, 0.0)), Some((Moment::Foe, 0.0))));
        s.art.get_mut().push((1000, Some(Pixels::from_rgba(1, 1, vec![9; 4]))));
        assert_eq!(moment(&mut s, 5.95, &mut tx), Some((Moment::Foe, 0.0)), "it begins now");
        assert!(moment(&mut s, 6.25, &mut tx).unwrap().1 > 0.24);
        assert!(moment(&mut s, 6.81, &mut tx).is_none() && s.moment.is_none(), "and ends");
        s.art.get_mut().clear();
        ask(&mut s);
        moment(&mut s, 7.0, &mut tx);
        moment(&mut s, 8.1, &mut tx);
        assert!(moment(&mut s, 8.4, &mut tx).unwrap().1 > 0.2, "without it all the same");
        s.calm.set(true);
        assert!(moment(&mut s, 8.45, &mut tx).is_none(), "Windows is asked to keep things still");
    }

    #[test]
    fn your_skin_is_the_one_you_have_on_or_last_had() {
        let mut s = finding();
        assert_eq!(s.worn(103), 103_000);
        s.view.you = Arc::new(crate::engine::You { me: crate::me::Me { skins: [(103, 103_027)].into(), ..Default::default() }, ..Default::default() });
        s.view.pick = crate::lcu::Pick { champion: 103, ..Default::default() };
        assert_eq!((s.worn(103), s.worn(1)), (103_027, 1000));
        s.view.pick.skin = 103_042;
        assert_eq!(s.worn(103), 103_042);
    }

    #[test]
    fn a_burst_of_news_is_drawn_once() {
        let (tx, shown) = mpsc::channel();
        let show = gather(move |n: i32| { let _ = tx.send(n); });
        for n in 1..=3 { show(n) }
        assert_eq!(shown.recv_timeout(Duration::from_secs(5)), Ok(3), "only the last");
        assert!(shown.recv_timeout(MOST * 2).is_err());
        // One that doesn't end is shown now and then all the same.
        let began = Instant::now();
        while began.elapsed() < MOST * 4 { show(4); std::thread::sleep(QUIET / 10) }
        assert!(shown.try_iter().count() >= 2);
    }

    #[test]
    fn on_a_slow_line_pictures_come_up_as_they_arrive() {
        let mut s = finding();
        let woken = Arc::new(AtomicUsize::new(0));
        s.waker = Some({ let woken = woken.clone(); Arc::new(move || { woken.fetch_add(1, SeqCst); }) });
        s.coming.store(5, SeqCst);
        let bring = s.bring().unwrap();
        bring(Loaded::Art(1, None));
        assert_eq!(woken.load(SeqCst), 0, "the others may be here in a moment");
        assert!(!poll(&mut s, 1.0, &mut Tx::default()) && poll(&mut s, 1.2, &mut Tx::default()));
        bring(Loaded::Art(2, None));
        assert_eq!(woken.load(SeqCst), 1);
        assert!(!poll(&mut s, 1.3, &mut Tx::default()));
        bring(Loaded::Art(4, None));
        assert!(!poll(&mut s, 1.4, &mut Tx::default()));
        bring(Loaded::Art(5, None));
        assert_eq!(woken.load(SeqCst), 2, "it looks again at 1.8 anyway");
        assert!(poll(&mut s, 1.81, &mut Tx::default()) && s.rx.try_recv().is_err());
        bring(Loaded::Art(3, None));
        assert!(woken.load(SeqCst) == 3 && poll(&mut s, 1.9, &mut Tx::default()) && !s.slow.load(SeqCst));
    }

    #[test]
    fn pictures_asked_for_together_come_up_together_unless_one_is_slow() {
        let mut s = finding();
        let mut tx = Tx::default();
        let art = || Loaded::Art(103, Some(Pixels::from_rgba(1, 1, vec![9; 4])));
        s.art.get_mut().extend([(103, None), (1, None)]);
        s.coming.store(2, SeqCst);
        assert!(s.soon(103) && !poll(&mut s, 1.0, &mut tx));
        s.tx.send(art()).unwrap();
        assert!(!poll(&mut s, 1.05, &mut tx) && s.art.get_mut()[0].1.is_none(), "the other may be here in a moment");
        s.tx.send(Loaded::Art(1, None)).unwrap();
        s.coming.store(0, SeqCst);
        assert!(poll(&mut s, 1.1, &mut tx) && s.art.get_mut()[0].1.is_some());
        s.art.get_mut()[0].1 = None;
        s.coming.store(2, SeqCst);
        assert!(s.soon(103) && !s.soon(1) && s.artless == [1], "that one failed, so something has to stand in for it");
        assert!(!poll(&mut s, 2.0, &mut tx) && poll(&mut s, 2.16, &mut tx) && !s.soon(103), "no longer waited for");
        assert_eq!(s.artless, [1], "nothing stands in for one that's only slow");
        // Asked for again after ten seconds: what stands in stays until it's here.
        forget_missing(&mut s, 70.0);
        assert_eq!(s.artless, [1]);
        assert!(!poll(&mut s, 3.0, &mut tx), "nothing new");
        s.tx.send(art()).unwrap();
        assert!(!poll(&mut s, 4.0, &mut tx) && !poll(&mut s, 4.4, &mut tx) && poll(&mut s, 4.51, &mut tx) && s.art.get_mut()[0].1.is_some());
    }

    #[test]
    fn news_is_drawn_once_together_with_its_art() {
        let mut s = finding();
        let mut tx = Tx::default();
        s.art.get_mut().push((103_000, None));
        s.coming.store(1, SeqCst);
        s.held = true;
        assert!(!poll(&mut s, 1.0, &mut tx) && s.held, "in a moment");
        s.tx.send(Loaded::Art(103_000, Some(Pixels::from_rgba(1, 1, vec![9; 4])))).unwrap();
        s.coming.store(0, SeqCst);
        assert!(poll(&mut s, 1.02, &mut tx) && !s.held && s.art.get_mut()[0].1.is_some());
        assert!(!poll(&mut s, 1.03, &mut tx), "and that's all");
        // A disk that's busy doesn't hold up the news.
        s.coming.store(1, SeqCst);
        s.held = true;
        assert!(!poll(&mut s, 2.0, &mut tx) && poll(&mut s, 2.16, &mut tx) && !s.held);
        // Nor does it stay away when nothing is on its way any more.
        s.coming.store(0, SeqCst);
        s.held = true;
        assert!(poll(&mut s, 3.0, &mut tx) && !s.held);
    }

    #[test]
    fn an_evening_of_looking_champions_up_leaves_no_pictures_behind() {
        let s = finding();
        let look = |from: i64| {
            s.turn();
            for skin in from..from + 8 { s.thumbs.borrow_mut().entry((skin, true)).or_insert_with(|| (Some(Pixels::from_rgba(1, 1, vec![9; 4])), 0)); assert!(s.thumb(skin, true).is_some()) }
        };
        for n in 0..20 {
            look(n * 8);
            look(n * 8);
            assert!(s.thumbs.borrow().len() <= THUMBS + 8 && (n * 8..n * 8 + 8).all(|c| s.thumbs.borrow().contains_key(&(c, true))), "what's on the screen stays");
        }
        let cache = ImageCache::new(Arc::new(|| {}));
        // A full cache from drawings long past, with one icon still on its way.
        s.drawing.set(ICONS as u64);
        for n in 0..ICONS { s.icons.borrow_mut().insert(format!("{n}.png"), ((n > 0).then(|| cache.rgba(1, 1, vec![9; 4])), n as u64)); }
        s.image("another.png".into());
        let all = s.icons.borrow();
        assert!(all.get("0.png").is_some_and(|(i, _)| i.is_none()) && all.get("another.png").is_some_and(|(i, _)| i.is_none()), "both are on their way");
        assert!(all.len() < ICONS && all.values().any(|(i, _)| i.is_some()), "the oldest went, not all of them");
    }

    #[test]
    fn a_full_sized_cache_drops_the_oldest_and_keeps_this_drawings() {
        let s = finding();
        let cache = ImageCache::new(Arc::new(|| {}));
        // An empty shelf, so nothing comes from the last windows.
        let _ = s.shelf.set(shelf::Shelf::default());
        let icon = |n: u8| Pixels::from_rgba(1, 1, vec![n; 4]);
        s.drawing.set(1000);
        // What this drawing and the one before it used, already decoded.
        s.icons.borrow_mut().insert("now.png".into(), (Some(cache.rgba(1, 1, vec![7; 4])), 1000));
        s.sized.borrow_mut().insert(("now.png".into(), 0), (icon(7), 1000));
        s.sized.borrow_mut().insert(("before.png".into(), 0), (icon(6), 999));
        // 600 from drawings long past.
        for n in 0..600u64 { s.sized.borrow_mut().insert((format!("old{n}.png"), 0), (icon(n as u8), n)); }
        // A new one asked for makes room: the old go, what's in use stays.
        s.icons.borrow_mut().insert("new.png".into(), (Some(cache.rgba(1, 1, vec![8; 4])), 1000));
        assert!(s.sized("new.png".into(), 0).is_some());
        let all = s.sized.borrow();
        assert!(all.contains_key(&("now.png".into(), 0)) && all.contains_key(&("before.png".into(), 0)) && all.contains_key(&("new.png".into(), 0)), "what's in use stays");
        assert_eq!(all.len(), 3, "the oldest went");
        // Even when the last two drawings fill it, only the oldest quarter goes, not all.
        drop(all);
        for n in 0..600u64 { s.sized.borrow_mut().insert((format!("full{n}.png"), 0), (icon(n as u8), 999)); }
        s.icons.borrow_mut().insert("more.png".into(), (Some(cache.rgba(1, 1, vec![9; 4])), 1000));
        assert!(s.sized("more.png".into(), 0).is_some());
        let all = s.sized.borrow();
        assert!(all.contains_key(&("now.png".into(), 0)), "this drawing's stays");
        assert_eq!(all.len(), 3 + 600 - 150 + 1, "a quarter of the oldest went");
    }

    #[test]
    fn what_could_not_be_fetched_is_asked_for_again_later() {
        let mut s = finding();
        let q = What::Ability(103, 'Q');
        s.told.get_mut().extend([(q, None), (What::Ability(103, 'W'), None), (What::Item(1), None)]);
        s.icons.get_mut().insert("a.png".into(), (None, 0));
        s.art.get_mut().push((103, None));
        s.missing = vec![(60.0, Missing::Told(q)), (60.0, Missing::Icon("a.png".into())), (60.0, Missing::Art(103))];
        assert!(!forget_missing(&mut s, 59.0) && s.told.get_mut().len() == 3);
        assert!(forget_missing(&mut s, 60.0) && s.missing.is_empty());
        assert_eq!(s.told.get_mut().keys().collect::<Vec<_>>(), [&What::Item(1)], "that one is still on its way");
        assert!(s.icons.get_mut().is_empty() && s.art.get_mut().is_empty());
    }
}
