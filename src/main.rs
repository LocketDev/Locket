//! hexlite: imports OP.GG runes, items and spells into League.

#![windows_subsystem = "windows"]

mod advice { pub mod cards; pub mod counter; pub mod draft; pub mod duels; pub mod history; pub mod matchup; pub mod picks; pub mod play; pub mod pool; pub mod power; pub mod styles; }
mod league { pub mod cache; pub mod lcu; pub mod opgg; pub mod players; pub mod riot; pub mod statics; pub mod words; }
mod game { pub mod hud; pub mod live; pub mod overlay; pub mod panel; }
mod engine;
mod ui;
mod win;

use advice::{cards, counter, draft, duels, history, matchup, picks, play, pool, power, styles};
use game::{hud, live, overlay, panel};
use league::{cache, lcu, opgg, players, riot, statics, words};

use engine::{Engine, Phase, Settings};
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

static QUIT: AtomicBool = AtomicBool::new(false);

const LOGO: &[u8] = include_bytes!("../assets/logo/32.png");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--tray") => watcher(),
        Some("--open") => window(),
        Some("--demo") => demo(),
        None if { rune::allow_foreground(None); win::show_running_watcher() } => {}
        _ => window(),
    }
}

fn start(mode: &str) {
    rune::allow_foreground(None);
    if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).arg(mode).spawn(); }
}

fn tray(open: impl Fn() + Send + Sync + 'static, quit: impl Fn() + Send + Sync + 'static) -> Option<Tray> {
    let spec = TraySpec::new("hexlite", "hexlite", TrayIcon::from_png(LOGO).ok()?).tooltip("hexlite")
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
    let mine = if settings.popup { Settings { runes: false, items: false, spells: false, popup: true, ..settings } } else { settings };
    Engine::start(mine, true, move |v| {
        overlay::follow(settings.show && v.phase == Phase::Game, v.statics.as_ref(), settings.hud);
        if settings.popup && v.phase == Phase::Select { show.set() }
    });
    show.wait();
    drop(icon);
    if !QUIT.load(SeqCst) { start("--open") }
}

fn window() {
    rune::set_app_icon_resource(1);
    let app = ui::app();
    if !rune::is_headless() && !rune::single_instance(win::id()) { return }
    let handle = app.handle();
    app.on_ready(move |_| {
        let (open, quit, feed) = (handle.clone(), handle.clone(), handle.clone());
        let icon = tray(move || open.open(), move || { QUIT.store(true, SeqCst); quit.quit() });
        let (last, going) = (std::sync::Mutex::new(Phase::NoClient), AtomicBool::new(false));
        let engine = Engine::start(Settings::load(), true, move |v| {
            let before = std::mem::replace(&mut *last.lock().unwrap_or_else(|p| p.into_inner()), v.phase);
            if v.phase == Phase::Game && matches!(before, Phase::Select | Phase::Idle) { going.store(true, SeqCst); feed.close() }
            if !going.load(SeqCst) { let s = Settings::load(); overlay::follow(s.show && v.phase == Phase::Game, v.statics.as_ref(), s.hud) }
            if v.phase == Phase::Select && before != Phase::Select && Settings::load().popup { win::raise() }
            feed.update(move |s, _| s.show(v));
        });
        handle.update(move |s, _| { s.engine = Some(engine); s.tray = icon });
    })
    .on_close(|_, _| if !QUIT.load(SeqCst) { rune::release_instance(); start("--tray") })
    .run();
}

fn demo() {
    rune::set_app_icon_resource(1);
    let app = ui::app();
    let handle = app.handle();
    app.on_ready(move |_| {
        let feed = handle.clone();
        let engine = Engine::demo(move |v| { feed.update(move |s, _| s.show(v)); });
        handle.update(move |s, _| { s.engine = Some(engine); s.draw(engine::Step::Locked) });
    }).run();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_exes_details_name_this_version() {
        let wide: Vec<u8> = env!("CARGO_PKG_VERSION").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        assert!(include_bytes!("../assets/logo/hexlite.res").windows(wide.len()).any(|w| w == wide), "run node tools/logo.js");
        assert!(rune::TrayIcon::from_png(super::LOGO).is_ok());
    }
}
