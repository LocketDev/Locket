//! Keeps the marks over the game up to date (F16): one game, one thread, in whichever of the window and the tray is running.
//! A second thread asks Riot's local API, because an answer can take its time, and a third looks up
//! who's playing while the game loads.

use crate::draft::Lanes;
use crate::history;
use crate::hud::{self, Hud, Piece, Places};
use crate::lcu::{Lcu, install_dir};
use crate::live::{self, Client, Lane, Now, Pace, Plan};
use crate::panel::{self, Fonts, Painter, Panel, Pic};
use crate::players::{self, Teams};
use crate::riot;
use crate::statics::{self, Statics};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

static PLAYING: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// The last read of League's own settings files, so a whole game can go by without reading them again.
static LAST: Mutex<Option<(PathBuf, [Option<SystemTime>; 3], Screen)>> = Mutex::new(None);

/// The size set by hand, or 0 to go by League's own settings, and which marks show. Both can change during a game.
#[derive(Clone, Copy)]
pub struct Want { pub size: f32, pub marks: [bool; 6] }
static WANT: Mutex<Want> = Mutex::new(Want { size: 0.0, marks: [true; 6] });
pub fn tune(want: Want) { *lock(&WANT) = want }
/// Whether this mark shows: the loading screen's ten have the first switch, the others one each.
fn on(key: u8, marks: &[bool; 6]) -> bool { marks[(key as usize).saturating_sub(19).min(5)] }
/// How large League itself draws its HUD.
pub fn usual_size() -> f32 { Screen::now().hud }
/// The scoreboard is on no key we know, so what waits for it never shows.
pub fn odd_key() -> bool { Screen::now().board.is_empty() }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }

/// One client for all of the overlay's fetches, so a connection stays warm between them.
fn web() -> ureq::Agent {
    static WEB: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    WEB.get_or_init(statics::web).clone()
}

/// Call this with everything the engine says; the marks come and go by themselves.
pub fn follow(playing: bool, statics: Option<&Arc<Statics>>, want: Want) {
    tune(want);
    // League's fonts, the first time: long before a game, so that its loading screen has them. Once all three are on disk, no more stats.
    static EARLY: std::sync::Once = std::sync::Once::new();
    static HAVE: AtomicBool = AtomicBool::new(false);
    if !playing && statics.is_some() && !HAVE.load(SeqCst) {
        if statics::FONTS.iter().all(|f| statics::has_font(f)) { HAVE.store(true, SeqCst); }
        else { EARLY.call_once(|| { std::thread::spawn(|| { let web = web(); std::thread::scope(|t| for f in statics::FONTS { let web = &web; t.spawn(move || { statics::font(web, f); }); }); }); }) }
    }
    if !playing && let Some(st) = statics && !crate::win::test() { measure(&st.version) }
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

/// Where League has its own things in this patch, ahead of a game: after a patch the marks move along by themselves. While
/// that isn't out yet or the line is down, it's tried again after an hour, and the last ones count.
fn measure(version: &str) {
    static TRIED: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let patch = version.split('.').take(2).collect::<Vec<_>>().join(".");
    let mut tried = lock(&TRIED);
    if tried.as_ref().is_some_and(|t| t.0 == patch && t.1.elapsed() < Duration::from_secs(3600)) { return }
    *tried = Some((patch.clone(), Instant::now()));
    let file = places_file();
    let mark = file.with_extension("txt");
    if std::fs::read_to_string(&mark).is_ok_and(|t| t == patch) { return }
    std::thread::spawn(move || {
        let web = web();
        let mut all = [const { Value::Null }; 4];
        // The four files are independent questions: together, not one after another.
        let got: Vec<Option<Value>> = std::thread::scope(|t| Places::FILES.into_iter().map(|name| {
            let (web, patch) = (&web, &patch);
            t.spawn(move || statics::layout(web, patch, name))
        }).collect::<Vec<_>>().into_iter().map(|h| h.join().ok().flatten()).collect());
        for (v, new) in all.iter_mut().zip(got) { let Some(new) = new else { return }; *v = new }
        // One we can't make sense of is no better in an hour.
        if Places::read(&all).is_none_or(|p| crate::cache::write(&file, &p.pack()).is_ok()) { let _ = crate::cache::write(&mark, &patch); }
    });
}

fn places_file() -> PathBuf { statics::dir().join("hud/places.json") }

/// What the other threads found out.
#[derive(Default)]
struct Found { now: Mutex<Option<Now>>, teams: Mutex<Teams>, usual: Mutex<Option<f64>>, /** `now` is newer than what was drawn. */ news: AtomicBool }

/// How often the gold is asked for, and everything else.
const PURSE: Duration = Duration::from_millis(250);
const ALL: Duration = Duration::from_secs(1);

/// How long to leave League alone after an answer that took this long: three times as long at least, so a slow PC is asked less.
fn rest(took: Duration) -> Duration { PURSE.saturating_sub(took).max(took * 3).min(ALL) }

/// Until there's news, `other` says so, or `most` is over.
fn wait(news: &AtomicBool, most: Duration, step: Duration, other: impl Fn() -> bool) {
    let end = Instant::now() + most;
    while !news.swap(false, SeqCst) && !other() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() { return }
        std::thread::park_timeout(left.min(step));
    }
}

fn run(st: &Arc<Statics>) {
    let home = statics::dir();
    // Opened after champ select, it takes a moment until there's one.
    let plan = loop {
        if let Some(p) = Plan::load(&home) { break p }
        if !PLAYING.load(SeqCst) { return }
        sleep(Duration::from_secs(2));
    };
    let found: Arc<Found> = Arc::default();
    let mut screen = Screen::now();
    // A plan left over from another game must not show on the loading screen.
    let fresh = std::fs::metadata(home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(600));
    let asking = { let (st, found, home, marks) = (st.clone(), found.clone(), home.clone(), std::thread::current()); std::thread::spawn(move || ask(&Client::new(), &st, &found, &home, &marks, &PLAYING)) };
    let (st2, found2, plan2) = (st.clone(), found.clone(), plan.clone());
    std::thread::spawn(move || look_up(&st2, &found2, &plan2, fresh, &home));
    // It can be changed during a game, and then the marks come right away.
    while !screen.shows && PLAYING.load(SeqCst) { sleep(Duration::from_secs(5)); screen = Screen::now() }
    if screen.shows { draw(st, plan, screen, fresh, &found) }
    let _ = asking.join();
}

/// `marks` is the thread that draws: it's woken for each answer, so nothing waits for its next look.
fn ask(client: &Client, st: &Statics, found: &Found, home: &Path, marks: &std::thread::Thread, playing: &AtomicBool) {
    let tell = || { found.news.store(true, SeqCst); marks.unpark() };
    let (mut kept, mut first, mut last) = (None, live::First::default(), None::<(Instant, i64)>);
    while playing.load(SeqCst) {
        let mut at = Instant::now();
        if let Some((all, had)) = last && all.elapsed() < ALL {
            // Only the next item needs it sooner.
            if !lock(&WANT).marks[2] { sleep(ALL.saturating_sub(all.elapsed())); continue }
            // No answer to this one alone: everything comes when it's due.
            let Some((gold, level)) = client.purse() else { sleep(PURSE); continue };
            // Less than before is something bought: with the old items it would count twice, so those come first.
            if gold >= had {
                last = Some((all, gold));
                if let Some(n) = lock(&found.now).as_mut().filter(|n| (n.gold, n.level) != (gold, level)) { (n.gold, n.level) = (gold, level); tell() }
                sleep(rest(at.elapsed()));
                continue;
            }
            at = Instant::now();
        }
        let sp = crate::otel::span("overlay.ask");
        let n = client.now(st);
        drop(sp);
        let Some(n) = n else {
            // One missed answer is no reason to blink.
            last = None;
            sleep(Duration::from_millis(500));
            continue;
        };
        last = Some((at, n.gold));
        *lock(&found.now) = Some(n.clone());
        tell();
        let took = at.elapsed();
        let new = (n.early.clone(), first.seen(&n, st));
        if kept.as_ref() != Some(&new) && remember(home, &n, new.1) { kept = Some(new) }
        sleep(rest(took));
    }
}

/// Everyone's rank for the loading screen, and how many minions you usually get.
fn look_up(st: &Statics, found: &Found, plan: &Plan, fresh: bool, home: &Path) {
    // An old one may be of another game; which champion it is comes from this one then.
    let of_now = if fresh { None } else {
        let me = loop {
            if let Some(n) = &*lock(&found.now) { break n.champion }
            if !PLAYING.load(SeqCst) { return }
            sleep(Duration::from_secs(1));
        };
        let Some(p) = Plan::load(home).filter(|p| p.champion == me) else { return };
        Some(p)
    };
    let plan = of_now.as_ref().unwrap_or(plan);
    let lane = !matches!(plan.lane.as_str(), "" | "support");
    if lane { *lock(&found.usual) = usual(&history::load(home), plan.champion, &plan.lane) }
    let Some(lcu) = Lcu::find(&install_dir()) else { return };
    let mut sp = crate::otel::span("overlay.look_up");
    sp.set("waits", true);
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

/// Where the player dragged the marks to, by `Piece::key`. Before there was one file for all of them the curve had its own.
fn spots(home: &Path) -> HashMap<u8, (f32, f32)> {
    let read = |name: &str| std::fs::read_to_string(home.join(name)).ok();
    read(SPOTS).map_or_else(|| read("graph-pos.json").and_then(|t| serde_json::from_str(&t).ok()).map(|p| HashMap::from([(20, p)])), |t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
const SPOTS: &str = "marks-pos.json";

fn fonts() -> Fonts { statics::FONTS.map(statics::saved_font) }

fn draw(st: &Statics, mut plan: Plan, mut screen: Screen, fresh: bool, found: &Found) {
    let Some(mut brush) = Painter::new(fonts()) else { return };
    let mut coming = fetch(&plan, st);
    let bytes = |p: Pic| match p { Pic::Ability(c, key) => statics::saved_icon(&st.ability(c, key)?), Pic::Item(id) => statics::saved_icon(&st.item_icon(id)), Pic::Own(name) => riot::icon(name).map(<[u8]>::to_vec) };
    let mut windows: HashMap<u8, (Panel, Option<(Piece, (i32, i32))>)> = HashMap::new();
    let (mut lane, mut pace, mut ahead, mut at) = (Lane::of(&plan), Pace::default(), None, 0.0);
    let home = statics::dir();
    // Where the marks are by themselves is kept after they're gone: two of them leave with the Tab that let them be dragged.
    let (mut moved, mut usual) = (spots(&home), HashMap::new());
    // Without any saved the ones counted beforehand have to do.
    let lanes = crate::cache::load(&home, "lanes").and_then(|s| Lanes::load(&s.text)).unwrap_or_default();
    let places = std::fs::read_to_string(places_file()).ok().and_then(|t| Places::unpack(&t)).unwrap_or_default();
    let mut looked = Instant::now();
    let mut planned = None;
    while PLAYING.load(SeqCst) {
        // The size of the HUD can be changed during a game too.
        if looked.elapsed() > Duration::from_secs(3) { (looked, screen) = (Instant::now(), Screen::now()) }
        let now = lock(&found.now).clone();
        // The enemies, and in Swiftplay which of your two champions it is, can come only while the game loads.
        let other = match &now {
            None if fresh && plan.enemy == 0 => plan_text(&home, &mut planned).and_then(|t| Plan::first(&t)),
            Some(n) if at == 0.0 || n.champion != plan.champion && n.time != at => plan_text(&home, &mut planned).and_then(|t| Plan::choose(&t, n).or_else(|| Plan::first(&t).filter(|p| p.champion == n.champion))),
            _ => None,
        };
        if let Some(p) = other.filter(|p| *p != plan) { (lane, coming) = (Lane::of(&p), fetch(&p, st)); plan = p }
        if let Some(n) = now.as_ref().filter(|n| n.time != at) {
            let faced = (plan.enemy, plan.partner);
            plan.seen(n, &lanes);
            if (plan.enemy, plan.partner) != faced { lane = Lane::of(&plan) }
            (at, ahead) = (n.time, lock(&found.usual).and_then(|u| pace.ahead(n, u)));
        }
        if coming.as_ref().is_some_and(|c| c.is_finished()) {
            coming = None;
            if let Some(b) = Painter::new(fonts()) { brush = b }
            for w in windows.values_mut() { w.1 = None }
        }
        // Only over League itself: never over a browser or a chat the player went to.
        let there = panel::game();
        let game = there.filter(|_| screen.shows && now.as_ref().map_or(fresh, |n| n.champion == plan.champion));
        let tab = game.is_some() && now.is_some() && panel::held(&screen.board);
        let Want { size: by_hand, marks } = *lock(&WANT);
        let (mut pieces, from) = game.map_or_else(Default::default, |(left, top, right, bottom)| {
            let size = ((right - left) as f32, (bottom - top) as f32);
            (hud::stretched(size, screen.picture, |size| match &now {
                Some(n) => hud::playing(size, Hud { size: if by_hand > 0.0 { by_hand.clamp(0.5, 1.5) } else { screen.hud }, at: places, mirrored: screen.mirrored }, &live::look(&plan, &lane, n, tab, ahead, st)),
                None => hud::loading(size, &lock(&found.teams), &plan, &lane),
            }), (left, top))
        });
        pieces.retain(|p| on(p.key, &marks));
        if let Some(game) = game { for p in &pieces { usual.insert(p.key, ([p.x, p.y, p.w, p.h], game)); } }
        for (key, w) in windows.iter_mut().filter(|w| *w.0 >= 20) {
            w.0.set_movable(tab && pieces.iter().any(|p| p.key == *key), game);
            let (to, reset) = w.0.take_drag();
            if reset { moved.remove(key); }
            else if let (Some((x, y)), Some(&(at, (l, t, r, b)))) = (to, usual.get(key)) { moved.insert(*key, hud::spot(*key, at, (x - l, y - t), (r - l, b - t))); }
            else { continue }
            let _ = crate::cache::write(&home.join(SPOTS), &json!(moved).to_string());
            // It isn't where it was last drawn.
            if w.1.is_some() { w.1 = Some((Piece { key: *key, x: 0, y: 0, w: 0, h: 0, ops: vec![] }, from)) }
        }
        if let Some((l, t, r, b)) = game { for p in &mut pieces { if let Some(s) = moved.get(&p.key) { (p.x, p.y) = hud::put(p.key, [p.x, p.y, p.w, p.h], *s, (r - l, b - t)) } } }
        for (key, w) in &mut windows { if !pieces.iter().any(|p| p.key == *key) && w.1.take().is_some() { w.0.hide() } }
        let mut dragging = false;
        for p in pieces {
            let Some(w) = (match windows.entry(p.key) {
                std::collections::hash_map::Entry::Occupied(e) => Some(e.into_mut()),
                std::collections::hash_map::Entry::Vacant(e) => Panel::new().map(|w| e.insert((w, None))),
            }) else { continue };
            if p.key >= 20 {
                w.0.set_movable(tab, game);
                if w.0.dragging() { dragging = true; continue; }
            }
            let new = Some((p, from));
            if w.1 != new { let _sp = crate::otel::span("overlay.mark"); let p = &new.as_ref().unwrap().0; w.0.show(&brush.draw(p, &bytes), from.0 + p.x, from.1 + p.y); w.1 = new }
        }
        Panel::pump();
        // An answer wakes this, and so do the scoreboard's key, whose marks should come up with League's own, and League coming or going.
        let most = match &now { _ if tab || dragging => 16, _ if game.is_none() => 500, None => 100, Some(_) => 250 };
        let step = Duration::from_millis(if game.is_some() { 50 } else { 250 });
        wait(&found.news, Duration::from_millis(most), step, || panel::game() != there || game.is_some() && now.is_some() && panel::held(&screen.board) != tab);
    }
}

/// Pictures the window hasn't shown before, now that the game is still loading. Later nothing is asked for.
fn fetch(plan: &Plan, st: &Statics) -> Option<std::thread::JoinHandle<()>> {
    // The two of each tip on the loading screen come first: it can be short. Then what there is to buy.
    let tips = [plan.enemy, plan.partner].into_iter().filter(|e| *e > 0).filter_map(|e| Some((e, crate::duels::answers(plan.champion, e).into_iter().next()?)));
    let abilities = tips.flat_map(|(e, a)| a.yours.iter().map(|t| (plan.champion, t.key)).chain([(e, a.theirs.key)]).collect::<Vec<_>>()).filter_map(|(c, key)| st.ability(c, key));
    let items = plan.items.iter().flat_map(|i| std::iter::once(i).chain(st.parts(*i))).chain(&live::EXTRAS).map(|&i| st.item_icon(i));
    // A shared part is asked for once, and only what's not on disk: a stat, not a read of every picture.
    let mut seen = HashSet::new();
    let icons: Vec<String> = abilities.chain(items).filter(|p| seen.insert(p.clone())).filter(|p| !statics::has_icon(p)).collect();
    let letters = statics::FONTS.iter().any(|f| !statics::has_font(f));
    (letters || !icons.is_empty()).then(|| std::thread::spawn(move || {
        let web = web();
        // The three fonts are independent questions: together, so the marks' text is there sooner.
        if letters { std::thread::scope(|t| for f in statics::FONTS { let web = &web; t.spawn(move || { statics::font(web, f); }); }); }
        // The icons too, a few at a time, and a miss stops the rest, as before.
        if !icons.is_empty() {
            let many = icons.len().min(statics::AT_ONCE / 2);
            let next = Mutex::new(icons.into_iter());
            let stop = AtomicBool::new(false);
            std::thread::scope(|t| for _ in 0..many {
                let (next, stop) = (&next, &stop);
                let web = &web;
                t.spawn(move || loop {
                    if stop.load(SeqCst) { return }
                    let Some(p) = next.lock().unwrap_or_else(|p| p.into_inner()).next() else { return };
                    if statics::icon(web, &p).is_none() { stop.store(true, SeqCst); return }
                });
            });
        }
    }))
}

/// The text of plan.json, read again only when the file has changed; one that can't be read just now is tried again next time.
fn plan_text(home: &Path, cache: &mut Option<(Option<SystemTime>, Option<String>)>) -> Option<String> {
    let file = home.join("plan.json");
    let at = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    if cache.as_ref().is_none_or(|(t, _)| *t != at) {
        let read = std::fs::read_to_string(&file);
        let ok = read.is_ok();
        // One that can't be read just now is tried again next time; a file created between the stat and the read is returned but not cached under the wrong stamp.
        if ok == at.is_some() { *cache = Some((at, read.ok())); } else { return read.ok(); }
    }
    cache.as_ref().and_then(|(_, t)| t.clone())
}

/// Leave the early deaths and the first big item where the result will find them.
fn remember(home: &Path, now: &Now, first: Option<(i64, i64)>) -> bool {
    let file = home.join("playing.json");
    let Some(mut v) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return false };
    if v["champion"] != now.champion { return true } // Another game than the one we know.
    v["early"] = json!(now.early);
    // Locket can start again in the middle of a game; what it saw before that still counts.
    if history::first(&v["first"]).is_none_or(|f| f.1 > now.time as i64) { v["first"] = json!(first) }
    crate::cache::write(&file, &v.to_string()).is_ok()
}

/// League is set to full screen. Tried on 25 December: a window on top of everything still isn't on the
/// monitor then, and drawing from inside League is what cheats do.
pub fn covered() -> bool { !Screen::now().shows }

/// The first time Locket opens beside an installed League it sees to that by itself, and never again: full screen after that is
/// what the player chose, and then there's a button. Says whether it switched.
pub fn uncover_once() -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    // Unit tests run beside the real League and the player's own settings.
    if cfg!(test) || DONE.load(SeqCst) || panel::running() || !install_dir().join("Config/game.cfg").is_file() { return false }
    DONE.store(true, SeqCst);
    // Noted before it's done: rather not at all than at every start.
    first(&statics::dir().join("borderless.txt")) && uncover()
}

/// Whether this is the first time, which it isn't from then on.
fn first(mark: &Path) -> bool { !mark.exists() && crate::cache::write(mark, "1").is_ok() }

/// Set League to Borderless, which fills the screen too. Not during a game: League writes this file itself when one ends.
pub fn uncover() -> bool {
    let file = install_dir().join("Config/game.cfg");
    let written = std::fs::read_to_string(&file).ok().and_then(|t| borderless(&t)).is_some_and(|t| crate::cache::write(&file, &t).is_ok());
    // The file changed under the last read: forget it before asking what League shows now.
    if written { Screen::forget(); }
    written && !covered()
}

/// 0 is full screen, 1 a window and 2 borderless. Everything else in the file stays as it is.
fn borderless(cfg: &str) -> Option<String> {
    let mut found = false;
    let all: String = cfg.split_inclusive('\n').map(|l| if l.trim() == "WindowMode=0" { found = true; l.replacen('0', "2", 1) } else { l.into() }).collect();
    found.then_some(all)
}

/// How League shows its game, from its own settings files.
#[derive(Clone, Debug, PartialEq)]
struct Screen {
    /// See `hud::size`.
    hud: f32,
    /// Nothing can be shown over a game in full screen.
    shows: bool,
    /// What League draws at when it's borderless, which can have another shape than the screen it then fills.
    picture: Option<(f32, f32)>,
    /// The blue side of the scoreboard is the other way round.
    mirrored: bool,
    /// What holds the scoreboard open: any of these, each with all its keys.
    board: Vec<Vec<i32>>,
}

/// What League's files say for this setting: `Name=value`, or `"name": "Name"` with its `"value"` after it.
fn setting<'a>(file: &'a str, name: &str) -> Option<&'a str> {
    if let Some(v) = file.lines().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix('=')) { return Some(v.trim()) }
    let rest = &file[file.find(&format!("\"{name}\""))? + name.len() + 2..];
    let rest = rest[..rest.find('}').unwrap_or(rest.len())].split_once("\"value\"")?.1.split_once('"')?.1;
    Some(rest.split_once('"')?.0)
}

/// The keys in `[Tab]` or `[Shift][x],[F1]`, as Windows numbers them. A way with one we don't know is left out.
fn keys(bound: &str) -> Vec<Vec<i32>> {
    let key = |k: &str| Some(match k.to_ascii_lowercase().as_str() {
        "tab" => 0x09, "shift" => 0x10, "ctrl" => 0x11, "alt" => 0x12, "space" | " " => 0x20, "`" => 0xC0,
        // The mouse's wheel and the two at its side.
        "button 3" => 0x04, "button 4" => 0x05, "button 5" => 0x06,
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.as_bytes()[0].to_ascii_uppercase() as i32,
        k => 0x6F + k.strip_prefix('f')?.parse::<i32>().ok().filter(|n| (1..=12).contains(n))?,
    });
    bound.split("],[").filter_map(|way| way.trim_matches(['[', ']']).split("][").map(key).collect()).collect()
}

impl Screen {
    fn now() -> Screen { Screen::of(&install_dir().join("Config")) }

    /// League's own files, read again only when one of them has changed: a whole game can go by with no read at all.
    fn of(dir: &Path) -> Screen {
        let at = |f: &str| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok();
        let stamp = ["game.cfg", "input.ini", "PersistedSettings.json"].map(|f| at(f));
        let mut last = lock(&LAST);
        if let Some((d, t, s)) = &*last && d.as_path() == dir && *t == stamp { return s.clone() }
        let [cfg, input, saved] = ["game.cfg", "input.ini", "PersistedSettings.json"].map(|f| std::fs::read_to_string(dir.join(f)));
        let s = Screen::read(cfg.as_deref().unwrap_or_default(), input.as_deref().unwrap_or_default(), saved.as_deref().unwrap_or_default(), [stamp[2] > stamp[0], stamp[2] > stamp[1]]);
        // One that can't be read just now is tried again next time; a file created between the stat and the read is not cached under the wrong stamp.
        if [&cfg, &input, &saved].iter().enumerate().all(|(i, t)| t.is_ok() == stamp[i].is_some()) { *last = Some((dir.to_path_buf(), stamp, s.clone())); }
        s
    }

    /// Forget the last read: one of the files was just written here.
    fn forget() { *lock(&LAST) = None; }
    /// The account's settings are in `saved` too. `newer` says whether that's from after `cfg`, and after `input`. Which window it is
    /// belongs to this PC, and is in `cfg` alone. What's in neither is as League comes: the smallest HUD, and Tab.
    fn read(cfg: &str, input: &str, saved: &str, newer: [bool; 2]) -> Screen {
        let either = |own: &str, newer: bool, k: &str| { let all = if newer { [saved, own] } else { [own, saved] }; all.into_iter().find_map(|f| setting(f, k)).map(str::to_string) };
        let number = |k: &str| either(cfg, newer[0], k).and_then(|v| v.parse::<f32>().ok()).filter(|n| n.is_finite());
        let side = |k: &str| setting(cfg, k).and_then(|v| v.parse::<f32>().ok()).filter(|n| (200.0..20000.0).contains(n));
        Screen {
            picture: side("Width").zip(side("Height")).filter(|_| setting(cfg, "WindowMode") == Some("2")),
            hud: hud::size(number("GlobalScale").unwrap_or(0.0)), shows: setting(cfg, "WindowMode") != Some("0"), mirrored: number("MirroredScoreboard") == Some(1.0),
            board: either(input, newer[1], "evtHoldShowScoreBoard").map_or_else(|| vec![vec![0x09]], |b| keys(&b)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks a League whose player has this much gold and these items until `f` is content, and says what was asked.
    fn asked(purse: bool, purses: [i64; 2], f: impl Fn(&Now) -> bool) -> (Now, Vec<String>) {
        let log = Arc::new(Mutex::new(vec![]));
        let seen = log.clone();
        let url = crate::lcu::tests::serve(move |what, _| {
            let name = what.rsplit('/').next().unwrap().to_string();
            let mut log = lock(&seen);
            log.push(name.clone());
            let at = log.iter().filter(|n| **n == "activeplayer").count();
            // The second time it's asked for, the player has been to the shop, or killed someone.
            let gold = if at < 2 { purses[0] } else { purses[1] };
            let items = if gold < purses[0] { json!([{"itemID": 1055, "count": 1, "slot": 0}]) } else { json!([]) };
            let me = json!({"riotId": "me", "level": 3 + at.min(2), "currentGold": gold});
            if name == "activeplayer" { return if purse { (200, "", me.to_string()) } else { (404, "", "{}".into()) } }
            (200, "", json!({"activePlayer": me, "allPlayers": [{"riotId": "me", "team": "ORDER", "rawChampionName": "x_Ahri", "items": items}], "gameData": {"gameTime": 20.0, "gameMode": "CLASSIC", "mapNumber": 11}}).to_string())
        });
        let (found, playing) = (Found::default(), AtomicBool::new(true));
        let me = std::thread::current();
        let now = std::thread::scope(|t| {
            t.spawn(|| ask(&Client::at(url), &Statics::default(), &found, Path::new("no such folder"), &me, &playing));
            let end = Instant::now() + Duration::from_secs(10);
            let now = loop {
                wait(&found.news, Duration::from_secs(1), Duration::from_millis(50), || false);
                if let Some(n) = lock(&found.now).clone() {
                    assert!(n.gold >= purses[0] || !n.items.is_empty(), "the gold is spent and the item isn't there");
                    if f(&n) { break Some(n) }
                }
                if Instant::now() > end { break None }
            };
            playing.store(false, SeqCst);
            now
        });
        let log = lock(&log).clone();
        (now.expect("it never came"), log)
    }

    #[test]
    fn gold_and_level_come_between_two_looks_at_everything() {
        let (now, log) = asked(true, [500, 800], |n| n.gold == 800);
        assert_eq!((now.level, log), (5, ["allgamedata", "activeplayer", "activeplayer"].map(String::from).to_vec()), "before everything is asked again");
    }

    #[test]
    fn something_bought_shows_with_the_gold_it_cost() {
        let (now, log) = asked(true, [500, 50], |n| n.gold == 50);
        assert_eq!((now.items, &log[..4]), (vec![1055], &["allgamedata", "activeplayer", "activeplayer", "allgamedata"].map(String::from)[..]), "not a second later");
    }

    #[test]
    fn without_the_small_answer_everything_is_still_asked_once_a_second() {
        let (_, log) = asked(false, [500, 800], |n| n.gold == 800);
        assert!(log.iter().filter(|n| *n == "allgamedata").count() == 2 && log.len() >= 4, "{log:?}");
    }

    #[test]
    fn a_slow_league_is_asked_less() {
        assert_eq!([0, 50, 100, 200, 2000].map(|ms| rest(Duration::from_millis(ms)).as_millis()), [250, 200, 300, 600, 1000]);
    }

    #[test]
    fn leagues_own_files_are_read_again_only_when_they_change() {
        let d = crate::cache::tests::home("screen");
        std::fs::create_dir_all(&d).unwrap();
        let cfg = d.join("game.cfg");
        std::fs::write(&cfg, "[General]\nWindowMode=1\n[HUD]\nGlobalScale=1.0000\n").unwrap();
        let first = Screen::of(&d);
        assert!((first.hud - 1.0).abs() < 1e-3 && first.shows);
        assert_eq!(Screen::of(&d), first, "unchanged files give the same answer");
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&cfg, "[General]\nWindowMode=0\n[HUD]\nGlobalScale=0.5000\n").unwrap();
        let second = Screen::of(&d);
        assert!(!second.shows && second.hud != first.hud, "a changed file is read again");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_plan_file_is_read_again_only_when_it_changes() {
        let d = crate::cache::tests::home("plan");
        std::fs::create_dir_all(&d).unwrap();
        let mut cache = None;
        assert_eq!(plan_text(&d, &mut cache), None, "no plan yet");
        Plan { champion: 103, ..Default::default() }.save(&d);
        assert_eq!(plan_text(&d, &mut cache).and_then(|t| Plan::first(&t)).map(|p| p.champion), Some(103));
        std::thread::sleep(std::time::Duration::from_millis(20));
        Plan { champion: 266, ..Default::default() }.save(&d);
        assert_eq!(plan_text(&d, &mut cache).and_then(|t| Plan::first(&t)).map(|p| p.champion), Some(266), "a changed file is read again");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_size_of_the_hud_comes_from_leagues_own_settings() {
        let read = |cfg: &str| Screen::read(cfg, "", "", [false; 2]);
        let s = read("[General]\nWindowMode=1\n[HUD]\nGlobalScale=1.0000\n");
        assert!((s.hud - 1.0).abs() < 1e-3 && s.shows && !s.mirrored);
        assert_eq!(read("GlobalScale=0.0000\r\nMinimapScale=1.2").hud, 0.66, "the smallest it goes");
        assert_eq!(read(""), Screen { hud: 0.66, shows: true, picture: None, mirrored: false, board: vec![vec![9]] }, "as League comes");
        assert!(!read("WindowMode=0\r\n").shows);
        assert_eq!(["2", "1"].map(|m| read(&format!("Height=1080\r\nWidth=1920\r\nWindowMode={m}")).picture), [Some((1920.0, 1080.0)), None], "a window is as large as its picture");
        // The account's own copy counts when it's newer, or when the other doesn't say.
        let saved = r#"{"files": [{"sections": [{"settings": [{"name": "GlobalScale", "value": "1.0000"}, {"name": "MirroredScoreboard", "value": "1"}, {"name": "evtHoldShowScoreBoard", "value": "[Shift][x],[F1]"}]}]}]}"#;
        let both = |newer| Screen::read("GlobalScale=0.0000", "evtHoldShowScoreBoard=[z]", saved, [newer; 2]);
        assert_eq!((both(true).hud, both(true).board), (1.0, vec![vec![0x10, 0x58], vec![0x70]]));
        assert_eq!((both(false).hud, both(false).board, both(false).mirrored), (0.66, vec![vec![0x5A]], true));
    }

    #[test]
    fn the_scoreboard_can_be_on_any_key() {
        assert_eq!([keys("[Tab]"), keys("[`],[Space]"), keys("[f12]")], [vec![vec![9]], vec![vec![0xC0], vec![0x20]], vec![vec![0x7B]]]);
        assert_eq!([keys("[Button 4]"), keys("[Tab],[[]")], [vec![vec![5]], vec![vec![9]]], "one we know is enough");
        assert_eq!([keys("[<Unbound>]"), keys("[Shift][Odd]"), keys("")], [const { Vec::<Vec<i32>>::new() }; 3], "none we know, so no marks without a scoreboard");
    }

    #[test]
    fn league_is_switched_by_itself_only_once() {
        let d = crate::cache::tests::home("borderless");
        let mark = d.join("borderless.txt");
        assert_eq!([first(&mark), first(&mark)], [true, false]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn switching_to_borderless_changes_that_one_line() {
        let cfg = "[General]\r\nWidth=1920\r\nWindowMode=0\r\n[HUD]\nGlobalScale=0.0000";
        let new = borderless(cfg).unwrap();
        assert_eq!(new, "[General]\r\nWidth=1920\r\nWindowMode=2\r\n[HUD]\nGlobalScale=0.0000");
        assert!(Screen::read(&new, "", "", [false; 2]).shows);
        assert_eq!([borderless(&new), borderless("")], [None, None], "nothing to change");
    }

    #[test]
    fn dragged_marks_are_there_in_the_next_game() {
        let d = crate::cache::tests::home("spots");
        std::fs::create_dir_all(&d).unwrap();
        assert!(spots(&d).is_empty());
        std::fs::write(d.join("graph-pos.json"), "[0.0,1.0]").unwrap();
        assert_eq!(spots(&d), HashMap::from([(20, (0.0, 1.0))]), "a curve moved before the others could be");
        let all = HashMap::from([(21, (0.25, 0.5)), (22, (-0.125, 0.0))]);
        crate::cache::write(&d.join(SPOTS), &json!(all).to_string()).unwrap();
        assert_eq!(spots(&d), all, "and it stays put back once it is");
        std::fs::write(d.join(SPOTS), "broken").unwrap();
        assert!(spots(&d).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn each_mark_has_its_own_switch() {
        let shown = |off: usize| { let mut m = [true; 6]; m[off] = false; [0, 9, 20, 21, 22, 23, 24].into_iter().filter(|&k| !on(k, &m)).collect::<Vec<u8>>() };
        assert_eq!([0, 1, 2, 3, 4, 5].map(shown), [vec![0, 9], vec![20], vec![21], vec![22], vec![23], vec![24]]);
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
