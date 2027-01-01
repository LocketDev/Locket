//! Locket: imports OP.GG runes, items and spells into League, and stays out of the game's way.
//!
//! One exe, two modes, one running at a time. The window (Rune, GPU) opens with League and for champ select, and stays for the
//! game, behind it and at low priority. The tray watcher has no window, renderer or timers: it sleeps on the
//! League client's socket. Each starts the other and exits, so a window that's closed leaves nothing in memory.

#![windows_subsystem = "windows"]

/// What to do: pure rules and tables, no network and no window.
mod advice { pub mod cards; pub mod combos; pub mod counter; pub mod draft; pub mod duels; pub mod farm; pub mod habits; pub mod history; pub mod matchup; pub mod picks; pub mod play; pub mod pool; pub mod power; pub mod profile; pub mod styles; }
/// The outside: the League client, OP.GG, Riot's game data, and what is saved of them.
mod league { pub mod ahead; pub mod away; pub mod cache; pub mod lcu; pub mod me; pub mod opgg; pub mod players; pub mod riot; pub mod statics; pub mod words; }
/// The marks over the game.
mod game { pub mod hud; pub mod live; pub mod overlay; pub mod panel; }
mod engine;
mod otel;
mod report;
mod signed;
mod ui;
mod update;
mod win;

use advice::{cards, counter, draft, duels, farm, history, matchup, picks, play, pool, power, styles};
use game::{hud, live, overlay, panel};
use league::{ahead, away, cache, lcu, me, opgg, players, riot, statics, words};

use engine::{Engine, Phase, Settings};
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

/// Set when the user quits, so closing the window doesn't leave the watcher behind.
static QUIT: AtomicBool = AtomicBool::new(false);

/// The tray's icon. The window, the taskbar and Explorer use the one in the exe.
const LOGO: &[u8] = include_bytes!("../assets/logo/32.png");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some(mode @ ("--tray" | CRASHED | ALONE)) => watcher(mode),
        Some("--open") => window(),
        Some("--demo") => demo(),
        // Asked by the uninstaller, which waits for it: 3 when League isn't open, so what's ours in it stays.
        Some("--forget") => std::process::exit(match lcu::Lcu::find(&lcu::install_dir()).map(|l| l.forget()) { Some(Ok(())) => 0, _ => 3 }),
        // Windows only lets the program the user just started come to the front, so that one passes it on.
        None if { rune::allow_foreground(None); win::show_running_watcher() } => {}
        _ => window(),
    }
}

/// The tray after a crash, and after one of a window that had only just opened: champ select doesn't open that again, and the tray
/// imports by itself. Until the player opens Locket.
const CRASHED: &str = "--crashed";
const ALONE: &str = "--alone";

/// How Locket comes back after a crash, if it does: a tray that can't stay up isn't started over and over.
fn back(window: bool, soon: bool) -> Option<&'static str> {
    match (window, soon) { (_, false) => Some(CRASHED), (true, true) => Some(ALONE), (false, true) => None }
}

fn come_back(window: bool) -> impl Fn(bool) + Send + Sync + 'static {
    move |soon| {
        // A damaged file would do it again at every start, also after reinstalling. These are only here to be quick.
        if soon {
            let home = statics::dir();
            for f in ["icons/ready.bin", "window.json", "ahead.txt"] { let _ = std::fs::remove_file(home.join(f)); }
            let _ = std::fs::remove_dir_all(home.join("builds"));
        }
        if !QUIT.load(SeqCst) && let Some(mode) = back(window, soon) { start(mode) }
    }
}

fn start(mode: &str) {
    rune::allow_foreground(None);
    if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).arg(mode).spawn(); }
}

fn tray(open: impl Fn() + Send + Sync + 'static, quit: impl Fn() + Send + Sync + 'static) -> Option<Tray> {
    let spec = TraySpec::new("locket", "Locket", TrayIcon::from_png(LOGO).ok()?).tooltip("Locket")
        .menu(vec![TrayItem::action("open", "Open Locket"), TrayItem::action("quit", "Quit")]);
    Tray::new(spec, move |e| match e {
        TrayEvent::Activate { .. } => open(),
        TrayEvent::Menu(id) if id == "open" => open(),
        TrayEvent::Menu(id) if id == "quit" => quit(),
        _ => {}
    }).ok()
}

/// Whether League was started just now. Not when it was open before the tray was, as after closing the window, and not during a game.
/// `last`: the phase before this one, and the client that was seen last.
fn launched(last: &mut (Phase, Option<String>), now: Phase, client: impl Fn() -> Option<String>) -> bool {
    if std::mem::replace(&mut last.0, now) != Phase::NoClient || now == Phase::NoClient { return false }
    let before = std::mem::replace(&mut last.1, client());
    now == Phase::Idle && before != last.1
}

fn watcher(mode: &str) {
    // The one that crashed can take Windows a few seconds to clear away.
    let tries = if mode == "--tray" { 1 } else { 50 };
    let Some(show) = (0..tries).find_map(|n| { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(200)) } win::ShowSignal::create() }) else { return };
    win::eco(true);
    otel::mode("tray");
    report::start("in the tray", come_back(false));
    let mut settings = Settings::load();
    settings.popup &= mode != ALONE;
    let icon = tray(move || show.set(), move || { QUIT.store(true, SeqCst); show.set() });
    // With the popup on, the window it opens does the importing.
    let mine = if settings.popup { Settings { runes: false, items: false, spells: false, popup: true, ..settings } } else { settings };
    let client = || lcu::lockfile(&lcu::install_dir());
    let last = std::sync::Mutex::new((Phase::NoClient, client()));
    Engine::start(mine, false, move |v| {
        report::seen(&v);
        if launched(&mut last.lock().unwrap_or_else(|p| p.into_inner()), v.phase, client) && settings.popup { show.set() }
        overlay::follow(settings.show && v.phase == Phase::Game, v.statics.as_ref(), ui::over(&settings));
        if settings.popup && v.phase == Phase::Select { show.set() }
    });
    let wanted = show.wait();
    drop(icon);
    otel::flush();
    if wanted && !QUIT.load(SeqCst) { start("--open") }
}

fn window() {
    otel::mode("window");
    rune::set_app_icon_resource(1);
    let app = ui::app();
    if !rune::is_headless() && !rune::single_instance(win::id()) { return }
    // A picture of a screen isn't somebody using it.
    if !rune::is_headless() { report::start("window", come_back(true)); win::keep_starting() }
    let handle = app.handle();
    if !rune::is_headless() { let quit = handle.clone(); win::on_quit(move || { QUIT.store(true, SeqCst); quit.quit() }) }
    app.on_ready(move |_| {
        let (open, quit, feed) = (handle.clone(), handle.clone(), handle.clone());
        let icon = tray(move || open.open(), move || { QUIT.store(true, SeqCst); quit.quit() });
        let last = std::sync::Mutex::new(Phase::NoClient);
        let show = { ui::gather(move |v| { feed.update(move |s, tx| if s.told_of(v) { tx.live_only() }); }) };
        let engine = Engine::start(Settings::load(), true, move |v| {
            report::seen(&v);
            let before = std::mem::replace(&mut *last.lock().unwrap_or_else(|p| p.into_inner()), v.phase);
            // The game comes first.
            if (v.phase == Phase::Game) != (before == Phase::Game) { win::eco(v.phase == Phase::Game) }
            // The tray that shows the marks isn't there while the window is.
            let s = Settings::load();
            overlay::follow(s.show && v.phase == Phase::Game, v.statics.as_ref(), ui::over(&s));
            if v.phase == Phase::Select && before != Phase::Select && Settings::load().popup { win::raise() }
            show(v);
        });
        let (web, news, feed) = (engine.web().clone(), handle.clone(), handle.clone());
        let book = engine.book(ui::gather(move |v| { feed.update(move |s, tx| if s.read(v) { tx.live_only() }); }));
        handle.update(move |s, tx| { s.engine = Some(engine); s.book = Some(book); s.tray = icon; tx.live_only() });
        // Someone who reads that League has to be Borderless switches it there, and the line has to go then.
        let seen = handle.clone();
        std::thread::spawn(move || {
            let mut was = overlay::covered();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(2));
                let now = overlay::covered();
                if now != was { was = now; seen.update(move |s, _| s.covers(now)) }
            }
        });
        // The window often opens for a pick with 30 seconds on the clock; the build goes first.
        if !win::test() { std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(15));
            // No internet in a game.
            while panel::running() { std::thread::sleep(std::time::Duration::from_secs(30)) }
            update::tidy(&statics::dir());
            if let Some(v) = update::check(&web, &statics::dir()) { news.update(move |s, _| s.newer(v)); }
        }); }
    })
    // Quitting, from wherever, only runs the first of these, and closing the window runs both.
    .on_quit(|s, _| leave(s))
    .on_close(|s, _| { leave(s); if !QUIT.load(SeqCst) { rune::release_instance(); start("--tray") } })
    .run();
}

/// The window goes, one way or another: keep what the next one opens with, once.
fn leave(s: &ui::State) {
    static LEFT: AtomicBool = AtomicBool::new(false);
    if !LEFT.swap(true, SeqCst) { ui::leave(s); otel::flush() }
}

/// Every screen with a random but usual matchup, without League. It imports nothing, keeps its files
/// apart and doesn't mind the real Locket running beside it.
fn demo() {
    rune::set_app_icon_resource(1);
    let app = ui::app();
    let handle = app.handle();
    app.on_ready(move |_| {
        let (feed, more) = (handle.clone(), handle.clone());
        let engine = Engine::demo(move |v| { feed.update(move |s, _| s.show(v)); });
        let book = engine.book(ui::gather(move |v| { more.update(move |s, tx| if s.read(v) { tx.live_only() }); }));
        let step = std::env::var("LOCKET_DEMO_STEP").ok().and_then(|s| engine::Step::parse(&s)).unwrap_or(engine::Step::Locked);
        handle.update(move |s, _| { s.engine = Some(engine); s.book = Some(book); s.draw(step) });
    }).run();
}

#[cfg(test)]
mod tests {
    #[test]
    fn after_a_crash_locket_comes_back_but_not_forever() {
        use super::{ALONE, CRASHED, back};
        assert_eq!([back(true, false), back(false, false)], [Some(CRASHED); 2]);
        assert_eq!((back(true, true), back(false, true)), (Some(ALONE), None));
    }

    #[test]
    fn the_window_opens_when_league_starts_and_not_when_it_was_open_already() {
        use super::{Phase::*, launched};
        let one = || Some("LeagueClient:1:1:a:https".to_string());
        let two = || Some("LeagueClient:2:2:b:https".to_string());
        let mut last = (NoClient, None);
        assert!(!launched(&mut last, NoClient, || None));
        assert!(launched(&mut last, Idle, one));
        assert!(!launched(&mut last, Idle, one));
        // Closed and started again.
        assert!(!launched(&mut last, NoClient, || None) && launched(&mut last, Idle, two));
        // The player closed the window, and League is still open.
        assert!(!launched(&mut (NoClient, one()), Idle, one));
        // League crashed and left its file behind.
        assert!(launched(&mut (NoClient, one()), Idle, two));
        // Back in the middle of a game, and after it.
        let mut last = (NoClient, None);
        assert!(!launched(&mut last, Game, one) && !launched(&mut last, Idle, one));
    }

    #[test]
    fn the_exes_details_name_this_version() {
        let wide: Vec<u8> = env!("CARGO_PKG_VERSION").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        assert!(include_bytes!("../assets/logo/locket.res").windows(wide.len()).any(|w| w == wide), "run node tools/logo.js");
        assert!(rune::TrayIcon::from_png(super::LOGO).is_ok());
    }
}
