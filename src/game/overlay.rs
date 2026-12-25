//! Keeps the in-game panel up to date (F16): one game, one thread, inside the tray process.
//! A second thread asks Riot's local API once a second, because an answer can take its time.

use crate::live::{Client, Now, Plan, Show, frame};
use crate::panel::{self, Icon, Painter, Panel};
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

static PLAYING: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Call this with everything the engine says; it starts and stops the panel by itself.
/// `own` lets it follow the player's gold and items.
pub fn follow(playing: bool, statics: Option<&Arc<Statics>>, own: bool) {
    PLAYING.store(playing, SeqCst);
    let Some(st) = statics.filter(|s| playing && s.items.get().is_some()).cloned() else { return };
    if RUNNING.swap(true, SeqCst) { return }
    std::thread::spawn(move || {
        run(&st, own);
        // A game nobody planned for ends here too; wait it out instead of trying again and again.
        while PLAYING.load(SeqCst) { std::thread::sleep(Duration::from_secs(1)) }
        RUNNING.store(false, SeqCst);
    });
}

fn run(st: &Arc<Statics>, own: bool) {
    let home = statics::dir();
    let Some(plan) = Plan::load(&home) else { return };
    let seen: Arc<Mutex<Option<Now>>> = Arc::default();
    let (st2, seen2, home2) = (st.clone(), seen.clone(), home.clone());
    let asking = std::thread::spawn(move || {
        let client = Client::new();
        let mut early = None;
        while PLAYING.load(SeqCst) {
            let now = client.now(&st2);
            if let Some(n) = &now && early.as_ref() != Some(&n.early) && remember(&home2, n) { early = Some(n.early.clone()) }
            // One missed answer is no reason to blink.
            if now.is_some() { *seen2.lock().unwrap_or_else(|p| p.into_inner()) = now }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    let map = Minimap::read(&std::fs::read_to_string(crate::lcu::install_dir().join("Config/game.cfg")).unwrap_or_default());
    // A plan left over from another game must not show on the loading screen.
    let fresh = std::fs::metadata(home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(600));
    if map.shows { draw(st, plan, own, &map, fresh, &seen) }
    let _ = asking.join();
}

fn draw(st: &Statics, mut plan: Plan, own: bool, map: &Minimap, fresh: bool, seen: &Mutex<Option<Now>>) {
    let (Some(mut painter), Some(mut window)) = (Painter::new(), Panel::new()) else { return };
    let mut coming = fetch(&plan, st);
    let me = plan.champion;
    // The scenes draw the player as champion 0.
    let path = |i: Icon| match i { Icon::Champion(0) => st.champion_icon(me), Icon::Champion(c) => st.champion_icon(c), Icon::Item(i) => Some(st.item_icon(i)), Icon::Ability(c, k) => st.ability(c, k) };
    let icons = |i: Icon| statics::saved_icon(&path(i)?);
    let (began, mut last) = (Instant::now(), None);
    while PLAYING.load(SeqCst) {
        window.pump();
        let now = seen.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(n) = &now { plan.seen(n) }
        let mine = now.as_ref().map_or(fresh, |n| n.champion == plan.champion);
        // Only over League itself: never over a browser or a chat the player went to.
        let Some((game, f)) = panel::game().filter(|_| mine).and_then(|g| Some((g, frame(&plan, now.as_ref(), panel::tab(), own, st)?))) else {
            if last.take().is_some() { window.hide() }
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        let (_, top, _, bottom) = game.rect;
        let scale = panel::scale(bottom - top, map.scale);
        // Scenes move only while there's time to look; the rest is drawn once per change.
        let moving = f.show != Show::Small && !f.cues.is_empty();
        if coming.as_ref().is_some_and(|c| c.is_finished()) { (coming, last) = (None, None) }
        let state = (f, game.rect);
        if moving || last.as_ref() != Some(&state) {
            let image = painter.draw(&state.0, scale, moving.then(|| began.elapsed().as_secs_f32()), &icons);
            let (x, y) = panel::place(state.0.show, (image.width, image.height), game.rect, map.scale, map.left);
            window.show(&image, x, y);
            last = Some(state);
        }
        std::thread::sleep(Duration::from_millis(if moving { 50 } else { 100 }));
    }
    window.hide();
}

/// Icons the window hasn't shown before, now that the game is still loading. Later nothing is asked for.
fn fetch(plan: &Plan, st: &Statics) -> Option<std::thread::JoinHandle<()>> {
    let cues = |c: i64| crate::cards::card(c).iter().filter_map(move |q| st.ability(c, q.key));
    let paths: Vec<String> = plan.foes.iter().chain([&plan.enemy, &plan.champion]).filter_map(|&c| st.champion_icon(c)).chain(cues(plan.enemy))
        .chain(plan.items.iter().flat_map(|&i| std::iter::once(i).chain(st.parts(i).iter().copied())).map(|i| st.item_icon(i)))
        .filter(|p| statics::saved_icon(p).is_none()).collect();
    (!paths.is_empty()).then(|| std::thread::spawn(move || { let web = statics::web(); for p in paths { if statics::icon(&web, &p).is_none() { break } } }))
}

/// Leave the early deaths where the result will find them.
fn remember(home: &Path, now: &Now) -> bool {
    let file = home.join("playing.json");
    let Some(mut v) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return false };
    if v["champion"] != now.champion { return true } // Another game than the one we know.
    v["early"] = json!(now.early);
    crate::cache::write(&file, &v.to_string()).is_ok()
}

/// How League draws its minimap, from its own settings file.
#[derive(Debug, PartialEq)]
struct Minimap { scale: f32, left: bool, /** Nothing can be shown over a game in full screen. */ shows: bool }

impl Minimap {
    fn read(cfg: &str) -> Minimap {
        let get = |k: &str| cfg.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=')?.trim().parse::<f32>().ok());
        // League's 1.0 is about three quarters of the size the panel was drawn for. To be checked in the trial.
        Minimap { scale: (get("MinimapScale").unwrap_or(1.0) * 0.77).clamp(0.5, 1.4), left: get("FlipMiniMap") == Some(1.0), shows: get("WindowMode") != Some(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_minimap_comes_from_leagues_own_settings() {
        let m = Minimap::read("[General]\nWindowMode=1\n[HUD]\nMinimapScale=1.2000\nFlipMiniMap=1\n");
        assert!((m.scale - 0.924).abs() < 1e-3 && m.left && m.shows);
        assert!(!Minimap::read("WindowMode=0\r\n").shows);
        assert_eq!(Minimap::read(""), Minimap { scale: 0.77, left: false, shows: true });
        assert_eq!(Minimap::read("MinimapScale=99").scale, 1.4);
    }

    #[test]
    fn early_deaths_are_left_for_the_result() {
        let d = crate::cache::tests::home("early");
        let now = Now { champion: 266, early: vec![122, 122], ..Default::default() };
        assert!(!remember(&d, &now), "no game known yet");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("playing.json"), r#"{"champion": 266, "lane": "top"}"#).unwrap();
        assert!(remember(&d, &now));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
        assert_eq!((&v["early"], &v["lane"]), (&json!([122, 122]), &json!("top")));
        remember(&d, &Now { champion: 1, ..now });
        assert!(std::fs::read_to_string(d.join("playing.json")).unwrap().contains("122"));
        let _ = std::fs::remove_dir_all(d);
    }
}
