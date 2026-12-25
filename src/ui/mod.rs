//! The window. One screen for each moment: `home` outside a draft, `draft` while banning and picking,
//! `build` once there's a champion and during the game, and `settings`.

mod build;
#[cfg(feature = "dev")]
mod demo;
mod draft;
mod home;
mod kit;
mod lane;
mod runes;
mod settings;
mod tip;

use crate::counter::Page;
use crate::engine::{Draft, Engine, Look, Phase, Settings, Step, View};
use crate::styles::{self, Style};
use crate::words::{self, Told, What};
use crate::{scene, statics};
use kit::*;
use rune::{App, AppSpec, CpuFirst, Cx, El, Image, ImageCache, Key, KeyEvent, Pixels, Tx, WakeKey, Waker, col, el, row};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, mpsc};

const RETRY_SECS: [f64; 3] = [5.0, 15.0, 60.0];
const RETRY_WAKE: WakeKey = WakeKey::new(1);
/// How many times the lane scenes play before they stand still.
const PLAY_LOOPS: f64 = 3.0;
/// How often they are drawn in a second.
const FRAMES: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen { Home, Draft, Build, Settings }

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Delete { #[default] Idle, Confirm, Done(bool) }

struct Retry { done: u8, due: f64 }

enum Loaded { Icon(String, Option<Vec<u8>>), Art(i64, Option<Pixels>), Told(Vec<(What, Told)>) }

/// A champion's art as it's kept: enough for the widest window, and under a megabyte.
const ART: (i32, i32) = (560, 392);

pub struct State {
    view: View,
    settings: Settings,
    pub engine: Option<Arc<Engine>>,
    /// Held for its icon, which goes when this drops.
    pub tray: Option<rune::Tray>,
    /// `None` is asked for and not here yet.
    icons: RefCell<HashMap<String, Option<Image>>>,
    /// Icons a screen wanted to draw for the first time; the next frame loads them.
    wanted: RefCell<Vec<String>>,
    /// The art of the few champions on screen, in the order it was asked for.
    art: RefCell<Vec<(i64, Option<Pixels>)>>,
    /// What things do, as Riot tells it. `None` is asked for and not here yet.
    told: RefCell<HashMap<What, Option<Arc<Told>>>>,
    /// What the mouse is on.
    tip: Option<tip::Tip>,
    /// Goes up with everything new to show, apart from the lane scenes moving.
    news: u64,
    /// What the last run of the view set. Rune gives the window's size divided by it.
    zoom: Cell<f32>,
    retries: HashMap<String, Retry>,
    cache: Option<ImageCache>,
    waker: Option<Waker>,
    tx: mpsc::Sender<Loaded>,
    rx: mpsc::Receiver<Loaded>,
    settings_open: bool,
    boot: bool,
    delete: Delete,
    /// The row to say who your lane opponent is, and the one to change your lane.
    ask_enemy: bool,
    ask_lane: bool,
    /// Back at the list of champions while one is only hovered.
    list: bool,
    /// The enemy whose lane scenes are playing, since when, and how far the loop is. None stands still.
    playing: (i64, f64),
    loop_at: Option<f32>,
    /// A made-up draft, and where the next one comes in from its thread.
    pub demo: Option<(Draft, Step)>,
    drawn: (mpsc::Sender<(Draft, Step)>, mpsc::Receiver<(Draft, Step)>),
}

impl State {
    fn new() -> State {
        let (tx, rx) = mpsc::channel();
        State {
            view: View::default(), settings: Settings::load(), engine: None, tray: None, icons: RefCell::default(), wanted: RefCell::default(), art: RefCell::default(), told: RefCell::default(), tip: None, news: 0, retries: HashMap::new(), cache: None, waker: None,
            tx, rx, settings_open: false, boot: false, delete: Delete::Idle, ask_enemy: false, ask_lane: false, list: false,
            playing: (0, 0.0), loop_at: None, zoom: Cell::new(1.0), demo: None, drawn: mpsc::channel(),
        }
    }

    fn screen(&self) -> Screen {
        let v = &self.view;
        if self.settings_open { Screen::Settings }
        else if v.statics.is_none() { Screen::Home }
        else if v.look != Look::No { Screen::Build }
        else if v.phase != Phase::Select { Screen::Home }
        else if v.pick.champion > 0 && !(self.list && !v.pick.locked) { Screen::Build }
        else { Screen::Draft }
    }

    fn enemy(&self) -> i64 { self.view.advice.versus.as_ref().map_or(0, |v| v.enemy.champion) }

    pub fn show(&mut self, v: View) {
        let (old_pick, old_enemy) = (self.view.pick.clone(), self.enemy());
        let enemy = v.advice.versus.as_ref().map_or(0, |x| x.enemy.champion);
        if v.pick.champion != old_pick.champion || v.pick.locked != old_pick.locked { (self.list, self.ask_lane) = (false, false) }
        if v.pick.champion != old_pick.champion || enemy != old_enemy { self.ask_enemy = false }
        (self.view, self.tip) = (v, None);
        self.news += 1;
    }

    fn open_settings(&mut self) { (self.settings_open, self.boot, self.delete) = (true, crate::win::starts_with_windows(), Delete::Idle) }

    fn push_settings(&mut self) { match &self.engine { Some(e) => e.set_settings(self.settings), None => self.settings.save() } }

    fn set_lane(&mut self, lane: &'static str) {
        (self.ask_lane, self.news) = (false, self.news + 1);
        match &self.engine { Some(e) => e.set_position(lane), None => self.view.position = lane.into() }
    }

    fn choose_enemy(&mut self, champion: i64) {
        self.ask_enemy = false;
        if let Some(e) = &self.engine { e.set_enemy(champion) }
    }

    fn apply_page(&mut self, page: Option<Page>) {
        (self.view.page, self.view.style, self.tip) = (page.clone(), None, None);
        self.news += 1;
        if let Some(e) = &self.engine { e.set_page(page) }
    }

    fn apply_style(&mut self, style: Option<Style>) {
        (self.view.page, self.view.style, self.tip) = (None, style.clone(), None);
        self.news += 1;
        if let Some(e) = &self.engine { e.set_style(style) }
    }

    /// The first, second or third way to play, as with the buttons over the runes.
    fn choose_slot(&mut self, n: usize) -> bool {
        let (ways, pages) = (ways(&self.view), alt_pages(&self.view));
        if let Some((style, _)) = ways.get(n) { self.apply_style(style.clone()); return true }
        if !ways.is_empty() || n > pages.len() { return false }
        self.apply_page(n.checked_sub(1).map(|i| pages[i].clone()));
        true
    }

    /// Back to where this screen was opened from.
    fn back(&mut self) {
        if self.settings_open { self.settings_open = false }
        else if self.view.look == Look::Browse { if let Some(e) = &self.engine { e.leave() } }
        else if self.can_list() { self.list = true }
    }

    /// While you only hover a champion, the others are one press away.
    fn can_list(&self) -> bool { self.view.phase == Phase::Select && self.view.mode == "ranked" && !self.view.pick.locked && self.view.pick.champion > 0 && !self.list }

    /// An icon, or `None` until it's there. The first time a screen wants one is what loads it.
    fn image(&self, path: String) -> Option<Image> {
        if let Some(i) = self.icons.borrow().get(&path) { return i.clone() }
        // A snapshot is one frame, so what's on disk is decoded for it at once.
        let now = rune::is_headless().then(|| { let i = self.cache.as_ref()?.load_scaled(statics::saved_icon(&path)?, icon_size(&path), 2.0); let _ = i.wait(); Some(i) }).flatten();
        self.icons.borrow_mut().insert(path.clone(), now.clone());
        if now.is_none() {
            self.wanted.borrow_mut().push(path);
            if let Some(w) = &self.waker { w() }
        }
        now
    }

    /// A champion's art, or `None` until it's there. Without internet it stays away until the champion comes up again.
    fn art(&self, champion: i64) -> Option<Pixels> {
        if let Some(a) = self.art.borrow().iter().find(|a| a.0 == champion) { return a.1.clone() }
        let path = self.view.statics.as_ref()?.champion_art(champion)?;
        let mut all = self.art.borrow_mut();
        if all.len() >= 4 { all.remove(0); }
        let read = |bytes: Vec<u8>| crate::panel::art(&bytes, ART.0, ART.1).map(|p| Pixels::from_rgba(ART.0 as u32, ART.1 as u32, p));
        if rune::is_headless() { all.push((champion, statics::saved_icon(&path).and_then(read))); return all.last()?.1.clone() }
        all.push((champion, None));
        let (waker, tx, web) = (self.waker.clone()?, self.tx.clone(), self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone()));
        std::thread::spawn(move || { let _ = tx.send(Loaded::Art(champion, statics::icon(&web, &path).and_then(read))); waker() });
        None
    }

    /// What something does, or `None` until it's read.
    fn told(&self, what: What) -> Option<Arc<Told>> {
        if let Some(t) = self.told.borrow().get(&what) { return t.clone() }
        let st = self.view.statics.clone()?;
        let web = self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone());
        let keep = |all: Vec<(What, Told)>| self.told.borrow_mut().extend(all.into_iter().map(|(w, t)| (w, Some(Arc::new(t)))));
        if rune::is_headless() { keep(words::tell(&web, &st, what)); return self.told.borrow().get(&what).cloned().flatten() }
        // The abilities of a champion come together.
        let all = if let What::Ability(c, _) = what { "PQWER".chars().map(|k| What::Ability(c, k)).collect() } else { vec![what] };
        self.told.borrow_mut().extend(all.into_iter().map(|w| (w, None)));
        let (waker, tx) = (self.waker.clone()?, self.tx.clone());
        std::thread::spawn(move || { let _ = tx.send(Loaded::Told(words::tell(&web, &st, what))); waker() });
        None
    }

    /// A part of the screen that stands still while the lane scenes move, so they cost only themselves.
    fn still(&self, name: &'static str, size: (f32, f32), build: impl FnOnce() -> El) -> El {
        rune::memo(name, (self.news, self.ask_enemy, self.ask_lane, self.list, size.0.to_bits(), size.1.to_bits()), build)
    }

    /// Fetch icons off the UI thread, a few at a time.
    fn fetch_icons(&self, paths: Vec<String>) {
        let Some(waker) = self.waker.clone().filter(|_| !paths.is_empty()) else { return };
        let web = self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone());
        for part in paths.chunks(paths.len().div_ceil(4)) {
            let (part, web, tx, waker) = (part.to_vec(), web.clone(), self.tx.clone(), waker.clone());
            std::thread::spawn(move || for p in part { let bytes = statics::icon(&web, &p); let _ = tx.send(Loaded::Icon(p, bytes)); waker() });
        }
    }

    /// A new made-up draft, drawn off the UI thread as it may have to ask OP.GG.
    pub fn draw(&self, step: Step) {
        let (Some(e), tx, waker) = (self.engine.clone(), self.drawn.0.clone(), self.waker.clone()) else { return };
        std::thread::spawn(move || if let Ok(d) = e.draw() { e.play(&d, step); let _ = tx.send((d, step)); if let Some(w) = waker { w() } });
    }
}

/// How large an icon is kept, in points. Runes are drawn smaller, and there are many.
fn icon_size(path: &str) -> f32 { if path.contains("perk-images") { 44.0 } else { 60.0 } }

/// The two ways to play, each with what choosing it sets: `None` for the one the popular build already is.
fn ways(v: &View) -> Vec<(Option<Style>, Style)> {
    let (Some(b), all) = (v.build.as_deref(), &v.advice.styles) else { return vec![] };
    let usual = styles::popular(all, b.primary.first().copied().unwrap_or(0), &b.core);
    let mut list: Vec<_> = all.iter().enumerate().map(|(i, s)| ((Some(i) != usual).then(|| s.clone()), s.clone())).collect();
    list.sort_by_key(|w| w.0.is_some());
    list
}

/// Up to two other rune pages that are played into this enemy.
fn alt_pages(v: &View) -> Vec<Page> {
    let Some(b) = v.build.as_deref() else { return vec![] };
    let key = |primary: &[i64], sub: i64| (primary.first().copied().unwrap_or(0), sub);
    let mut seen = vec![key(&b.primary, b.sub_style)];
    v.advice.pages.iter().filter(|p| { let k = key(&p.primary, p.sub_style); let new = !seen.contains(&k); seen.push(k); new }).take(2).cloned().collect()
}

fn setup(s: &mut State, waker: Waker) { (s.cache, s.waker) = (Some(ImageCache::new(waker.clone())), Some(waker)) }

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(got) = s.rx.try_recv() {
        let (path, bytes) = match got {
            Loaded::Icon(path, bytes) => (path, bytes),
            Loaded::Art(c, art) => { if let Some(a) = s.art.get_mut().iter_mut().find(|a| a.0 == c) { (a.1, changed) = (art, true) } continue }
            Loaded::Told(all) => { changed = true; s.told.get_mut().extend(all.into_iter().map(|(w, t)| (w, Some(Arc::new(t))))); continue }
        };
        match (bytes, &s.cache) {
            (Some(b), Some(cache)) => {
                s.icons.borrow_mut().insert(path.clone(), Some(cache.load_scaled(b, icon_size(&path), 2.0)));
                s.retries.remove(&path);
                changed = true;
            }
            _ => {
                let done = s.retries.get(&path).map_or(0, |r| r.done);
                match RETRY_SECS.get(done as usize) { Some(wait) => { s.retries.insert(path, Retry { done: done + 1, due: clock + wait }); } None => { s.retries.remove(&path); } }
            }
        }
    }
    while let Ok(d) = s.drawn.1.try_recv() { (s.demo, changed) = (Some(d), true) }
    if changed { s.news += 1 }
    let mut now = s.wanted.take();
    for (p, r) in s.retries.iter_mut().filter(|(_, r)| r.due <= clock) { r.due = f64::INFINITY; now.push(p.clone()) }
    s.fetch_icons(now);
    match s.retries.values().map(|r| r.due).filter(|d| d.is_finite()).min_by(f64::total_cmp) { Some(due) => tx.wake_at_key(RETRY_WAKE, due), None => tx.cancel_wake(RETRY_WAKE) }
    let changed = play(s, clock, tx) || changed;
    if changed { tx.instant() } // Rune would draw each one for most of a second more, at full speed.
    changed
}

/// Moves the lane scenes for a few loops when a new enemy shows up, then leaves them still.
fn play(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let enemy = s.enemy();
    if enemy != s.playing.0 { s.playing = (enemy, clock) }
    let since = clock - s.playing.1;
    let moving = enemy > 0 && !rune::is_headless() && matches!(s.screen(), Screen::Build | Screen::Draft) && tx.window_visible() && since < PLAY_LOOPS * scene::SECONDS as f64;
    let (at, wait) = frame(since);
    let next = moving.then_some(at);
    if moving { tx.wake_after(std::time::Duration::from_secs_f64(wait)) }
    let changed = next != s.loop_at;
    s.loop_at = next;
    changed
}

/// Where the loop is after `since` seconds, and how long that drawing lasts. It goes in steps:
/// otherwise each drawing would find the clock moved and ask for the next at once.
fn frame(since: f64) -> (f32, f64) {
    let step = (since * FRAMES).floor();
    ((step / FRAMES) as f32 / scene::SECONDS % 1.0, ((step + 1.0) / FRAMES - since).max(0.004))
}

fn key(s: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt { return false }
    match &ev.key {
        Key::Escape => { s.back(); true }
        Key::Text(t) if s.screen() == Screen::Build => match t.as_str() { "1" => s.choose_slot(0), "2" => s.choose_slot(1), "3" => s.choose_slot(2), _ => false },
        _ => false,
    }
}

pub fn app() -> App<State> {
    App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(key),
        min_size: Some((600.0, 440.0)),
        fonts: &[include_bytes!("../../assets/Barlow-Regular.ttf"), include_bytes!("../../assets/Barlow-Medium.ttf"), include_bytes!("../../assets/Barlow-SemiBold.ttf")],
        families: ("Barlow", "ui-monospace"),
        #[cfg(feature = "dev")]
        scenes: demo::SCENES,
        // Next to a League client of 1280 by 720 there's just this much left.
        ..AppSpec::new("hexlite", (640.0, 720.0), State::new, view)
    })
    // Without the graphics driver the window takes 40 MB instead of 104, for the same CPU.
    .cpu_first(CpuFirst::Only)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let (w, h) = (w * s.zoom.get(), h * s.zoom.get()); // It comes divided by the zoom the last run set.
    let room = Room::of(w);
    let screen = s.screen();
    let k = room.zoom(w, h, matches!(screen, Screen::Home | Screen::Draft));
    s.zoom.set(k);
    cx.zoom(k);
    let width = w / k;
    // Wider than this and the eye has to travel too far.
    let inner = (width - if room == Room::Small { 32.0 } else { 56.0 }).min(1400.0);
    // The top reaches both edges of the window; the rest keeps its margins.
    let tall = lane::tall(room, h / k) * match screen { Screen::Build if s.view.mode == "aram" => 0.75, Screen::Build => 1.0, _ => 1.15 };
    let (top, body) = match screen {
        Screen::Settings => (el().h(if room == Room::Small { 12.0 } else { 20.0 }), settings::view(s)),
        Screen::Home => home::view(s, room, width, tall),
        Screen::Draft => draft::view(s, room, width, inner, tall),
        Screen::Build => build::view(s, room, width, inner, tall),
    };
    let body = col().w(inner).pt(if room == Room::Small { 10.0 } else { 14.0 }).pb(14.0).child(body);
    let mut page = col().w_full().h_full().fill(theme().bg);
    if s.demo.is_some() { page = page.child(demo_bar(s)) }
    let card = tip::card(s, cx, width, h / k);
    let page = page.child(col().key("body").w_full().grow(1.0).min_h(0.0).items_center().scroll(Default::default()).child(top).child(body)).child(footer(s));
    match card { Some(c) => page.child(c), None => page }
}

/// What hexlite is doing, in one line, on every screen.
fn footer(s: &State) -> El {
    let t = theme();
    let (dot, words) = status(s);
    row().w_full().px(16.0).py(5.0).gap(10.0).items_center().fill(card()).border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
        .child(el().size(8.0, 8.0).radius(4.0).fill(dot))
        .child(label(words, 13.5, 500.0, if dot == bad() { bad() } else { t.text }).wrap().max_lines(3).grow(1.0).min_w(0.0))
        .child(if s.settings_open { text_button("done", "Done", |s| s.back()) } else { gear() })
}

fn status(s: &State) -> (rune::Color, String) {
    let (v, set) = (&s.view, &s.settings);
    if s.demo.is_some() && v.note.as_ref().is_none_or(|n| n.0) { return (theme().indicator, "Made-up draft. Nothing goes into League".into()) }
    if let Some((fine, note)) = &v.note { return (if *fine { good() } else { bad() }, note.replace("OP.GG", "The build server")) }
    let what: Vec<&str> = [(set.runes, "runes"), (set.items, "items"), (set.spells, "spells")].into_iter().filter_map(|(on, n)| on.then_some(n)).collect();
    let idle = theme().indicator;
    match v.phase {
        _ if v.look == Look::Browse => (idle, "Just looking. Nothing goes into League".into()),
        Phase::NoClient => (idle, "Waiting for League to start".into()),
        Phase::Idle => (good(), "Connected to League".into()),
        Phase::Game => (good(), "In game".into()),
        Phase::Select if v.mode.is_empty() => (idle, "No builds for this game mode".into()),
        Phase::Select if v.loading && v.build.is_none() => (idle, "Getting the build".into()),
        Phase::Select if what.is_empty() => (idle, "Putting builds into League is off".into()),
        Phase::Select if v.pick.locked => (idle, "Putting it into League".into()),
        Phase::Select if v.advice.banning => (idle, "Ban first, then pick".into()),
        Phase::Select => (idle, format!("Lock in and your {} are set", match what[..] { [a, b, c] => format!("{a}, {b} and {c}"), [a, b] => format!("{a} and {b}"), _ => what[0].to_string() })),
    }
}

/// Only with `--demo`: every moment of a made-up draft, without League.
fn demo_bar(s: &State) -> El {
    const STEPS: [(Step, &str); 6] = [(Step::Ban, "Ban"), (Step::Pick, "Pick"), (Step::Enemy, "Enemy"), (Step::Locked, "Locked in"), (Step::Game, "In game"), (Step::Aram, "ARAM")];
    let t = theme();
    let now = s.demo.as_ref().map(|d| d.1);
    row().w_full().px(12.0).py(6.0).gap(4.0).items_center().fill(card()).border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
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

    #[test]
    fn a_drawing_lasts_until_the_next_one_is_due() {
        for i in 0..200 {
            let (at, wait) = frame(i as f64 * 0.0171);
            assert!(wait <= 1.0 / FRAMES + 1e-9 && (0.0..1.0).contains(&at));
        }
        let (at, wait) = frame(1.001);
        assert_eq!(frame(1.001 + wait * 0.9).0, at, "drawing it doesn't ask for another");
        assert!(frame(1.001 + wait + 0.001).0 > at);
    }
}
