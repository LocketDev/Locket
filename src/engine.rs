//! Watches the League client and tells the window what to show, as `View`s. One file per job in `engine/`; the tests are split the same way.

mod accept;
mod act;
mod advise;
mod browse;
mod builds;
mod demo;
mod import;
mod ready;
mod scout;
mod swiftplay;
mod sync;
#[cfg(test)]
mod tests;
mod view;

pub use demo::{Draft, Step};
pub use import::KEPT;
pub use view::*;
use advise::*;
use import::*;

use crate::ahead;
use crate::cache;
use crate::counter::{self, Good, Page, Team};
use crate::styles::{self, Chosen, Own, Style};
use crate::draft::{self, Act, Board, Lanes, Snag};
use crate::history::{self, Record};
use crate::live::{self, Plan};
use crate::lcu::{self, Fill, Lcu, Pick, Slot, TAG, install_dir};
use crate::players;
use crate::me::{self, Me};
use crate::matchup::{self, Matchup, Versus};
use crate::opgg::{Build, Fail, OpGg, TIER};
use crate::otel::span;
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
/// What Locket put into the two champions of a Swiftplay lobby, for as long as that lobby lasts.
const SLOTS: &str = "slots.json";
/// Another champion this soon after one was asked for: somebody is going through them.
const SOON: Duration = Duration::from_millis(600);
/// On one for this long, somebody may well pick it.
const STAY: Duration = Duration::from_millis(700);
/// Builds kept ready for the champions this player plays.
const READY: usize = 10;

struct Inner {
    view: View,
    settings: Settings,
    lcu: Option<Lcu>,
    map: i64,
    /// The Practice Tool or a custom game, which says nothing about what somebody plays.
    practice: bool,
    /// The lane picked in the window, over the assigned one.
    chosen: Option<String>,
    /// Counts builds asked for; an answer to an older question is dropped.
    asked: u64,
    undone: Undone,
    /// Something of this pick is in League, or the player's own page was left there for it: from then on the choice of runes is only theirs to change.
    landed: bool,
    /// The rune pages as Locket left them in this champ select, and whether somebody is about to look what became of them.
    league: sync::There,
    looking: bool,
    /// Goes up with every change to your own build made here.
    tuned: u64,
    /// The last of them isn't in League yet.
    tuning: bool,
    /// The page title spells were last set for in this champ select.
    spelled: String,
    /// The one thread that asks OP.GG is running, and when it last asked for a build.
    working: bool,
    studying: bool,
    last_ask: Option<Instant>,
    /// How often OP.GG was asked again for the build that's wanted now.
    tries: u32,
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
    /// Counts the matches found, so that an answer meant for one never goes to the next.
    found: u64,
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
    /// Counts the player pages asked for; an answer for an older one is dropped. And the games read for them, by account, in memory only.
    page: u64,
    tracks: HashMap<String, Vec<crate::advice::habits::Track>>,
    /// Somebody is finding out who's in this game, and somebody waits for its window to close.
    meeting: bool,
    holding: bool,
}

impl Inner {
    fn lane(&self) -> String { self.chosen.clone().unwrap_or_else(|| self.view.pick.position.clone()) }
}

fn in_game(phase: &str) -> bool { matches!(phase, "GameStart" | "InProgress" | "Reconnect") }

pub struct Engine {
    inner: Mutex<Inner>,
    /// Held while loading game data; when and why it last failed.
    loading: Mutex<Option<(Instant, String)>>,
    /// What the advice has read from disk and kept parsed, while the files are unchanged.
    parsed: Mutex<Parsed>,
    /// Held while getting today's file of every build; not before this is it asked for again.
    everything: Mutex<Option<Instant>>,
    /// Held while importing, so that the newest build is always written last.
    importing: Mutex<()>,
    web: ureq::Agent,
    opgg: OpGg,
    home: PathBuf,
    #[cfg(test)]
    _keep: Option<cache::tests::Home>,
    /// Whether to look into the lane opponent at all.
    matchups: bool,
    /// What the running game says about itself, and whether its window is open.
    game: live::Client,
    there: fn() -> bool,
    tell: Box<dyn Fn(View) + Send + Sync>,
}

impl Engine {
    /// `window`: somebody looks at it, also before League is open.
    pub fn start(settings: Settings, window: bool, tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let web = statics::web();
        let e = Arc::new(Engine::new(settings, OpGg::new(web.clone()), web, statics::dir(), true, Box::new(tell)));
        // Names and icons are ready before champ select, also on the first run and a new patch.
        let me = e.clone();
        std::thread::spawn(move || {
            me.list_ready();
            // On a slow line the first download can fail, with League open or not. A game isn't the time to try again.
            let s = loop {
                match me.statics() { Ok(s) => break s, Err(_) => std::thread::sleep(STATICS_RETRY) }
                while me.lock().view.phase == Phase::Game { std::thread::sleep(STATICS_RETRY) }
            };
            // Beside the item names, which are larger: with it, a champ select that's already on has its build.
            { let me = me.clone(); std::thread::spawn(move || me.get_everything()); }
            // Without them there are no item names, and no marks over the game.
            while !me.fill_items() {
                std::thread::sleep(STATICS_RETRY);
                while me.lock().view.phase == Phase::Game { std::thread::sleep(STATICS_RETRY) }
            }
            me.change(|_| {});
            // Just installed, or a new patch, and League isn't open yet: the best time there is for pictures. Once it is, they come with your champions' builds.
            if !crate::win::test() && !cfg!(test) {
                let me = me.clone();
                std::thread::spawn(move || {
                    let closed = || me.lock().view.phase == Phase::NoClient;
                    for wait in [5, 60, 300] {
                        std::thread::sleep(Duration::from_secs(wait));
                        if !closed() || me.get_pictures(Duration::from_millis(100), &closed) { return }
                    }
                });
            }
            // With League open they come with your champions' builds. Before that the first screen lists them by lane too.
            while window && me.lock().view.phase == Phase::NoClient && me.known_lanes().is_none_or(|l| !l.1) {
                if me.ask_lanes(&s, Instant::now() + me.opgg.limit).is_ok() { return me.list_ready() }
                std::thread::sleep(STATICS_RETRY);
            }
        });
        let me = e.clone();
        std::thread::spawn(move || me.watch());
        e
    }

    fn new(settings: Settings, opgg: OpGg, web: ureq::Agent, home: PathBuf, matchups: bool, tell: Box<dyn Fn(View) + Send + Sync>) -> Engine {
        let inner = Inner { view: View::default(), settings, lcu: None, map: 11, practice: false, chosen: None, asked: 0, page: 0, tracks: HashMap::new(), undone: Undone::default(), landed: false, league: Default::default(), looking: false, tuned: 0, tuning: false, spelled: String::new(), working: false, studying: false, last_ask: None, tries: 0, old: None, next_check: None, next_ready: Some(Instant::now()),
            board: Board::default(), pool: vec![], played: HashMap::new(), pickable: None, tier: None, skin: 0, arts: HashMap::new(), enemies: vec![], chosen_enemy: None, lanes: None, versus: None, partner: None, chances: vec![], slots: vec![], flow: String::new(), found: 0, curious: false, again: None, never: HashSet::new(), retrying: false, demo: false, turn: 0, meeting: false, holding: false };
        Engine { inner: Mutex::new(inner), loading: Mutex::new(None), parsed: Mutex::new(Parsed::default()), everything: Mutex::new(None), importing: Mutex::new(()), web, opgg, home, #[cfg(test)] _keep: None, matchups, game: live::Client::new(), there: crate::panel::running, tell }
    }

    pub fn web(&self) -> &ureq::Agent { &self.web }

    fn lock(&self) -> MutexGuard<'_, Inner> { self.inner.lock().unwrap_or_else(|p| p.into_inner()) }

    fn change(&self, f: impl FnOnce(&mut Inner)) {
        let view = { let mut i = self.lock(); f(&mut i); i.view.clone() };
        (self.tell)(view);
    }

    fn watch(self: Arc<Self>) {
        loop {
            // Two small files read every few seconds, and only while the client isn't running. Where League is gets read
            // each time: it can be installed or moved while Locket runs.
            let dir = install_dir();
            let running = || crate::lcu::lockfile(&dir);
            let client = running();
            if let Some(lcu) = Lcu::find(&dir) && let Ok(mut events) = lcu.listen() {
                let sp = span("engine.connect");
                // Opened during a game: say so at once.
                let flow = lcu.get("/lol-gameflow/v1/gameflow-phase");
                let first = match &flow { Ok(Value::String(p)) if in_game(p) => Phase::Game, Ok(Value::String(p)) if p == "None" && self.playing() => Phase::Game, _ => Phase::Idle };
                self.change(|i| { i.lcu = Some(lcu.clone()); i.view.phase = first; if first == Phase::Idle && i.view.look == Look::Game { i.view = i.view.afresh() } });
                let rank = self.ranked(&lcu);
                // Not in champ select: there the build comes first, and nothing shows this.
                if first == Phase::Idle && !matches!(&flow, Ok(Value::String(p)) if p == "ChampSelect") { self.know(|m| m.meet(&lcu, rank)) }
                self.list_ready();
                self.complete_profile(&lcu);
                if first == Phase::Game && self.lock().view.look != Look::Game { self.resume(true) }
                if let Ok(Value::String(p)) = flow { self.phase(&lcu, &p) }
                if let Ok(l) = lcu.get("/lol-lobby/v2/lobby") { self.lobby(&l) }
                self.get_ready(Duration::from_secs(5));
                drop(sp);
                let mut cut = false;
                loop {
                    while let Some((uri, data)) = events.next() {
                        match uri.as_str() {
                            "/lol-lobby/v2/lobby" => self.lobby(&data),
                            "/lol-gameflow/v1/gameflow-phase" => self.phase(&lcu, data.as_str().unwrap_or("")),
                            "/lol-champ-select/v1/session" => self.session(&data),
                            u if u.starts_with("/lol-perks/v1/") => self.pages_changed(),
                            _ => {}
                        }
                    }
                    // The client can hang up while it goes on running. That's not League closing: the draft stays as it is.
                    std::thread::sleep(Duration::from_millis(300));
                    if running() != client { break }
                    let Ok(again) = lcu.listen() else { break };
                    events = again;
                    if !std::mem::replace(&mut cut, true) { crate::report::log("League hung up, and is back") }
                    self.catch_up(&lcu);
                }
                if self.playing() { self.change(|i| i.lcu = None) } else { self.gone() }
            }
            self.without_client();
            self.check_patch();
            std::thread::sleep(Duration::from_secs(4));
        }
    }

    /// What happened while nobody listened.
    fn catch_up(self: &Arc<Self>, lcu: &Lcu) {
        let _sp = span("engine.catch_up");
        let Ok(Value::String(p)) = lcu.get("/lol-gameflow/v1/gameflow-phase") else { return };
        self.phase(lcu, &p);
        if let Ok(l) = lcu.get("/lol-lobby/v2/lobby") { self.lobby(&l) }
        if p == "ChampSelect" && let Ok(s) = lcu.get("/lol-champ-select/v1/session") { self.session(&s) }
    }

    /// A game was going on, and its window is still open: it goes on whatever the client says or doesn't.
    fn playing(&self) -> bool { self.lock().view.phase == Phase::Game && (self.there)() }

    /// League is closed, and no game of it is left either.
    fn gone(&self) { self.change(|i| { (i.lcu, i.slots) = (None, vec![]); i.asked += 1; i.page += 1; i.tracks.clear(); i.view = View { phase: Phase::NoClient, two: vec![], timers: None, scouts: vec![], ..i.view.afresh() } }) }

    /// League's client can close, or crash, while its game goes on. Looked at every few seconds, and only while it isn't there.
    fn without_client(self: &Arc<Self>) {
        let phase = self.lock().view.phase;
        if phase == Phase::Game && !(self.there)() { self.gone() }
        // Only a game that was planned for: it can also be a replay.
        if phase == Phase::NoClient && (self.there)() && self.plan().is_some() { self.change(|i| i.view.phase = Phase::Game); self.resume(true) }
    }

    /// A client started again during a game says "None" until it finds that game. If it never does, the game's window tells when it's over.
    fn hold(self: &Arc<Self>, lcu: &Lcu) {
        { let mut i = self.lock(); if i.holding { return } i.holding = true }
        let (me, lcu) = (self.clone(), lcu.clone());
        std::thread::spawn(move || {
            let held = || { let i = me.lock(); i.flow == "None" && i.view.phase == Phase::Game && i.lcu.is_some() };
            while held() && (me.there)() { std::thread::sleep(RETRY) }
            me.lock().holding = false;
            if held() { me.phase(&lcu, "None") }
        });
    }

    fn phase(self: &Arc<Self>, lcu: &Lcu, phase: &str) {
        let mut sp = span("engine.phase");
        sp.set("to", match phase { "ChampSelect" => "champ select", p if in_game(p) => "game", "EndOfGame" => "end of game", _ => "between games" });
        self.lock().flow = phase.into();
        if phase == "ReadyCheck" { self.found(lcu) }
        if phase == "None" {
            if self.playing() { return self.hold(lcu) }
            self.lobby(&Value::Null)
        }
        let two = !self.lock().slots.is_empty();
        // Swiftplay goes through champ select in a second, with nothing in it to choose.
        let next = match phase { "ChampSelect" if !two => Phase::Select, p if in_game(p) => Phase::Game, _ => Phase::Idle };
        // Before anyone hears that a game starts: the marks over it need the plan.
        if two && next == Phase::Game && self.lock().view.phase != Phase::Game { self.plan_two() }
        if phase == "EndOfGame" { let (me, lcu) = (self.clone(), lcu.clone()); std::thread::spawn(move || me.result(&lcu)); }
        // Between games the client moves from lobby to queue and back; each is a chance to get ready.
        if self.lock().view.phase == next { return if next == Phase::Idle { self.get_ready(Duration::from_secs(5)) } }
        // Only straight from champ select: after a dodge, or for TFT, the last pick isn't what's being played.
        // What was changed in League's rune menu in the last moment still counts.
        if next == Phase::Game && self.lock().view.phase == Phase::Select { self.follow(true); self.remember() }
        if next != Phase::Select {
            self.clear_parsed();
            let mut played = false;
            // Whatever was still being asked for is no use now.
            self.change(|i| { i.asked += 1; i.view.loading = false; i.curious = false;
                // The build of the draft that just ended stays up for its game, and goes when that ends.
                played = next == Phase::Game && (i.view.phase == Phase::Select || i.view.look == Look::Lobby) && i.view.pick.champion > 0;
                // The game the two champions were for is over.
                if i.view.phase == Phase::Game { i.slots.clear(); i.view.two.clear(); }
                // Leaving a game: the enemy roster and any open player page go too.
                if i.view.phase == Phase::Game && next != Phase::Game { i.view.scouts.clear(); i.tracks.clear(); i.page += 1; i.view.profile = None; i.view.profile_loading = false; i.view.profile_miss = None; i.view.asked = None; }
                i.view.phase = next;
                // What didn't go in can't any more.
                if played && matches!(&i.view.note, Some((false, n)) if n.contains("Couldn't import")) { i.view.note = None }
                if played { i.view.look = Look::Game } else if i.view.look == Look::Game { i.view = i.view.afresh() }
            });
            if next == Phase::Idle { self.check_patch(); self.get_ready(Duration::from_secs(5)) }
            else if two { let (me, lcu) = (self.clone(), lcu.clone()); std::thread::spawn(move || me.dealt(&lcu)); }
            else if played {
                // Picked in the last second: its build hadn't come yet.
                if self.lock().view.build.is_none() { self.fetch() }
                self.face(true);
                self.meet();
                self.refresh_scouts();
            } else { self.resume(false); if next == Phase::Game { self.refresh_scouts(); } }
            return
        }
        let flow = lcu.get("/lol-gameflow/v1/session").unwrap_or_default();
        let queue = &flow["gameData"]["queue"];
        self.change(|i| {
            i.map = queue["mapId"].as_i64().unwrap_or(11);
            i.practice = queue["gameMode"] == "PRACTICETOOL" || flow["gameData"]["isCustomGame"] == true;
            i.chosen = None;
            i.spelled.clear();
            i.league = Default::default();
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

    /// Another process will be running when the result comes, so what it needs is left in a file.
    fn leave_note(&self, v: &View, enemy: i64) {
        let playing = json!({"champion": v.pick.champion, "lane": v.position, "enemy": enemy, "keystone": v.shown().and_then(|b| b.primary.first().copied()).unwrap_or(0)});
        let _ = cache::write(&self.home.join("playing.json"), &playing.to_string());
    }

    /// The same once it's known whom this game is against. What the marks saw of it so far stays.
    fn note_enemy(&self, v: &View, enemy: i64) {
        let file = self.home.join("playing.json");
        match std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|n| n["champion"] == v.pick.champion) {
            Some(mut n) => { (n["enemy"], n["lane"]) = (enemy.into(), v.position.as_str().into()); let _ = cache::write(&file, &n.to_string()); }
            None => self.leave_note(v, enemy),
        }
    }

    fn session(self: &Arc<Self>, s: &Value) {
        // Swiftplay has one too, for a second.
        if self.lock().view.phase != Phase::Select { return }
        let _sp = span("engine.session");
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

    /// Your rank now, for the builds of your rank too. When League doesn't say, the last one stays.
    fn ranked(&self, lcu: &Lcu) -> Result<Option<lcu::Rank>, String> {
        let rank = lcu.rank();
        let known = rank.as_ref().ok().map(|r| r.as_ref().map(|r| r.tier));
        let mut i = self.lock();
        i.tier = known.unwrap_or(i.tier);
        rank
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
        let (p, lane, real) = { let i = self.lock(); (i.view.pick.clone(), i.lane(), i.view.mode == "ranked" && !i.practice) };
        if p.locked && p.champion > 0 && real { pool::add(&self.home, p.champion, &lane, cache::now()) }
        if p.locked && p.skin > 0 { self.know(|m| m.wear(p.skin)) }
        let (view, enemy) = { let i = self.lock(); (i.view.clone(), i.versus.as_ref().map_or(0, |v| v.enemy)) };
        self.leave_note(&view, enemy);
        plan_of(&view).save(&self.home);
    }

    /// The game is over: keep the result, on this PC only.
    fn result(&self, lcu: &Lcu) {
        let _sp = span("engine.result");
        let last: Value = std::fs::read_to_string(self.home.join("playing.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // The numbers can come a moment after the screen does.
        for _ in 0..3 {
            if let Some(stats) = lcu.results() {
                let same = stats["localPlayer"]["championId"] == last["champion"];
                let (lane, enemy, keystone) = if same { (last["lane"].as_str().unwrap_or(""), last["enemy"].as_i64().unwrap_or(0), last["keystone"].as_i64().unwrap_or(0)) } else { ("", 0, 0) };
                let patch = self.patch();
                if let Some(mut g) = history::finished(&stats, lane, enemy, keystone, &patch, cache::now()) {
                    if same {
                        g.early = last["early"].as_array().map(|l| l.iter().filter_map(Value::as_i64).collect());
                        g.first = history::first(&last["first"]).filter(|f| g.minutes.is_none_or(|m| f.1 < (m + 1) * 60));
                    }
                    history::add(&self.home, g);
                    // Your rank has moved.
                    let rank = self.ranked(lcu);
                    self.know(|m| m.meet(lcu, rank));
                    self.list_ready();
                }
                return
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }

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

    /// Delete results and past picks.
    pub fn forget(self: &Arc<Self>) -> bool {
        let _ = std::fs::remove_file(self.home.join("playing.json"));
        let ok = history::forget(&self.home).is_ok();
        self.clear_parsed();
        self.list_ready();
        self.advise();
        ok
    }

    pub fn statics(&self) -> Result<Arc<Statics>, String> {
        // Already loaded: answered from memory, so a patch download in `newer_statics` never holds this up.
        if let Some(s) = self.lock().view.statics.clone() { return Ok(s) }
        let mut failed = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        // Whoever waited for the first load finds it here.
        if let Some(s) = self.lock().view.statics.clone() { return Ok(s) }
        // Whoever waited for a failed download gets its answer instead of waiting for another.
        if let Some((at, e)) = &*failed && at.elapsed() < Duration::from_secs(2) { return Err(e.clone()) }
        match Statics::load(&self.web) {
            Ok(s) => { let s = Arc::new(s); self.lock().view.statics = Some(s.clone()); Ok(s) }
            Err(e) => { *failed = Some((Instant::now(), e.clone())); Err(e) }
        }
    }

    /// The items of the patch that's in use. One at a time with `newer_statics`, so an older patch never takes a newer one's place.
    fn fill_items(&self) -> bool {
        let _one = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        let Some(s) = self.lock().view.statics.clone() else { return false };
        s.load_items(&self.web)
    }

    /// The newest patch's data if ours is older. The old one stays in use until all of the new one is saved.
    fn newer_statics(&self) -> Result<Option<Arc<Statics>>, String> {
        let _one = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        let have = self.patch();
        let Some(s) = Statics::newer(&self.web, &have)? else { return Ok(None) };
        if !s.load_items(&self.web) { return Err("Couldn't download game data".into()) }
        let s = Arc::new(s);
        self.change(|i| i.view.statics = Some(s.clone()));
        Ok(Some(s))
    }

    /// Look for a new patch now and then, only outside champ select and games.
    fn check_patch(self: &Arc<Self>) {
        {
            let mut i = self.lock();
            if !matches!(i.view.phase, Phase::NoClient | Phase::Idle) || i.view.statics.is_none() || i.next_check.is_some_and(|t| Instant::now() < t) { return }
            i.next_check = Some(Instant::now() + Duration::from_secs(3 * 3600));
        }
        let me = self.clone();
        std::thread::spawn(move || if me.newer_statics().is_err() { me.lock().next_check = Some(Instant::now() + Duration::from_secs(600)) });
    }
}

/// What the in-game panel needs to know, decided now and not looked up again during the game.
fn plan_of(view: &View) -> Plan {
    let (a, b) = (&view.advice, view.shown().unwrap_or_default());
    let extra: Vec<i64> = if a.versus.is_some() && !a.good.is_empty() { a.good.iter().map(|g| g.item).collect() } else { vec![] };
    Plan {
        champion: view.pick.champion,
        lane: if view.mode == "ranked" { view.position.clone() } else { String::new() },
        enemy: a.versus.as_ref().map_or(0, |v| v.enemy),
        partner: a.partner.unwrap_or(0),
        edge: a.versus.as_ref().and_then(|v| v.matchup).map_or(0.0, |m| m.edge()),
        foes: a.enemies.clone(),
        skills: b.skills.iter().filter_map(|s| s.chars().next()).collect(),
        max: b.max_order().chars().filter(|c| "QWE".contains(*c)).collect(),
        items: live::path(&b.core, &b.boots, &extra, &b.late),
    }
}

/// Riot's game mode as OP.GG's; empty for modes it can't answer for (URF and Nexus Blitz fail there).
fn mode(riot: &str) -> &'static str {
    match riot { "CLASSIC" | "SWIFTPLAY" | "PRACTICETOOL" => "ranked", "ARAM" | "KIWI" => "aram", _ => "" }
}
