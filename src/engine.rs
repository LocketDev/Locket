//! Watches the League client and imports builds. The UI only shows the `View`s this sends.

use crate::draft::{self, Laner, Lanes};
use crate::lcu::{Lcu, Pick, TAG, install_dir};
use crate::cache;
use crate::matchup::{self, Matchup, Versus};
use crate::opgg::{Build, Fail, OpGg};
use crate::pool;
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Seconds a saved build is used without asking OP.GG again.
const FRESH: u64 = 12 * 3600;
/// The same for matchups and lanes, which move slower.
const FRESH_LANES: u64 = 24 * 3600;
/// Builds kept ready for the champions this player plays.
const READY: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase { #[default] NoClient, Idle, Select, Game }

#[derive(Clone, Copy, Debug, PartialEq)]
/// What to import, and whether champ select opens the window (`popup`).
pub struct Settings { pub runes: bool, pub items: bool, pub spells: bool, pub popup: bool }

impl Settings {
    pub fn load() -> Settings {
        let v: Value = std::fs::read_to_string(statics::dir().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let on = |k: &str| v[k].as_bool().unwrap_or(true);
        Settings { runes: on("runes"), items: on("items"), spells: on("spells"), popup: on("popup") }
    }
    pub fn save(&self) {
        let _ = cache::write(&statics::dir().join("settings.json"), &json!({"runes": self.runes, "items": self.items, "spells": self.spells, "popup": self.popup}).to_string());
    }
}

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
}

struct Inner {
    view: View,
    settings: Settings,
    lcu: Option<Lcu>,
    map: i64,
    /// The lane picked in the window, over the assigned one.
    chosen: Option<String>,
    /// Counts builds asked for; an answer to an older question is dropped.
    asked: u64,
    /// The page title spells were last set for in this champ select.
    spelled: String,
    /// The one thread that asks OP.GG is running.
    working: bool,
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
    /// Something about the matchup is still to be asked for.
    curious: bool,
}

impl Inner {
    fn lane(&self) -> String { self.chosen.clone().unwrap_or_else(|| self.view.pick.position.clone()) }
}

fn counters_key(champion: i64, lane: usize) -> String { format!("vs-{champion}-{}", draft::LANES[lane]) }
fn tip_key(champion: i64, enemy: i64, lane: usize) -> String { format!("tip-{champion}-{enemy}-{}", draft::LANES[lane]) }

struct Saved { lane: String, build: Build, fresh: bool, old: Option<String> }

/// The rank is OP.GG's default. It's in the name so that a choice of rank won't mix with these.
fn key(champion: i64, mode: &str, lane: &str) -> String { format!("{mode}-{champion}-{lane}-emerald_plus") }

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
        std::thread::spawn(move || if let Ok(s) = me.statics() { s.load_items(&me.web); me.change(|_| {}) });
        let me = e.clone();
        std::thread::spawn(move || me.watch());
        e
    }

    fn new(settings: Settings, opgg: OpGg, web: ureq::Agent, home: PathBuf, matchups: bool, tell: Box<dyn Fn(View) + Send + Sync>) -> Engine {
        let inner = Inner { view: View::default(), settings, lcu: None, map: 11, chosen: None, asked: 0, spelled: String::new(), working: false, old: None, next_check: None, next_ready: Some(Instant::now()),
            enemies: vec![], chosen_enemy: None, lanes: None, versus: None, curious: false };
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
                self.change(|i| { i.lcu = Some(lcu.clone()); i.view.phase = Phase::Idle });
                if let Ok(Value::String(p)) = lcu.get("/lol-gameflow/v1/gameflow-phase") { self.phase(&lcu, &p) }
                self.get_ready(Duration::from_secs(5));
                while let Some((uri, data)) = events.next() {
                    match uri.as_str() {
                        "/lol-gameflow/v1/gameflow-phase" => self.phase(&lcu, data.as_str().unwrap_or("")),
                        "/lol-champ-select/v1/session" => self.session(&data),
                        _ => {}
                    }
                }
                self.change(|i| { i.lcu = None; i.asked += 1; i.view = View { statics: i.view.statics.take(), ..View::default() } });
            }
            self.check_patch();
            std::thread::sleep(Duration::from_secs(4));
        }
    }

    fn phase(self: &Arc<Self>, lcu: &Lcu, phase: &str) {
        let next = match phase { "ChampSelect" => Phase::Select, "GameStart" | "InProgress" | "Reconnect" => Phase::Game, _ => Phase::Idle };
        // Between games the client moves from lobby to queue and back; each is a chance to get ready.
        if self.lock().view.phase == next { return if next == Phase::Idle { self.get_ready(Duration::from_secs(5)) } }
        // Only straight from champ select: after a dodge, or for TFT, the last pick isn't what's being played.
        if next == Phase::Game && self.lock().view.phase == Phase::Select { self.remember() }
        if next != Phase::Select {
            // Whatever was still being asked for is no use now, least of all in a game.
            self.change(|i| { i.asked += 1; i.view.loading = false; i.curious = false; i.view.phase = next });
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
            i.versus = None;
            i.curious = false;
            i.asked += 1;
            i.view = View { phase: next, mode: mode(queue["gameMode"].as_str().unwrap_or("CLASSIC")).into(), statics: i.view.statics.take(), ..View::default() };
        });
        if !self.lock().view.mode.is_empty() { let me = self.clone(); std::thread::spawn(move || me.opgg.warm()); }
        // The session can predate the subscription.
        if let Ok(s) = lcu.get("/lol-champ-select/v1/session") { self.session(&s) }
    }

    fn session(self: &Arc<Self>, s: &Value) {
        if let Some(p) = Pick::from_session(s) { self.picked(p); self.drafted(draft::enemies(s)) }
    }

    /// Champ select sends its whole session about once a second; most of it changes nothing here.
    fn picked(self: &Arc<Self>, p: Pick) {
        let (new, now_locked) = {
            let mut i = self.lock();
            let old = std::mem::replace(&mut i.view.pick, p.clone());
            if (old.champion, old.locked, &old.position) == (p.champion, p.locked, &p.position) { return }
            let new = old.champion != p.champion || old.position != p.position;
            // Nobody may import the last champion's build for this one.
            if new { i.view.build = None }
            (new, p.locked && !old.locked)
        };
        if new { self.fetch(); self.face(true) } else if now_locked && self.lock().view.build.is_some() { self.import_later(false) } else { self.change(|_| {}) }
    }

    /// A game starts: note the champion and lane. ARAM deals champions out, so it says nothing about the player.
    fn remember(&self) {
        let (p, lane, mode) = { let i = self.lock(); (i.view.pick.clone(), i.lane(), i.view.mode.clone()) };
        if p.locked && p.champion > 0 && mode == "ranked" { pool::add(&self.home, p.champion, &lane, cache::now()) }
    }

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
                let mastery = lcu.and_then(|l| l.get("/lol-champion-mastery/v1/local-player/champion-mastery").ok()).unwrap_or_default();
                for (champion, lane) in pool::likely(&pool::load(&me.home), &mastery, cache::now(), READY) {
                    if me.saved(champion, "ranked", &lane).is_some_and(|s| s.old.is_none()) { continue }
                    if !idle() { return Ok(()) }
                    me.refresh(champion, "ranked", &lane, &idle)?;
                    std::thread::sleep(pause / 5);
                }
                Ok(())
            };
            // Mostly there's nothing to fetch, so looking again is cheap. After an error, leave OP.GG alone for longer.
            let wait = if go().is_ok() { 600 } else { 1800 };
            me.lock().next_ready = Some(Instant::now() + Duration::from_secs(wait));
        });
    }

    /// The lane for a champion when League didn't assign one: where this player plays it, else (`None`) where most do.
    fn usual_lane(&self, champion: i64) -> Option<String> { pool::usual_lane(&pool::load(&self.home), champion, cache::now()) }

    /// Use another lane's build.
    pub fn set_position(self: &Arc<Self>, position: &str) {
        self.lock().chosen = Some(position.into());
        self.fetch();
        self.face(true);
    }

    pub fn set_settings(&self, s: Settings) { self.lock().settings = s; s.save() }

    /// Show the saved build at once, then ask OP.GG if it is missing or old.
    fn fetch(self: &Arc<Self>) {
        let (asked, champion, mode, lane, ask) = {
            let mut i = self.lock();
            i.asked += 1;
            i.old = None;
            let ask = i.view.pick.champion > 0 && !i.view.mode.is_empty() && i.view.phase == Phase::Select;
            let lane = i.lane();
            i.view = View { build: None, note: None, loading: ask, position: lane.clone(), ..i.view.clone() };
            (i.asked, i.view.pick.champion, i.view.mode.clone(), lane, ask)
        };
        let saved = if ask { self.saved(champion, &mode, &lane) } else { None };
        let mut import = false;
        self.change(|i| if i.asked == asked && let Some(s) = saved {
            i.view.loading = !s.fresh;
            i.view.position = s.lane;
            i.view.build = Some(Arc::new(s.build));
            i.old = s.old;
            import = i.view.pick.locked;
        });
        if import { self.import_later(false) }
        self.work();
    }

    /// One worker asks for one build at a time, always the newest one wanted. It ends when there is nothing left to ask.
    fn work(self: &Arc<Self>) {
        { let mut i = self.lock(); if i.working || !i.view.loading && !i.curious { return } i.working = true }
        let me = self.clone();
        std::thread::spawn(move || loop {
            let asked = me.lock().asked;
            // Hovering over champions shouldn't ask for each one.
            std::thread::sleep(Duration::from_millis(250));
            let (champion, mode, lane) = {
                let mut i = me.lock();
                if i.asked != asked { continue }
                // The build comes first; it's what gets imported.
                if !i.view.loading && !std::mem::take(&mut i.curious) { i.working = false; return }
                if !i.view.loading { drop(i); me.study(); continue }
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
            if import { me.import(false) }
            me.face(true); // The main lane may only be known now.
        });
    }

    /// Everything about the lane opponent, for the window.
    #[allow(dead_code)] // The matchup screen will call these two.
    pub fn versus(&self) -> Option<Arc<Versus>> { self.lock().versus.clone() }

    /// The player says who they're up against.
    #[allow(dead_code)]
    pub fn set_enemy(self: &Arc<Self>, champion: i64) {
        self.lock().chosen_enemy = Some(champion);
        self.face(true);
    }

    fn drafted(self: &Arc<Self>, enemies: Vec<i64>) {
        { let mut i = self.lock(); if i.enemies == enemies { return } i.enemies = enemies }
        self.face(true);
    }

    /// Work out the lane opponent from what's saved, and with `ask` have the worker get the rest.
    fn face(self: &Arc<Self>, ask: bool) {
        if !self.matchups { return }
        let (champion, lane, enemies, chosen, lanes, on, patch) = {
            let i = self.lock();
            (i.view.pick.champion, draft::lane(&i.view.position), i.enemies.clone(), i.chosen_enemy, i.lanes.clone(),
                i.view.mode == "ranked" && i.view.phase == Phase::Select, i.view.statics.as_ref().map(|s| s.version.clone()))
        };
        let (Some(lane), true, false) = (lane, on, enemies.is_empty()) else {
            return if self.lock().versus.take().is_some() { self.change(|_| {}) }
        };
        let lanes = lanes.or_else(|| {
            let s = cache::load(&self.home, "lanes")?;
            let l = (Arc::new(Lanes::load(&s.text)?), s.age < FRESH_LANES && Some(&s.patch) == patch.as_ref());
            self.lock().lanes = Some(l.clone());
            Some(l)
        });
        let mut missing = lanes.as_ref().is_none_or(|l| !l.1);
        let versus = lanes.and_then(|(lanes, _)| {
            let enemy = match chosen.filter(|c| enemies.contains(c)) { Some(champion) => Laner { champion, likely: true }, None => draft::laner(&enemies, lane, &lanes)? };
            let partner = draft::partner_lane(lane).and_then(|l| draft::laner(&enemies, l, &lanes)).filter(|p| p.champion != enemy.champion);
            let read = |key: &str| {
                let s = cache::load(&self.home, key);
                let fresh = s.as_ref().is_some_and(|s| s.age < FRESH_LANES && Some(&s.patch) == patch.as_ref());
                (s.map(|s| s.text), fresh)
            };
            let (counters, tip) = if champion > 0 {
                let (c, t) = (read(&counters_key(champion, lane)), read(&tip_key(champion, enemy.champion, lane)));
                missing |= !c.1 || !t.1;
                (c.0, t.0)
            } else { (None, None) };
            let matchup = counters.and_then(|t| matchup::load_counters(&t)).and_then(|c| c.into_iter().find(|c| c.0 == enemy.champion))
                .map(|(_, games, wins)| Matchup::new(games, wins, lanes.win_rate(champion, lane), lanes.win_rate(enemy.champion, lane)));
            Some(Arc::new(Versus { enemy, partner, matchup, tip: tip.filter(|t| !t.is_empty()) }))
        });
        let changed = {
            let mut i = self.lock();
            // Someone picked in the meantime; their own call has the answer.
            if i.enemies != enemies || i.view.pick.champion != champion || i.chosen_enemy != chosen { return }
            i.curious |= ask && missing;
            std::mem::replace(&mut i.versus, versus.clone()) != versus
        };
        if changed { self.change(|_| {}) }
        if ask { self.work() }
    }

    /// Ask OP.GG for whatever `face` was missing. A failure stays quiet: the build matters more, and the next pick tries again.
    fn study(self: &Arc<Self>) {
        let Ok(statics) = self.statics() else { return };
        // Short, because a new pick's build has to wait for it.
        let until = || Instant::now() + self.opgg.limit.min(Duration::from_secs(3));
        if self.lock().lanes.as_ref().is_none_or(|l| !l.1) {
            let Some(l) = self.opgg.lanes(until()).ok().and_then(|v| Lanes::read(&v, |n| statics.champion_id(n))) else { return };
            cache::save(&self.home, "lanes", &statics.version, &l.save());
            self.lock().lanes = Some((Arc::new(l), true));
            // Now it's known who the opponent is; ask about them next, unless a build is waiting.
            return self.face(true);
        }
        let (champion, enemy, lane) = {
            let i = self.lock();
            let (Some(v), Some(lane)) = (&i.versus, draft::lane(&i.view.position)) else { return };
            (i.view.pick.champion, v.enemy.champion, lane)
        };
        let (me, them) = (statics.champion(champion), statics.champion(enemy));
        if me.is_empty() || them.is_empty() { return }
        let Ok(g) = self.opgg.guide(me, them, draft::LANES[lane], until()) else { return };
        cache::save(&self.home, &counters_key(champion, lane), &statics.version, &matchup::save_counters(&g.counters));
        cache::save(&self.home, &tip_key(champion, enemy, lane), &statics.version, &g.tip);
        self.face(false);
    }

    fn saved(&self, champion: i64, mode: &str, lane: &str) -> Option<Saved> {
        let lane = match (mode, lane) { ("ranked", "") => match self.usual_lane(champion) { Some(l) => l, None => cache::load(&self.home, &format!("lane-{champion}"))?.text }, (_, "") => "mid".into(), _ => lane.into() };
        let s = cache::load(&self.home, &key(champion, mode, &lane))?;
        let build = Build::read(&s.text)?;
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
            let (b, text) = self.opgg.build(name, mode, &lane, until)?;
            cache::save(&self.home, &key(champion, mode, &lane), &statics.version, &text);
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
        }.map_err(|e| match e { Fail::Later(e, _) | Fail::Never(e) => e })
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

    /// The import button.
    pub fn import_soon(self: &Arc<Self>) { self.import_later(true) }

    fn import_later(self: &Arc<Self>, by_hand: bool) {
        let me = self.clone();
        std::thread::spawn(move || me.import(by_hand));
    }

    /// By itself (not `by_hand`), an import leaves alone what the player changed since the last one.
    fn import(&self, by_hand: bool) {
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let (lcu, view, settings, map, spelled) = { let i = self.lock(); (i.lcu.clone(), i.view.clone(), i.settings, i.map, i.spelled.clone()) };
        let (Some(lcu), Some(b), Some(st)) = (lcu, view.build, view.statics) else { return };
        let lane = if view.mode == "ranked" { view.position.as_str() } else { view.mode.as_str() };
        let title = title(st.champion(view.pick.champion), lane);
        let (mut done, mut failed, mut kept) = (vec![], vec![], false);
        let mut tally = |what: &'static str, r: Result<(), String>| { let ok = r.is_ok(); match r { Ok(()) => done.push(what), Err(e) => failed.push((what, e)) } ok };
        if settings.runes {
            // What we last put on the page, to see whether the player changed it.
            let file = self.home.join("page.json");
            let last: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let ours: Option<Vec<i64>> = (!by_hand && last["title"] == title.as_str()).then(|| last["perks"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect());
            match lcu.set_runes(&title, b.primary_style, b.sub_style, &perks(&b, &st), ours.as_deref()) {
                Ok(Some(perks)) => { let _ = cache::write(&file, &json!({"title": title, "perks": perks}).to_string()); tally("runes", Ok(())); }
                Ok(None) => kept = true,
                Err(e) => { tally("runes", Err(e)); }
            }
        }
        if settings.items { tally("items", lcu.set_items(item_set(&title, view.pick.champion, map, &b))); }
        if settings.spells && !b.spells.is_empty() && (by_hand || spelled != title) && tally("spells", lcu.set_spells(&b.spells, view.pick.spells)) { self.lock().spelled = title }
        let fine = failed.is_empty();
        let mut said = vec![];
        if !done.is_empty() { said.push(capital(&format!("{} imported", list(&done)))) }
        if kept { said.push("Kept your changes to the rune page".into()) }
        while let Some((_, e)) = failed.first().cloned() {
            let (these, rest): (Vec<_>, Vec<_>) = failed.into_iter().partition(|f| f.1 == e);
            said.push(format!("Couldn't import {}: {e}", list(&these.iter().map(|f| f.0).collect::<Vec<_>>())));
            failed = rest;
        }
        let note = (!said.is_empty()).then(|| (fine, said.join(". ")));
        self.change(|i| if i.view.pick.champion == view.pick.champion {
            i.view.note = note.map(|(fine, n)| (fine, match &i.old { Some(old) if fine => format!("{n}. {old}"), _ => n }));
        });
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

fn item_set(title: &str, champion: i64, map: i64, b: &Build) -> Value {
    let block = |name: String, ids: &[i64]| (!ids.is_empty()).then(|| {
        let mut items: Vec<(i64, i64)> = vec![];
        for &id in ids { match items.iter_mut().find(|i| i.0 == id) { Some(i) => i.1 += 1, None => items.push((id, 1)) } }
        json!({"type": name, "hideIfSummonerSpell": "", "showIfSummonerSpell": "",
            "items": items.iter().map(|(id, n)| json!({"id": id.to_string(), "count": n})).collect::<Vec<_>>()})
    });
    let blocks: Vec<Value> = [
        block(format!("Start (max {})", b.max_order().replace(" > ", ", then ")), &b.starter), block("Boots".into(), &b.boots), block("Core items".into(), &b.core),
        block("Fourth item".into(), &b.late[0]), block("Fifth item".into(), &b.late[1]), block("Sixth item".into(), &b.late[2]),
    ].into_iter().flatten().collect();
    json!({"uid": format!("hexlite-{champion}"), "title": title, "type": "custom", "map": "any", "mode": "any", "sortrank": 0, "startedFrom": "blank",
        "associatedChampions": [champion], "associatedMaps": [map], "preferredItemSlots": [], "blocks": blocks})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_set_counts_repeats_and_skips_empty_blocks() {
        let b = Build { starter: vec![1055, 2003, 2003], core: vec![6692], ..Default::default() };
        let s = item_set(&title("Aatrox", "top"), 266, 11, &b);
        assert_eq!(s["blocks"].as_array().unwrap().len(), 2);
        assert_eq!(s["blocks"][0]["items"], json!([{"id": "1055", "count": 1}, {"id": "2003", "count": 2}]));
    }

    use crate::cache::tests::{home, save_old};
    use crate::opgg::tests::AATROX;
    use crate::lcu::tests::{Client, page, serve};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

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
    fn engine(home: &std::path::Path, url: &str) -> Arc<Engine> {
        let off = Settings { runes: false, items: false, spells: false, popup: false };
        let web = statics::web();
        let e = Engine::new(off, OpGg { agent: web.clone(), url: url.into(), limit: Duration::from_millis(1500) }, web, home.into(), true, Box::new(|_| {}));
        let champions = (266..276).map(|c| (c, (format!("Champ {c}"), String::new()))).collect();
        e.lock().view = View { phase: Phase::Select, mode: "ranked".into(), statics: Some(Arc::new(Statics { version: "16.24.1".into(), champions, ..Default::default() })), ..Default::default() };
        Arc::new(e)
    }

    fn pick(champion: i64) -> Pick { Pick { champion, position: "top".into(), ..Default::default() } }

    fn settled(e: &Engine) -> View {
        for _ in 0..400 {
            { let i = e.lock(); if !i.working && !i.view.loading { return i.view.clone() } }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still loading")
    }

    const DEAD: &str = "http://127.0.0.1:1";
    fn other() -> String { AATROX.replace("6692,6610,6333", "3071,6610,6333") }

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

    #[test]
    fn with_opgg_down_the_saved_build_stays_and_says_how_old_it_is() {
        let d = home("down");
        save_old(&d, &key(266, "ranked", "top"), "16.23.1", AATROX, 50 * 3600);
        save_old(&d, "lane-266", "16.23.1", "top", 50 * 3600);
        let e = engine(&d, DEAD);
        e.picked(Pick { position: String::new(), ..pick(266) }); // No lane given: the saved main lane.
        let v = settled(&e);
        assert_eq!((v.build.is_some(), v.position.as_str()), (true, "top"));
        assert_eq!(v.note, Some((false, "Couldn't reach OP.GG. Build saved 2 days ago, patch 16.23".into())));
        // Another champion never gets this one's build.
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
        for (name, code, header, ok, asks) in [("500", 500, "", true, 2), ("429", 429, "", true, 2), ("drop", 0, "", true, 2), ("wait", 429, "retry-after: 60\r\n", false, 1)] {
            let (url, count) = fake(busy(code, header));
            let e = engine(&home(name), &url);
            e.picked(pick(266));
            assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (ok, asks), "{name}");
        }
        let (url, count) = fake(|_| (200, "", "not a build".into()));
        let e = engine(&home("never"), &url);
        e.picked(pick(266));
        assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (false, 1));
    }

    #[test]
    fn a_silent_server_is_given_up_on_and_a_game_stops_everything() {
        let (url, count) = fake(|_| { std::thread::sleep(Duration::from_secs(4)); (500, "", String::new()) });
        let e = engine(&home("slow"), &url);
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
        let e = engine(home, url);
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

    #[test]
    fn the_lane_opponent_is_found_after_the_build_and_remembered() {
        let d = home("versus");
        let (url, log) = opponents();
        let e = against(&d, &url);
        e.picked(mid());
        e.drafted(vec![238]);
        settled(&e);
        let v = e.versus().unwrap();
        assert_eq!(*log.lock().unwrap(), ["build", "lanes", "guide"]);
        assert_eq!((v.enemy.champion, v.tip.as_deref()), (238, Some("Save your dash")));
        assert_eq!(v.matchup, Some(Matchup { games: 1000, wins: 600, verdict: Some(matchup::Verdict::Good) }));
        // The next game needs no internet for any of it.
        let e = against(&d, DEAD);
        e.picked(mid());
        e.drafted(vec![238]);
        assert_eq!(e.versus(), Some(v));
    }

    #[test]
    fn saying_who_you_face_wins_until_they_swap_away() {
        let (url, _) = opponents();
        let e = against(&home("chosen"), &url);
        e.picked(mid());
        e.drafted(vec![238, 103]);
        settled(&e);
        e.set_enemy(103);
        settled(&e);
        let v = e.versus().unwrap();
        // 50 games are shown but never judged.
        assert_eq!((v.enemy, v.tip.clone(), v.matchup.unwrap().verdict), (Laner { champion: 103, likely: true }, None, None));
        e.drafted(vec![238]);
        settled(&e);
        assert_eq!(e.versus().unwrap().enemy.champion, 238);
    }

    #[test]
    fn no_matchup_means_no_fuss() {
        // OP.GG down: the build's note is all there is, and it doesn't keep asking.
        let (url, count) = fake(|_| (500, "", String::new()));
        let d = home("quiet");
        save_old(&d, &key(266, "ranked", "mid"), "16.24.1", AATROX, 60);
        let e = against(&d, &url);
        e.picked(mid());
        e.drafted(vec![238]);
        let v = settled(&e);
        assert_eq!((v.build.is_some(), v.note, e.versus()), (true, None, None));
        assert_eq!(count.load(SeqCst), 1);
        // ARAM has no lanes.
        e.lock().view.mode = "aram".into();
        e.drafted(vec![238, 103]);
        settled(&e);
        assert_eq!(count.load(SeqCst), 1);
    }

    const TITLE: &str = "Hexlite: Champ 266 Top";
    const AATROX_RUNES: [i64; 9] = [8010, 9111, 9105, 8299, 8453, 8473, 5008, 5008, 5001];

    /// Locked in on Aatrox with a fresh saved build, so no OP.GG is needed.
    fn lock_in(home: &std::path::Path, lcu: &Lcu) -> (Arc<Engine>, View) {
        save_old(home, &key(266, "ranked", "top"), "16.24.1", AATROX, 60);
        let e = engine(home, DEAD);
        { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.settings = Settings { runes: true, items: true, spells: true, popup: false } }
        e.picked(Pick { locked: true, ..pick(266) });
        for _ in 0..200 { if e.lock().view.note.is_some() { break } std::thread::sleep(Duration::from_millis(10)) }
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
        // "Import again" means it.
        e.import(true);
        assert_eq!(c.lock().unwrap().pages.last().unwrap()["selectedPerkIds"], json!(AATROX_RUNES));
        assert_eq!(c.lock().unwrap().names(), ["Mine", TITLE]);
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
    fn a_background_refresh_leaves_spells_the_player_picked_alone() {
        let (lcu, c) = Client::start(vec![], 3);
        let (e, _) = lock_in(&home("spells"), &lcu);
        assert_eq!(c.lock().unwrap().spells, json!({"spell1Id": 14, "spell2Id": 4}));
        c.lock().unwrap().spells = json!("their own");
        e.import(false);
        assert_eq!(c.lock().unwrap().spells, "their own");
        // Another lane needs other spells.
        e.lock().view.position = "jungle".into();
        e.import(false);
        assert_ne!(c.lock().unwrap().spells, "their own");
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
        let e = Engine::start(Settings { runes: false, items: false, spells: false, popup: false }, false, |_| {});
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
        let row = |me, them, id| *e.opgg.guide(me, them, "mid", until()).unwrap().counters.iter().find(|c| c.0 == id).unwrap();
        let (ahri, zed) = (row("Ahri", "Zed", 238), row("Zed", "Ahri", 103));
        println!("Ahri into Zed: {ahri:?}, Zed into Ahri: {zed:?}");
        assert!((ahri.1 - zed.1).abs() <= ahri.1 / 50 && (ahri.2 + zed.2 - ahri.1).abs() <= ahri.1 / 50);
        assert!(statics::icon(e.web(), &st.item_icon(1055)).unwrap().starts_with(b"\x89PNG"));
    }
}
