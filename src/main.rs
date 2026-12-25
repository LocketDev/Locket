//! hexlite: imports OP.GG runes, items and spells into League, and stays out of the game's way.
//!
//! One exe, two modes, one running at a time. The window (Rune, GPU) is for champ select. The
//! tray watcher has no window, renderer or timers: it sleeps on the League client's socket.
//! Each starts the other and exits, so nothing of the window is left in memory during a game.

#![windows_subsystem = "windows"]

/// What to do: pure rules and tables, no network and no window.
mod advice { pub mod cards; pub mod counter; pub mod draft; pub mod duels; pub mod history; pub mod matchup; pub mod notes; pub mod picks; pub mod pool; pub mod power; pub mod styles; }
/// The outside: the League client, OP.GG, Riot's game data, and what is saved of them.
mod league { pub mod cache; pub mod lcu; pub mod opgg; pub mod statics; pub mod words; }
/// The panel over the game.
mod game { pub mod live; pub mod overlay; pub mod panel; pub mod scene; }
mod engine;
mod ui;
mod win;

use advice::{cards, counter, draft, history, matchup, notes, picks, pool, power, styles};
use game::{live, overlay, panel, scene};
use league::{cache, lcu, opgg, statics, words};

use engine::{Engine, Phase, Settings};
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

/// Set when the user quits, so closing the window doesn't leave the watcher behind.
static QUIT: AtomicBool = AtomicBool::new(false);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--tray") => watcher(),
        Some("--window") => window(),
        Some("--demo") => demo(),
        None if win::show_running_watcher() => {}
        _ => window(),
    }
}

fn start(mode: &str) {
    if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).arg(mode).spawn(); }
}

fn tray(open: impl Fn() + Send + Sync + 'static, quit: impl Fn() + Send + Sync + 'static) -> Option<Tray> {
    let spec = TraySpec::new("hexlite", "hexlite", TrayIcon::rgba(32, 32, hexagon(32))).tooltip("hexlite")
        .menu(vec![TrayItem::action("open", "Open hexlite"), TrayItem::action("quit", "Quit")]);
    Tray::new(spec, move |e| match e {
        TrayEvent::Activate { .. } => open(),
        TrayEvent::Menu(id) if id == "open" => open(),
        TrayEvent::Menu(id) if id == "quit" => quit(),
        _ => {}
    }).ok()
}

fn watcher() {
    let Some(show) = win::ShowSignal::create() else { return };
    win::eco();
    let settings = Settings::load();
    let icon = tray(move || show.set(), move || { QUIT.store(true, SeqCst); show.set() });
    // With the popup on, the window it opens does the importing.
    let mine = if settings.popup { Settings { runes: false, items: false, spells: false, popup: true, ..settings } } else { settings };
    Engine::start(mine, true, move |v| {
        overlay::follow(settings.show && v.phase == Phase::Game, v.statics.as_ref(), settings.live);
        if settings.popup && v.phase == Phase::Select { show.set() }
    });
    show.wait();
    drop(icon);
    if !QUIT.load(SeqCst) { start("--window") }
}

fn window() {
    let app = ui::app();
    if !rune::is_headless() && !rune::single_instance("hexlite") { return }
    let handle = app.handle();
    app.on_ready(move |_| {
        let (open, quit, feed) = (handle.clone(), handle.clone(), handle.clone());
        let icon = tray(move || open.open(), move || { QUIT.store(true, SeqCst); quit.quit() });
        let last = std::sync::Mutex::new(Phase::NoClient);
        let engine = Engine::start(Settings::load(), true, move |v| {
            let before = std::mem::replace(&mut *last.lock().unwrap_or_else(|p| p.into_inner()), v.phase);
            // A window opened during a game stays; one left over from champ select goes.
            if v.phase == Phase::Game && matches!(before, Phase::Select | Phase::Idle) { feed.close() }
            feed.update(move |s, _| s.show(v));
        });
        handle.update(move |s, _| { s.engine = Some(engine); s.tray = icon });
    })
    .on_close(|_, _| if !QUIT.load(SeqCst) { rune::release_instance(); start("--tray") })
    .run();
}

/// Every screen with a random but usual matchup, without League. It imports nothing, keeps its files
/// apart and doesn't mind the real hexlite running beside it.
fn demo() {
    let app = ui::app();
    let handle = app.handle();
    app.on_ready(move |_| {
        let feed = handle.clone();
        let engine = Engine::demo(move |v| { feed.update(move |s, _| s.show(v)); });
        handle.update(move |s, _| { s.engine = Some(engine); s.draw(engine::Step::Locked) });
    }).run();
}

/// The tray icon: a gold hexagon with a dark centre, antialiased by supersampling.
fn hexagon(n: u32) -> Vec<u8> {
    let inside = |x: f32, y: f32, r: f32| { let (x, y) = (x.abs(), y.abs()); x <= r * 0.866 && y <= r - x * 0.577 };
    (0..n * n).flat_map(|i| {
        let (mut a, mut gold) = (0, 0);
        for s in 0..16 {
            let at = |v: u32, o: u32| (v as f32 + (o as f32 + 0.5) / 4.0) / n as f32 * 2.0 - 1.0;
            let (x, y) = (at(i % n, s % 4), at(i / n, s / 4));
            if inside(x, y, 0.98) { a += 1; if !inside(x, y, 0.62) || inside(x, y, 0.3) { gold += 1 } }
        }
        let mix = |g: u32, d: u32| (g * gold + d * (a - gold)).checked_div(a).unwrap_or(0) as u8;
        [mix(226, 18), mix(184, 24), mix(92, 38), (a * 255 / 16) as u8]
    }).collect()
}
