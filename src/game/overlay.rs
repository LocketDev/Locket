//! Keeps the marks over the game up to date (F16): one game, one thread, inside the tray process.
//! A second thread asks Riot's local API, because an answer can take its time, and a third looks up
//! who's playing while the game loads.

use crate::history;
use crate::hud::{self, Piece};
use crate::lcu::{Lcu, install_dir};
use crate::live::{self, Client, Lane, Now, Pace, Plan};
use crate::panel::{self, Painter, Panel, Pic};
use crate::players::{self, Teams};
use crate::riot;
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

static PLAYING: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The size set by hand, or 0 to go by League's own settings, which marks show, and the theme's light colour. All can change during a game.
#[derive(Clone, Copy)]
pub struct Want { pub size: f32, pub marks: [bool; 7], pub light: u32 }
static WANT: Mutex<Want> = Mutex::new(Want { size: 0.0, marks: [true; 7], light: 0xFFDFE2E5 });
pub fn tune(want: Want) { *lock(&WANT) = want }
/// Whether this mark shows: the loading screen's ten have the first switch, the others one each.
fn on(key: u8, marks: &[bool; 7]) -> bool { marks[(key as usize).saturating_sub(19).min(6)] }
/// How large League itself draws its HUD.
pub fn usual_size() -> f32 { Screen::now().hud }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }

/// Call this with everything the engine says; the marks come and go by themselves.
pub fn follow(playing: bool, statics: Option<&Arc<Statics>>, want: Want) {
    tune(want);
    PLAYING.store(playing, SeqCst);
    let Some(st) = statics.filter(|s| playing && s.items.get().is_some()).cloned() else { return };
    if RUNNING.swap(true, SeqCst) { return }
    std::thread::spawn(move || {
        run(&st);
        // A game nobody planned for ends here too; wait it out instead of trying again and again.
        while PLAYING.load(SeqCst) { sleep(Duration::from_secs(1)) }
        RUNNING.store(false, SeqCst);
    });
}

/// What the other threads found out.
#[derive(Default)]
struct Found { now: Mutex<Option<Now>>, teams: Mutex<Teams>, usual: Mutex<Option<f64>> }

fn run(st: &Arc<Statics>) {
    let home = statics::dir();
    let Some(plan) = Plan::load(&home) else { return };
    let found: Arc<Found> = Arc::default();
    let mut screen = Screen::now();
    // A plan left over from another game must not show on the loading screen.
    let fresh = std::fs::metadata(home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(600));
    let asking = { let (st, found, home) = (st.clone(), found.clone(), home.clone()); std::thread::spawn(move || ask(&st, &found, &home)) };
    let (st2, found2, plan2) = (st.clone(), found.clone(), plan.clone());
    std::thread::spawn(move || look_up(&st2, &found2, &plan2, fresh, &home));
    // It can be changed during a game, and then the marks come right away.
    while !screen.shows && PLAYING.load(SeqCst) { sleep(Duration::from_secs(5)); screen = Screen::now() }
    if screen.shows { draw(st, plan, &screen, fresh, &found) }
    let _ = asking.join();
}

fn ask(st: &Statics, found: &Found, home: &Path) {
    let client = Client::new();
    let (mut kept, mut first) = (None, live::First::default());
    while PLAYING.load(SeqCst) {
        let now = client.now(st);
        if let Some(n) = &now {
            let new = (n.early.clone(), first.seen(n, st));
            if kept.as_ref() != Some(&new) && remember(home, n, new.1) { kept = Some(new) }
        }
        let wait = wait(now.as_ref());
        // One missed answer is no reason to blink.
        if now.is_some() { *lock(&found.now) = now }
        sleep(Duration::from_millis(wait));
    }
}

/// Once a point is spent League's buttons go at once, so a waiting point is read four times a second for as long as
/// it waits. That also keeps the mark on it from lingering after it's spent.
fn wait(now: Option<&Now>) -> u64 { match now { None => 500, Some(n) if n.unspent() => 250, _ => 1000 } }

/// Everyone's rank for the loading screen, and how many minions you usually get.
fn look_up(st: &Statics, found: &Found, plan: &Plan, fresh: bool, home: &Path) {
    let lane = !matches!(plan.lane.as_str(), "" | "support");
    if lane { *lock(&found.usual) = usual(&history::load(home), plan.champion, &plan.lane) }
    let Some(lcu) = Lcu::find(&install_dir()) else { return };
    if fresh && lock(&WANT).marks[0] {
        // The client can be a moment behind when a game starts.
        for _ in 0..5 {
            if !PLAYING.load(SeqCst) || players::read(&lcu, &|c| st.champion(c).to_string(), &|t| *lock(&found.teams) = t.clone()) { break }
            sleep(Duration::from_secs(2));
        }
    }
    if lane && lock(&found.usual).is_none() { let n = players::usual(&lcu, plan.champion); *lock(&found.usual) = n }
}

/// Minions a minute over your saved games in this lane, on this champion once there are three.
fn usual(games: &[history::Game], champion: i64, lane: &str) -> Option<f64> {
    let of = |same: bool| { let all: Vec<f64> = games.iter().filter(|g| g.lane == lane && (!same || g.champion == champion)).filter_map(|g| g.cs).collect(); (all.len() >= 3).then(|| all.iter().sum::<f64>() / all.len() as f64) };
    of(true).or_else(|| of(false))
}

fn draw(st: &Statics, mut plan: Plan, screen: &Screen, fresh: bool, found: &Found) {
    let Some(mut brush) = Painter::new() else { return };
    let mut coming = fetch(&plan, st);
    let bytes = |p: Pic| match p { Pic::Item(i) => statics::saved_icon(&st.item_icon(i)), Pic::Ability(c, key) => statics::saved_icon(&st.ability(c, key)?), Pic::Crest(rank) => riot::icon(rank).map(<[u8]>::to_vec) };
    let mut windows: HashMap<u8, (Panel, Option<(Piece, (i32, i32))>)> = HashMap::new();
    let (mut lane, mut pace, mut ahead, mut at) = (Lane::of(&plan), Pace::default(), None, 0.0);
    let home = statics::dir();
    while PLAYING.load(SeqCst) {
        let now = lock(&found.now).clone();
        // In Swiftplay the enemies, and which of your two champions it is, come only while the game loads.
        let other = match &now { None if fresh && plan.enemy == 0 => Plan::load(&home), Some(n) if at == 0.0 => Plan::playing(&home, n), _ => None };
        if let Some(p) = other.filter(|p| *p != plan) { (lane, coming) = (Lane::of(&p), fetch(&p, st)); plan = p }
        if let Some(n) = now.as_ref().filter(|n| n.time != at) {
            let faced = (plan.enemy, plan.partner);
            plan.seen(n);
            if (plan.enemy, plan.partner) != faced { lane = Lane::of(&plan) }
            (at, ahead) = (n.time, lock(&found.usual).and_then(|u| pace.ahead(n, u)));
        }
        if coming.as_ref().is_some_and(|c| c.is_finished()) {
            coming = None;
            for w in windows.values_mut() { w.1 = None }
        }
        // Only over League itself: never over a browser or a chat the player went to.
        let game = panel::game().filter(|_| now.as_ref().map_or(fresh, |n| n.champion == plan.champion));
        let Want { size: by_hand, marks, light } = *lock(&WANT);
        let (mut pieces, from) = game.map_or_else(Default::default, |(left, top, right, bottom)| {
            let size = ((right - left) as f32, (bottom - top) as f32);
            (match &now {
                Some(n) => hud::playing(size, if by_hand > 0.0 { by_hand.clamp(0.5, 1.5) } else { screen.hud }, &live::look(&plan, &lane, n, panel::tab(), ahead, st), light),
                None => hud::loading(size, &lock(&found.teams), &plan, &lane, light),
            }, (left, top))
        });
        pieces.retain(|p| on(p.key, &marks));
        for (key, w) in &mut windows { if !pieces.iter().any(|p| p.key == *key) && w.1.take().is_some() { w.0.hide() } }
        for p in pieces {
            let Some(w) = (match windows.entry(p.key) {
                std::collections::hash_map::Entry::Occupied(e) => Some(e.into_mut()),
                std::collections::hash_map::Entry::Vacant(e) => Panel::new().map(|w| e.insert((w, None))),
            }) else { continue };
            let new = Some((p, from));
            if w.1 != new { let p = &new.as_ref().unwrap().0; w.0.show(&brush.draw(p, &bytes), from.0 + p.x, from.1 + p.y); w.1 = new }
        }
        Panel::pump();
        sleep(Duration::from_millis(if game.is_some() { 100 } else { 500 }));
    }
}

/// Pictures the window hasn't shown before, now that the game is still loading. Later nothing is asked for.
fn fetch(plan: &Plan, st: &Statics) -> Option<std::thread::JoinHandle<()>> {
    // The two of each tip on the loading screen come first: it can be short.
    let tips = [plan.enemy, plan.partner].into_iter().filter(|e| *e > 0).filter_map(|e| Some((e, crate::duels::answers(plan.champion, e).into_iter().next()?)));
    let abilities = tips.flat_map(|(e, a)| a.yours.iter().map(|t| (plan.champion, t.key)).chain([(e, a.theirs.key)]).collect::<Vec<_>>()).filter_map(|(c, key)| st.ability(c, key));
    let icons: Vec<String> = abilities.chain(plan.items.iter().map(|&i| st.item_icon(i))).filter(|p| statics::saved_icon(p).is_none()).collect();
    (!icons.is_empty()).then(|| std::thread::spawn(move || { let web = statics::web(); for p in icons { if statics::icon(&web, &p).is_none() { break } } }))
}

/// Leave the early deaths and the first big item where the result will find them.
fn remember(home: &Path, now: &Now, first: Option<(i64, i64)>) -> bool {
    let file = home.join("playing.json");
    let Some(mut v) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return false };
    if v["champion"] != now.champion { return true } // Another game than the one we know.
    v["early"] = json!(now.early);
    // hexlite can start again in the middle of a game; what it saw before that still counts.
    if history::first(&v["first"]).is_none_or(|f| f.1 > now.time as i64) { v["first"] = json!(first) }
    crate::cache::write(&file, &v.to_string()).is_ok()
}

/// League is set to full screen. Tried on 25 December: a window on top of everything still isn't on the
/// monitor then, and drawing from inside League is what cheats do.
pub fn covered() -> bool { !Screen::now().shows }

/// Set League to Borderless, which fills the screen too. Only when the player asks, and not during a game:
/// League writes this file itself when one ends.
pub fn uncover() -> bool {
    let file = install_dir().join("Config/game.cfg");
    std::fs::read_to_string(&file).ok().and_then(|t| borderless(&t)).is_some_and(|t| crate::cache::write(&file, &t).is_ok()) && !covered()
}

/// 0 is full screen, 1 a window and 2 borderless. Everything else in the file stays as it is.
fn borderless(cfg: &str) -> Option<String> {
    let mut found = false;
    let all: String = cfg.split_inclusive('\n').map(|l| if l.trim() == "WindowMode=0" { found = true; l.replacen('0', "2", 1) } else { l.into() }).collect();
    found.then_some(all)
}

/// How League shows its game, from its own settings file.
#[derive(Debug, PartialEq)]
struct Screen { /** See `hud::size`. */ hud: f32, /** Nothing can be shown over a game in full screen. */ shows: bool }

impl Screen {
    fn now() -> Screen { Screen::read(&std::fs::read_to_string(install_dir().join("Config/game.cfg")).unwrap_or_default()) }
    fn read(cfg: &str) -> Screen {
        let get = |k: &str| cfg.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=')?.trim().parse::<f32>().ok());
        Screen { hud: hud::size(get("GlobalScale").unwrap_or(1.0)), shows: get("WindowMode") != Some(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_the_hud_comes_from_leagues_own_settings() {
        let s = Screen::read("[General]\nWindowMode=1\n[HUD]\nGlobalScale=1.0000\n");
        assert!((s.hud - 1.0).abs() < 1e-3 && s.shows);
        assert_eq!(Screen::read("GlobalScale=0.0000\r\nMinimapScale=1.2").hud, 1.0, "unset/old 0 is League's 100%");
        assert_eq!(Screen::read("GlobalScale=0.8000").hud, 0.8);
        assert!(!Screen::read("WindowMode=0\r\n").shows);
    }

    #[test]
    fn a_waiting_point_is_read_four_times_a_second_for_as_long_as_it_waits() {
        let spent = Now { champion: 266, level: 3, ranks: [1, 1, 1, 0], ..Default::default() };
        let waiting = Now { level: 4, ..spent.clone() };
        assert!(!spent.unspent() && waiting.unspent());
        assert_eq!([wait(None), wait(Some(&spent)), wait(Some(&waiting))], [500, 1000, 250]);
    }

    #[test]
    fn switching_to_borderless_changes_that_one_line() {
        let cfg = "[General]\r\nWidth=1920\r\nWindowMode=0\r\n[HUD]\nGlobalScale=0.0000";
        let new = borderless(cfg).unwrap();
        assert_eq!(new, "[General]\r\nWidth=1920\r\nWindowMode=2\r\n[HUD]\nGlobalScale=0.0000");
        assert!(Screen::read(&new).shows);
        assert_eq!([borderless(&new), borderless("")], [None, None], "nothing to change");
    }

    #[test]
    fn each_mark_has_its_own_switch() {
        let shown = |off: usize| { let mut m = [true; 7]; m[off] = false; [0, 9, 20, 21, 22, 23, 24, 25].into_iter().filter(|&k| !on(k, &m)).collect::<Vec<u8>>() };
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(shown), [vec![0, 9], vec![20], vec![21], vec![22], vec![23], vec![24], vec![25]]);
    }

    #[test]
    fn your_usual_comes_from_your_own_games_first() {
        let g = |champion, lane: &str, cs| history::Game { champion, lane: lane.into(), cs, ..Default::default() };
        let mut all = vec![g(103, "mid", Some(7.0)), g(103, "mid", Some(8.0)), g(103, "mid", None), g(238, "mid", Some(6.0)), g(122, "top", Some(1.0))];
        assert_eq!(usual(&all, 103, "mid"), Some(7.0), "two on Ahri are too few, so every mid game");
        all.push(g(103, "mid", Some(9.0)));
        assert_eq!((usual(&all, 103, "mid"), usual(&all, 103, "top")), (Some(8.0), None));
    }

    #[test]
    fn early_deaths_are_left_for_the_result() {
        let d = crate::cache::tests::home("early");
        let now = Now { time: 700.0, champion: 266, early: vec![122, 122], ..Default::default() };
        assert!(!remember(&d, &now, None),"no game known yet");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("playing.json"), r#"{"champion": 266, "lane": "top"}"#).unwrap();
        let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
        assert!(remember(&d, &now, Some((3071, 650))));
        let v = read();
        assert_eq!((&v["early"], &v["lane"]), (&json!([122, 122]), &json!("top")));
        remember(&d, &now, None);
        assert_eq!(read()["first"], json!([3071, 650]), "a restart keeps it");
        remember(&d, &Now { time: 90.0, ..now.clone() }, None);
        assert_eq!(read()["first"], json!(null), "left from another game");
        remember(&d, &Now { champion: 1, ..now }, None);
        assert!(std::fs::read_to_string(d.join("playing.json")).unwrap().contains("122"));
        let _ = std::fs::remove_dir_all(d);
    }
}
