//! Watches the League client and imports builds. The UI only shows the `View`s this sends.

use crate::lcu::{Lcu, Pick, TAG, install_dir};
use crate::opgg::{self, Build};
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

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
        let _ = std::fs::create_dir_all(statics::dir());
        let _ = std::fs::write(statics::dir().join("settings.json"), json!({"runes": self.runes, "items": self.items, "spells": self.spells, "popup": self.popup}).to_string());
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
}

pub struct Engine { inner: Mutex<Inner>, loading: Mutex<()>, web: ureq::Agent, tell: Box<dyn Fn(View) + Send + Sync> }

impl Engine {
    pub fn start(settings: Settings, tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let web = statics::web();
        let e = Arc::new(Engine {
            inner: Mutex::new(Inner { view: View::default(), settings, lcu: None, map: 11, chosen: None, asked: 0 }),
            loading: Mutex::new(()), web, tell: Box::new(tell),
        });
        // Names and icons are ready before champ select, also on the first run and a new patch.
        let me = e.clone();
        std::thread::spawn(move || if let Ok(s) = me.statics() { s.load_items(&me.web); me.change(|_| {}) });
        let me = e.clone();
        std::thread::spawn(move || me.watch());
        e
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
                while let Some((uri, data)) = events.next() {
                    match uri.as_str() {
                        "/lol-gameflow/v1/gameflow-phase" => self.phase(&lcu, data.as_str().unwrap_or("")),
                        "/lol-champ-select/v1/session" => if let Some(p) = Pick::from_session(&data) { self.picked(p) },
                        _ => {}
                    }
                }
                self.change(|i| { i.lcu = None; i.asked += 1; i.view = View { statics: i.view.statics.take(), ..View::default() } });
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    }

    fn phase(self: &Arc<Self>, lcu: &Lcu, phase: &str) {
        let next = match phase { "ChampSelect" => Phase::Select, "GameStart" | "InProgress" | "Reconnect" => Phase::Game, _ => Phase::Idle };
        if self.lock().view.phase == next { return }
        if next != Phase::Select { return self.change(|i| i.view.phase = next) }
        let flow = lcu.get("/lol-gameflow/v1/session").unwrap_or_default();
        let queue = &flow["gameData"]["queue"];
        self.change(|i| {
            i.map = queue["mapId"].as_i64().unwrap_or(11);
            i.chosen = None;
            i.asked += 1;
            i.view = View { phase: next, mode: mode(queue["gameMode"].as_str().unwrap_or("CLASSIC")).into(), statics: i.view.statics.take(), ..View::default() };
        });
        // The session can predate the subscription.
        if let Ok(s) = lcu.get("/lol-champ-select/v1/session") && let Some(p) = Pick::from_session(&s) { self.picked(p) }
    }

    /// Champ select sends its whole session about once a second; most of it changes nothing here.
    fn picked(self: &Arc<Self>, p: Pick) {
        let (new, now_locked) = {
            let mut i = self.lock();
            let old = std::mem::replace(&mut i.view.pick, p.clone());
            if (old.champion, old.locked, &old.position) == (p.champion, p.locked, &p.position) { return }
            (old.champion != p.champion || old.position != p.position, p.locked && !old.locked)
        };
        if new { self.fetch() } else if now_locked && self.lock().view.build.is_some() { self.import_soon() } else { self.change(|_| {}) }
    }

    /// Use another lane's build.
    pub fn set_position(self: &Arc<Self>, position: &str) {
        self.lock().chosen = Some(position.into());
        self.fetch();
    }

    pub fn set_settings(&self, s: Settings) { self.lock().settings = s; s.save() }

    fn fetch(self: &Arc<Self>) {
        let mut asked = 0;
        self.change(|i| {
            i.asked += 1;
            asked = i.asked;
            i.view.build = None;
            i.view.note = None;
            i.view.loading = i.view.pick.champion > 0 && !i.view.mode.is_empty();
        });
        let me = self.clone();
        std::thread::spawn(move || {
            // Hovering over champions shouldn't ask for each one.
            std::thread::sleep(Duration::from_millis(250));
            let (champion, mode, lane) = {
                let i = me.lock();
                if i.asked != asked || !i.view.loading { return }
                (i.view.pick.champion, i.view.mode.clone(), i.chosen.clone().unwrap_or_else(|| i.view.pick.position.clone()))
            };
            let got = me.build(champion, &mode, lane);
            let mut import = false;
            me.change(|i| {
                if i.asked != asked { return }
                i.view.loading = false;
                match got {
                    Ok((lane, b)) => { i.view.position = lane; i.view.build = Some(Arc::new(b)); import = i.view.pick.locked }
                    Err(e) => i.view.note = Some((false, e)),
                }
            });
            if import { me.import() }
        });
    }

    fn build(&self, champion: i64, mode: &str, lane: String) -> Result<(String, Build), String> {
        let statics = self.statics()?;
        let name = statics.champion(champion);
        if name.is_empty() { return Err("This champion is newer than Riot's published game data".into()) }
        let lane = match (mode, lane.is_empty()) {
            ("ranked", true) => opgg::main_position(&self.web, name)?,
            (_, true) => "mid".into(), // Other modes have no lanes, but OP.GG still wants one named.
            _ => lane,
        };
        Ok((lane.clone(), opgg::build(&self.web, name, mode, &lane)?))
    }

    pub fn statics(&self) -> Result<Arc<Statics>, String> {
        let _one = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(s) = self.lock().view.statics.clone() { return Ok(s) }
        let s = Arc::new(Statics::load(&self.web)?);
        self.lock().view.statics = Some(s.clone());
        Ok(s)
    }

    pub fn import_soon(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || me.import());
    }

    fn import(&self) {
        let (lcu, view, settings, map) = { let i = self.lock(); (i.lcu.clone(), i.view.clone(), i.settings, i.map) };
        let (Some(lcu), Some(b), Some(st)) = (lcu, view.build, view.statics) else { return };
        let lane = if view.mode == "ranked" { view.position.as_str() } else { view.mode.as_str() };
        let title = format!("{TAG} {} {lane}", st.champion(view.pick.champion));
        let (mut done, mut failed) = (vec![], vec![]);
        let mut run = |on: bool, what: &'static str, r: &dyn Fn() -> Result<(), String>| if on {
            match r() { Ok(()) => done.push(what), Err(e) => failed.push(e) }
        };
        run(settings.runes, "runes", &|| lcu.set_runes(&title, b.primary_style, b.sub_style, &perks(&b, &st)));
        run(settings.items, "items", &|| lcu.set_items(item_set(&title, view.pick.champion, map, &b)));
        run(settings.spells && !b.spells.is_empty(), "spells", &|| lcu.set_spells(&b.spells, view.pick.spells));
        failed.dedup();
        let note = if !failed.is_empty() { Some((false, failed.join("\n"))) }
            else if done.is_empty() { None }
            else { Some((true, format!("Imported {}", done.join(", ")))) };
        self.change(|i| if i.view.pick.champion == view.pick.champion { i.view.note = note });
    }
}

/// Riot's game mode as OP.GG's; empty for modes without rune pages and lane builds.
fn mode(riot: &str) -> &'static str {
    match riot { "CLASSIC" | "SWIFTPLAY" | "PRACTICETOOL" => "ranked", "ARAM" | "KIWI" => "aram", "URF" | "ARURF" => "urf", "NEXUSBLITZ" => "nexus_blitz", _ => "" }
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
        block(format!("Start · max {}", b.max_order()), &b.starter), block("Boots".into(), &b.boots), block("Core".into(), &b.core),
        block("Fourth item".into(), &b.late[0]), block("Fifth item".into(), &b.late[1]), block("Sixth item".into(), &b.late[2]),
    ].into_iter().flatten().collect();
    json!({"uid": format!("{TAG}-{champion}"), "title": title, "type": "custom", "map": "any", "mode": "any", "sortrank": 0, "startedFrom": "blank",
        "associatedChampions": [champion], "associatedMaps": [map], "preferredItemSlots": [], "blocks": blocks})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_set_counts_repeats_and_skips_empty_blocks() {
        let b = Build { starter: vec![1055, 2003, 2003], core: vec![6692], ..Default::default() };
        let s = item_set("hexlite Aatrox top", 266, 11, &b);
        assert_eq!(s["blocks"].as_array().unwrap().len(), 2);
        assert_eq!(s["blocks"][0]["items"], json!([{"id": "1055", "count": 1}, {"id": "2003", "count": 2}]));
    }

    /// Asks OP.GG and Riot for real: `cargo test live -- --ignored --nocapture`
    #[test]
    #[ignore = "uses the network"]
    fn live_builds_are_importable() {
        let e = Engine::start(Settings { runes: false, items: false, spells: false, popup: false }, |_| {});
        let st = e.statics().unwrap();
        st.load_items(e.web());
        for (id, mode, lane) in [(266, "ranked", "top"), (145, "ranked", ""), (20, "ranked", "jungle"), (22, "aram", ""), (555, "ranked", "support")] {
            let (lane, b) = e.build(id, mode, lane.into()).unwrap();
            let p = perks(&b, &st);
            println!("{} {mode} {lane}: {p:?} {:?} core {:?} late {:?} {}", st.champion(id), b.spells, b.core, b.late, b.max_order());
            assert_eq!(p.len(), 9);
            assert!(p[..6].iter().all(|r| st.runes.contains_key(r)));
            assert!(b.core.iter().chain(&b.starter).chain(&b.boots).all(|&i| st.item(i) != "Item"));
        }
        assert!(statics::icon(e.web(), &st.item_icon(1055)).unwrap().starts_with(b"\x89PNG"));
    }
}
