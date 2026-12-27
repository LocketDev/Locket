//! Watches the League client and imports builds. The UI only shows the `View`s this sends.

use crate::cache;
use crate::counter::{self, Good, Page, Team};
use crate::styles::{self, Chosen, Style};
use crate::draft::{self, Board, Lanes};
use crate::history::{self, Record};
use crate::live::{self, Plan};
use crate::lcu::{self, Fill, Lcu, Pick, Slot, TAG, install_dir};
use crate::players;
use crate::me::{self, Me};
use crate::matchup::{self, Matchup, Versus};
use crate::opgg::{Build, Fail, OpGg, TIER};
use crate::picks::{self, Ban, Blind, Choice, Odds, Tables};
use crate::pool;
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// Seconds a saved build is used without asking OP.GG again.
const FRESH: u64 = 12 * 3600;
/// The same for matchups and lanes, which move slower.
const FRESH_LANES: u64 = 24 * 3600;
/// How long after names and icons couldn't be downloaded they're asked for again.
const STATICS_RETRY: Duration = Duration::from_secs(30);
/// How long after a failed import it's tried again.
const RETRY: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 4000 });
/// What hexlite put into the two champions of a Swiftplay lobby, for as long as that lobby lasts.
const SLOTS: &str = "slots.json";
/// Another champion this soon after one was asked for: somebody is going through them.
const SOON: Duration = Duration::from_millis(600);
/// On one for this long, somebody may well pick it.
const STAY: Duration = Duration::from_millis(700);
/// Builds kept ready for the champions this player plays.
const READY: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase { #[default] NoClient, Idle, Select, Game }

/// Why the window shows a build outside champ select.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look { #[default] No, /** You opened a champion yourself. */ Browse, /** One of the two you bring to Swiftplay, while you're in its lobby. */ Lobby, /** The game you're in. */ Game }

impl Look {
    /// Whether it's about a champion with nobody to play against.
    fn alone(self, enemy: Option<i64>) -> bool { self == Look::Lobby || self == Look::Browse && enemy.is_none() }
}

/// League's own camp timers on the minimap: turned off in its settings, just turned on, or it wouldn't.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timers { Off, On, Stuck }

/// Whose games builds come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rank { #[default] Emerald, Mine, All }

/// What to import, whether champ select opens the window (`popup`), and whose builds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings { pub runes: bool, pub items: bool, pub spells: bool, pub popup: bool, pub rank: Rank, /** The marks over the game. */ pub show: bool, /** How large League's HUD is; 0 goes by League's settings. */ pub hud: f32, /** Which of the marks show, by `MARKS`. */ pub marks: [bool; 7], /** A place in `THEMES`. */ pub theme: usize }

pub const MARKS: [&str; 7] = ["loading", "fight", "skill", "item", "minions", "leads", "objectives"];
pub const THEMES: [&str; 6] = ["graphite", "black", "navy", "ice", "violet", "pink"];

impl Default for Settings { fn default() -> Settings { Settings { runes: true, items: true, spells: true, popup: true, rank: Rank::Emerald, show: true, hud: 0.0, marks: [true; 7], theme: 0 } } }

/// Settings with the modification time of the file they came from, so an unchanged file isn't read and parsed again.
type Loaded = Mutex<Option<(SystemTime, Settings)>>;
static LOADED: Loaded = Mutex::new(None);

impl Settings {
    pub fn load() -> Settings { Settings::load_from(&statics::dir().join("settings.json"), &LOADED) }

    fn load_from(path: &Path, loaded: &Loaded) -> Settings {
        let mut loaded = loaded.lock().unwrap_or_else(|p| p.into_inner());
        let at = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((t, s)) = *loaded && Some(t) == at { return s }
        // One that can't be read just now is tried again next time: the defaults it gives must not stay.
        let text = std::fs::read_to_string(path);
        let s = Settings::read(text.as_deref().unwrap_or_default());
        *loaded = at.filter(|_| text.is_ok()).map(|t| (t, s));
        s
    }

    /// Marks a file from an older hexlite doesn't name start on, so a newer one only ever adds.
    fn read(text: &str) -> Settings {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let on = |k: &str| v[k].as_bool().unwrap_or(true);
        Settings { runes: on("runes"), items: on("items"), spells: on("spells"), popup: on("popup"), show: on("show"), hud: v["hud"].as_f64().unwrap_or(0.0) as f32, marks: MARKS.map(|m| v["marks"][m].as_bool().unwrap_or(true)), theme: THEMES.iter().position(|t| v["theme"] == *t).unwrap_or(if v["theme"] == "gold" { 2 } else { 0 }), rank: match v["rank"].as_str() { Some("mine") => Rank::Mine, Some("all") => Rank::All, _ => Rank::Emerald } }
    }
    pub fn save(&self) {
        let _ = cache::write(&statics::dir().join("settings.json"), &json!({"runes": self.runes, "items": self.items, "spells": self.spells, "popup": self.popup, "show": self.show, "hud": self.hud, "marks": MARKS.iter().zip(self.marks).collect::<HashMap<_, _>>(), "theme": THEMES[self.theme], "rank": match self.rank { Rank::Emerald => "emerald", Rank::Mine => "mine", Rank::All => "all" }}).to_string());
        // A load after this reads the file again, so the save takes effect at once.
        *LOADED.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// What's known about this draft beyond the build.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advice {
    pub versus: Option<Versus>,
    /// In a bot lane, the other one you'll face. It can be known before your own opponent is.
    pub partner: Option<i64>,
    /// The enemies locked in so far, from top to support as far as that can be told, and their damage.
    pub enemies: Vec<i64>,
    /// While it isn't clear who's in your lane: how likely each enemy is to be, the likeliest first. Empty when nobody is.
    pub chances: Vec<(i64, f64)>,
    pub team: Team,
    /// Rune pages played into this enemy, the most played first.
    pub pages: Vec<Page>,
    /// Items for this enemy. When not `compared`, they're only popular, not special to it.
    pub good: Vec<Good>,
    pub compared: bool,
    /// The ways to play this champion, or empty where there's only one.
    pub styles: Vec<Style>,
    /// Your own games with this champion into this enemy.
    pub record: Record,
    /// Your champions for this lane, best first, each with your record into the enemy laner.
    pub choices: Vec<(Choice, Record)>,
    /// Every champion of the role, best first, with the chance to win and what speaks for it. Champ select only.
    pub odds: Vec<Odds>,
    /// None of your champions is played in this lane, so these are others that are.
    pub filled: bool,
    /// About how many games you have on each champion.
    pub played: HashMap<i64, i64>,
    /// Your champions that can take hits, while nobody on your team can.
    pub tough: Vec<i64>,
    /// A safer champion of yours, while this one is better picked late.
    pub late: Option<i64>,
    /// You still have a ban to make.
    pub banning: bool,
    pub bans: Vec<Ban>,
    /// ARAM: your champion and the bench with games and share won, the best first.
    pub bench: Vec<(i64, i64, f64)>,
    /// What your teammates picked or want to play, from top to support. Those in `sure` are locked in.
    pub mates: Vec<i64>,
    pub sure: Vec<i64>,
    /// The same by their places in the team; 0 is yours, or hasn't shown anything.
    pub beside: [i64; 5],
    /// How your champions do into everyone in this lane.
    pub tables: Tables,
    /// The saved builds of your champions, to compare them before you pick.
    pub builds: HashMap<i64, Arc<Build>>,
    /// What's bought first, second and so on into this enemy, with how many games.
    pub slots: styles::Slots,
    /// Boots bought into this enemy, with how many games.
    pub shoes: Vec<(i64, i64)>,
}

/// What's known about you, from this PC and the client.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct You { pub me: Me, pub records: HashMap<i64, Record>, pub beats: Vec<history::Beat>, /** Your usual first big item in each lane, in seconds. */ pub first: HashMap<String, i64>, /** How your last games with the champion you play most went, the newest last. */ pub form: Vec<bool>, /** Before there are games to go by: whom that champion does worst against, with games and wins. */ pub hard: Vec<(i64, i64, i64)> }

/// Everything the window shows.
#[derive(Clone, Default)]
pub struct View {
    pub phase: Phase,
    pub pick: Pick,
    /// The lane the build is for.
    pub position: String,
    /// `ranked`, `aram`, … as OP.GG names them; empty where it has no builds.
    pub mode: String,
    pub build: Option<Arc<Build>>,
    pub loading: bool,
    /// What the last import did, or what went wrong: (fine, message).
    pub note: Option<(bool, String)>,
    pub statics: Option<Arc<Statics>>,
    pub advice: Arc<Advice>,
    /// The rune page chosen instead of the build's own.
    pub page: Option<Page>,
    /// The way to play chosen instead, for the few champions that have two.
    pub style: Option<Style>,
    /// Your champions with their lane, and how each does as an early pick, where that's known.
    pub ready: Arc<Vec<(i64, String, Option<Blind>)>>,
    /// How many of those you added yourself.
    pub added: usize,
    /// Your last games, the newest first.
    pub recent: Arc<Vec<history::Game>>,
    pub you: Arc<You>,
    /// Where every champion is played, and how it does there.
    pub lanes: Option<Arc<Lanes>>,
    /// Items you put in the place of others: (this one, by that).
    pub swaps: Vec<(i64, i64)>,
    pub look: Look,
    /// Your two champions for Swiftplay with their lanes; empty in every other queue.
    pub two: Vec<(i64, String)>,
    /// For a jungler. `None` when there's nothing to say about them.
    pub timers: Option<Timers>,
}

impl View {
    /// There's a champion's build to work on: in champ select, or opened outside it.
    fn open(&self) -> bool { self.phase == Phase::Select || self.look != Look::No }
    /// What stays when a draft begins or ends.
    fn afresh(&self) -> View { View { phase: self.phase, statics: self.statics.clone(), ready: self.ready.clone(), added: self.added, recent: self.recent.clone(), you: self.you.clone(), lanes: self.lanes.clone(), two: self.two.clone(), timers: self.timers, ..View::default() } }

    /// What a support's World Atlas should become.
    pub fn quest(&self) -> Option<i64> {
        let me = self.pick.champion;
        (me > 0 && self.mode == "ranked" && self.position == "support").then(|| counter::quest(me, self.statics.as_ref().is_some_and(|s| s.tanks.contains(&me))))
    }

    /// How much more or less items are bought with this page than usual.
    fn times(&self, page: Option<(i64, i64)>) -> styles::Times {
        match page { Some(p) if self.style.is_none() && self.mode == "ranked" => styles::times(self.pick.champion, &self.position, &self.advice.pages, p), _ => Default::default() }
    }
    fn chosen(&self) -> Option<(i64, i64)> { self.page.as_ref().map(|p| (p.primary.first().copied().unwrap_or(0), p.sub_style)) }

    /// What's bought first, second and so on with these runes. A style has its own items only.
    pub fn slots(&self) -> styles::Slots {
        let own = self.build.as_deref().map(|b| (b.primary.first().copied().unwrap_or(0), b.sub_style));
        let styles = &self.advice.styles;
        if let (Some(b), false) = (self.build.as_deref(), styles.is_empty()) {
            let now = self.style.as_ref().or_else(|| styles::popular(styles, own.map_or(0, |o| o.0), &b.core).map(|n| &styles[n]));
            let other = |i: &i64| !now.is_some_and(|s| s.items.contains(i)) && (self.style.is_some() || styles.iter().any(|s| s.items.contains(i)));
            return self.advice.slots.iter().map(|s| s.iter().filter(|x| !other(&x.0)).copied().collect()).collect();
        }
        let times = self.times(self.chosen().or(own));
        let mut all = styles::weigh(&self.advice.slots, &times);
        // Where the pages buy different things, only what belongs to this one can take an item's place.
        let pages: Vec<_> = [None].into_iter().chain(self.advice.pages.iter().cloned().map(Some)).collect();
        if times != Default::default() && self.signs(&pages).is_some() { for s in &mut all { s.retain(|x| times.suits(x.0)) } }
        all
    }

    /// One item for each page (`None` is the build's own) that tells them apart, or nothing where they all buy the same.
    pub fn signs(&self, pages: &[Option<Page>]) -> Option<Vec<i64>> {
        let cores: Vec<Vec<i64>> = pages.iter().map(|p| Some(View { page: p.clone(), style: None, swaps: vec![], ..self.clone() }.shown()?.core)).collect::<Option<_>>()?;
        let n = (0..cores.iter().map(Vec::len).min()?).find(|&n| cores.iter().any(|c| c[n] != cores[0][n]))?;
        Some(cores.iter().map(|c| c[n]).collect())
    }

    /// The build as it will be imported: with the style or rune page the player chose, and the items that go with it.
    pub fn shown(&self) -> Option<Build> {
        let mut b = self.build.as_deref()?.clone();
        if let Some(s) = self.style.clone() {
            // Other runes than the build's own mean another start as well.
            if let Some(p) = s.page.as_ref().filter(|p| p.primary.first() != b.primary.first()) { styles::times(self.pick.champion, &self.position, &self.advice.pages, (p.primary.first().copied().unwrap_or(0), p.sub_style)).begin(&mut b.starter) }
            (b.core, b.late) = (s.core, s.late);
            if !s.boots.is_empty() { b.boots = s.boots }
        } else if self.page.is_some() {
            styles::suit(&mut b, &self.advice.slots, &self.advice.shoes, &self.times(self.chosen()));
        }
        for &(from, to) in &self.swaps { b.swap(from, to) }
        // OP.GG leaves out what every support starts with.
        if self.quest().is_some() && !b.starter.contains(&counter::ATLAS) { b.starter.insert(0, counter::ATLAS) }
        if !self.two.is_empty() && self.look != Look::Browse { for i in &mut b.starter { *i = counter::swift(*i) } }
        Some(match self.style.as_ref().map_or(&self.page, |s| &s.page).clone() {
            Some(p) => Build { primary_style: p.primary_style, sub_style: p.sub_style, primary: p.primary, secondary: p.secondary, shards: p.shards, rune_games: p.games, rune_wins: p.wins, ..b },
            None => b,
        })
    }
}

/// Said when an automatic import left the player's own version of the page alone.
pub const KEPT: &str = "Kept your changes to the rune page";

/// How much of the build to import. `Auto` leaves alone what the player changed; the rest are asked for.
#[derive(Clone, Copy, PartialEq)]
enum Import { Auto, Runes, Items, /** Another style: runes and items. */ Style }

/// What still has to go into League, and why it didn't. Only good while the same build is asked for.
#[derive(Clone, Default)]
struct Undone { asked: u64, /** The player asked for these runes, so their own changes to the page don't stop them. */ force: bool, parts: Vec<(&'static str, String)> }

struct Inner {
    view: View,
    settings: Settings,
    lcu: Option<Lcu>,
    map: i64,
    /// The lane picked in the window, over the assigned one.
    chosen: Option<String>,
    /// Counts builds asked for; an answer to an older question is dropped.
    asked: u64,
    undone: Undone,
    /// The page title spells were last set for in this champ select.
    spelled: String,
    /// The one thread that asks OP.GG is running, and when it last asked for a build.
    working: bool,
    studying: bool,
    last_ask: Option<Instant>,
    /// Set while the build shown is an old saved one: how old, in words.
    old: Option<String>,
    next_check: Option<Instant>,
    /// Not before this are the player's champions looked at again; `None` while that's going on.
    next_ready: Option<Instant>,
    enemies: Vec<i64>,
    /// The lane opponent picked in the window, over the one worked out.
    chosen_enemy: Option<i64>,
    /// Where every champion is played, and whether that's recent.
    lanes: Option<(Arc<Lanes>, bool)>,
    versus: Option<Arc<Versus>>,
    /// As in `Advice`.
    partner: Option<i64>,
    chances: Vec<(i64, f64)>,
    /// The Swiftplay champions as the lobby last had them. They stay until the game they're for has started.
    slots: Vec<Slot>,
    /// The client's own word for what's going on.
    flow: String,
    board: Board,
    /// The player's champions with their lanes, for this champ select.
    pool: Vec<(i64, String)>,
    /// About how many games the player has on each champion.
    played: HashMap<i64, i64>,
    /// What the client lets the player pick, where it says.
    pickable: Option<Vec<i64>>,
    /// The player's own rank, as OP.GG names it.
    tier: Option<&'static str>,
    /// The skin League says you have on, and for every one looked up, the skin whose art it has.
    skin: i64,
    arts: HashMap<i64, i64>,
    /// Something about the matchup is still to be asked for.
    curious: bool,
    /// The champion and enemies it was asked for once more, after OP.GG didn't answer.
    again: Option<(i64, Vec<i64>)>,
    /// What OP.GG has no answer for in this draft, and isn't asked again until the next one.
    never: HashSet<String>,
    /// A failed import is being tried again.
    retrying: bool,
    /// A made-up draft without League: nothing is imported or remembered.
    demo: bool,
    /// Which moment of a made-up draft this is, counted up.
    turn: u64,
}

impl Inner {
    fn lane(&self) -> String { self.chosen.clone().unwrap_or_else(|| self.view.pick.position.clone()) }
}

fn counters_key(champion: i64, lane: usize) -> String { format!("vs-{champion}-{}", draft::LANES[lane]) }
fn in_game(phase: &str) -> bool { matches!(phase, "GameStart" | "InProgress" | "Reconnect") }

/// Tip, items and rune pages for one enemy. The lane comes first, so that all enemies in it can be listed.
fn guide_key(champion: i64, enemy: i64, lane: usize) -> String { format!("guide-{champion}-{}-{enemy}", draft::LANES[lane]) }

/// A locked teammate's commonest partners in your lane.
fn pairs_key(ally: i64, ally_lane: usize, lane: usize) -> String { format!("pairs-{ally}-{}-{}", draft::LANES[ally_lane], draft::LANES[lane]) }

/// One thing this draft still needs for the whole role's odds.
enum Want { /** An enemy's own table, asked with his commonest opponent so the shared cache is hit. */ Table(i64, usize), /** A locked teammate's partners in this lane. */ Pairs(i64, usize, usize) }

impl Want { fn key(&self) -> String { match *self { Want::Table(e, lane) => counters_key(e, lane), Want::Pairs(a, al, lane) => pairs_key(a, al, lane) } } }

struct Saved { lane: String, build: Build, fresh: bool, old: Option<String> }

#[cfg(test)]
/// The rank is in the name so that a choice of rank won't mix them up.
fn key(champion: i64, mode: &str, lane: &str) -> String { key_for(champion, mode, lane, TIER) }
fn key_for(champion: i64, mode: &str, lane: &str, tier: &str) -> String { format!("{mode}-{champion}-{lane}-{tier}") }

/// Fewer games than this and a wider rank group is used.
const ENOUGH: i64 = 100;

fn rank_name(tier: &str) -> String { match tier { TIER => "Emerald+".into(), "all" => "All ranks".into(), t => capital(t) } }

/// A made-up draft: your lane, champions you could play with the picked one first, and the enemies with yours first.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft { pub lane: String, pub pool: Vec<i64>, pub foes: Vec<i64>, pub mates: Vec<i64> }

/// The moments of a draft, for `--demo`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Ban, Pick, Enemy, Locked, Game, Aram }

pub struct Engine {
    inner: Mutex<Inner>,
    /// Held while loading game data; when and why it last failed.
    loading: Mutex<Option<(Instant, String)>>,
    /// Held while importing, so that the newest build is always written last.
    importing: Mutex<()>,
    web: ureq::Agent,
    opgg: OpGg,
    home: PathBuf,
    /// Whether to look into the lane opponent at all.
    matchups: bool,
    tell: Box<dyn Fn(View) + Send + Sync>,
}

impl Engine {
    pub fn start(settings: Settings, matchups: bool, tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let web = statics::web();
        let e = Arc::new(Engine::new(settings, OpGg::new(web.clone()), web, statics::dir(), matchups, Box::new(tell)));
        // Names and icons are ready before champ select, also on the first run and a new patch.
        let me = e.clone();
        std::thread::spawn(move || {
            me.list_ready();
            // On a slow line the first download can fail, with League open or not. A game isn't the time to try again.
            let s = loop {
                match me.statics() { Ok(s) => break s, Err(_) => std::thread::sleep(STATICS_RETRY) }
                while me.lock().view.phase == Phase::Game { std::thread::sleep(STATICS_RETRY) }
            };
            s.load_items(&me.web);
            me.change(|_| {});
        });
        let me = e.clone();
        std::thread::spawn(move || me.watch());
        e
    }

    fn new(settings: Settings, opgg: OpGg, web: ureq::Agent, home: PathBuf, matchups: bool, tell: Box<dyn Fn(View) + Send + Sync>) -> Engine {
        let inner = Inner { view: View::default(), settings, lcu: None, map: 11, chosen: None, asked: 0, undone: Undone::default(), spelled: String::new(), working: false, studying: false, last_ask: None, old: None, next_check: None, next_ready: Some(Instant::now()),
            board: Board::default(), pool: vec![], played: HashMap::new(), pickable: None, tier: None, skin: 0, arts: HashMap::new(), enemies: vec![], chosen_enemy: None, lanes: None, versus: None, partner: None, chances: vec![], slots: vec![], flow: String::new(), curious: false, again: None, never: HashSet::new(), retrying: false, demo: false, turn: 0 };
        Engine { inner: Mutex::new(inner), loading: Mutex::new(None), importing: Mutex::new(()), web, opgg, home, matchups, tell }
    }

    pub fn web(&self) -> &ureq::Agent { &self.web }

    fn lock(&self) -> MutexGuard<'_, Inner> { self.inner.lock().unwrap_or_else(|p| p.into_inner()) }

    fn change(&self, f: impl FnOnce(&mut Inner)) {
        let view = { let mut i = self.lock(); f(&mut i); i.view.clone() };
        (self.tell)(view);
    }

    fn watch(self: Arc<Self>) {
        let dir = install_dir();
        loop {
            // One small file read every few seconds, and only while the client isn't running.
            if let Some(lcu) = Lcu::find(&dir) && let Ok(mut events) = lcu.listen() {
                // Opened during a game: say so at once. Going through Idle looks like a game starting, which closes the window.
                let flow = lcu.get("/lol-gameflow/v1/gameflow-phase");
                let first = match &flow { Ok(Value::String(p)) if in_game(p) => Phase::Game, _ => Phase::Idle };
                self.change(|i| { i.lcu = Some(lcu.clone()); i.view.phase = first });
                let rank = lcu.rank();
                self.lock().tier = rank.as_ref().map(|r| r.tier);
                // Not in champ select: there the build comes first, and nothing shows this.
                if first == Phase::Idle && !matches!(&flow, Ok(Value::String(p)) if p == "ChampSelect") { self.know(|m| m.meet(&lcu, rank)) }
                self.list_ready();
                if first == Phase::Game { self.resume() }
                if let Ok(Value::String(p)) = flow { self.phase(&lcu, &p) }
                if let Ok(l) = lcu.get("/lol-lobby/v2/lobby") { self.lobby(&l) }
                self.get_ready(Duration::from_secs(5));
                while let Some((uri, data)) = events.next() {
                    match uri.as_str() {
                        "/lol-lobby/v2/lobby" => self.lobby(&data),
                        "/lol-gameflow/v1/gameflow-phase" => self.phase(&lcu, data.as_str().unwrap_or("")),
                        "/lol-champ-select/v1/session" => self.session(&data),
                        _ => {}
                    }
                }
                self.change(|i| { (i.lcu, i.slots) = (None, vec![]); i.asked += 1; i.view = View { phase: Phase::NoClient, two: vec![], timers: None, ..i.view.afresh() } });
            }
            self.check_patch();
            std::thread::sleep(Duration::from_secs(4));
        }
    }

    fn phase(self: &Arc<Self>, lcu: &Lcu, phase: &str) {
        self.lock().flow = phase.into();
        if phase == "None" { self.lobby(&Value::Null) }
        let two = !self.lock().slots.is_empty();
        // Swiftplay goes through champ select in a second, with nothing in it to choose.
        let next = match phase { "ChampSelect" if !two => Phase::Select, p if in_game(p) => Phase::Game, _ => Phase::Idle };
        // Before anyone hears that a game starts: the marks over it need the plan.
        if two && next == Phase::Game && self.lock().view.phase != Phase::Game { self.plan_two(); let (me, lcu) = (self.clone(), lcu.clone()); std::thread::spawn(move || me.dealt(&lcu)); }
        if phase == "EndOfGame" { let (me, lcu) = (self.clone(), lcu.clone()); std::thread::spawn(move || me.result(&lcu)); }
        // Between games the client moves from lobby to queue and back; each is a chance to get ready.
        if self.lock().view.phase == next { return if next == Phase::Idle { self.get_ready(Duration::from_secs(5)) } }
        // Only straight from champ select: after a dodge, or for TFT, the last pick isn't what's being played.
        if next == Phase::Game && self.lock().view.phase == Phase::Select { self.remember() }
        if next != Phase::Select {
            // Whatever was still being asked for is no use now, least of all in a game.
            self.change(|i| { i.asked += 1; i.view.loading = false; i.curious = false;
                // The build of the draft that just ended stays up for its game, and goes when that ends.
                let played = next == Phase::Game && (i.view.phase == Phase::Select || i.view.look == Look::Lobby) && i.view.pick.champion > 0;
                // The game the two champions were for is over.
                if i.view.phase == Phase::Game { i.slots.clear(); i.view.two.clear() }
                i.view.phase = next;
                if played { i.view.look = Look::Game } else if i.view.look == Look::Game { i.view = i.view.afresh() }
            });
            if next == Phase::Idle { self.check_patch(); self.get_ready(Duration::from_secs(5)) }
            return
        }
        let flow = lcu.get("/lol-gameflow/v1/session").unwrap_or_default();
        let queue = &flow["gameData"]["queue"];
        self.change(|i| {
            i.map = queue["mapId"].as_i64().unwrap_or(11);
            i.chosen = None;
            i.spelled.clear();
            i.enemies.clear();
            i.chosen_enemy = None;
            (i.versus, i.partner, i.chances) = (None, None, vec![]);
            (i.view.two, i.view.timers) = (vec![], None);
            i.board = Board::default();
            (i.pool, i.pickable) = (vec![], None);
            (i.curious, i.again) = (false, None);
            i.never.clear();
            i.asked += 1;
            i.slots.clear();
            i.view = View { phase: next, mode: mode(queue["gameMode"].as_str().unwrap_or("CLASSIC")).into(), ..i.view.afresh() };
        });
        if self.matchups && self.lock().view.mode == "ranked" { let (me, lcu) = (self.clone(), lcu.clone()); std::thread::spawn(move || me.know_pool(&lcu)); }
        if !self.lock().view.mode.is_empty() { let me = self.clone(); std::thread::spawn(move || me.opgg.warm()); }
        // The session can predate the subscription.
        if let Ok(s) = lcu.get("/lol-champ-select/v1/session") { self.session(&s) }
        self.look_at_timers();
    }

    /// Whether League's own camp timers are on, for a jungler to turn on. They can't be ours: League tells no one when a camp dies.
    fn look_at_timers(self: &Arc<Self>) {
        let (Some(lcu), me) = (self.lock().lcu.clone(), self.clone()) else { return };
        std::thread::spawn(move || if lcu.camp_timers() == Some(false) { me.change(|i| i.view.timers = Some(Timers::Off)) });
    }

    /// The player wants League's camp timers on the minimap.
    pub fn show_timers(self: &Arc<Self>) {
        if self.lock().demo { return self.change(|i| i.view.timers = Some(Timers::On)) }
        let (Some(lcu), me) = (self.lock().lcu.clone(), self.clone()) else { return };
        std::thread::spawn(move || { let on = lcu.show_camp_timers(); me.change(|i| i.view.timers = Some(if on { Timers::On } else { Timers::Stuck })) });
    }

    /// The lobby changed. For Swiftplay it's where you choose: two champions, each with a lane.
    fn lobby(self: &Arc<Self>, lobby: &Value) {
        let slots = Slot::all(lobby);
        let two: Vec<(i64, String)> = slots.iter().map(|s| (s.champion, s.lane.clone())).collect();
        let (old, look, shown) = {
            let mut i = self.lock();
            // It also ends when the game begins, and then the two still count.
            if i.demo || i.view.phase != Phase::Idle || slots.is_empty() && !matches!(i.flow.as_str(), "" | "None" | "Lobby") { return }
            i.slots = slots;
            (i.view.two.clone(), i.view.look, (i.view.pick.champion, i.view.pick.position.clone()))
        };
        if two.is_empty() {
            let _ = std::fs::remove_file(self.home.join(SLOTS));
            if !old.is_empty() { self.change(|i| { (i.view.two, i.view.timers) = (vec![], None); if i.view.look == Look::Lobby { i.asked += 1; i.view = i.view.afresh() } }) }
            return
        }
        if old != two {
            self.change(|i| i.view.two = two.clone());
            let on = if look == Look::Lobby && two.contains(&shown) { shown.clone() } else { two.iter().find(|t| !old.contains(t)).unwrap_or(&two[0]).clone() };
            if look == Look::No || look == Look::Lobby && on != shown { self.show_slot(on.0, &on.1) }
            if old.is_empty() { self.look_at_timers() }
            self.fill_two(false);
        }
        self.tick();
    }

    /// Show one of the two Swiftplay champions.
    pub fn show_slot(self: &Arc<Self>, champion: i64, lane: &str) { self.show(Look::Lobby, champion, lane, None, vec![]); self.tick() }

    /// League says itself which runes are in the slot, so that's what the tick goes by.
    fn tick(&self) {
        self.change(|i| {
            let (Look::Lobby, Some(b), Some(st)) = (i.view.look, i.view.shown(), i.view.statics.as_ref()) else { return };
            let (me, lane, p) = (i.view.pick.champion, &i.view.pick.position, perks(&b, st));
            let there = i.slots.iter().any(|s| s.champion == me && s.lane == *lane && lcu::same(&s.perks, &p));
            if there { i.view.note = Some((true, "Runes and spells imported".into())) } else if matches!(i.view.note, Some((true, _))) { i.view.note = None }
        });
    }

    /// A champion's build outside a draft, with the rune page or style you last chose for it.
    fn prepared(&self, champion: i64, lane: &str, build: Build) -> View {
        let mut v = { let i = self.lock(); View { mode: "ranked".into(), position: lane.into(), pick: Pick { champion, position: lane.into(), ..Default::default() }, build: Some(Arc::new(build)), ..i.view.afresh() } };
        let Some((l, e)) = draft::lane(lane).and_then(|l| Some((l, self.guide(champion, l)?))) else { return v };
        let styles = styles::of(champion, draft::LANES[l], &e.slots, &e.firsts, &e.buys, &e.pages);
        match styles::chosen(&self.home, champion, lane) {
            Some(Chosen::Style(name)) => v.style = styles.into_iter().find(|s| s.name == name),
            Some(Chosen::Page(key, sub)) if !styles.is_empty() => v.style = styles::with(&styles, key, sub),
            Some(Chosen::Page(key, sub)) => v.page = e.pages.iter().find(|p| p.primary.first() == Some(&key) && p.sub_style == sub).cloned(),
            None => {}
        }
        v.advice = Arc::new(Advice { shoes: styles::shoes(&e.buys), pages: e.pages, slots: e.slots, ..Default::default() });
        v
    }

    /// What's saved about a champion into the first of its common opponents that anything is known about.
    fn guide(&self, champion: i64, lane: usize) -> Option<Extra> {
        self.common(champion, draft::LANES[lane], 5).into_iter().find_map(|e| Extra::load(&cache::load(&self.home, &guide_key(champion, e, lane))?.text))
    }

    /// The build for a slot: as it's shown, or as it would be.
    fn slot_view(&self, s: &Slot) -> Option<View> {
        let v = self.lock().view.clone();
        if v.look == Look::Lobby && v.build.is_some() && (v.pick.champion, &v.pick.position) == (s.champion, &s.lane) { return Some(v) }
        let saved = self.saved(s.champion, "ranked", &s.lane)?;
        Some(self.prepared(s.champion, &saved.lane, saved.build))
    }

    /// Runes, spells and items for both Swiftplay champions, each in its own place. What you changed there yourself
    /// stays, unless you `asked` for the one that's shown.
    fn fill_two(self: &Arc<Self>, asked: bool) {
        let me = self.clone();
        std::thread::spawn(move || {
            // Someone going through champions doesn't want each one.
            std::thread::sleep(Duration::from_millis(250));
            let slots = me.lock().slots.clone();
            for s in &slots {
                let there = || me.lock().slots.iter().any(|x| (x.champion, &x.lane) == (s.champion, &s.lane));
                let shown = || { let i = me.lock(); i.view.look == Look::Lobby && (i.view.pick.champion, &i.view.pick.position) == (s.champion, &s.lane) && i.view.loading };
                // The one on screen is being asked for already.
                while shown() { std::thread::sleep(Duration::from_millis(100)) }
                if there() && me.saved(s.champion, "ranked", &s.lane).is_none_or(|b| !b.fresh) { let _ = me.refresh(s.champion, "ranked", &s.lane, &there); }
            }
            let mut said = None;
            for _ in 0..3 {
                said = me.fill_now(asked).err();
                if said.is_none() { break }
                std::thread::sleep(RETRY);
            }
            if let Some(e) = said { if me.lock().flow == "Lobby" { me.change(|i| if i.view.look == Look::Lobby { i.view.note = Some((false, format!("Couldn't import runes: {e}"))) }) } } else { me.tick() }
        });
    }

    fn fill_now(&self, asked: bool) -> Result<(), String> {
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let (lcu, settings, slots, st, shown) = { let i = self.lock(); (i.lcu.clone(), i.settings, i.slots.clone(), i.view.statics.clone(), (i.view.pick.champion, i.view.pick.position.clone())) };
        let (Some(lcu), Some(st)) = (lcu, st) else { return Ok(()) };
        // No window opens for a lobby, so the import isn't left to one.
        let settings = if settings.popup { Settings::load() } else { settings };
        // What went into the slots of this lobby. The tray and the window share it.
        let file = self.home.join(SLOTS);
        let mut put: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let key = |s: &Slot| format!("{}-{}", s.champion, s.lane);
        // One that was taken out and comes back starts over.
        if let Some(p) = put.as_object_mut() { p.retain(|k, _| k == "sets" || slots.iter().any(|s| key(s) == *k)) }
        let (mut want, mut sets) = (vec![], vec![]);
        for s in &slots {
            let Some((v, b)) = self.slot_view(s).and_then(|v| { let b = v.shown()?; Some((v, b)) }) else { continue };
            let (last, p) = (put[key(s)].as_array().map(|_| lcu::ids(&put[key(s)])), perks(&b, &st));
            let theirs = last.as_ref().is_some_and(|l| !lcu::same(l, &s.perks)) && !(asked && shown == (s.champion, s.lane.clone()));
            if !theirs { want.push(Fill { champion: s.champion, lane: s.lane.clone(), runes: (settings.runes && p.len() == 9).then_some((b.primary_style, b.sub_style, p)), spells: if settings.spells && last.is_none() { b.spells.clone() } else { vec![] } }) }
            sets.push(item_set(&title(st.champion(s.champion), &v.position), s.champion, 11, &b, &[], &v.slots(), &st, v.quest()));
        }
        if settings.items {
            let what = json!(sets.iter().map(|s| (&s["title"], &s["blocks"])).collect::<Vec<_>>());
            if put["sets"] != what { lcu.set_items(sets)?; put["sets"] = what }
        }
        if !want.is_empty() {
            let now = lcu.fill_slots(&want)?;
            for s in now.iter().filter(|s| want.iter().any(|w| (w.champion, &w.lane) == (s.champion, &s.lane))) { put[key(s)] = json!(s.perks) }
            self.lock().slots = now.into_iter().filter(|s| s.champion > 0).collect();
        }
        let _ = cache::write(&file, &put.to_string());
        Ok(())
    }

    /// A Swiftplay game starts, and which of the two it's for isn't known yet: leave a plan for each.
    fn plan_two(&self) {
        let slots = self.lock().slots.clone();
        let views: Vec<View> = slots.iter().filter_map(|s| self.slot_view(s)).collect();
        let Some(first) = views.first() else { return };
        self.leave_note(first, 0);
        Plan::save_all(&views.iter().map(plan_of).collect::<Vec<_>>(), &self.home);
    }

    /// Which of the two champions it is, and against whom, from the game that's loading.
    fn dealt(&self, lcu: &Lcu) {
        let me = lcu.get("/lol-summoner/v1/current-summoner").unwrap_or_default()["puuid"].as_str().unwrap_or("").to_string();
        for _ in 0..15 {
            let found = lcu.get("/lol-gameflow/v1/session").ok().and_then(|f| players::dealt(&f, &me)).filter(|d| !d.1.is_empty());
            if let Some(((champion, lane), foes)) = found {
                let skin = self.lock().slots.iter().find(|s| s.champion == champion).map_or(0, |s| s.skin);
                let skin = if skin % 1000 == 0 { skin } else { me::arts(lcu, champion).get(&skin).copied().unwrap_or(skin) };
                self.know(|m| m.wear(skin));
                return self.play_one(champion, &lane, &foes)
            }
            std::thread::sleep(Duration::from_secs(2));
            if self.lock().view.phase != Phase::Game { return }
        }
    }

    fn play_one(&self, champion: i64, lane: &str, foes: &[(i64, String)]) {
        let slots = self.lock().slots.clone();
        let Some(slot) = slots.iter().find(|s| s.champion == champion && s.lane == lane).or_else(|| slots.iter().find(|s| s.champion == champion)) else { return };
        let Some(mut v) = self.slot_view(slot) else { return };
        // The lane League gave you, even where it wasn't the one you asked for.
        if !lane.is_empty() { v.position = lane.into() }
        let all: Vec<i64> = foes.iter().map(|f| f.0).collect();
        let lanes = self.known_lanes();
        let at = |l: usize| foes.iter().find(|f| f.1 == draft::LANES[l]).map(|f| f.0).or_else(|| draft::laner(&all, l, &lanes.as_ref()?.0));
        let here = draft::lane(&v.position);
        let enemy = here.and_then(at).unwrap_or(0);
        let partner = here.and_then(draft::partner_lane).and_then(at).filter(|p| *p != enemy).unwrap_or(0);
        let edge = here.and_then(|l| self.table(champion, l)).and_then(|t| t.into_iter().find(|t| t.0 == enemy)).map_or(0.0, |t| Matchup::new(t.1, t.2, None, None).edge());
        pool::add(&self.home, champion, &v.position, cache::now());
        self.leave_note(&v, enemy);
        Plan { enemy, partner, edge, foes: all, ..plan_of(&v) }.save(&self.home);
    }

    /// Another process will be running when the result comes, so what it needs is left in a file.
    fn leave_note(&self, v: &View, enemy: i64) {
        let playing = json!({"champion": v.pick.champion, "lane": v.position, "enemy": enemy, "keystone": v.shown().and_then(|b| b.primary.first().copied()).unwrap_or(0)});
        let _ = cache::write(&self.home.join("playing.json"), &playing.to_string());
    }

    fn session(self: &Arc<Self>, s: &Value) {
        // Swiftplay has one too, for a second.
        if self.lock().view.phase != Phase::Select { return }
        if let Some(p) = Pick::from_session(s) { self.picked(p); self.drafted(draft::enemies(s), draft::board(s)) }
    }

    /// Champ select sends its whole session about once a second; most of it changes nothing here.
    fn picked(self: &Arc<Self>, mut p: Pick) {
        p.skin = self.shown_skin(p.champion, p.skin);
        let (new, now_locked) = {
            let mut i = self.lock();
            let old = std::mem::replace(&mut i.view.pick, p.clone());
            if (old.champion, old.locked, &old.position, old.skin) == (p.champion, p.locked, &p.position, p.skin) { return }
            let new = old.champion != p.champion || old.position != p.position;
            // Nobody may import the last champion's build for this one.
            if new { i.view.build = None }
            (new, p.locked && !old.locked)
        };
        if new { self.fetch(); self.face(true) } else if now_locked && self.lock().view.build.is_some() { self.import_later(Import::Auto) } else { self.change(|_| {}) }
    }

    /// The skin whose art stands for the one you have on. Until League said which that is, the last one stays.
    fn shown_skin(self: &Arc<Self>, champion: i64, skin: i64) -> i64 {
        let mut i = self.lock();
        i.skin = skin;
        if skin % 1000 == 0 { return skin }
        if let Some(&s) = i.arts.get(&skin) { return s }
        let now = Some(i.view.pick.skin).filter(|s| s / 1000 == champion).unwrap_or(champion * 1000);
        i.arts.insert(skin, now);
        let (Some(lcu), me) = (i.lcu.clone(), self.clone()) else { return now };
        std::thread::spawn(move || {
            let all = me::arts(&lcu, champion);
            let art = all.get(&skin).copied().unwrap_or(skin);
            me.change(|i| { i.arts.extend(all); i.arts.insert(skin, art); if i.skin == skin && i.view.pick.champion == champion { i.view.pick.skin = art } });
        });
        now
    }

    /// Learn something about you, and keep it.
    fn know(&self, learn: impl FnOnce(&mut Me)) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
        let old = Me::load(&self.home);
        let mut now = old.clone();
        learn(&mut now);
        if now != old { now.save(&self.home) }
        Arc::make_mut(&mut self.lock().view.you).me = now;
    }

    /// A game starts: note the champion and lane. ARAM deals champions out, so it says nothing about the player.
    fn remember(&self) {
        let (p, lane, mode) = { let i = self.lock(); (i.view.pick.clone(), i.lane(), i.view.mode.clone()) };
        if p.locked && p.champion > 0 && mode == "ranked" { pool::add(&self.home, p.champion, &lane, cache::now()) }
        if p.locked && p.skin > 0 { self.know(|m| m.wear(p.skin)) }
        let (view, enemy) = { let i = self.lock(); (i.view.clone(), i.versus.as_ref().map_or(0, |v| v.enemy)) };
        self.leave_note(&view, enemy);
        plan_of(&view).save(&self.home);
    }

    /// The game is over: keep the result, on this PC only.
    fn result(&self, lcu: &Lcu) {
        let last: Value = std::fs::read_to_string(self.home.join("playing.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // The numbers can come a moment after the screen does.
        for _ in 0..3 {
            if let Some(stats) = lcu.results() {
                let same = stats["localPlayer"]["championId"] == last["champion"];
                let (lane, enemy, keystone) = if same { (last["lane"].as_str().unwrap_or(""), last["enemy"].as_i64().unwrap_or(0), last["keystone"].as_i64().unwrap_or(0)) } else { ("", 0, 0) };
                let patch = self.lock().view.statics.as_ref().map_or(String::new(), |s| s.version.clone());
                if let Some(mut g) = history::finished(&stats, lane, enemy, keystone, &patch, cache::now()) {
                    if same {
                        g.early = last["early"].as_array().map(|l| l.iter().filter_map(Value::as_i64).collect());
                        g.first = history::first(&last["first"]).filter(|f| g.minutes.is_none_or(|m| f.1 < (m + 1) * 60));
                    }
                    history::add(&self.home, g);
                    // Your rank has moved.
                    let rank = lcu.rank();
                    self.know(|m| m.meet(lcu, rank));
                    self.list_ready();
                }
                return
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    /// The player's champions for this champ select, from the last look at them or else from the client.
    fn know_pool(self: &Arc<Self>, lcu: &Lcu) {
        let mut pool = self.saved_pool();
        let mastery = mastery(lcu);
        if pool.is_empty() { pool = pool::likely(&pool::load(&self.home), &mastery, cache::now(), READY) }
        let played = mastery.as_array().into_iter().flatten().filter_map(|m| Some((m["championId"].as_i64()?, pool::games(m["championPoints"].as_i64()?)))).collect();
        let pool = self.yours(pool).into_iter().filter(|p| !p.1.is_empty()).collect();
        let pickable = lcu.pickable();
        { let mut i = self.lock(); (i.pool, i.pickable, i.played) = (pool, pickable, played) }
        self.face(true);
    }

    fn saved_pool(&self) -> Vec<(i64, String)> { cache::load(&self.home, "pool").and_then(|s| serde_json::from_str(&s.text).ok()).unwrap_or_default() }

    /// Each with its lane, where that's known.
    fn laned(&self, pool: Vec<(i64, String)>) -> Vec<(i64, String)> {
        pool.into_iter().map(|(c, lane)| (c, if lane.is_empty() { self.usual_lane(c).or_else(|| self.saved_lane(c)).unwrap_or_default() } else { lane })).collect()
    }

    /// These champions, with the ones the player added and without those taken off.
    fn yours(&self, pool: Vec<(i64, String)>) -> Vec<(i64, String)> { pool::yours(&self.laned(pool), &pool::own(&self.home), READY) }

    /// The player adds the champion being looked up to their own, in this lane, or takes it off.
    pub fn keep(&self, on: bool) {
        let (champion, lane) = { let i = self.lock(); (i.view.pick.champion, i.view.position.clone()) };
        if champion <= 0 || lane.is_empty() { return }
        pool::keep(&self.home, &self.laned(self.saved_pool()), champion, &lane, on, READY);
        self.list_ready();
    }

    /// The other engine added a champion to yours or took one off: this draft offers them from now on.
    pub fn yours_changed(self: &Arc<Self>) {
        self.list_ready();
        let pool = self.saved_pool();
        { let mut i = self.lock(); if i.demo || i.pool.is_empty() || pool.is_empty() { return } i.pool.clear() }
        let pool = self.yours(pool).into_iter().filter(|p| !p.1.is_empty()).collect();
        self.lock().pool = pool;
        self.face(true);
    }

    /// The champions for the Ready screen, each judged as an early pick in its own lane.
    fn list_ready(&self) {
        let lanes = self.known_lanes();
        let added = pool::own(&self.home).iter().filter(|o| o.2).count();
        let list: Vec<(i64, String, Option<Blind>)> = self.yours(self.saved_pool()).into_iter().map(|(c, lane)| {
            let blind = draft::lane(&lane).zip(lanes.as_ref()).and_then(|(l, lanes)| picks::blind(c, l, &self.table(c, l)?, &lanes.0));
            (c, lane, blind)
        }).collect();
        let mut recent = history::load(&self.home);
        let (records, beats, first) = (history::records(&recent), history::beats(&recent), history::usual_first(&recent));
        let main = list.first();
        let form = main.map_or(vec![], |m| history::form(&recent, m.0));
        let hard = main.filter(|_| recent.is_empty()).and_then(|m| { let l = draft::lane(&m.1)?; Some(picks::hardest(m.0, l, &self.table(m.0, l)?, &lanes.as_ref()?.0, 4)) }).unwrap_or_default();
        let me = Me::load(&self.home);
        recent.sort_by_key(|g| std::cmp::Reverse(g.at));
        recent.truncate(6);
        self.change(|i| {
            (i.view.ready, i.view.added, i.view.recent) = (Arc::new(list), added, Arc::new(recent));
            i.view.you = Arc::new(You { me, records, beats, first, form, hard });
            i.view.lanes = i.lanes.as_ref().map(|l| l.0.clone());
        });
    }

    /// Show a champion's build outside champ select, against `foe` where that's known. Nothing goes into League.
    fn show(self: &Arc<Self>, look: Look, champion: i64, lane: &str, foe: Option<i64>, foes: Vec<i64>) {
        self.show_in(if lane.is_empty() && look == Look::Game { "aram" } else { "ranked" }, look, champion, lane, foe, foes)
    }

    fn show_in(self: &Arc<Self>, mode: &str, look: Look, champion: i64, lane: &str, foe: Option<i64>, foes: Vec<i64>) {
        self.change(|i| {
            i.asked += 1;
            (i.chosen, i.chosen_enemy, i.versus, i.partner, i.chances, i.curious) = (None, foe, None, None, vec![], false);
            (i.enemies, i.board) = (foes, Board::default());
            i.never.clear();
            i.view = View { look, mode: mode.into(), pick: Pick { champion, position: lane.into(), ..Default::default() }, ..i.view.afresh() };
        });
        self.fetch();
        self.face(true);
    }

    /// A second one, to look champions up with while this one stays with the draft. It never talks to League.
    pub fn book(&self, tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let opgg = OpGg { agent: self.opgg.agent.clone(), url: self.opgg.url.clone(), limit: self.opgg.limit, shared: self.opgg.shared.clone(), resting: Default::default() };
        Arc::new(Engine::new(self.lock().settings, opgg, self.web.clone(), self.home.clone(), self.matchups, Box::new(tell)))
    }

    /// Look a champion up with it, by itself or against `foe`: for ARAM while `main` is there, and with the `foes` of its draft to choose from.
    pub fn look_up(self: &Arc<Self>, main: &Engine, champion: i64, lane: &str, foe: i64, foes: Vec<i64>) {
        let (settings, tier, lanes, demo, view) = { let i = main.lock(); (i.settings, i.tier, i.lanes.clone(), i.demo, i.view.clone()) };
        {
            let mut i = self.lock();
            (i.settings, i.tier, i.demo, i.lanes) = (settings, tier, demo, lanes.or(i.lanes.take()));
            i.view = View { phase: Phase::Idle, two: vec![], timers: None, ..view.afresh() };
        }
        if view.mode == "aram" { return self.show_in("aram", Look::Browse, champion, "", None, vec![]) }
        if foes.contains(&foe) && foe != champion { return self.show(Look::Browse, champion, lane, Some(foe), foes) }
        self.browse(champion, lane, foe)
    }

    /// Back to one that was looked up before, as it was left.
    pub fn reopen(self: &Arc<Self>, v: View, foe: i64) {
        self.change(|i| {
            i.asked += 1;
            i.chosen = Some(v.position.clone()).filter(|p| !p.is_empty());
            (i.chosen_enemy, i.versus, i.partner, i.chances, i.curious) = (Some(foe).filter(|f| *f > 0), None, None, vec![], false);
            (i.enemies, i.board) = (v.advice.enemies.clone(), Board::default());
            i.never.clear();
            i.view = View { ready: i.view.ready.clone(), added: i.view.added, ..v };
        });
        // It was left before its build came.
        if self.lock().view.build.is_none() { self.fetch() }
        self.face(true);
    }

    /// Look a champion up by itself, or against `foe`, with others from that lane to choose from.
    fn browse(self: &Arc<Self>, champion: i64, lane: &str, foe: i64) {
        if foe <= 0 || foe == champion { return self.show(Look::Browse, champion, lane, None, vec![]) }
        let mut foes = self.common(champion, lane, 5);
        foes.retain(|c| *c != foe);
        foes.insert(0, foe);
        foes.truncate(5);
        self.show(Look::Browse, champion, lane, Some(foe), foes)
    }

    /// Back to the first screen. A champ select that's running stays.
    pub fn leave(self: &Arc<Self>) {
        self.change(|i| if i.view.phase != Phase::Select { i.asked += 1; i.enemies.clear(); (i.versus, i.partner, i.chances) = (None, None, vec![]); i.curious = false; i.view = i.view.afresh() });
    }

    /// Opened during a game: show what was decided in champ select, unless that was another game.
    fn resume(self: &Arc<Self>) {
        let fresh = std::fs::metadata(self.home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(90 * 60));
        let Some(p) = Plan::load(&self.home).filter(|p| fresh && p.champion > 0) else { return };
        let mut foes = p.foes.clone();
        foes.sort_by_key(|&c| c != p.enemy);
        self.show(Look::Game, p.champion, &p.lane, Some(p.enemy).filter(|e| *e > 0), foes);
    }

    /// The champions met most in a lane.
    fn common(&self, but: i64, lane: &str, n: usize) -> Vec<i64> {
        let (Some(lane), Some((lanes, _))) = (draft::lane(lane), self.known_lanes()) else { return vec![] };
        let mut all: Vec<i64> = lanes.0.keys().copied().filter(|&c| c != but && lanes.share(c, lane) > 0.0).collect();
        all.sort_by(|a, b| lanes.share(*b, lane).total_cmp(&lanes.share(*a, lane)).then(a.cmp(b)));
        all.truncate(n);
        all
    }

    /// An engine that never looks at League and keeps its files apart from the real ones.
    pub fn demo(tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let web = statics::web();
        let settings = Settings { rank: Rank::Emerald, ..Settings::load() };
        let e = Arc::new(Engine::new(settings, OpGg::new(web.clone()), web, statics::dir().join("demo"), true, Box::new(tell)));
        e.lock().demo = true;
        e
    }

    /// A usual draft: a random lane and champions that are really played there. Needs OP.GG the first time.
    pub fn draw(&self) -> Result<Draft, String> {
        let statics = self.statics()?;
        statics.load_items(&self.web);
        if self.known_lanes().is_none() { self.ask_lanes(&statics, Instant::now() + self.opgg.limit).map_err(Fail::said)? }
        let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let mut dice = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 20) as usize % n.max(1) };
        let lane = dice(5);
        let mut taken: Vec<i64> = vec![];
        let mut take = |l: usize, taken: &mut Vec<i64>| { let all: Vec<i64> = self.common(0, draft::LANES[l], 20).into_iter().filter(|c| !taken.contains(c)).collect(); if let Some(&c) = all.get(dice(all.len())) { taken.push(c) } };
        for _ in 0..5 { take(lane, &mut taken) }
        let pool = taken.clone();
        for l in [lane].into_iter().chain((0..5).filter(|l| *l != lane)) { take(l, &mut taken) }
        let foes = taken.split_off(pool.len());
        taken.extend(&foes);
        let known = taken.len();
        for l in (0..5).filter(|l| *l != lane) { take(l, &mut taken) }
        Ok(Draft { lane: draft::LANES[lane].into(), foes, mates: taken.split_off(known), pool })
    }

    /// Show one moment of a made-up draft.
    pub fn play(self: &Arc<Self>, d: &Draft, step: Step) {
        let me = d.pool.first().copied().unwrap_or(0);
        let picked = matches!(step, Step::Locked | Step::Game | Step::Aram);
        self.change(|i| {
            i.asked += 1;
            (i.chosen, i.chosen_enemy, i.versus, i.partner, i.chances, i.curious, i.pickable) = (None, None, None, None, vec![], false, None);
            i.never.clear();
            i.enemies = if picked && step != Step::Aram { d.foes.clone() } else { vec![] };
            i.turn += 1;
            i.pool = d.pool.iter().map(|&c| (c, d.lane.clone())).collect();
            i.played = d.pool.iter().copied().zip([142, 61, 24, 8, 0]).collect();
            let spots = d.mates.iter().copied().zip((0..5).filter(|l| draft::LANES[*l] != d.lane)).collect();
            i.board = Board { banning: step == Step::Ban, wanted: d.mates.clone(), spots, bench: if step == Step::Aram { d.pool[1..].to_vec() } else { vec![] }, ..Default::default() };
            let (mode, lane) = if step == Step::Aram { ("aram", "") } else { ("ranked", d.lane.as_str()) };
            i.view = View { phase: if step == Step::Game { Phase::Game } else { Phase::Select }, look: if step == Step::Game { Look::Game } else { Look::No }, mode: mode.into(),
                pick: Pick { champion: if picked { me } else { 0 }, locked: picked, position: lane.into(), ..Default::default() }, ..i.view.afresh() };
        });
        self.fetch();
        self.face(true);
        if picked { return }
        if step == Step::Enemy { self.pick_in_turn(d) }
        // The real app has these from before champ select.
        let (me, d) = (self.clone(), d.clone());
        std::thread::spawn(move || {
            let (Ok(statics), Some(lane)) = (me.statics(), draft::lane(&d.lane)) else { return };
            for &c in &d.pool {
                if me.table(c, lane).is_none() && me.ask_guide(&statics, c, d.foes[0], lane, Instant::now() + me.opgg.limit).is_err() { return }
                if me.saved(c, "ranked", &d.lane).is_none() { let _ = me.refresh(c, "ranked", &d.lane, &|| true); }
                me.face(false);
            }
        });
    }

    /// Both teams of a made-up draft lock in one after another, your opponent near the end.
    fn pick_in_turn(self: &Arc<Self>, d: &Draft) {
        let (me, d, turn) = (self.clone(), d.clone(), self.lock().turn);
        std::thread::spawn(move || for (n, (theirs, at)) in [(false, 1), (true, 2), (true, 1), (false, 0), (false, 3), (true, 3), (true, 0), (false, 2), (true, 4)].into_iter().enumerate() {
            std::thread::sleep(Duration::from_millis(800));
            {
                let mut i = me.lock();
                if i.turn != turn { return }
                let Some(&c) = (if theirs { &d.foes } else { &d.mates }).get(at) else { continue };
                if theirs { i.enemies.push(c) } else { i.board.wanted.retain(|w| *w != c); i.board.allies.push(c) }
                i.board.taken.push(c);
            }
            me.face(n == 8);
        });
    }

    fn table(&self, champion: i64, lane: usize) -> Option<Vec<(i64, i64, i64)>> { matchup::load_counters(&cache::load(&self.home, &counters_key(champion, lane))?.text) }

    /// While nothing is going on, fetch the builds this player is likely to need that are a day old, from
    /// an older patch or not there yet. One at a time, and it stops for champ select, a game or an error.
    fn get_ready(self: &Arc<Self>, pause: Duration) {
        {
            let mut i = self.lock();
            if i.view.phase != Phase::Idle || i.next_ready.is_none_or(|t| Instant::now() < t) { return }
            i.next_ready = None;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let idle = || me.lock().view.phase == Phase::Idle;
            let go = || -> Result<(), String> {
                std::thread::sleep(pause); // The client is busy just after it starts and after a game.
                if !idle() { return Ok(()) }
                me.statics()?; // Decides which patch counts as current.
                let lcu = me.lock().lcu.clone();
                let list = lcu.as_ref().map(mastery).unwrap_or_default();
                if let Some(l) = &lcu { let rank = l.rank(); me.know(|m| { m.meet(l, rank); m.master(&list) }) }
                // Some more, to take the place of those the player took off.
                let pool = pool::likely(&pool::load(&me.home), &list, cache::now(), READY + pool::own(&me.home).len());
                let patch = me.patch();
                cache::save(&me.home, "pool", &patch, &json!(pool).to_string());
                let pool = me.yours(pool);
                for (champion, lane) in &pool {
                    if me.saved(*champion, "ranked", lane).is_some_and(|s| s.old.is_none()) { continue }
                    if !idle() { return Ok(()) }
                    me.refresh(*champion, "ranked", lane, &idle)?;
                    std::thread::sleep(pause / 5);
                }
                if me.matchups { me.study_pool(&pool, &patch, pause / 5, &idle)? }
                me.list_ready();
                if me.matchups { me.get_pictures(&pool, pause / 50, &idle) }
                Ok(())
            };
            // Mostly there's nothing to fetch, so looking again is cheap. After an error, leave OP.GG alone for longer.
            let wait = if go().is_ok() { 600 } else { 1800 };
            me.lock().next_ready = Some(Instant::now() + Duration::from_secs(wait));
        });
    }

    /// You stay on a champion: get the pictures its own screen has, so that they're there as you lock in. From then on the window gets them.
    fn look_ahead(self: &Arc<Self>, asked: u64) {
        // The test client's champions have no pictures.
        if self.home != statics::dir() { return }
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(STAY);
            let wanted = || { let i = me.lock(); (i.asked == asked && i.view.phase == Phase::Select && i.view.mode == "ranked" && !i.view.pick.locked).then(|| i.view.clone()) };
            let Some((v, st, b)) = wanted().and_then(|v| Some((v.clone(), v.statics.clone()?, v.build.clone()?))) else { return };
            let left = Mutex::new(drawn_with(&st, v.pick.champion, v.pick.skin, &b).into_iter().filter(|p| !statics::has_icon(p)).collect::<Vec<_>>());
            let next = || left.lock().unwrap_or_else(|p| p.into_inner()).pop();
            // Half of what the window may take: the matchup is being asked for too.
            std::thread::scope(|t| for _ in 0..statics::AT_ONCE / 2 { t.spawn(|| while wanted().is_some() && let Some(p) = next() { if statics::get_icon(&me.web, &p).is_err() { return } }); });
        });
    }

    /// The pictures those builds are drawn with, so that a pick has them at once, also on a slow line: about 0.3 MB for a
    /// champion the first time. And the art of whom the first few meet most. After a patch, the icons again.
    fn get_pictures(&self, pool: &[(i64, String)], pause: Duration, idle: &dyn Fn() -> bool) {
        let Ok(st) = self.statics() else { return };
        // The test client's champions have no pictures.
        if self.home != statics::dir() { return }
        statics::renew_icons(&self.web, &st.version, idle);
        let skins = self.lock().view.you.me.skins.clone();
        let get = |all: &mut dyn Iterator<Item = String>| {
            for path in all.filter(|p| !statics::has_icon(p)) {
                if !idle() || statics::get_icon(&self.web, &path).is_err() { return false }
                std::thread::sleep(pause);
            }
            true
        };
        for (n,(champion, lane)) in pool.iter().enumerate() {
            let b = self.saved(*champion, "ranked", lane).map(|s| s.build).unwrap_or_default();
            let foes = self.common(*champion, lane, if n < 3 { 4 } else { 0 });
            let all = drawn_with(&st, *champion, skins.get(champion).copied().unwrap_or(0), &b);
            if !get(&mut all.into_iter().chain(foes.into_iter().flat_map(|f| [st.art(f * 1000), st.champion_icon(f)]).flatten())) { return }
        }
        // Then what every page and every draft has: the board shows all runes of a tree, and everyone's champion has a face.
        // And every item, as those are most of what a champion you never picked is drawn with. Once, 7 MB.
        let mut faces: Vec<_> = st.champions.keys().copied().collect();
        faces.sort_unstable();
        get(&mut st.runes.keys().filter_map(|&r| st.rune_icon(r)).chain(faces.into_iter().filter_map(|c| st.champion_icon(c))).chain(st.shop().into_iter().map(|i| st.item_icon(i))).chain(st.spells.keys().filter_map(|&s| st.spell_icon(s))));
    }

    /// Matchups for the player's champions: a day old at most, and enough enemies of the first few to
    /// tell what's special about one. The same rules as for builds, which come first.
    fn study_pool(&self, pool: &[(i64, String)], patch: &str, pause: Duration, idle: &dyn Fn() -> bool) -> Result<(), String> {
        let statics = self.statics()?;
        if self.known_lanes().is_none_or(|l| !l.1) {
            if !idle() { return Ok(()) }
            self.ask_lanes(&statics, Instant::now() + self.opgg.limit).map_err(Fail::said)?;
        }
        for (n, (champion, lane)) in pool.iter().enumerate() {
            let lane = if lane.is_empty() { self.saved_lane(*champion).unwrap_or_default() } else { lane.clone() };
            let Some(lane) = draft::lane(&lane) else { continue };
            let common = self.common(*champion, draft::LANES[lane], usize::MAX).into_iter().filter(|&c| !statics.champion(c).is_empty());
            for (m, enemy) in common.take(if n < 3 { 4 } else { 1 }).enumerate() {
                let have = cache::load(&self.home, &guide_key(*champion, enemy, lane)).is_some_and(|s| s.patch == patch);
                let table = m > 0 || cache::load(&self.home, &counters_key(*champion, lane)).is_some_and(|s| s.patch == patch && s.age < FRESH_LANES);
                if have && table { continue }
                if !idle() { return Ok(()) }
                match self.ask_guide(&statics, *champion, enemy, lane, Instant::now() + self.opgg.limit) { Err(Fail::Later(e, _)) => return Err(e), Err(Fail::Never(_)) => break, Ok(()) => {} }
                std::thread::sleep(pause);
            }
        }
        Ok(())
    }

    /// The lane for a champion when League didn't assign one: where this player plays it, else (`None`) where most do.
    fn usual_lane(&self, champion: i64) -> Option<String> { pool::usual_lane(&pool::load(&self.home), champion, cache::now()) }

    /// Where most people play it, if that was asked before.
    fn saved_lane(&self, champion: i64) -> Option<String> { cache::load(&self.home, &format!("lane-{champion}")).map(|s| s.text) }

    /// Use another lane's build.
    pub fn set_position(self: &Arc<Self>, position: &str) {
        self.lock().chosen = Some(position.into());
        self.fetch();
        self.face(true);
    }

    pub fn set_settings(self: &Arc<Self>, s: Settings) {
        let (before, demo) = { let mut i = self.lock(); (std::mem::replace(&mut i.settings, s), i.demo) };
        if !demo { s.save() }
        if before.rank != s.rank && self.lock().view.open() { self.fetch(); self.face(true) }
    }

    /// Use this rune page with the items that go with it, or with `None` the build's own, and import it if you're locked in.
    pub fn set_page(self: &Arc<Self>, page: Option<Page>) {
        self.choose(page.as_ref().map(|p| Chosen::Page(p.primary.first().copied().unwrap_or(0), p.sub_style)));
        let items = |v: &View| v.shown().map(|b| (b.core, b.boots, b.late));
        let mut what = Import::Runes;
        self.change(|i| {
            let had = items(&i.view);
            (i.view.page, i.view.style) = (page, None);
            // What you put in the place of an item belonged to the other build.
            if items(&i.view) != had { (i.view.swaps, what) = (vec![], Import::Style) }
        });
        self.advise();
        self.put(what);
    }

    /// Bring a change you made here into League, if there's a pick of yours to change.
    fn put(self: &Arc<Self>, what: Import) {
        let (locked, lobby) = { let i = self.lock(); (i.view.pick.locked, i.view.look == Look::Lobby) };
        if locked { self.import_later(what) } else if lobby { self.fill_two(true) }
    }

    /// Put the rune page back as it's shown, over what the player changed on it.
    pub fn import_again(self: &Arc<Self>) { if self.lock().view.pick.locked { self.import_later(Import::Runes) } }

    /// Play it this way, or with `None` the popular way, and import it if you're locked in.
    pub fn set_style(self: &Arc<Self>, style: Option<Style>) {
        self.choose(style.as_ref().map(|s| Chosen::Style(s.name.into())));
        self.change(|i| (i.view.page, i.view.style, i.view.swaps) = (None, style, vec![]));
        self.advise();
        self.put(Import::Style);
    }

    /// Buy another item in the place of one, also in the item set if you're locked in.
    pub fn set_item(self: &Arc<Self>, from: i64, to: i64) {
        self.change(|i| i.view.swaps.push((from, to)));
        self.put(Import::Items);
    }

    /// Remember the choice for the next game with this champion.
    fn choose(&self, what: Option<Chosen>) {
        let (champion, lane, mode) = { let i = self.lock(); (i.view.pick.champion, i.view.position.clone(), i.view.mode.clone()) };
        if champion > 0 && mode == "ranked" { styles::choose(&self.home, champion, &lane, what) }
    }

    /// Delete results and past picks.
    pub fn forget(self: &Arc<Self>) -> bool {
        let _ = std::fs::remove_file(self.home.join("playing.json"));
        let ok = history::forget(&self.home).is_ok();
        self.list_ready();
        self.advise();
        ok
    }

    /// The rank group to ask OP.GG for.
    fn tier(&self, mode: &str) -> &'static str {
        let i = self.lock();
        match i.settings.rank { _ if mode != "ranked" => TIER, Rank::Emerald => TIER, Rank::All => "all", Rank::Mine => i.tier.unwrap_or("all") }
    }

    fn patch(&self) -> String { self.lock().view.statics.as_ref().map_or(String::new(), |s| s.version.clone()) }

    /// Show the saved build at once, then ask OP.GG if it is missing or old.
    fn fetch(self: &Arc<Self>) {
        let (asked, champion, mode, lane, ask) = {
            let mut i = self.lock();
            i.asked += 1;
            i.old = None;
            let ask = i.view.pick.champion > 0 && !i.view.mode.is_empty() && i.view.open();
            let lane = i.lane();
            i.view = View { build: None, page: None, style: None, swaps: vec![], note: None, loading: ask, position: lane.clone(), ..i.view.clone() };
            (i.asked, i.view.pick.champion, i.view.mode.clone(), lane, ask)
        };
        let saved = if ask { self.saved(champion, &mode, &lane) } else { None };
        if saved.is_some() { self.look_ahead(asked) }
        let mut import = false;
        self.change(|i| if i.asked == asked && let Some(s) = saved {
            i.view.loading = !s.fresh;
            i.view.position = s.lane;
            i.view.build = Some(Arc::new(s.build));
            i.old = s.old;
            import = i.view.pick.locked;
        });
        if import { self.import_later(Import::Auto) }
        self.work();
    }

    /// One worker asks for one build at a time, always the newest one wanted, and one looks into the matchup once the build is there.
    /// They're apart so that a new pick's build never waits for a slow matchup. Each ends when there is nothing left to ask.
    fn work(self: &Arc<Self>) {
        let (build, study) = {
            let mut i = self.lock();
            // The build comes first; it's what gets imported.
            let (build, study) = (i.view.loading && !i.working, !i.view.loading && !i.studying && std::mem::take(&mut i.curious));
            i.working |= build;
            i.studying |= study;
            (build, study)
        };
        if study { let me = self.clone(); std::thread::spawn(move || { me.study(); me.lock().studying = false; me.work() }); }
        if !build { return }
        let me = self.clone();
        std::thread::spawn(move || loop {
            let (asked, hovering) = { let i = me.lock(); (i.asked, i.view.loading && !i.view.pick.locked && i.last_ask.is_some_and(|t| t.elapsed() < SOON)) };
            // Hovering over champions shouldn't ask for each one. The first is asked for at once, and so is your pick.
            if hovering { std::thread::sleep(Duration::from_millis(250)) }
            let (champion, mode, lane) = {
                let mut i = me.lock();
                if i.asked != asked { continue }
                if !i.view.loading { i.working = false; drop(i); return me.work() }
                i.last_ask = Some(Instant::now());
                (i.view.pick.champion, i.view.mode.clone(), i.lane())
            };
            let got = me.refresh(champion, &mode, &lane, &|| me.lock().asked == asked);
            let mut import = false;
            me.change(|i| {
                if i.asked != asked { return }
                i.view.loading = false;
                match got {
                    Ok((lane, b)) => {
                        // The saved build is up to date after all, so the import's note needn't say it's old.
                        if let (Some(old), Some((true, n))) = (i.old.take(), &mut i.view.note) { *n = n.replace(&format!(". {old}"), "") }
                        if i.view.build.as_deref() == Some(&b) && i.view.position == lane { return }
                        (i.view.position, i.view.build, i.view.note) = (lane, Some(Arc::new(b)), None);
                        import = i.view.pick.locked;
                    }
                    Err(e) if i.view.build.is_none() => i.view.note = Some((false, e)),
                    Err(e) => if let (Some(old), None) = (&i.old, &i.view.note) { i.view.note = Some((false, format!("{e}. {old}"))) },
                }
            });
            if import { me.import_later(Import::Auto) }
            me.look_ahead(asked);
            me.face(true); // The main lane may only be known now.
        });
    }

    #[cfg(test)]
    fn versus(&self) -> Option<Arc<Versus>> { self.lock().versus.clone() }

    /// The player says who they're up against.
    pub fn set_enemy(self: &Arc<Self>, champion: i64) {
        // Another enemy has its own pages; what you chose is found again among them.
        { let mut i = self.lock(); i.chosen_enemy = Some(champion); if !i.view.pick.locked { i.view.page = None } }
        self.face(true);
    }

    fn drafted(self: &Arc<Self>, enemies: Vec<i64>, board: Board) {
        { let mut i = self.lock(); if i.enemies == enemies && i.board == board { return } (i.enemies, i.board) = (enemies, board) }
        self.face(true);
    }

    /// Work out the lane opponent from what's saved, and with `ask` have the worker get the rest.
    fn face(self: &Arc<Self>, ask: bool) {
        if !self.matchups { return }
        let (champion, lane, enemies, chosen, lanes, on, patch) = {
            let i = self.lock();
            (i.view.pick.champion, draft::lane(&i.view.position), i.enemies.clone(), i.chosen_enemy, i.lanes.clone(),
                i.view.mode == "ranked" && i.view.open(), i.view.statics.as_ref().map(|s| s.version.clone()))
        };
        let (Some(lane), true) = (lane, on) else {
            let missing = self.unknown_on_bench().is_some();
            { let mut i = self.lock(); (i.versus, i.partner, i.chances) = (None, None, vec![]); i.curious |= ask && missing }
            self.advise();
            return if ask && missing { self.work() }
        };
        let lanes = lanes.or_else(|| self.known_lanes());
        // Before the enemy shows, lanes only help to rank the pool.
        let look = self.lock().view.look;
        let alone = champion > 0 && look.alone(chosen);
        let mut missing = lanes.as_ref().is_none_or(|l| !l.1) && (!enemies.is_empty() || alone || !self.lock().pool.is_empty());
        // Rune pages and items to choose from come with a guide, also while there's nobody to play against.
        missing |= alone && self.guide(champion, lane).is_none();
        // Whom it beats is most of what a champion's own screen says, so that has to be of this patch.
        missing |= alone && look == Look::Browse && self.common(champion, draft::LANES[lane], 1).first().is_some_and(|&e| !self.has_guide(champion, e, lane, patch.as_deref()));
        // Named only when it's clear or the player says so: until then nothing in the build may lean on a guess.
        let enemy = chosen.filter(|c| enemies.contains(c)).or_else(|| draft::laner(&enemies, lane, &lanes.as_ref()?.0));
        let mut chances: Vec<(i64, f64)> = match &lanes { Some((l, _)) if enemy.is_none() => enemies.iter().copied().zip(draft::chances(&enemies, lane, l)).collect(), _ => vec![] };
        chances.sort_by(|a, b| b.1.total_cmp(&a.1));
        if chances.first().is_none_or(|c| c.1 < draft::MAYBE) { chances.clear() }
        // The likeliest one's guide is fetched ahead, and with it how this champion does into all of them.
        if let (Some(c), true) = (chances.first(), champion > 0) { missing |= !self.has_guide(champion, c.0, lane, patch.as_deref()) }
        // The whole role is ranked against both teams: the laner's table, likely laners' while unclear, then pairs.
        missing |= self.want(lane, patch.as_deref(), enemy, &chances).is_some();
        // While looking a champion up, the enemies are only those to choose from.
        let partner = draft::partner_lane(lane).filter(|_| self.lock().view.look != Look::Browse).and_then(|l| draft::laner(&enemies, l, &lanes.as_ref()?.0)).filter(|p| Some(*p) != enemy);
        let versus = lanes.zip(enemy).map(|((lanes, _), enemy)| {
            let read = |key: &str| cache::load(&self.home, key).map(|s| s.text);
            let (counters, tip) = if champion > 0 {
                missing |= !self.has_guide(champion, enemy, lane, patch.as_deref());
                (read(&counters_key(champion, lane)), read(&guide_key(champion, enemy, lane)))
            } else { (None, None) };
            let matchup = counters.and_then(|t| matchup::load_counters(&t)).and_then(|c| c.into_iter().find(|c| c.0 == enemy))
                .map(|(_, games, wins)| Matchup::new(games, wins, lanes.win_rate(champion, lane), lanes.win_rate(enemy, lane)));
            Arc::new(Versus { enemy, matchup, tip: tip.and_then(|t| Extra::load(&t)).map(|e| e.tip).filter(|t| !t.is_empty()) })
        });
        {
            let mut i = self.lock();
            // Someone picked in the meantime; their own call has the answer.
            if i.enemies != enemies || i.view.pick.champion != champion || i.chosen_enemy != chosen { return }
            i.curious |= ask && missing;
            (i.versus, i.partner, i.chances) = (versus, partner, chances);
        }
        self.advise();
        if ask && self.unstudied().is_some() { self.lock().curious = true }
        if ask { self.work() }
    }

    /// Autofilled: a champion offered for this lane that nothing is known about, as it's none of yours. Nobody waits for it once you've picked.
    fn unstudied(&self) -> Option<i64> {
        let (a, lane) = { let i = self.lock(); if i.view.phase != Phase::Select || i.view.pick.locked { return None } (i.view.advice.clone(), draft::lane(&i.view.position)?) };
        a.choices.iter().filter(|_| a.filled).map(|c| c.0.champion).find(|&c| self.table(c, lane).is_none())
    }

    /// Everything about this lane is saved, from this patch and not too old.
    fn has_guide(&self, champion: i64, enemy: i64, lane: usize, patch: Option<&str>) -> bool {
        [counters_key(champion, lane), guide_key(champion, enemy, lane)].iter().all(|k| cache::load(&self.home, k).is_some_and(|s| s.age < FRESH_LANES && Some(s.patch.as_str()) == patch))
    }

    /// What this draft still needs for the whole role's odds, the first one: the enemy laner's table, while
    /// it's unclear each likely laner's (three at most), then each locked teammate's pairs. None when all is fresh.
    /// Only in champ select, ranked, and while the player hasn't locked in.
    fn want(&self, lane: usize, patch: Option<&str>, laner: Option<i64>, chances: &[(i64, f64)]) -> Option<Want> {
        let fresh = |key: &str| cache::load(&self.home, key).is_some_and(|s| s.age < FRESH_LANES && Some(s.patch.as_str()) == patch);
        let (likely, roles, never) = {
            let i = self.lock();
            if i.view.phase != Phase::Select || i.view.pick.locked || i.view.mode != "ranked" { return None }
            let likely: Vec<i64> = match laner { Some(e) => vec![e], None => chances.iter().filter(|c| c.1 >= draft::MAYBE).take(3).map(|c| c.0).collect() };
            (likely, i.board.roles.clone(), i.never.clone())
        };
        for e in likely {
            let w = Want::Table(e, lane);
            if fresh(&w.key()) || never.contains(&w.key()) { continue }
            if self.common(e, draft::LANES[lane], 1).first().is_none() { continue }
            return Some(w)
        }
        for &(ally, al) in &roles {
            let w = Want::Pairs(ally, al, lane);
            if fresh(&w.key()) || never.contains(&w.key()) { continue }
            return Some(w)
        }
        None
    }

    /// ARAM: the champions to choose from, yours first. Empty when there's nothing to swap with.
    fn bench(&self) -> Vec<i64> {
        let i = self.lock();
        if i.view.mode != "aram" || i.view.phase != Phase::Select || i.view.pick.champion <= 0 || i.board.bench.is_empty() { return vec![] }
        let me = i.view.pick.champion;
        [me].into_iter().chain(i.board.bench.iter().copied().filter(|c| *c != me)).collect()
    }

    fn unknown_on_bench(&self) -> Option<i64> { self.bench().into_iter().find(|&c| self.saved(c, "aram", "").is_none_or(|s| !s.fresh || s.build.overall.is_none())) }

    fn known_lanes(&self) -> Option<(Arc<Lanes>, bool)> {
        if let Some(l) = self.lock().lanes.clone().filter(|l| l.1) { return Some(l) }
        let s = cache::load(&self.home, "lanes")?;
        let l = (Arc::new(Lanes::load(&s.text)?), s.age < FRESH_LANES && s.patch == self.patch());
        self.lock().lanes = Some(l.clone());
        Some(l)
    }

    /// Put together what's saved about this draft. Asks nothing, so it's quick enough for every change.
    fn advise(self: &Arc<Self>) {
        if !self.matchups { return }
        let (view, versus, partner, chances, enemies, board, pool, pickable, lanes, played) = { let i = self.lock();
            (i.view.clone(), i.versus.clone(), i.partner, i.chances.clone(), i.enemies.clone(), i.board.clone(), i.pool.clone(), i.pickable.clone(), i.lanes.clone(), i.played.clone()) };
        let me = view.pick.champion;
        let mut a = Advice { versus: versus.as_deref().cloned(), partner, ..Default::default() };
        if let (Some(lane), "ranked", true) = (draft::lane(&view.position), view.mode.as_str(), view.open()) {
            let games = history::load(&self.home);
            let enemy = versus.as_ref().map(|v| v.enemy);
            // While browsing, the enemies are only those to choose from, not a team.
            let facing: Vec<i64> = if view.look == Look::Browse { enemy.into_iter().collect() } else { enemies.clone() };
            (a.team, a.banning) = (counter::team(&facing), board.banning);
            a.mates = board.allies.clone();
            for c in &board.wanted { if !a.mates.contains(c) { a.mates.push(*c) } }
            let gone = |c: &i64| board.banned.contains(c) || board.taken.contains(c);
            let can = |c: &i64| !gone(c) && pickable.as_ref().is_none_or(|p| p.contains(c));
            // Yours are for other lanes when you're autofilled. Then it's what you know that fits here, and what's strong.
            a.filled = view.phase == Phase::Select && !pool.is_empty() && lanes.is_some() && !pool.iter().any(|(c, l)| draft::lane(l) == Some(lane) && can(c));
            let pool: Vec<i64> = match &lanes {
                Some((l, _)) if a.filled => picks::fill(lane, &played, l, &|c| can(&c) && !board.wanted.contains(&c), 5),
                _ => pool.iter().filter(|(c, l)| draft::lane(l) == Some(lane) && can(c)).map(|p| p.0).collect(),
            };
            let tables: Tables = pool.iter().chain(&[me]).filter_map(|&c| Some((c, self.table(c, lane)?))).collect();
            if let Some((lanes, _)) = &lanes {
                // The whole role, best first: every champion of the lane that can be picked, plus your own, minus
                // what teammates want. Only in champ select, and not while banning.
                let mut odds = Vec::new();
                if view.phase == Phase::Select && !board.banning {
                    let total: i64 = lanes.0.values().map(|l| l[lane].0).sum();
                    let mut candidates: Vec<i64> = lanes.0.keys().copied().filter(|&c| total > 0 && lanes.0[&c][lane].0 * 200 >= total && can(&c)).collect();
                    for &c in pool.iter().chain(&[me]) { if !candidates.contains(&c) { candidates.push(c) } }
                    candidates.retain(|&c| !board.wanted.contains(&c) || pool.contains(&c) || c == me);
                    // The laner's and likely laners' own tables, turned round for every candidate, and each teammate's pairs.
                    let mut all = tables.clone();
                    for &e in enemy.iter().chain(chances.iter().map(|c| &c.0)) { if let Some(t) = self.table(e, lane) { all.entry(e).or_insert(t); } }
                    let mut pairs: HashMap<i64, Vec<(i64, i64, i64)>> = HashMap::new();
                    for &(ally, al) in &board.roles {
                        if let Some(rows) = cache::load(&self.home, &pairs_key(ally, al, lane)).and_then(|s| matchup::load_counters(&s.text)) { pairs.insert(ally, rows); }
                    }
                    let seen: Vec<(i64, f64)> = match enemy { Some(e) => vec![(e, 1.0)], None => chances.clone() };
                    odds = picks::odds(&candidates, &picks::Facing { lane, lanes, tables: &all, laner: enemy, chances: &seen, foes: &facing, mates: &board.roles, pairs: &pairs });
                }
                let mut list = match enemy { Some(e) => picks::against(&pool, e, lane, &tables, lanes), None => picks::early(&pool, lane, &tables, lanes) };
                // One of yours without a table of its own is in the enemy laner's.
                for c in list.iter_mut().filter(|c| enemy.is_some() && c.matchup.is_none()) { c.matchup = odds.iter().find(|o| o.champion == c.champion).and_then(|o| o.matchup) }
                if enemy.is_none() && chances.is_empty() && me > 0 && !view.pick.locked { a.late = picks::early(&[me], lane, &tables, lanes).first().and_then(|c| picks::late_pick(c, &list)) }
                // Once the laner is known or likely, the order fits the numbers shown; before that, blind-pick safety.
                let chance_of = |c: i64| odds.iter().find(|o| o.champion == c).map(|o| o.chance);
                let score = |c: &Choice| match enemy {
                    Some(e) => c.matchup.filter(|m| m.verdict.is_some()).and_then(|m| chance_of(c.champion).or(Some(matchup::adjusted(m.games, m.wins, lanes.win_rate(c.champion, lane), lanes.win_rate(e, lane))))),
                    None if !chances.is_empty() => chance_of(c.champion).or_else(|| picks::weighed(c.champion, &chances, lane, &tables, lanes)),
                    None => c.blind.as_ref().map(|b| 1.0 - b.chance / 2.0),
                };
                if enemy.is_some() || !chances.is_empty() { list.sort_by(|a, b| score(b).unwrap_or(0.0).total_cmp(&score(a).unwrap_or(0.0))) }
                picks::known_first(&mut list, &played, &score);
                // The one you're on is in the laner's table too, before its own guide is there.
                if let Some(v) = a.versus.as_mut().filter(|v| v.matchup.is_none()) { v.matchup = odds.iter().find(|o| o.champion == me).and_then(|o| o.matchup) }
                a.odds = odds;
                // Said only once most of the team has picked; before that a tank may still come.
                if let Some(st) = view.statics.as_ref().filter(|s| board.allies.len() >= 3 && !board.allies.iter().any(|c| s.tanks.contains(c))) { a.tough = list.iter().map(|c| c.champion).filter(|c| st.tanks.contains(c)).collect() }
                a.played = list.iter().filter_map(|c| Some((c.champion, played.get(&c.champion).copied().or(a.filled.then_some(0))?))).collect();
                a.choices = list.into_iter().map(|c| { let r = history::record(&games, c.champion, enemy.unwrap_or(0)); (c, r) }).collect();
                if board.banning {
                    // What's strong is offered to you when you're autofilled, so it isn't to be banned as well.
                    let skip = [&board.banned[..], &board.taken, &board.wanted, if a.filled { &pool } else { &[] }].concat();
                    a.bans = picks::bans(me, if a.filled { &[] } else { &pool }, lane, &tables, lanes, &history::beaten_by(&games, draft::LANES[lane]), &history::killers(&games, draft::LANES[lane]), &skip);
                    if a.filled { a.bans = picks::fill_bans(a.bans, lane, lanes, &[&skip[..], &[me]].concat()) }
                }
            }
            if view.look.alone(enemy) && let Some(e) = self.guide(me, lane) { (a.shoes, a.pages, a.slots) = (styles::shoes(&e.buys), e.pages, e.slots) }
            if let (Some(enemy), true) = (enemy, me > 0) {
                a.record = history::record(&games, me, enemy);
                let guide = guide_key(me, enemy, lane);
                if let Some(e) = cache::load(&self.home, &guide).and_then(|s| Extra::load(&s.text)) {
                    let patch = self.patch();
                    let others: Vec<_> = cache::keys(&self.home, &format!("guide-{me}-{}-", draft::LANES[lane])).into_iter().filter(|k| *k != guide)
                        .filter_map(|k| cache::load(&self.home, &k)).filter(|s| s.patch == patch).filter_map(|s| Extra::load(&s.text)).map(|e| e.buys).collect();
                    let have: Vec<i64> = view.shown().iter().flat_map(|b| b.core.iter().chain(&b.boots).chain(&b.starter)).copied().collect();
                    let tags = view.statics.as_ref().and_then(|s| s.item_tags.get());
                    let reason = |item: i64| counter::reason(item, tags.and_then(|t| t.get(&item)).map_or(&[][..], |t| t), counter::damage(enemy), &a.team);
                    (a.good, a.compared) = counter::good_into(&e.buys, &others, &have, &reason);
                    // Not one that hardly anyone buys with these runes.
                    let times = view.times(view.chosen());
                    a.good.retain(|g| times.allows(g.item));
                    a.shoes = styles::shoes(&e.buys);
                    (a.pages, a.slots) = (e.pages, e.slots);
                }
            }
            if view.phase == Phase::Select && !view.pick.locked {
                a.builds = a.choices.iter().take(6).filter_map(|(c, _)| Some((c.champion, view.advice.builds.get(&c.champion).cloned().or_else(|| Some(Arc::new(self.saved(c.champion, "ranked", draft::LANES[lane])?.build)))?))).collect();
            }
            a.tables = tables;
            // Both teams stand from top to support, like in the game. While browsing, the enemies are all from one lane.
            a.enemies = match &lanes { Some((l, _)) if view.look != Look::Browse => draft::seated(&enemies, enemy.map(|e| (e, lane)), l), _ => enemies };
            a.chances = chances;
            let spot = |c: &i64| board.spots.iter().find(|s| s.0 == *c).map(|s| draft::place(s.1));
            a.mates.sort_by_key(|c| spot(c).unwrap_or(5));
            a.beside = draft::beside(&a.mates, &board.spots, draft::place(lane));
            a.sure = board.allies;
            // Any guide of this patch tells the styles apart; the enemy's own comes first.
            let start = format!("guide-{me}-{}-", draft::LANES[lane]);
            let mut keys = cache::keys(&self.home, &start);
            keys.sort_by_key(|k| Some(k.as_str()) != enemy.map(|e| guide_key(me, e, lane)).as_deref());
            a.styles = keys.iter().filter_map(|k| Extra::load(&cache::load(&self.home, k)?.text))
                .map(|e| styles::of(me, draft::LANES[lane], &e.slots, &e.firsts, &e.buys, &e.pages)).find(|s| !s.is_empty()).unwrap_or_default();
        }
        a.bench = self.bench().into_iter().filter_map(|c| { let (games, won) = self.saved(c, "aram", "")?.build.overall?; Some((c, games, won)) }).collect();
        a.bench.sort_by(|a, b| b.2.total_cmp(&a.2));
        let again = styles::chosen(&self.home, me, &view.position).filter(|_| view.mode == "ranked");
        let (told, items, recalled) = {
            let mut i = self.lock();
            if i.view.pick.champion != me || i.view.position != view.position { return } // Their own call has the answer.
            // Start with what you chose last time, unless something is in League already.
            let mut recalled = false;
            if i.view.style.is_none() && i.view.page.is_none() && !(i.view.pick.locked && i.view.note.is_some()) {
                match &again {
                    Some(Chosen::Style(name)) => i.view.style = a.styles.iter().find(|s| s.name == name).cloned(),
                    // Chosen before its builds had names.
                    Some(Chosen::Page(key, sub)) if !a.styles.is_empty() => i.view.style = styles::with(&a.styles, *key, *sub),
                    Some(Chosen::Page(key, sub)) => i.view.page = a.pages.iter().find(|p| p.primary.first() == Some(key) && p.sub_style == *sub).cloned(),
                    None => {}
                }
                recalled = i.view.style.is_some() || i.view.page.is_some();
            }
            // Items for this enemy came after the import: add them. Runes never change by themselves.
            let items = i.view.advice.good != a.good && i.view.pick.locked && i.view.note.is_some();
            if *i.view.advice == a { (recalled, false, recalled) } else { i.view.advice = Arc::new(a); (true, items, recalled) }
        };
        // Items for this enemy are worked out beside the build that is there now.
        if recalled { self.advise() }
        if told { self.change(|_| {}) }
        if items { self.import_later(Import::Items) }
    }

    fn ask_lanes(&self, statics: &Statics, until: Instant) -> Result<(), Fail> {
        let l = Lanes::read(&self.opgg.lanes(until)?, |n| statics.champion_id(n)).ok_or_else(|| Fail::Never("OP.GG sent no lanes".into()))?;
        cache::save(&self.home, "lanes", &statics.version, &l.save());
        let l = Arc::new(l);
        let mut i = self.lock();
        (i.view.lanes, i.lanes) = (Some(l.clone()), Some((l, true)));
        Ok(())
    }

    fn ask_guide(&self, statics: &Statics, champion: i64, enemy: i64, lane: usize, until: Instant) -> Result<(), Fail> {
        let (me, them) = (statics.champion(champion), statics.champion(enemy));
        if me.is_empty() || them.is_empty() { return Err(Fail::Never("Unknown champion".into())) }
        let (g, text) = self.opgg.guide(me, them, draft::LANES[lane], until)?;
        cache::save(&self.home, &counters_key(champion, lane), &statics.version, &matchup::save_counters(&g.counters));
        let e = Extra { tip: g.tip, buys: counter::buys(&text).unwrap_or_default(), pages: counter::pages(&text), slots: styles::slots(&text), firsts: styles::firsts(&text) };
        cache::save(&self.home, &guide_key(champion, enemy, lane), &statics.version, &e.save());
        Ok(())
    }

    /// Ask OP.GG for whatever `face` was missing. A failure stays quiet: the build matters more, and it's asked for `again`.
    fn study(self: &Arc<Self>) {
        // Its build comes along, so a swap shows it at once.
        if let Some(c) = self.unknown_on_bench() {
            if self.refresh(c, "aram", "", &|| self.bench().contains(&c)).is_ok() { self.face(true) }
            return
        }
        let Ok(statics) = self.statics() else { return };
        let until = || Instant::now() + self.opgg.limit;
        if self.lock().lanes.as_ref().is_none_or(|l| !l.1) {
            if let Err(e) = self.ask_lanes(&statics, until()) { return self.again(e) }
            // Now it's known who the opponent is; ask about them next, unless a build is waiting.
            return self.face(true);
        }
        let (champion, enemy, lane, alone) = {
            let i = self.lock();
            let enemy = i.versus.as_ref().map(|v| v.enemy).or_else(|| i.chances.first().map(|c| c.0));
            let Some(lane) = draft::lane(&i.view.position) else { return };
            (i.view.pick.champion, enemy, lane, i.view.look.alone(i.chosen_enemy))
        };
        let usual = |c: i64| self.common(c, draft::LANES[lane], 1).first().copied();
        if champion > 0 && let Some(enemy) = enemy.or_else(|| if alone { usual(champion) } else { None }) {
            // Champions studied one by one bring us back here with this one answered.
            if !self.has_guide(champion, enemy, lane, Some(&statics.version)) {
                if let Err(e) = self.ask_guide(&statics, champion, enemy, lane, until()) { return self.again(e) }
                self.face(false);
            }
        }
        // One at a time, and a pick made meanwhile goes first.
        if let Some(c) = self.unstudied() && let Some(enemy) = enemy.or_else(|| usual(c)) && self.ask_guide(&statics, c, enemy, lane, until()).is_ok() {
            // With its build, as your own champions have before you pick.
            let at = draft::LANES[lane];
            if self.saved(c, "ranked", at).is_none_or(|b| !b.fresh) { let _ = self.refresh(c, "ranked", at, &|| self.lock().view.pick.champion == champion); }
            // On to the next, unless this one couldn't be saved: it would be asked for again and again.
            self.face(self.table(c, lane).is_some())
        }
        // The whole role's odds, one request at a time and only while picking, after everything above: the laner's
        // table, likely laners' while it's unclear, then each locked teammate's pairs. A new pick's own guide goes first.
        let (laner, chances) = { let i = self.lock(); (i.versus.as_ref().map(|v| v.enemy), i.chances.clone()) };
        if let Some(w) = self.want(lane, Some(&statics.version), laner, &chances) {
            let key = w.key();
            let asked = match w {
                Want::Table(e, lane) => self.ask_guide(&statics, e, self.common(e, draft::LANES[lane], 1).first().copied().unwrap_or(0), lane, until()),
                Want::Pairs(ally, al, lane) => match statics.champion(ally) {
                    "" => Err(Fail::Never("Unknown champion".into())),
                    name => self.opgg.pairs(name, draft::LANES[al], draft::LANES[lane], until()).map(|rows| cache::save(&self.home, &pairs_key(ally, al, lane), &statics.version, &matchup::save_counters(&rows))),
                },
            };
            match asked {
                // The screen updates after each answer; on to the next unless the answer couldn't be saved.
                Ok(()) => self.face(cache::load(&self.home, &key).is_some()),
                Err(e @ Fail::Later(..)) => return self.again(e),
                Err(Fail::Never(_)) => { self.lock().never.insert(key); self.face(true) }
            }
        }
    }

    /// One slow answer shouldn't cost you the matchup: the enemy may be the last to pick, so nothing else would ask. Once for each draft as it stands.
    fn again(self: &Arc<Self>, e: Fail) {
        let Fail::Later(_, wait) = e else { return };
        let now = |i: &Inner| (i.view.phase != Phase::Game).then(|| (i.view.pick.champion, i.enemies.clone()));
        let who = { let mut i = self.lock(); let who = now(&i); if who.is_none() || i.again == who { return } i.again = who.clone(); who };
        let me = self.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(wait.unwrap_or(1))); if now(&me.lock()) == who { me.face(true) } });
    }

    fn saved(&self, champion: i64, mode: &str, lane: &str) -> Option<Saved> {
        let lane = match (mode, lane) { ("ranked", "") => self.usual_lane(champion).or_else(|| self.saved_lane(champion))?, (_, "") => "mid".into(), _ => lane.into() };
        let tier = self.tier(mode);
        let read = |tier: &str| { let s = cache::load(&self.home, &key_for(champion, mode, &lane, tier))?; let b = Build::read(&s.text)?; Some((s, b)) };
        let (mut s, mut build) = read(tier)?;
        build.rank = rank_name(tier);
        if tier != TIER && build.rune_games < ENOUGH {
            (s, build) = read(TIER)?;
            build.rank = wider(tier);
        }
        if mode != "ranked" { build.rank.clear() }
        let same = self.lock().view.statics.as_ref().is_none_or(|st| st.version == s.patch);
        let old = (!same || s.age >= 24 * 3600).then(|| format!("Build saved {}, patch {}", cache::ago(s.age), s.patch.splitn(3, '.').take(2).collect::<Vec<_>>().join(".")));
        Some(Saved { lane, build, fresh: same && s.age < FRESH, old })
    }

    /// Ask OP.GG, once more if it may help, and save the answer. Everything has to fit in `opgg.limit`.
    fn refresh(&self, champion: i64, mode: &str, lane: &str, wanted: &dyn Fn() -> bool) -> Result<(String, Build), String> {
        let mut statics = self.statics()?;
        if statics.champion(champion).is_empty() { statics = self.newer_statics()?.unwrap_or(statics) }
        let name = statics.champion(champion);
        if name.is_empty() { return Err("This champion is newer than Riot's published game data".into()) }
        let until = Instant::now() + self.opgg.limit;
        let ask = || {
            let lane = match (mode, lane) {
                ("ranked", "") => match self.usual_lane(champion) { Some(l) => l, None => self.main_lane(champion, name, &statics.version, until)? },
                (_, "") => "mid".into(), // Other modes have no lanes, but OP.GG still wants one named.
                _ => lane.to_string(),
            };
            let tier = self.tier(mode);
            let get = |tier: &str| { let (b, text) = self.opgg.build(name, mode, &lane, tier, until)?; cache::save(&self.home, &key_for(champion, mode, &lane, tier), &statics.version, &text); Ok(b) };
            let mut b = get(tier)?;
            b.rank = if mode == "ranked" { rank_name(tier) } else { String::new() };
            if tier != TIER && b.rune_games < ENOUGH { b = get(TIER)?; b.rank = wider(tier) }
            Ok((lane, b))
        };
        match ask() {
            Err(Fail::Later(e, wait)) => {
                // Not everyone who got an error should come back at the same moment.
                let odd = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as u64 % 400);
                let wait = wait.map_or(Duration::from_millis(300), Duration::from_secs) + Duration::from_millis(odd);
                if until.saturating_duration_since(Instant::now()) < wait.saturating_add(Duration::from_millis(500)) { return Err(e) }
                std::thread::sleep(wait);
                if !wanted() { return Err(e) }
                ask()
            }
            r => r,
        }.map_err(Fail::said)
    }

    /// Main lanes hardly move, so a saved one is good for a week, and longer when OP.GG can't be reached.
    fn main_lane(&self, champion: i64, name: &str, patch: &str, until: Instant) -> Result<String, Fail> {
        let key = format!("lane-{champion}");
        let saved = cache::load(&self.home, &key);
        if let Some(s) = &saved && s.age < 7 * 24 * 3600 { return Ok(s.text.clone()) }
        match (self.opgg.main_position(name, until), saved) {
            (Ok(lane), _) => { cache::save(&self.home, &key, patch, &lane); Ok(lane) }
            (Err(_), Some(s)) => Ok(s.text),
            (Err(e), None) => Err(e),
        }
    }

    pub fn statics(&self) -> Result<Arc<Statics>, String> {
        let mut failed = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(s) = self.lock().view.statics.clone() { return Ok(s) }
        // Whoever waited for a failed download gets its answer instead of waiting for another.
        if let Some((at, e)) = &*failed && at.elapsed() < Duration::from_secs(2) { return Err(e.clone()) }
        match Statics::load(&self.web) {
            Ok(s) => { let s = Arc::new(s); self.lock().view.statics = Some(s.clone()); Ok(s) }
            Err(e) => { *failed = Some((Instant::now(), e.clone())); Err(e) }
        }
    }

    /// The newest patch's data if ours is older. The old one stays in use until all of the new one is saved.
    fn newer_statics(&self) -> Result<Option<Arc<Statics>>, String> {
        let _one = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        let have = self.lock().view.statics.as_ref().map_or(String::new(), |s| s.version.clone());
        let Some(s) = Statics::newer(&self.web, &have)? else { return Ok(None) };
        s.load_items(&self.web);
        let s = Arc::new(s);
        self.change(|i| i.view.statics = Some(s.clone()));
        Ok(Some(s))
    }

    /// Look for a new patch now and then, only outside champ select and games.
    fn check_patch(self: &Arc<Self>) {
        {
            let mut i = self.lock();
            if i.view.statics.is_none() || i.next_check.is_some_and(|t| Instant::now() < t) { return }
            i.next_check = Some(Instant::now() + Duration::from_secs(3 * 3600));
        }
        let me = self.clone();
        std::thread::spawn(move || if me.newer_statics().is_err() { me.lock().next_check = Some(Instant::now() + Duration::from_secs(600)) });
    }

    /// What failed, such as runes with every page taken, is tried again by itself until it works or
    /// champ select ends. After a swap that goes for the new champion.
    fn import_later(self: &Arc<Self>, what: Import) {
        let me = self.clone();
        std::thread::spawn(move || {
            me.import(what);
            let failed = |i: &Inner| i.view.phase == Phase::Select && i.view.pick.locked && i.view.build.is_some() && matches!(i.view.note, Some((false, _)));
            { let mut i = me.lock(); if i.retrying || !failed(&i) { return } i.retrying = true }
            loop {
                std::thread::sleep(RETRY);
                { let mut i = me.lock(); if !failed(&i) { i.retrying = false; return } }
                me.import(Import::Auto);
            }
        });
    }

    fn import(&self, what: Import) {
        let by_hand = matches!(what, Import::Runes | Import::Style);
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let (lcu, view, settings, map, spelled, asked, before) = { let i = self.lock(); (i.lcu.clone(), i.view.clone(), i.settings, i.map, i.spelled.clone(), i.asked, i.undone.clone()) };
        let before = if before.asked == asked { before } else { Undone::default() };
        let force = by_hand || before.force;
        if self.lock().demo { return self.change(|i| i.view.note = Some((true, "Runes, items and spells imported".into()))) }
        let slots = view.slots();
        let (Some(lcu), Some(b), Some(st)) = (lcu, view.shown(), view.statics.clone()) else { return };
        let lane = if view.mode == "ranked" { view.position.as_str() } else { view.mode.as_str() };
        let title = title(st.champion(view.pick.champion), lane);
        let a = &view.advice;
        let extra: Vec<i64> = a.versus.as_ref().filter(|_| !a.good.is_empty()).map(|_| a.good.iter().map(|g| g.item).collect()).unwrap_or_default();
        let quest = view.quest();
        let set = || vec![item_set(&title, view.pick.champion, map, &b, &extra, &slots, &st, quest)];
        // Only the block for this enemy is new, so there is nothing to report.
        if what == Import::Items { if settings.items { let _ = lcu.set_items(set()); } return }
        let (mut done, mut failed, mut kept) = (vec![], vec![], false);
        let mut tally = |what: &'static str, r: Result<(), String>| { let ok = r.is_ok(); match r { Ok(()) => done.push(what), Err(e) => failed.push((what, e)) } ok };
        if settings.runes {
            // What we last put on the page, to see whether the player changed it.
            let file = self.home.join("page.json");
            let last: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let ours: Option<Vec<i64>> = (!force && last["title"] == title.as_str()).then(|| last["perks"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect());
            match lcu.set_runes(&title, b.primary_style, b.sub_style, &perks(&b, &st), ours.as_deref()) {
                Ok(Some(perks)) => { let _ = cache::write(&file, &json!({"title": title, "perks": perks}).to_string()); tally("runes", Ok(())); }
                Ok(None) => kept = true,
                Err(e) => { tally("runes", Err(e)); }
            }
        }
        if settings.items && what != Import::Runes { tally("items", lcu.set_items(set())); }
        if settings.spells && !by_hand && !b.spells.is_empty() && spelled != title && tally("spells", lcu.set_spells(&b.spells, view.pick.spells)) { self.lock().spelled = title }
        // What this import didn't try is still missing.
        failed.extend(before.parts.into_iter().filter(|f| match f.0 { "items" => settings.items && what == Import::Runes, "spells" => settings.spells && by_hand, _ => false }));
        let undone = Undone { asked, force: force && failed.iter().any(|f| f.0 == "runes"), parts: failed.clone() };
        let fine = failed.is_empty();
        let mut said = vec![];
        if !done.is_empty() { said.push(capital(&format!("{} imported", list(&done)))) }
        if kept { said.push(KEPT.into()) }
        while let Some((_, e)) = failed.first().cloned() {
            let (these, rest): (Vec<_>, Vec<_>) = failed.into_iter().partition(|f| f.1 == e);
            said.push(format!("Couldn't import {}: {e}", list(&these.iter().map(|f| f.0).collect::<Vec<_>>())));
            failed = rest;
        }
        let note = (!said.is_empty()).then(|| (fine, said.join(". ")));
        self.change(|i| if i.view.pick.champion == view.pick.champion {
            i.undone = undone;
            i.view.note = note.map(|(fine, n)| (fine, match &i.old { Some(old) if fine => format!("{n}. {old}"), _ => n }));
        });
    }
}

/// Every picture a champion's own screen has, in this skin or with 0 as it comes.
fn drawn_with(st: &Statics, champion: i64, skin: i64, b: &Build) -> Vec<String> {
    let items = [&b.starter, &b.boots, &b.core].into_iter().chain(&b.late).flatten().map(|&i| Some(st.item_icon(i)));
    let runes = [&b.primary, &b.secondary].into_iter().flatten().chain([&b.primary_style, &b.sub_style]).map(|&r| st.rune_icon(r));
    let art = st.art(if skin / 1000 == champion { skin } else { champion * 1000 });
    [art, st.champion_icon(champion)].into_iter().chain("PQWER".chars().map(|k| st.ability(champion, k))).chain(items).chain(runes).chain(b.spells.iter().map(|&s| st.spell_icon(s))).flatten().collect()
}

/// What the in-game panel needs to know, decided now and not looked up again during the game.
fn plan_of(view: &View) -> Plan {
    let (a, b) = (&view.advice, view.shown().unwrap_or_default());
    let called_for: Vec<i64> = a.good.iter().filter(|g| g.reason.is_some()).map(|g| g.item).collect();
    Plan {
        champion: view.pick.champion,
        lane: if view.mode == "ranked" { view.position.clone() } else { String::new() },
        enemy: a.versus.as_ref().map_or(0, |v| v.enemy),
        partner: a.partner.unwrap_or(0),
        edge: a.versus.as_ref().and_then(|v| v.matchup).map_or(0.0, |m| m.edge()),
        foes: a.enemies.clone(),
        items: live::path(&b.core, &b.boots, &called_for, &b.late),
        skills: b.skills.iter().filter_map(|s| s.chars().next()).collect(),
        max: b.max_order().chars().filter(|c| "QWE".contains(*c)).collect(),
    }
}

fn wider(tier: &str) -> String { format!("{}, not enough {} games", rank_name(TIER), rank_name(tier)) }

fn mastery(lcu: &Lcu) -> Value { lcu.get("/lol-champion-mastery/v1/local-player/champion-mastery").unwrap_or_default() }

/// What's kept of a guide besides the results: advice, items and rune pages for one enemy.
struct Extra { tip: String, buys: Vec<counter::Buy>, pages: Vec<Page>, slots: styles::Slots, /** Empty in what an older hexlite saved. */ firsts: styles::Firsts }

impl Extra {
    fn save(&self) -> String { json!([self.tip, counter::save_buys(&self.buys), counter::save_pages(&self.pages), self.slots, self.firsts]).to_string() }
    fn load(text: &str) -> Option<Extra> {
        let v: Value = serde_json::from_str(text).ok()?;
        Some(Extra { tip: v[0].as_str()?.into(), buys: counter::load_buys(v[1].as_str()?)?, pages: counter::load_pages(v[2].as_str()?)?, slots: serde_json::from_value(v[3].clone()).unwrap_or_default(), firsts: serde_json::from_value(v[4].clone()).unwrap_or_default() })
    }
}

/// What a rune page and item set are called in League: `Hexlite: Ahri Mid`.
fn title(champion: &str, lane: &str) -> String {
    let lane = match lane { "adc" => "Bot".into(), "aram" => "ARAM".into(), l => capital(l) };
    format!("{TAG}: {champion} {lane}")
}

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// `runes, items and spells`
fn list(words: &[&str]) -> String {
    match words { [] => String::new(), [one] => one.to_string(), [first @ .., last] => format!("{} and {last}", first.join(", ")) }
}

/// Riot's game mode as OP.GG's; empty for modes it can't answer for (URF and Nexus Blitz fail there).
fn mode(riot: &str) -> &'static str {
    match riot { "CLASSIC" | "SWIFTPLAY" | "PRACTICETOOL" => "ranked", "ARAM" | "KIWI" => "aram", _ => "" }
}

/// The nine ids the client takes: keystone tree, second tree, shards.
fn perks(b: &Build, s: &Statics) -> Vec<i64> {
    [s.by_row(&b.primary), s.by_row(&b.secondary), b.shards.clone()].concat()
}

#[allow(clippy::too_many_arguments)]
fn item_set(title: &str, champion: i64, map: i64, b: &Build, extra: &[i64], slots: &[Vec<(i64, i64)>], st: &Statics, quest: Option<i64>) -> Value {
    let mut ids: Vec<i64> = vec![];
    // The main build first, without starting items, then every other suggested item.
    for id in live::path(&b.core, &b.boots, extra, &b.late) { push(&mut ids, id) }
    // A support's free upgrade comes about when boots do.
    if let Some(q) = quest.filter(|_| !ids.is_empty()) { ids.insert(ids.len().min(2), q) }
    for &id in extra { push(&mut ids, id) }
    let fresh = |id: i64, ids: &[i64]| !ids.contains(&id) && !ids.iter().any(|&l| st.parts(l).contains(&id));
    for &id in b.boots.iter().skip(1).take(2) { if fresh(id, &ids) { ids.push(id) } }
    for slot in slots.iter().take(b.core.len()) {
        let mut n = 0;
        for &(id, games) in slot {
            if games >= 30 && fresh(id, &ids) && !b.boots.contains(&id) { ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    for l in &b.late {
        let mut n = 0;
        for &id in l.iter().skip(1) {
            if fresh(id, &ids) { ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    let blocks: Vec<Value> = (!ids.is_empty()).then(|| json!({
        "type": "Buy, in order", "hideIfSummonerSpell": "", "showIfSummonerSpell": "",
        "items": ids.iter().map(|id| json!({"id": id.to_string(), "count": 1})).collect::<Vec<_>>()
    })).into_iter().collect();
    json!({"uid": set_uid(title), "title": title, "type": "custom", "map": "any", "mode": "any", "sortrank": 0, "startedFrom": "blank",
        "associatedChampions": [champion], "associatedMaps": [map], "preferredItemSlots": [], "blocks": blocks})
}

/// A fresh UUID for each import: the client expects the usual 8-4-4-4-12 form.
fn set_uid(title: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in title.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let h = h ^ t.rotate_left(17) ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e3779b97f4a7c15);
    format!("{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}", h as u32, (h >> 32) as u16, (h >> 48) & 0xfff, (h >> 4) & 0xfff, h & 0xffff_ffff_ffff)
}

fn push(ids: &mut Vec<i64>, id: i64) { if !ids.contains(&id) { ids.push(id) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_set_is_one_row_without_starters_and_with_alternatives() {
        let b = Build { starter: vec![1055, 2003, 2003], boots: vec![3047, 3006], core: vec![6692, 6610, 6333],
            late: [vec![6333, 3053], vec![3053, 6672], vec![]], ..Default::default() };
        let st = Statics::default();
        let _ = st.item_parts.set(HashMap::from([(6692, vec![1036])]));
        let slots = vec![vec![(6692, 1000), (6655, 200), (1036, 100), (3047, 50), (3157, 40)], vec![(6610, 500), (3053, 80)], vec![(6333, 300), (3152, 20)]];
        let s = item_set(&title("Aatrox", "top"), 266, 11, &b, &[3075, 3123], &slots, &st, None);
        let blocks = s["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 1);
        let items: Vec<&str> = blocks[0]["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        assert_eq!(items, ["6692", "3047", "3075", "6610", "6333", "3053", "3123", "3006", "6655", "3157", "6672"]);
        let uid = s["uid"].as_str().unwrap();
        assert_eq!(uid.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert_eq!(uid.as_bytes()[14], b'4');
        assert!(uid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
        assert_ne!(uid, item_set(&title("Aatrox", "top"), 266, 11, &b, &[], &[], &st, None)["uid"].as_str().unwrap());
        assert_eq!(item_set(&title("Aatrox", "top"), 266, 11, &Build::default(), &[], &[], &st, Some(3869))["blocks"], json!([]));
        assert_eq!(item_set(&title("Leona", "support"), 89, 11, &b, &[], &[], &st, Some(3869))["blocks"][0]["items"][2]["id"], "3869");
    }

    use crate::cache::tests::{home, save_old};
    use crate::opgg::tests::AATROX;
    use crate::lcu::tests::{Client, page, serve};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn a_champions_pictures_are_its_own_skin_and_its_builds() {
        let st = Statics { version: "1.1".into(), champions: [(266, ("Aatrox".into(), "Aatrox.png".into()))].into(), ..Default::default() };
        let b = Build { boots: vec![3047], core: vec![3071], ..Default::default() };
        let has = |skin: i64, what: &str| drawn_with(&st, 266, skin, &b).iter().any(|p| p.ends_with(what));
        assert!(has(266_007, "Aatrox_7.jpg") && has(0, "Aatrox_0.jpg") && has(103_005, "Aatrox_0.jpg"), "the skin can still be the last champion's");
        assert!(["champion/Aatrox.png", "item/3047.png", "item/3071.png"].iter().all(|p| has(0, p)));
    }

    #[test]
    fn a_settings_file_saved_with_six_marks_keeps_its_choices() {
        let old = r#"{"runes":false,"spells":false,"show":true,"hud":0.9,"rank":"all","theme":"gold","marks":{"loading":false,"fight":true,"skill":false,"item":true,"minions":false,"leads":true}}"#;
        let s = Settings::read(old);
        assert_eq!((s.runes, s.spells, s.hud, s.rank, s.theme), (false, false, 0.9, Rank::All, 2));
        assert_eq!((THEMES[s.theme], Settings::read(r#"{"theme":"navy"}"#).theme), ("navy", 2), "gold is called navy now");
        assert_eq!(s.marks, [false, true, false, true, false, true, true], "the six stay as they were, the objectives start on");
        assert_eq!(Settings::read(""), Settings::default(), "no file at all");
    }

    #[test]
    fn settings_are_read_again_only_when_the_file_changed() {
        let (d, loaded) = (home("settings"), Loaded::default());
        let (file, at) = (d.join("settings.json"), SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
        let write = |text: &str, at: SystemTime| { std::fs::write(&file, text).unwrap(); std::fs::File::options().write(true).open(&file).unwrap().set_modified(at).unwrap() };
        let runes = || Settings::load_from(&file, &loaded).runes;
        std::fs::create_dir_all(&d).unwrap();
        assert!(runes(), "no file yet");
        write(r#"{"runes":false}"#, at);
        assert!(!runes());
        write(r#"{"runes":true}"#, at);
        assert!(!runes(), "the same time: not read again");
        write(r#"{"runes":true}"#, at + Duration::from_secs(1));
        assert!(runes());
        // Its time can be read and its text can't, as when another program holds it.
        write("", at);
        std::fs::write(&file, [0xFF]).unwrap();
        assert!(runes() && loaded.lock().unwrap().is_none(), "the defaults aren't kept");
        let _ = std::fs::remove_dir_all(d);
    }

    /// An OP.GG on this PC: `answer` gets the number of the request, from 0, and gives status, extra header and text.
    fn fake(answer: impl Fn(usize) -> (u16, &'static str, String) + Send + 'static) -> (String, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let url = serve(move |_, _| {
            let (code, header, text) = answer(seen.fetch_add(1, SeqCst));
            (code, header, json!({"result": {"content": [{"text": text}]}}).to_string())
        });
        (url, count)
    }

    /// In champ select, with Aatrox and nine others known.
    fn engine(home: &std::path::Path, url: &str) -> Arc<Engine> { with(home, url, true) }

    fn with(home: &std::path::Path, url: &str, matchups: bool) -> Arc<Engine> {
        with_limit(home, url, matchups, Duration::from_millis(1500))
    }

    fn with_limit(home: &std::path::Path, url: &str, matchups: bool, limit: Duration) -> Arc<Engine> {
        let off = Settings { runes: false, items: false, spells: false, popup: false, show: false, ..Settings::default() };
        let web = statics::web();
        let e = Engine::new(off, OpGg { agent: web.clone(), url: url.into(), limit, shared: String::new(), resting: Default::default() }, web, home.into(), matchups, Box::new(|_| {}));
        let champions = (266..276).map(|c| (c, (format!("Champ {c}"), String::new()))).collect();
        e.lock().view = View { phase: Phase::Select, mode: "ranked".into(), statics: Some(Arc::new(Statics { version: "16.24.1".into(), champions, ..Default::default() })), ..Default::default() };
        Arc::new(e)
    }

    /// For tests that only wait for a timeout, not for a retry to fit.
    fn quick(home: &std::path::Path, url: &str) -> Arc<Engine> { with_limit(home, url, true, Duration::from_millis(150)) }

    fn pick(champion: i64) -> Pick { Pick { champion, position: "top".into(), ..Default::default() } }

    fn settled(e: &Engine) -> View {
        for _ in 0..400 {
            { let i = e.lock(); if !i.working && !i.studying && !i.curious && !i.view.loading { return i.view.clone() } }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still loading")
    }

    const DEAD: &str = "http://127.0.0.1:1";
    fn other() -> String { AATROX.replace("6692,6610,6333", "3071,6610,6333") }

    #[test]
    fn a_champion_can_be_looked_up_between_games_and_nothing_is_imported() {
        let d = home("browse");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let e = with(&d, DEAD, false);
        e.lock().view.phase = Phase::NoClient; // Not even League is needed.
        e.browse(266, "top", 0);
        let v = e.lock().view.clone();
        assert_eq!((v.look, v.pick.champion, v.pick.locked, v.build.unwrap().core[0], v.note), (Look::Browse, 266, false, 6692, None));
        // Champ select starts: what was looked up is gone, and leaving it does nothing to the draft.
        e.lock().view.phase = Phase::Select;
        e.leave();
        assert_eq!(e.lock().view.pick.champion, 266, "a running draft stays");
        e.lock().view.phase = Phase::Idle;
        e.leave();
        let v = e.lock().view.clone();
        assert!(v.look == Look::No && v.pick.champion == 0 && v.build.is_none() && v.statics.is_some());
    }

    #[test]
    fn opened_during_a_game_it_shows_that_games_plan() {
        let d = home("resume");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let e = with(&d, DEAD, false);
        e.lock().view.phase = Phase::Game;
        e.resume();
        assert_eq!(e.lock().view.look, Look::No, "no plan, nothing to show");
        Plan { champion: 266, lane: "top".into(), enemy: 270, foes: vec![268, 270], ..Default::default() }.save(&d);
        e.resume();
        let i = e.lock();
        assert_eq!((i.view.look, i.view.phase, i.view.pick.champion, i.view.position.as_str()), (Look::Game, Phase::Game, 266, "top"));
        assert_eq!((i.chosen_enemy, i.enemies.as_slice(), i.view.build.is_some()), (Some(270), &[270, 268][..], true));
    }

    #[test]
    fn a_made_up_draft_walks_through_every_moment_and_leaves_no_trace() {
        let d = home("demo");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let e = with(&d, DEAD, true);
        e.lock().demo = true;
        let draft = Draft { lane: "top".into(), pool: vec![266, 267], foes: vec![270, 268, 269, 271, 272], mates: vec![273] };
        for (step, phase, champion, foes, banning) in [(Step::Ban, Phase::Select, 0, 0, true), (Step::Pick, Phase::Select, 0, 0, false), (Step::Enemy, Phase::Select, 0, 0, false), (Step::Locked, Phase::Select, 266, 5, false), (Step::Game, Phase::Game, 266, 5, false), (Step::Aram, Phase::Select, 266, 0, false)] {
            e.play(&draft, step);
            let i = e.lock();
            assert_eq!((i.view.phase, i.view.pick.champion, i.enemies.len(), i.board.banning), (phase, champion, foes, banning), "{step:?}");
        }
        assert!(!d.join("picks.json").exists() && !d.join("playing.json").exists());
    }

    #[test]
    fn both_teams_stand_from_top_to_support() {
        const LEE: i64 = 64;
        let d = home("seats");
        let e = mids(&d, &real(Arc::new(Mutex::new(vec![]))));
        e.picked(at_mid(AHRI));
        e.drafted(vec![YASUO, LEE], Board { allies: vec![412, 266], wanted: vec![254], spots: vec![(412, 4), (254, 2), (266, 0)], ..Default::default() });
        let a = settled(&e).advice;
        assert_eq!((&a.mates[..], a.beside, &a.sure[..]), (&[266, 254, 412][..], [266, 254, 0, 0, 412], &[412, 266][..]), "you're between the jungler and the bot laner, who hasn't shown anything");
        assert_eq!(a.enemies, [LEE, YASUO], "Yasuo picked first and plays mid");
        e.set_enemy(LEE);
        assert_eq!(advice(&e).enemies, [YASUO, LEE], "the one you press is in your lane");
    }

    #[test]
    fn a_fresh_saved_build_shows_at_once_and_asks_nothing() {
        let d = home("fresh");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let (url, count) = fake(|_| (200, "", other()));
        let e = engine(&d, &url);
        let t = Instant::now();
        e.picked(pick(266));
        let v = e.lock().view.clone();
        assert!(t.elapsed() < Duration::from_millis(100));
        assert_eq!((v.build.unwrap().core[0], v.loading, v.position.as_str(), v.note), (6692, false, "top", None));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(count.load(SeqCst), 0);
    }

    #[test]
    fn an_old_build_shows_first_and_is_then_replaced() {
        let d = home("old");
        for (patch, age) in [("16.24.1", 13 * 3600), ("16.23.1", 60)] {
            save_old(&d, &key(266, "ranked", "top"), patch, AATROX, age);
            let (url, _) = fake(|_| (200, "", other()));
            let e = engine(&d, &url);
            e.picked(pick(266));
            assert_eq!(e.lock().view.build.as_ref().unwrap().core[0], 6692);
            assert_eq!(settled(&e).build.unwrap().core[0], 3071);
            assert_eq!(engine(&d, DEAD).saved(266, "ranked", "top").unwrap().build.core[0], 3071, "saved for next time");
        }
    }

    /// OP.GG out of reach, with Aatrox top saved two days ago.
    fn down(name: &str) -> Arc<Engine> {
        let d = home(name);
        save_old(&d, &key(266, "ranked", "top"), "16.23.1", AATROX, 50 * 3600);
        save_old(&d, "lane-266", "16.23.1", "top", 50 * 3600);
        quick(&d, DEAD)
    }

    #[test]
    fn with_opgg_down_the_saved_build_stays_and_says_how_old_it_is() {
        let e = down("down");
        e.picked(Pick { position: String::new(), ..pick(266) }); // No lane given: the saved main lane.
        let v = settled(&e);
        assert_eq!((v.build.is_some(), v.position.as_str()), (true, "top"));
        assert_eq!(v.note, Some((false, "Couldn't reach OP.GG. Build saved 2 days ago, patch 16.23".into())));
    }

    #[test]
    fn changing_your_skin_shows_it_and_imports_nothing_again() {
        let d = home("skin");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let e = with(&d, DEAD, false);
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().skins = json!({"skins": [{"id": 266_000}, {"id": 266_002, "chromas": [{"id": 266_003}]}]});
        e.lock().lcu = Some(lcu);
        let on = |skin| Pick { locked: true, skin, ..pick(266) };
        e.picked(on(266_000));
        let (asked, build) = { let i = e.lock(); (i.asked, i.view.build.clone().unwrap()) };
        e.picked(on(266_003));
        assert_eq!(e.lock().view.pick.skin, 266_000, "the last one stays until it's known");
        for _ in 0..200 { if e.lock().view.pick.skin == 266_002 { break } std::thread::sleep(Duration::from_millis(10)) }
        e.picked(on(266_003));
        let i = e.lock();
        assert_eq!((i.view.pick.skin, i.asked), (266_002, asked), "a colour has its skin's art, and nothing was asked for");
        assert!(Arc::ptr_eq(&build, i.view.build.as_ref().unwrap()));
        drop(i);
        e.remember();
        assert_eq!(Me::load(&d).skins[&266], 266_002, "and it's there next time");
    }

    // Apart from the one above, so they run at once: Windows takes 2 s to give up on a closed port.
    #[test]
    fn with_opgg_down_another_champion_never_gets_a_saved_build() {
        let e = down("down-other");
        e.picked(Pick { position: String::new(), ..pick(266) });
        assert!(e.lock().view.build.is_some());
        e.picked(pick(267));
        assert!(e.lock().view.build.is_none());
        let v = settled(&e);
        assert_eq!((v.build.is_none(), v.note), (true, Some((false, "Couldn't reach OP.GG".into()))));
    }

    #[test]
    fn a_damaged_saved_build_is_fetched_again() {
        let d = home("damaged");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", &AATROX[..300], 60);
        let (url, count) = fake(|_| (200, "", AATROX.into()));
        let e = engine(&d, &url);
        e.picked(pick(266));
        assert!(settled(&e).build.is_some());
        assert_eq!(count.load(SeqCst), 1);
        assert!(e.saved(266, "ranked", "top").unwrap().fresh);
    }

    #[test]
    fn quick_hovering_asks_for_the_last_champion_only() {
        let (url, count) = fake(|_| (200, "", AATROX.into()));
        let e = engine(&home("hover"), &url);
        for n in 0..20 { e.picked(pick(266 + n % 10)); std::thread::sleep(Duration::from_millis(10)) }
        let v = settled(&e);
        assert_eq!((v.pick.champion, v.build.is_some()), (275, true));
        assert!(count.load(SeqCst) <= 2, "{count:?}");
        assert!(e.saved(275, "ranked", "top").is_some());
    }

    #[test]
    fn only_passing_trouble_is_tried_once_more() {
        let busy = |code, header| move |n| if n == 0 { (code, header, String::new()) } else { (200, "", AATROX.to_string()) };
        // At once: nearly all of the time goes to waiting before the second try.
        std::thread::scope(|s| for (name, code, header, ok, asks) in [("500", 500, "", true, 2), ("429", 429, "", true, 2), ("drop", 0, "", true, 2), ("wait", 429, "retry-after: 60\r\n", false, 1)] {
            s.spawn(move || {
                let (url, count) = fake(busy(code, header));
                let e = engine(&home(name), &url);
                e.picked(pick(266));
                assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (ok, asks), "{name}");
            });
        });
        let (url, count) = fake(|_| (200, "", "not a build".into()));
        let e = engine(&home("never"), &url);
        e.picked(pick(266));
        assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (false, 1));
    }

    #[test]
    fn a_silent_server_is_given_up_on_and_a_game_stops_everything() {
        let (url, count) = fake(|_| { std::thread::sleep(Duration::from_millis(400)); (500, "", String::new()) });
        let e = quick(&home("slow"), &url);
        let t = Instant::now();
        e.picked(pick(266));
        assert_eq!(settled(&e).note, Some((false, "Couldn't reach OP.GG".into())));
        assert!(t.elapsed() < Duration::from_millis(2500));
        assert_eq!(count.load(SeqCst), 1);
        e.lock().view.phase = Phase::Game;
        e.picked(pick(267));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!((count.load(SeqCst), e.lock().view.loading), (1, false));
    }

    /// Between games, with these champions played today.
    fn idle(home: &std::path::Path, url: &str, played: &[(i64, &str)]) -> Arc<Engine> {
        for (n, (c, lane)) in played.iter().enumerate() { pool::add(home, *c, lane, cache::now() - n as u64 * 3600) }
        let e = with(home, url, false);
        e.lock().view.phase = Phase::Idle;
        e
    }

    fn readied(e: &Arc<Engine>) {
        e.get_ready(Duration::from_millis(10));
        for _ in 0..400 { if e.lock().next_ready.is_some() { return } std::thread::sleep(Duration::from_millis(10)) }
        panic!("still getting ready")
    }

    #[test]
    fn the_players_champions_are_ready_before_the_first_pick() {
        let d = home("ready");
        let (url, count) = fake(|_| (200, "", AATROX.into()));
        save_old(&d, &key(267, "ranked", "mid"), "16.24.1", AATROX, 3600); // Fresh, so left alone.
        save_old(&d, &key(268, "ranked", "adc"), "16.23.1", AATROX, 3600); // From before the patch.
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().mastery = json!([{"championId": 269, "championPoints": 1000}]);
        save_old(&d, "lane-269", "16.24.1", "jungle", 60);
        let e = idle(&d, &url, &[(266, "top"), (267, "mid"), (268, "adc")]);
        e.lock().lcu = Some(lcu);
        readied(&e);
        assert_eq!(count.load(SeqCst), 3);
        for (c, lane) in [(266, "top"), (268, "adc"), (269, "jungle")] { assert!(e.saved(c, "ranked", lane).unwrap().fresh, "{c}") }
        // Now everything is there: looking again asks nothing, and the pick shows at once.
        e.lock().next_ready = Some(Instant::now());
        readied(&e);
        assert_eq!(count.load(SeqCst), 3);
        e.lock().view.phase = Phase::Select;
        e.picked(pick(266));
        assert!(e.lock().view.build.is_some());
    }

    #[test]
    fn a_champion_you_add_is_ready_too_and_one_you_take_off_is_not() {
        let d = home("yours");
        let (url, _) = fake(|_| (200, "", AATROX.into()));
        let e = idle(&d, &url, &[(266, "top"), (267, "mid")]);
        cache::save(&d, "pool", "16.24.1", &json!([[266, "top"], [267, "mid"]]).to_string());
        let list = || { let v = e.lock().view.clone(); (v.ready.iter().map(|r| r.0).collect::<Vec<_>>(), v.added) };
        let look = |c: i64, lane: &str, on| { { let mut i = e.lock(); (i.view.pick.champion, i.view.position) = (c, lane.into()) } e.keep(on) };
        look(268, "", true);
        assert_eq!(pool::own(&d), [], "not before its lane is known");
        look(268, "adc", true);
        look(267, "mid", false);
        assert_eq!(list(), (vec![266, 268], 1));
        readied(&e);
        assert!(e.saved(268, "ranked", "adc").is_some() && e.saved(267, "ranked", "mid").is_none());
        assert_eq!(list(), (vec![266, 268], 1), "also after the next look at what you play");
        assert!(e.forget());
        assert_eq!(list(), (vec![266, 267], 0));
    }

    #[test]
    fn getting_ready_stops_for_champ_select_and_for_errors() {
        let six: Vec<_> = (266..272).map(|c| (c, "top")).collect();
        let (url, count) = fake(|_| { std::thread::sleep(Duration::from_millis(150)); (200, "", AATROX.into()) });
        let e = idle(&home("interrupted"), &url, &six);
        e.get_ready(Duration::from_millis(10));
        std::thread::sleep(Duration::from_millis(230));
        e.lock().view.phase = Phase::Select;
        std::thread::sleep(Duration::from_millis(500));
        assert!((1..=2).contains(&count.load(SeqCst)), "{count:?}");
        // OP.GG down: one try and its one retry, then a long rest.
        let (url, count) = fake(|_| (500, "", String::new()));
        let e = idle(&home("resting"), &url, &six);
        readied(&e);
        assert_eq!(count.load(SeqCst), 2);
        assert!(e.lock().next_ready.unwrap() > Instant::now() + Duration::from_secs(1000));
        // Never in a game.
        { let mut i = e.lock(); i.view.phase = Phase::Game; i.next_ready = Some(Instant::now()) }
        e.get_ready(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(count.load(SeqCst), 2);
    }

    #[test]
    fn a_game_is_remembered_with_its_lane_and_decides_the_next_one() {
        let d = home("remember");
        save_old(&d, "lane-266", "16.24.1", "top", 60);
        save_old(&d, &key(266, "ranked", "jungle"), "16.24.1", AATROX, 60);
        let (lcu, _) = Client::start(vec![], 3);
        let e = engine(&d, DEAD);
        e.picked(Pick { position: "jungle".into(), locked: true, ..pick(266) });
        e.phase(&lcu, "InProgress");
        let v = e.lock().view.clone();
        assert_eq!((v.look, v.pick.champion), (Look::Game, 266), "the build stays up for its game");
        assert_eq!(pool::load(&d).iter().map(|p| (p.champion, p.lane.as_str())).collect::<Vec<_>>(), [(266, "jungle")]);
        // Next time no lane is assigned. Most play Aatrox top; this player doesn't.
        let e = engine(&d, DEAD);
        e.picked(Pick { position: String::new(), ..pick(266) });
        assert_eq!(e.lock().view.position, "jungle");
        // ARAM champions aren't chosen, and a dodge isn't a game.
        let e = engine(&d, DEAD);
        e.lock().view.mode = "aram".into();
        e.picked(Pick { locked: true, ..pick(267) });
        e.phase(&lcu, "InProgress");
        let e = engine(&d, DEAD);
        e.picked(Pick { locked: true, ..pick(268) });
        e.phase(&lcu, "Lobby");
        e.phase(&lcu, "InProgress"); // TFT, say.
        assert_eq!(e.lock().view.look, Look::No);
        assert_eq!(pool::load(&d).len(), 1);
    }

    /// An OP.GG for champ select against Zed (238) and Ahri (103), counting what it's asked.
    fn opponents() -> (String, Arc<Mutex<Vec<&'static str>>>) {
        let log = Arc::new(Mutex::new(vec![]));
        let seen = log.clone();
        let url = serve(move |_, body| {
            let (what, text) = if body.contains("lane_meta") {
                let list = |c: &str| format!("[Top({c})]");
                ("lanes", format!("class L: data\nclass Data: positions\nclass Positions: top,mid,jungle,adc,support\nclass Top: champion,play,win\n\nL(Data(Positions({},{},[],[],[])))",
                    list("\"Champ 266\",1000,500"), "[Top(\"Zed\",9000,4410),Top(\"Ahri\",9000,4590)]"))
            } else if body.contains("matchup_guide") {
                ("guide", json!({"data": {"counters": [{"champion_id": 238, "play": 1000, "win": 600}, {"champion_id": 103, "play": 50, "win": 40}],
                    "opponent_champion_tip": if body.contains("ZED") { json!("Save your dash") } else { Value::Null }}}).to_string())
            } else { ("build", AATROX.into()) };
            seen.lock().unwrap().push(what);
            (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
        });
        (url, log)
    }

    fn against(home: &std::path::Path, url: &str) -> Arc<Engine> {
        let e = engine(home, url);
        let st = Statics { version: "16.24.1".into(), champions: [(266, "Champ 266"), (238, "Zed"), (103, "Ahri")].map(|(c, n)| (c, (n.to_string(), String::new()))).into(), ..Default::default() };
        e.lock().view.statics = Some(Arc::new(st));
        e
    }

    fn mid() -> Pick { Pick { position: "mid".into(), ..pick(266) } }

    /// Lee Sin and Darius: with them there, Zed can only be mid.
    const OTHERS: [i64; 2] = [64, 122];
    fn with_others(enemies: &[i64]) -> Vec<i64> { [enemies, &OTHERS].concat() }

    #[test]
    fn a_matchup_opgg_was_too_slow_for_is_asked_for_once_more() {
        // Once the retry works, one more guide request follows: the laner's table, for the whole role's odds.
        for (fails, found, asks) in [(1, true, 3), (9, false, 2)] {
            let (good, _) = opponents();
            let asked = Arc::new(AtomicUsize::new(0));
            let (web, n) = (statics::web(), asked.clone());
            let url = serve(move |_, body| {
                if body.contains("matchup_guide") && n.fetch_add(1, SeqCst) < fails { return (500, "", String::new()) }
                (200, "", web.post(&good).send(body).unwrap().body_mut().read_to_string().unwrap())
            });
            let e = against(&home(&format!("again-{fails}")), &url);
            e.picked(mid());
            e.drafted(with_others(&[238]), Board::default());
            std::thread::sleep(Duration::from_millis(2500));
            settled(&e);
            assert_eq!((e.versus().is_some_and(|v| v.tip.is_some()), asked.load(SeqCst)), (found, asks), "{fails}");
        }
    }

    #[test]
    fn a_new_pick_never_waits_for_a_slow_matchup() {
        let (good, _) = opponents();
        let web = statics::web();
        let url = crate::lcu::tests::serve_all(move |_, body| {
            if body.contains("matchup_guide") { std::thread::sleep(Duration::from_millis(900)) }
            (200, "", web.post(&good).send(body).unwrap().body_mut().read_to_string().unwrap())
        });
        let e = against(&home("beside"), &url);
        e.picked(mid());
        e.drafted(with_others(&[238]), Board::default());
        until("the matchup is asked for", || e.lock().studying && e.lock().lanes.as_ref().is_some_and(|l| l.1));
        std::thread::sleep(Duration::from_millis(100));
        let from = Instant::now();
        e.picked(Pick { champion: 103, ..mid() });
        until("the build is there", || { let i = e.lock(); i.view.build.is_some() && i.view.pick.champion == 103 });
        assert!(from.elapsed() < Duration::from_millis(600), "{:?}", from.elapsed());
        assert!(e.versus().is_none_or(|v| v.tip.is_none()));
        settled(&e);
        assert_eq!(e.versus().and_then(|v| v.tip.clone()).as_deref(), Some("Save your dash"), "and then its own matchup");
    }

    #[test]
    fn the_lane_opponent_is_found_after_the_build_and_remembered() {
        let d = home("versus");
        let (url, log) = opponents();
        let e = against(&d, &url);
        e.picked(mid());
        e.drafted(with_others(&[238]), Board::default());
        settled(&e);
        let v = e.versus().unwrap();
        assert_eq!(*log.lock().unwrap(), ["build", "lanes", "guide", "guide"], "the pick's own guide, then the laner's table for the whole role's odds");
        assert_eq!((v.enemy, v.tip.as_deref()), (238, Some("Save your dash")));
        assert_eq!(v.matchup, Some(Matchup { games: 1000, wins: 600, verdict: Some(matchup::Verdict::Good) }));
        // The next game needs no internet for any of it.
        let e = against(&d, DEAD);
        e.picked(mid());
        e.drafted(with_others(&[238]), Board::default());
        assert_eq!(e.versus(), Some(v));
    }

    /// The whole role ranked once the laner locks: the pick's own guide first, then exactly one more
    /// request (the laner's table), and a champion that is not the player's shows with its matchup.
    #[test]
    fn the_whole_role_is_ranked_once_the_laner_locks() {
        const LEE: i64 = 64;
        const DARIUS: i64 = 122;
        let d = home("odds");
        // Ahri, Yasuo, Zed, Syndra and Galio mid; Lee Sin jungle, Darius top.
        let mut lanes = Lanes::default();
        for (c, l, g, w) in [(AHRI, 1, 6000, 3000), (YASUO, 1, 5000, 2600), (ZED, 1, 5500, 2600), (SYNDRA, 1, 3000, 1500), (GALIO, 1, 2500, 1300), (LEE, 2, 9000, 4500), (DARIUS, 0, 9000, 4500)] {
            lanes.0.entry(c).or_default()[l] = (g, w);
        }
        save_old(&d, "lanes", "16.24.1", &lanes.save(), 60);
        for c in [AHRI, YASUO] { save_old(&d, &key(c, "ranked", "mid"), "16.24.1", AATROX, 60) }
        let log = Arc::new(Mutex::new(vec![]));
        let seen = log.clone();
        let url = serve(move |_, body| {
            let v: Value = serde_json::from_str(body).unwrap_or_default();
            let a = &v["params"]["arguments"];
            let name = |k: &str| a[k].as_str().unwrap_or("").to_lowercase();
            let text = if v["params"]["name"] == "lol_get_lane_matchup_guide" {
                let pair = format!("{}-{}", name("my_champion"), name("opponent_champion"));
                seen.lock().unwrap().push(pair.clone());
                let counters = match pair.as_str() {
                    "ahri-zed" => json!([{"champion_id": ZED, "play": 2000, "win": 1100}, {"champion_id": SYNDRA, "play": 1500, "win": 800}]),
                    "zed-ahri" => json!([{"champion_id": AHRI, "play": 2000, "win": 900}, {"champion_id": YASUO, "play": 1800, "win": 900}, {"champion_id": SYNDRA, "play": 2000, "win": 1200}, {"champion_id": GALIO, "play": 2000, "win": 800}]),
                    _ => json!([]),
                };
                json!({"data": {"counters": counters}}).to_string()
            } else { AATROX.into() };
            (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
        });
        let e = engine(&d, &url);
        let st = Statics { version: "16.24.1".into(), champions: [(AHRI, "Ahri"), (YASUO, "Yasuo"), (ZED, "Zed"), (SYNDRA, "Syndra"), (GALIO, "Galio"), (LEE, "Lee Sin"), (DARIUS, "Darius")].map(|(c, n)| (c, (n.to_string(), String::new()))).into(), ..Default::default() };
        { let mut i = e.lock(); i.view.statics = Some(Arc::new(st)); i.pool = vec![(AHRI, "mid".into()), (YASUO, "mid".into())] }
        e.picked(at_mid(AHRI));
        e.drafted(vec![], Board::default());
        settled(&e);
        assert!(log.lock().unwrap().is_empty(), "nothing asked before anyone locks: {:?}", log.lock().unwrap());
        // The laner locks: the pick's own guide first, then one more request, the laner's table.
        e.drafted(vec![ZED, LEE, DARIUS], Board { taken: vec![ZED, LEE, DARIUS], ..Default::default() });
        settled(&e);
        assert_eq!(*log.lock().unwrap(), ["ahri-zed", "zed-ahri"]);
        let a = advice(&e);
        assert!(a.odds.windows(2).all(|w| w[0].chance >= w[1].chance), "best first: {:?}", a.odds);
        let syndra = a.odds.iter().find(|o| o.champion == SYNDRA).expect("a champion that is not the player's");
        assert!(syndra.matchup.is_some(), "with its matchup into the laner: {syndra:?}");
        assert!(a.odds.iter().any(|o| o.champion == AHRI), "the player's own included");
        assert_eq!(a.choices.iter().find(|c| c.0.champion == YASUO).unwrap().0.matchup.map(|m| (m.games, m.wins)), Some((1800, 900)), "nothing is saved for Yasuo, but Zed's table has him");
        // A second pass asks nothing.
        e.face(true);
        settled(&e);
        assert_eq!(log.lock().unwrap().len(), 2);
        // Going through champions that aren't yours, each has its number before its own guide is there.
        e.picked(at_mid(GALIO));
        assert_eq!(advice(&e).versus.as_ref().and_then(|v| v.matchup).map(|m| (m.games, m.wins)), Some((2000, 1200)));
        settled(&e);
        assert_eq!(advice(&e).versus.as_ref().and_then(|v| v.matchup).map(|m| (m.games, m.wins)), Some((2000, 1200)), "its own guide has nobody in it");
    }

    #[test]
    fn a_champion_is_looked_up_by_itself_unless_an_enemy_is_named() {
        let d = home("alone");
        let (url, log) = opponents();
        let e = against(&d, &url);
        e.lock().view.phase = Phase::Idle;
        e.browse(266, "mid", 0);
        let v = settled(&e);
        assert_eq!(*log.lock().unwrap(), ["build", "lanes", "guide"], "whom it beats comes along");
        assert!(v.advice.versus.is_none() && v.advice.enemies.is_empty() && v.advice.tables.contains_key(&266) && v.build.is_some());
        e.browse(266, "mid", 238);
        let v = settled(&e);
        assert_eq!((v.advice.versus.as_ref().map(|v| v.enemy), v.advice.enemies.first()), (Some(238), Some(&238)));
        // And back to the champion, from what's saved.
        let asked = log.lock().unwrap().len();
        e.browse(266, "mid", 0);
        assert!(settled(&e).advice.versus.is_none() && log.lock().unwrap().len() == asked);
    }

    #[test]
    fn looking_someone_up_leaves_the_draft_as_it_is() {
        let d = home("book");
        let (url, _) = opponents();
        let e = against(&d, &url);
        e.picked(mid());
        e.drafted(with_others(&[238]), Board::default());
        settled(&e);
        let about = |v: &View| (v.phase, v.look, v.pick.champion, v.position.clone(), v.advice.enemies.clone());
        let before = about(&e.lock().view);
        let b = e.book(|_| {});
        let foes = e.lock().view.advice.enemies.clone();
        b.look_up(&e, 103, "mid", 238, foes);
        let v = settled(&b);
        assert_eq!((v.phase, v.look, v.pick.champion, v.advice.versus.as_ref().map(|v| v.enemy)), (Phase::Idle, Look::Browse, 103, Some(238)));
        assert_eq!({ let mut all = v.advice.enemies.clone(); all.sort(); all }, [64, 122, 238], "the ones who are really there");
        assert!(v.build.is_some() && v.note.is_none());
        // Somebody not in this draft, by themselves; then back to the first as it was, with the other enemy it was seen against.
        b.look_up(&e, 266, "mid", 0, vec![]);
        assert!(settled(&b).advice.enemies.is_empty());
        b.reopen(v, 122);
        let v = settled(&b);
        assert_eq!((v.pick.champion, v.position.as_str(), v.advice.versus.as_ref().map(|v| v.enemy)), (103, "mid", Some(122)));
        settled(&e);
        assert_eq!(about(&e.lock().view), before);
        // In ARAM it's that build, and nobody to face.
        e.lock().view.mode = "aram".into();
        b.look_up(&e, 103, "", 0, vec![]);
        let v = settled(&b);
        assert!(v.mode == "aram" && v.build.is_some() && v.advice.versus.is_none() && v.advice.enemies.is_empty());
    }

    #[test]
    fn saying_who_you_face_wins_until_they_swap_away() {
        let (url, _) = opponents();
        let e = against(&home("chosen"), &url);
        e.picked(mid());
        e.drafted(with_others(&[238, 103]), Board::default());
        settled(&e);
        e.set_enemy(103);
        settled(&e);
        let v = e.versus().unwrap();
        // 50 games are shown but never judged.
        assert_eq!((v.enemy, v.tip.clone(), v.matchup.unwrap().verdict), (103, None, None));
        e.drafted(with_others(&[238]), Board::default());
        settled(&e);
        assert_eq!(e.versus().unwrap().enemy, 238);
    }

    /// Yasuo and Sylas both play mid, and elsewhere.
    #[test]
    fn a_guess_shows_the_chances_and_changes_nothing_in_the_build() {
        const SYLAS: i64 = 517;
        let d = home("unclear");
        let log = Arc::new(Mutex::new(vec![]));
        let e = mids(&d, &real(log.clone()));
        let st = e.lock().view.statics.clone().unwrap();
        for (me, them) in [(AHRI, SYNDRA), (AHRI, YASUO), (AHRI, GALIO), (YASUO, AHRI)] { e.ask_guide(&st, me, them, 1, Instant::now() + Duration::from_secs(5)).unwrap() }
        e.picked(Pick { locked: true, ..at_mid(AHRI) });
        e.drafted(vec![], Board::default());
        let before = settled(&e);
        assert!(before.advice.chances.is_empty() && before.advice.choices.iter().any(|c| c.0.blind.is_some()));
        e.drafted(vec![YASUO, SYLAS], Board::default());
        let v = settled(&e);
        let a = &v.advice;
        assert!(a.versus.is_none() && a.good.is_empty() && a.pages.is_empty() && a.late.is_none(), "{:?}", a.chances);
        assert_eq!(v.shown(), before.shown(), "the build is still the one for anyone");
        assert_eq!(a.chances.iter().map(|c| c.0).collect::<std::collections::HashSet<_>>(), [YASUO, SYLAS].into());
        assert!(a.chances[0].1 >= a.chances[1].1 && a.chances.iter().map(|c| c.1).sum::<f64>() < 1.0 && a.chances[0].1 < 0.8);
        assert!(!a.choices.is_empty() && a.choices.iter().all(|c| c.0.matchup.is_none()), "no verdict into someone who may not be there");
        assert_eq!(plan_of(&v).enemy, 0);
        // Pressing one settles it, and the items for them follow.
        e.set_enemy(YASUO);
        let a = advice(&e);
        assert_eq!((a.versus.as_ref().unwrap().enemy, a.chances.len()), (YASUO, 0));
        assert!(!a.pages.is_empty());
        // They only hovered: back to nobody.
        e.drafted(vec![], Board::default());
        let a = advice(&e);
        assert!(a.versus.is_none() && a.chances.is_empty() && a.pages.is_empty());
    }

    #[test]
    fn opened_during_a_game_without_a_known_opponent_nobody_is_named() {
        let d = home("resume-unclear");
        save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
        let e = with(&d, DEAD, false);
        e.lock().view.phase = Phase::Game;
        Plan { champion: 266, lane: "top".into(), enemy: 0, foes: vec![268, 270], ..Default::default() }.save(&d);
        e.resume();
        let i = e.lock();
        assert_eq!((i.chosen_enemy, i.enemies.as_slice()), (None, &[268, 270][..]));
    }

    #[test]
    fn no_matchup_means_no_fuss() {
        // OP.GG down: the build's note is all there is, and it doesn't keep asking.
        let (url, count) = fake(|_| (500, "", String::new()));
        let d = home("quiet");
        save_old(&d, &key(266, "ranked", "mid"), "16.24.1", AATROX, 60);
        let e = against(&d, &url);
        e.picked(mid());
        e.drafted(vec![238], Board::default());
        let v = settled(&e);
        assert_eq!((v.build.is_some(), v.note, e.versus()), (true, None, None));
        assert_eq!(count.load(SeqCst), 1);
        // ARAM has no lanes.
        e.lock().view.mode = "aram".into();
        e.drafted(vec![238, 103], Board::default());
        settled(&e);
        assert_eq!(count.load(SeqCst), 1);
    }

    /// Real OP.GG answers for Ahri and Yasuo in mid, with real lanes, and an empty one for anything else.
    fn real(log: Arc<Mutex<Vec<String>>>) -> String {
        let guides: Value = serde_json::from_str(include_str!("../tests/guides.json")).unwrap();
        serve(move |_, body| {
            let v: Value = serde_json::from_str(body).unwrap_or_default();
            let a = &v["params"]["arguments"];
            let name = |k: &str| a[k].as_str().unwrap_or("").to_lowercase();
            let pair = format!("{}-{}", name("my_champion"), name("opponent_champion"));
            log.lock().unwrap().push(if pair == "-" { v["params"]["name"].to_string() } else { pair.clone() });
            // Another enemy gets the same table without items of its own.
            let text = if pair == "-" { AATROX.to_string() } else { guides.get(&pair).or(guides.get("yasuo-ahri").filter(|_| pair.starts_with("yasuo"))).map_or("{}".into(), Value::to_string) };
            (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
        })
    }

    const AHRI: i64 = 103;
    const YASUO: i64 = 157;
    const ZED: i64 = 238;
    const SYNDRA: i64 = 134;
    const GALIO: i64 = 3;
    const KATARINA: i64 = 55;

    /// Ahri and Yasuo are this player's mids, and today's lanes are saved.
    fn mids(home: &std::path::Path, url: &str) -> Arc<Engine> {
        let v: Value = serde_json::from_str(include_str!("../tests/drafts.json")).unwrap();
        save_old(home, "lanes", "16.24.1", &v["lanes"].to_string(), 60);
        for c in [AHRI, YASUO] { save_old(home, &key(c, "ranked", "mid"), "16.24.1", AATROX, 60) }
        let e = engine(home, url);
        let champions = [(AHRI, "Ahri"), (YASUO, "Yasuo"), (ZED, "Zed"), (SYNDRA, "Syndra"), (GALIO, "Galio")].map(|(c, n)| (c, (n.to_string(), String::new()))).into();
        let st = Statics { version: "16.24.1".into(), champions, ..Default::default() };
        let _ = st.item_tags.set([(3157, vec!["Armor".to_string()]), (3047, vec!["Armor".into(), "Boots".into()])].into());
        { let mut i = e.lock(); i.view.statics = Some(Arc::new(st)); i.pool = vec![(YASUO, "mid".into()), (AHRI, "mid".into()), (266, "top".into())] }
        e
    }

    fn at_mid(champion: i64) -> Pick { Pick { position: "mid".into(), ..pick(champion) } }
    fn advice(e: &Engine) -> Arc<Advice> { settled(e).advice }

    #[test]
    fn a_whole_draft_from_bans_to_items_for_this_enemy() {
        let d = home("draft");
        let log = Arc::new(Mutex::new(vec![]));
        let e = mids(&d, &real(log.clone()));
        let st = e.lock().view.statics.clone().unwrap();
        let until = || Instant::now() + Duration::from_secs(5);
        for (me, them) in [(AHRI, SYNDRA), (AHRI, YASUO), (AHRI, GALIO), (YASUO, AHRI)] { e.ask_guide(&st, me, them, 1, until()).unwrap() }
        for id in 1..4 { history::add(&d, history::Game { id, at: 1, champion: AHRI, lane: "mid".into(), enemy: ZED, won: id == 1, ..Default::default() }); }
        // Banning, nothing hovered: what beat this player comes first, with why.
        e.picked(at_mid(0));
        e.drafted(vec![], Board { banning: true, ..Default::default() });
        let a = advice(&e);
        assert_eq!(a.bans[0], Ban { champion: ZED, why: picks::Why::BeatYou { lost: 2, games: 3 } });
        assert!(a.banning && a.bans.len() > 1);
        // Ahri is the safe early pick; Yasuo is better picked late. Aatrox is a top laner.
        assert_eq!(a.choices.iter().map(|c| c.0.champion).collect::<Vec<_>>(), [AHRI, YASUO]);
        e.picked(at_mid(YASUO));
        assert_eq!(advice(&e).late, Some(AHRI));
        // Zed shows up: verdicts instead of guesses, and nothing left to say about picking late.
        e.drafted(with_others(&[ZED]), Board { taken: vec![ZED], ..Default::default() });
        let a = advice(&e);
        assert!(a.late.is_none() && a.bans.is_empty() && a.choices.iter().all(|c| c.0.blind.is_none()));
        assert_eq!(a.choices.iter().find(|c| c.0.champion == AHRI).unwrap().1, Record { wins: 1, losses: 2 });
        // Ahri it is. Zhonya's is bought more into Zed than into the other three. So are Steelcaps, but this build has them.
        e.picked(Pick { locked: true, ..at_mid(AHRI) });
        let a = advice(&e);
        assert_eq!(a.good.iter().map(|g| (g.item, g.reason)).collect::<Vec<_>>(), [(3157, Some(counter::Reason::Armour))]);
        assert!(a.compared && a.pages.len() >= 2 && a.pages[0].primary[0] == 8112);
        assert_eq!((a.team.physical, a.record), (3, Record { wins: 1, losses: 2 }));
        assert!(a.versus.as_ref().unwrap().tip.as_ref().unwrap().contains("Charm"));
        cache::save(&d, "pool", "16.24.1", &json!([(AHRI, "mid")]).to_string());
        e.know(|m| m.name = "Me".into());
        e.list_ready();
        assert!(!e.lock().view.recent.is_empty());
        let you = e.lock().view.you.clone();
        assert_eq!((you.form.len(), you.hard.len(), you.me.name.as_str()), (3, 0, "Me"));
        assert!(e.forget());
        assert!(e.lock().view.recent.is_empty() && e.lock().view.you.records.is_empty() && e.lock().view.you.me == Me::default(), "gone from the first screen too");
        assert!(!d.join(me::FILE).exists());
        assert_eq!(e.lock().view.you.hard.first().map(|h| h.1 > 0), Some(true), "without games, whom your champion does badly against");
        assert_eq!(advice(&e).record, Record::default());
        // The next game against Zed asks for nothing. The laner's table is saved too, so the whole role's odds need none.
        save_old(&d, &counters_key(ZED, 1), "16.24.1", &matchup::save_counters(&[(AHRI, 2_000, 900), (YASUO, 2_000, 1_000)]), 60);
        let asked = log.lock().unwrap().len();
        let e = mids(&d, &real(log.clone()));
        e.picked(at_mid(AHRI));
        e.drafted(with_others(&[ZED]), Board::default());
        assert_eq!(advice(&e).good.len(), 1);
        assert_eq!(log.lock().unwrap().len(), asked);
    }

    #[test]
    fn banned_taken_and_locked_away_champions_leave_the_list() {
        let e = mids(&home("gone"), DEAD);
        e.picked(at_mid(0));
        let list = |e: &Engine| advice(e).choices.iter().map(|c| c.0.champion).collect::<Vec<_>>();
        assert_eq!(list(&e), [YASUO, AHRI], "nothing known: the player's own order");
        e.drafted(vec![], Board { banned: vec![YASUO], ..Default::default() });
        assert_eq!(list(&e), [AHRI]);
        e.lock().pickable = Some(vec![YASUO]);
        e.drafted(vec![], Board::default());
        assert_eq!(list(&e), [YASUO]);
    }

    #[test]
    fn matchups_are_ready_before_the_first_pick() {
        let d = home("study");
        let log = Arc::new(Mutex::new(vec![]));
        let e = mids(&d, &real(log.clone()));
        e.lock().view.phase = Phase::Idle;
        let pool = [(AHRI, "mid".to_string()), (YASUO, "mid".into())];
        e.study_pool(&pool, "16.24.1", Duration::ZERO, &|| true).unwrap();
        let asked = log.lock().unwrap().clone();
        assert!(asked.len() <= 8 && asked.iter().any(|a| a.starts_with("ahri-")) && asked.iter().any(|a| a.starts_with("yasuo-")), "{asked:?}");
        e.study_pool(&pool, "16.24.1", Duration::ZERO, &|| true).unwrap();
        assert_eq!(log.lock().unwrap().len(), asked.len(), "everything is there");
        cache::save(&d, "pool", "16.24.1", &json!(pool).to_string());
        e.list_ready();
        let ready = e.lock().view.ready.clone();
        let spread = |c| ready.iter().find(|r| r.0 == c).unwrap().2.as_ref().unwrap().spread;
        assert!(spread(AHRI) < 1.7 && spread(YASUO) > 2.2);
        // A game or champ select stops it.
        e.study_pool(&[(GALIO, "mid".into())], "16.24.1", Duration::ZERO, &|| false).unwrap();
        assert_eq!(log.lock().unwrap().len(), asked.len());
    }

    #[test]
    fn a_rank_with_too_few_games_gives_way_to_a_wider_one() {
        let d = home("rank");
        let few = AATROX.replace("32980,16124", "41,24");
        let url = serve(move |_, body| (200, "", json!({"result": {"content": [{"text": if body.contains("silver") { few.clone() } else { AATROX.into() }}]}}).to_string()));
        let e = engine(&d, &url);
        { let mut i = e.lock(); i.settings.rank = Rank::Mine; i.tier = Some("silver") }
        e.picked(pick(266));
        let b = settled(&e).build.unwrap();
        assert_eq!((b.rank.as_str(), b.rune_games), ("Emerald+, not enough Silver games", 32980));
        assert_eq!(e.saved(266, "ranked", "top").unwrap().build, *b, "the same from disk");
        // Unranked players get everyone's games.
        e.lock().tier = None;
        assert_eq!((e.tier("ranked"), e.tier("aram")), ("all", TIER));
    }

    #[test]
    fn another_rune_page_is_imported_at_once_and_only_the_page() {
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 3);
        let (e, _) = lock_in(&home("page"), &lcu);
        c.lock().unwrap().spells = json!("their own");
        let p = Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8140, 8106], secondary: vec![8210, 8237], shards: vec![5008, 5008, 5001], games: 300, wins: 150 };
        e.set_page(Some(p));
        // The new page is there a moment before the old one goes.
        until("only the new page is there", || { let c = c.lock().unwrap(); c.names().len() == 2 && c.pages.last().unwrap()["selectedPerkIds"][0] == 8112 });
        let c = c.lock().unwrap();
        assert_eq!(c.pages.last().unwrap()["selectedPerkIds"][0], 8112);
        assert_eq!((c.names(), &c.spells), (vec!["Mine", TITLE], &json!("their own")));
    }

    #[test]
    fn a_style_brings_its_runes_and_items_and_is_there_again_next_game() {
        const KAYN: i64 = 141;
        let d = home("style");
        let (g, t) = (crate::matchup::Guide::read(styles::KAYN).unwrap(), styles::KAYN);
        let extra = Extra { tip: g.tip, buys: counter::buys(t).unwrap(), pages: counter::pages(t), slots: styles::slots(t), firsts: styles::firsts(t) };
        cache::save(&d, &guide_key(KAYN, 64, draft::lane("jungle").unwrap()), "16.24.1", &extra.save());
        let game = || { let e = engine(&d, DEAD); { let mut i = e.lock();
            (i.view.phase, i.view.mode, i.view.position) = (Phase::Select, "ranked".into(), "jungle".into());
            i.view.pick = Pick { champion: KAYN, position: "jungle".into(), ..Default::default() };
            i.view.build = Some(Arc::new(Build { primary: vec![8128], core: vec![6699, 3071, 6333], spells: vec![4, 11], ..Default::default() })) }
            e };
        let e = game();
        e.advise();
        let v = e.lock().view.clone();
        assert_eq!((v.advice.styles.len(), v.style.is_none(), v.shown().unwrap().core), (2, true, vec![6699, 3071, 6333]), "popular until you choose");
        e.set_style(Some(v.advice.styles[1].clone()));
        let e = game();
        e.advise();
        let b = e.lock().view.shown().unwrap();
        assert_eq!((b.primary[0], b.core, b.boots, b.spells), (8010, vec![6692, 3071, 6333], vec![3047], vec![4, 11]));
        e.set_style(None);
        e.advise();
        assert!(e.lock().view.style.is_none(), "back to popular, and it stays that way");
    }

    /// Real numbers for Katarina into Ahri: ability power with Electrocute, attack speed with Conqueror.
    #[test]
    fn another_rune_page_brings_the_items_that_go_with_it() {
        let d = home("runes-items");
        let page = |key, sub, games| Page { sub_style: sub, primary: vec![key, 9111, 9104, 8014], games, wins: games / 2, ..Default::default() };
        let pages = vec![page(8112, 8000, 1673), page(8010, 8100, 420)];
        let slots = vec![vec![(3100, 4549), (6672, 1401), (3146, 970)], vec![(4645, 4208), (3153, 645), (3302, 589)], vec![(3157, 1645), (3089, 1028), (3302, 448), (6333, 325)]];
        let buys = [(3020, 4720), (3008, 523)].map(|(item, games)| counter::Buy { item, games, share: 0.5 }).to_vec();
        cache::save(&d, &guide_key(KATARINA, AHRI, draft::lane("mid").unwrap()), "16.24.1", &Extra { tip: String::new(), buys, pages: pages.clone(), slots, firsts: vec![] }.save());
        let game = || { let e = mids(&d, DEAD); { let mut i = e.lock();
            (i.view.phase, i.view.mode, i.view.position, i.chosen_enemy, i.enemies) = (Phase::Select, "ranked".into(), "mid".into(), Some(AHRI), vec![AHRI]);
            i.versus = Some(Arc::new(Versus { enemy: AHRI, matchup: None, tip: None }));
            i.view.pick = Pick { champion: KATARINA, ..at_mid(KATARINA) };
            i.view.build = Some(Arc::new(Build { primary: vec![8112], core: vec![3100, 4645, 3157], boots: vec![3020], ..Default::default() })) }
            e.advise();
            e };
        let e = game();
        let v = e.lock().view.clone();
        assert_eq!((v.shown().unwrap().core, v.signs(&[None, Some(pages[0].clone())]), v.signs(&[None, Some(pages[1].clone())])), (vec![3100, 4645, 3157], None, Some(vec![3100, 6672])));
        assert_eq!(v.slots()[1].iter().map(|x| x.0).collect::<Vec<_>>(), [4645], "the other build's items can't take its place");
        // Her builds have names, and what's offered beside each step belongs to the one chosen.
        let on_hit = v.advice.styles[1].clone();
        let v = View { style: Some(on_hit), build: Some(Arc::new(Build { starter: vec![1056, 2003], ..v.build.as_deref().unwrap().clone() })), ..v };
        assert_eq!((v.style.as_ref().unwrap().name, v.shown().unwrap().starter[0]), ("On-hit", 1055), "Doran's Blade with Conqueror");
        assert_eq!(v.slots()[1].iter().map(|x| x.0).collect::<Vec<_>>(), [3153, 3302]);
        e.set_item(4645, 3089);
        e.set_page(Some(pages[1].clone()));
        let b = e.lock().view.shown().unwrap();
        assert_eq!((b.primary[0], &b.core[..2], b.boots[0]), (8010, &[6672, 3153][..], 3008), "and nothing left of what was swapped before");
        assert_eq!(game().lock().view.shown().unwrap().core, b.core, "there again next game");
        e.set_page(None);
        assert_eq!(e.lock().view.shown().unwrap().core, [3100, 4645, 3157]);
    }

    #[test]
    fn the_result_is_kept_with_the_enemy_worked_out_in_champ_select() {
        let d = home("result");
        let (lcu, c) = Client::start(vec![], 3);
        let e = mids(&d, DEAD);
        e.picked(Pick { locked: true, ..at_mid(AHRI) });
        e.drafted(with_others(&[ZED]), Board::default());
        e.phase(&lcu, "InProgress");
        // The tray, a new process, sees the game end.
        c.lock().unwrap().eog = json!({"gameId": 77, "gameMode": "CLASSIC", "localPlayer": {"championId": AHRI, "detectedTeamPosition": ""},
            "teams": [{"isPlayerTeam": true, "isWinningTeam": true, "players": [{"championId": AHRI}]}, {"isPlayerTeam": false, "isWinningTeam": false, "players": [{"championId": ZED}]}]});
        // And has seen the first item during it.
        let mut p: Value = serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
        p["first"] = json!([3118, 640]);
        std::fs::write(d.join("playing.json"), p.to_string()).unwrap();
        let e = mids(&d, DEAD);
        e.result(&lcu);
        e.result(&lcu);
        let g = history::load(&d);
        assert_eq!(g[0].first, Some((3118, 640)));
        assert_eq!(g.iter().map(|g| (g.champion, g.lane.as_str(), g.enemy, g.won, g.keystone)).collect::<Vec<_>>(), [(AHRI, "mid", ZED, true, 8010)]);
    }

    /// Between games, with Aatrox top and jungle saved, and a Swiftplay lobby with him in both.
    fn swift(home: &std::path::Path, lcu: &Lcu) -> Arc<Engine> {
        for lane in ["top", "jungle"] { save_old(home, &key(266, "ranked", lane), "16.24.1", AATROX, 60) }
        let e = with(home, DEAD, false);
        { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.flow = "Lobby".into(); i.view.phase = Phase::Idle; i.settings = Settings { runes: true, items: true, spells: true, ..i.settings } }
        e
    }
    fn swift_lobby(two: &Value) -> Value { json!({"gameConfig": {"queueId": 480, "gameMode": "SWIFTPLAY"}, "localMember": {"playerSlots": two}}) }

    #[test]
    fn both_swiftplay_champions_are_filled_in_the_lobby_and_your_changes_stay() {
        use crate::lcu::tests::slot;
        let (d, (lcu, c)) = (home("swiftplay"), Client::start(vec![], 3));
        let two = json!([slot(266, "TOP", &[1], (4, 14)), slot(266, "JUNGLE", &[2], (4, 11))]);
        c.lock().unwrap().two = two.clone();
        let e = swift(&d, &lcu);
        e.lobby(&json!({"gameConfig": {"queueId": 420, "gameMode": "CLASSIC"}, "localMember": {"playerSlots": two}}));
        assert!(e.lock().view.look == Look::No && e.lock().view.two.is_empty(), "a ranked lobby has no champions");
        e.lobby(&swift_lobby(&two));
        until("both are filled", || d.join(SLOTS).exists());
        let there = c.lock().unwrap().two.clone();
        let perks = |v: &Value| lcu::ids(&serde_json::from_str::<Value>(v["perks"].as_str().unwrap()).unwrap()["perkIds"]);
        assert_eq!((perks(&there[0]), perks(&there[1])), (AATROX_RUNES.to_vec(), AATROX_RUNES.to_vec()));
        let sets = c.lock().unwrap().sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(sets, ["My set", "Hexlite: Champ 266 Top", "Hexlite: Champ 266 Jungle"]);
        until("it says so", || e.lock().view.note == Some((true, "Runes and spells imported".into())));
        let v = e.lock().view.clone();
        assert_eq!((v.look, v.two.len(), v.position.as_str()), (Look::Lobby, 2, "top"));
        // League says what we put there, and then the player changes the jungler's.
        let mut now = there.clone();
        now[1] = slot(266, "JUNGLE", &[5], (4, 11));
        c.lock().unwrap().two = now.clone();
        e.lobby(&swift_lobby(&now));
        e.fill_now(false).unwrap();
        assert_eq!(c.lock().unwrap().two[1], now[1], "the player's own");
        e.show_slot(266, "jungle");
        e.fill_now(false).unwrap();
        assert_eq!((c.lock().unwrap().two[1].clone(), e.lock().view.note.clone()), (now[1].clone(), None));
        e.fill_now(true).unwrap();
        assert_eq!(perks(&c.lock().unwrap().two[1]), AATROX_RUNES, "asked for");
        // Another queue: they're gone from the window.
        e.lobby(&Value::Null);
        assert!(e.lock().view.look == Look::No && e.lock().view.two.is_empty() && !d.join(SLOTS).exists());
    }

    #[test]
    fn a_swiftplay_game_gets_the_plan_for_the_champion_and_lane_dealt() {
        use crate::lcu::tests::slot;
        let (d, (lcu, c)) = (home("dealt"), Client::start(vec![], 3));
        let two = json!([slot(266, "TOP", &[1], (4, 14)), slot(266, "JUNGLE", &[2], (4, 11))]);
        let v: Value = serde_json::from_str(include_str!("../tests/drafts.json")).unwrap();
        save_old(&d, "lanes", "16.24.1", &v["lanes"].to_string(), 60);
        c.lock().unwrap().two = two.clone();
        let e = swift(&d, &lcu);
        e.lobby(&swift_lobby(&two));
        until("both are filled", || d.join(SLOTS).exists());
        e.phase(&lcu, "ChampSelect");
        assert!(e.lock().view.phase == Phase::Idle, "there's nothing to pick in it");
        let who = |id: &str, champion: i64, lane: &str| json!({"puuid": id, "championId": champion, "selectedPosition": lane});
        c.lock().unwrap().flow = json!({"gameData": {"teamOne": [who("a", 64, "JUNGLE"), who("b", 122, "TOP"), who("c", ZED, "MIDDLE")], "teamTwo": [who("me", 266, "JUNGLE")]}});
        e.phase(&lcu, "InProgress");
        until("it's known who plays what", || Plan::load(&d).is_some_and(|p| p.enemy > 0));
        let p = Plan::load(&d).unwrap();
        assert_eq!((p.champion, p.lane.as_str(), p.enemy, p.foes.len()), (266, "jungle", 64, 3));
        let note: Value = serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
        assert_eq!((&note["lane"], &note["enemy"]), (&json!("jungle"), &json!(64)));
        e.phase(&lcu, "EndOfGame");
        assert!(e.lock().slots.is_empty() && e.lock().view.two.is_empty());
    }

    #[test]
    fn autofilled_support_gets_picks_and_bans_and_what_every_support_buys() {
        let e = mids(&home("autofill"), DEAD);
        let support = |champion| Pick { position: "support".into(), ..pick(champion) };
        e.lock().played = HashMap::from([(99, 40)]);
        e.picked(support(0));
        e.drafted(vec![], Board { banning: true, ..Default::default() });
        let a = advice(&e);
        assert!(a.filled && a.choices.len() == 5 && !a.bans.is_empty(), "{:?}", a.bans);
        assert!(a.bans.iter().all(|b| matches!(b.why, picks::Why::Strong { .. })), "there's nothing of your own to go by");
        assert!(a.bans.iter().all(|b| a.choices.iter().all(|c| c.0.champion != b.champion)), "nobody is offered and banned at once");
        assert!(a.choices.iter().all(|c| ![AHRI, YASUO].contains(&c.0.champion)), "your mids aren't supports");
        // World Atlas is in no list, and every support has it.
        let v = View { pick: support(266), position: "support".into(), build: Some(Arc::new(Build { starter: vec![2003], ..Default::default() })), ..e.lock().view.clone() };
        assert_eq!((v.shown().unwrap().starter, v.quest().is_some()), (vec![counter::ATLAS, 2003], true));
        let v = View { position: "mid".into(), ..v };
        assert_eq!((v.shown().unwrap().starter, v.quest()), (vec![2003], None));
    }

    #[test]
    fn autofill_picks_come_with_their_numbers_and_builds_and_each_is_asked_for_once() {
        const TWO: [i64; 2] = [SYNDRA, GALIO];
        let (url, count) = fake(|n| (200, "", if n % 2 == 0 { json!({"data": {"counters": [{"champion_id": ZED, "play": 1000, "win": 510}]}}).to_string() } else { AATROX.into() }));
        let e = mids(&home("autofill-study"), &url);
        // Yours are for top, and these two are the mids you've played before.
        { let mut i = e.lock(); i.pool = vec![(266, "top".into())]; i.pickable = Some(TWO.to_vec()); i.played = TWO.map(|c| (c, 20)).into() }
        e.picked(at_mid(0));
        e.drafted(vec![], Board::default());
        until("both have a build", || e.lock().view.advice.builds.len() == 2);
        let a = advice(&e);
        assert!(a.filled && TWO.iter().all(|c| a.tables.contains_key(c)));
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(count.load(SeqCst), 4);
    }

    #[test]
    fn in_a_bot_lane_the_partner_is_known_and_goes_into_the_plan() {
        const JINX: i64 = 222;
        const CAITLYN: i64 = 51;
        const LEONA: i64 = 89;
        let d = home("partner");
        let e = mids(&d, DEAD);
        save_old(&d, &key(JINX, "ranked", "adc"), "16.24.1", AATROX, 60);
        e.picked(Pick { position: "adc".into(), ..pick(JINX) });
        e.drafted(with_others(&[LEONA]), Board::default());
        let a = advice(&e);
        assert_eq!((a.versus.as_ref().map(|v| v.enemy), a.partner), (None, Some(LEONA)), "the support shows first");
        e.drafted(with_others(&[LEONA, CAITLYN]), Board::default());
        let v = settled(&e);
        assert_eq!((v.advice.versus.as_ref().map(|v| v.enemy), v.advice.partner), (Some(CAITLYN), Some(LEONA)));
        let p = plan_of(&v);
        assert_eq!((p.enemy, p.partner), (CAITLYN, LEONA));
    }

    #[test]
    fn camp_timers_that_are_off_can_be_turned_on() {
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().settings = json!({"HUD": {"MinimapEnableAllTimers": false}});
        let e = with(&home("timers"), DEAD, false);
        e.lock().lcu = Some(lcu);
        e.look_at_timers();
        until("they're off", || e.lock().view.timers == Some(Timers::Off));
        e.show_timers();
        until("they're on", || e.lock().view.timers == Some(Timers::On));
        assert_eq!(c.lock().unwrap().settings["HUD"]["MinimapEnableAllTimers"], true);
    }

    const TITLE: &str = "Hexlite: Champ 266 Top";
    const AATROX_RUNES: [i64; 9] = [8010, 9111, 9105, 8299, 8453, 8473, 5008, 5008, 5001];

    /// Locked in on Aatrox with a fresh saved build, so no OP.GG is needed.
    fn lock_in(home: &std::path::Path, lcu: &Lcu) -> (Arc<Engine>, View) {
        save_old(home, &key(266, "ranked", "top"), "16.24.1", AATROX, 60);
        let e = engine(home, DEAD);
        { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.settings = Settings { runes: true, items: true, spells: true, popup: false, show: false, ..Settings::default() } }
        e.picked(Pick { locked: true, ..pick(266) });
        until("the import is over", || e.lock().view.note.is_some());
        let v = e.lock().view.clone();
        (e, v)
    }

    #[test]
    fn a_rune_page_the_player_changed_is_kept_until_they_ask() {
        let (d, (lcu, c)) = (home("edited"), Client::start(vec![page(1, "Mine", &[7])], 3));
        assert_eq!(lock_in(&d, &lcu).1.note, Some((true, "Runes, items and spells imported".into())));
        c.lock().unwrap().pages[1]["selectedPerkIds"][1] = json!(9999);
        // The same champion in the next game, in a new process.
        let (e, v) = lock_in(&d, &lcu);
        assert_eq!(v.note, Some((true, "Items and spells imported. Kept your changes to the rune page".into())));
        assert_eq!(c.lock().unwrap().pages[1]["selectedPerkIds"][1], 9999);
        // Choosing a rune page in hexlite means it.
        e.import(Import::Runes);
        assert_eq!(c.lock().unwrap().pages.last().unwrap()["selectedPerkIds"], json!(AATROX_RUNES));
        assert_eq!(c.lock().unwrap().names(), ["Mine", TITLE]);
    }

    fn until(what: &str, ok: impl Fn() -> bool) {
        for _ in 0..200 { if ok() { return } std::thread::sleep(Duration::from_millis(10)) }
        panic!("never happened: {what}");
    }

    #[test]
    fn runes_asked_for_again_go_in_even_when_the_first_try_fails() {
        let (d, (lcu, c)) = (home("again"), Client::start(vec![], 3));
        lock_in(&d, &lcu);
        c.lock().unwrap().pages[0]["selectedPerkIds"][1] = json!(9999);
        let (e, v) = lock_in(&d, &lcu);
        assert!(v.note.unwrap().1.contains(KEPT));
        c.lock().unwrap().no_runes = true;
        e.import_again();
        until("the failure is said", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
        std::thread::sleep(RETRY * 2); // Failed again by itself, and still not forgotten.
        c.lock().unwrap().no_runes = false;
        until("the page is back", || c.lock().unwrap().pages.last().unwrap()["selectedPerkIds"] == json!(AATROX_RUNES));
        until("and it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
        // From here on their changes count again.
        c.lock().unwrap().pages.last_mut().unwrap()["selectedPerkIds"][1] = json!(9999);
        e.import(Import::Auto);
        assert!(e.lock().view.note.as_ref().unwrap().1.contains(KEPT));
    }

    #[test]
    fn items_that_failed_are_not_forgotten_when_only_runes_go_in() {
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().no_items = true;
        let (e, v) = lock_in(&home("items-later"), &lcu);
        assert_eq!(v.note, Some((false, "Runes and spells imported. Couldn't import items: League client: Item sets down".into())));
        e.import(Import::Runes);
        assert_eq!(e.lock().view.note, Some((false, "Runes imported. Couldn't import items: League client: Item sets down".into())));
        c.lock().unwrap().no_items = false;
        until("the items arrive", || c.lock().unwrap().sets["itemSets"].as_array().unwrap().len() == 2);
        until("and it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    }

    #[test]
    fn when_runes_fail_the_note_says_what_did_work() {
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().no_runes = true;
        let (_, v) = lock_in(&home("half"), &lcu);
        assert_eq!(v.note, Some((false, "Items and spells imported. Couldn't import runes: League client: Perks service down".into())));
        assert_eq!(c.lock().unwrap().sets["itemSets"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn runes_arrive_by_themselves_once_there_is_room() {
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 1);
        let (e, v) = lock_in(&home("retry"), &lcu);
        assert!(!v.note.unwrap().0);
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(c.lock().unwrap().names(), ["Mine"]);
        c.lock().unwrap().slots = 2; // The player made room.
        until("the page is there", || c.lock().unwrap().names() == ["Mine", TITLE]);
        until("the retries end", || !e.lock().retrying);
        assert!(e.lock().view.note.as_ref().unwrap().0);
    }

    #[test]
    fn a_swap_while_an_import_is_retried_gets_its_runes_too() {
        let (d, (lcu, c)) = (home("retry-swap"), Client::start(vec![page(1, "Mine", &[7])], 1));
        save_old(&d, &key(267, "ranked", "top"), "16.24.1", AATROX, 60);
        let (e, v) = lock_in(&d, &lcu);
        assert!(!v.note.unwrap().0);
        until("it is being retried", || e.lock().retrying);
        e.picked(Pick { locked: true, ..pick(267) });
        until("the new champion has no room either", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
        std::thread::sleep(RETRY * 3);
        c.lock().unwrap().slots = 2;
        until("the new champion's page is there", || c.lock().unwrap().names() == ["Mine", "Hexlite: Champ 267 Top"]);
    }

    #[test]
    fn a_background_refresh_leaves_spells_the_player_picked_alone() {
        let (lcu, c) = Client::start(vec![], 3);
        let (e, _) = lock_in(&home("spells"), &lcu);
        assert_eq!(c.lock().unwrap().spells, json!({"spell1Id": 14, "spell2Id": 4}));
        c.lock().unwrap().spells = json!("their own");
        e.import(Import::Auto);
        assert_eq!(c.lock().unwrap().spells, "their own");
        // Another lane needs other spells.
        e.lock().view.position = "jungle".into();
        e.import(Import::Auto);
        assert_ne!(c.lock().unwrap().spells, "their own");
    }

    #[test]
    fn the_aram_bench_is_compared_and_a_swap_has_its_build_ready() {
        let d = home("bench");
        let aram = |won: &str| AATROX.replace("class Data: ", "class Summary: average_stats\nclass AverageStats: play,win_rate\nclass Data: summary,").replace("Data(CoreItems", &format!("Data(Summary(AverageStats(66384,{won})),CoreItems"));
        let (url, asked) = fake(move |n| (200, "", aram(["0.48", "0.53", "0.51"][n.min(2)])));
        let e = engine(&d, &url);
        e.lock().view.mode = "aram".into();
        let me = Pick { champion: 266, locked: true, ..Default::default() };
        e.picked(me.clone());
        settled(&e);
        assert!(e.lock().view.advice.bench.is_empty(), "nothing to swap with");
        e.drafted(vec![], Board { bench: vec![267, 268], ..Default::default() });
        for _ in 0..400 { if e.lock().view.advice.bench.len() == 3 { break } std::thread::sleep(Duration::from_millis(10)) }
        assert_eq!(e.lock().view.advice.bench, [(267, 66384, 0.53), (268, 66384, 0.51), (266, 66384, 0.48)]);
        settled(&e);
        let before = asked.load(SeqCst);
        assert_eq!(before, 3, "each champion once");
        e.picked(Pick { champion: 267, ..me });
        assert!(e.lock().view.build.is_some(), "shown without asking");
        settled(&e);
        assert_eq!(asked.load(SeqCst), before);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn names_and_messages_read_like_english() {
        for (c, lane, t) in [("Ahri", "mid", "Hexlite: Ahri Mid"), ("Kai'Sa", "adc", "Hexlite: Kai'Sa Bot"), ("Ashe", "aram", "Hexlite: Ashe ARAM")] { assert_eq!(title(c, lane), t) }
        assert_eq!((list(&["runes"]), list(&["runes", "items"]), list(&["runes", "items", "spells"])), ("runes".into(), "runes and items".into(), "runes, items and spells".into()));
    }

    /// Asks OP.GG and Riot for real: `cargo test live -- --ignored --nocapture`
    #[test]
    #[ignore = "uses the network"]
    fn live_builds_are_importable() {
        let e = Engine::start(Settings { runes: false, items: false, spells: false, popup: false, show: false, ..Settings::default() }, false, |_| {});
        let st = e.statics().unwrap();
        st.load_items(e.web());
        for (id, mode, lane) in [(266, "ranked", "top"), (145, "ranked", ""), (20, "ranked", "jungle"), (22, "aram", ""), (555, "ranked", "support")] {
            let (lane, b) = e.refresh(id, mode, lane, &|| true).unwrap();
            let p = perks(&b, &st);
            println!("{} {mode} {lane}: {p:?} {:?} core {:?} late {:?} {}", st.champion(id), b.spells, b.core, b.late, b.max_order());
            assert_eq!(p.len(), 9);
            assert!(p[..6].iter().all(|r| st.runes.contains_key(r)));
            assert!(b.core.iter().chain(&b.starter).chain(&b.boots).all(|&i| st.item(i) != "Item"));
        }
        // Both sides of a matchup count the same games, and each counts its own wins.
        let until = || Instant::now() + Duration::from_secs(5);
        let lanes = Lanes::read(&e.opgg.lanes(until()).unwrap(), |n| st.champion_id(n)).unwrap();
        assert!(lanes.0.len() > 160 && lanes.win_rate(103, 1).is_some(), "{}", lanes.0.len());
        let row = |me, them, id| *e.opgg.guide(me, them, "mid", until()).unwrap().0.counters.iter().find(|c| c.0 == id).unwrap();
        let (ahri, zed) = (row("Ahri", "Zed", 238), row("Zed", "Ahri", 103));
        println!("Ahri into Zed: {ahri:?}, Zed into Ahri: {zed:?}");
        assert!((ahri.1 - zed.1).abs() <= ahri.1 / 50 && (ahri.2 + zed.2 - ahri.1).abs() <= ahri.1 / 50);
        let path = st.item_icon(1055);
        let icon = statics::icon(e.web(), &path).unwrap();
        assert!(icon.starts_with(b"\x89PNG"));
        // Riot says how large an icon is without sending it, which is how the changed ones are found after a patch.
        let other = |path: &str, size| statics::is_other(e.web(), path, size);
        assert_eq!((other(&path, icon.len() as u64), other(&path, 1), other(&st.item_icon(1), 1)), (Ok(false), Ok(true), Ok(true)));
    }
}
