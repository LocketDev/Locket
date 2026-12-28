//! What happened lately, in one small text file on this PC, for the player to send when something doesn't work.
//! Nothing here goes anywhere by itself, and there are no other players, names or passwords in it.

use crate::engine::{Phase, Settings, View};
use crate::{cache, statics};
use std::path::Path;
use std::sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};

/// Bytes at most; when it's over that, the older half goes.
const KEEP: usize = 64 * 1024;
/// How much of the end goes into a report.
const LINES: usize = 150;

/// The parts of a `View` worth a line when they change.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen { phase: Phase, mode: String, patch: String, locked: Option<(i64, String)>, note: Option<(bool, String)> }

static LAST: Mutex<Option<Seen>> = Mutex::new(None);

/// A process that crashes sooner than this would most likely do so again.
const SOON: Duration = Duration::from_secs(60);

/// A process begins. From here on a crash leaves a line too, and calls `after` with whether it came soon.
pub fn start(mode: &str, after: impl Fn(bool) + Send + Sync + 'static) {
    trim(&statics::dir());
    log(&format!("hexlite {} {mode}", env!("CARGO_PKG_VERSION")));
    let (usual, began, once) = (std::panic::take_hook(), Instant::now(), AtomicBool::new(false));
    std::panic::set_hook(Box::new(move |p| {
        log(&format!("crashed: {p}"));
        usual(p);
        // In a debug build only the thread ends and the process goes on, except in tools/e2e, where it's as in the real one.
        if !cfg!(panic = "abort") && !crate::win::test() { return }
        if !once.swap(true, SeqCst) { after(began.elapsed() < SOON) }
        std::process::abort()
    }));
    // For tools/e2e, which can't break anything in here from outside.
    if crate::win::test() && std::env::var("HEXLITE_CRASH").is_ok_and(|m| m == mode) { std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(3)); panic!("asked to") }); }
}

pub fn log(line: &str) { write(&statics::dir(), line) }

/// Write down what's new since the last one. Called for every `View`, and nearly always has nothing to do.
pub fn seen(v: &View) {
    let now = Seen {
        phase: v.phase, mode: v.mode.clone(), patch: v.statics.as_ref().map_or(String::new(), |s| s.version.clone()),
        locked: (v.phase == Phase::Select && v.pick.locked).then(|| (v.pick.champion, v.position.clone())), note: v.note.clone(),
    };
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if last.as_ref() == Some(&now) { return }
    for l in news(&last.take().unwrap_or_default(), &now) { log(&l) }
    *last = Some(now);
}

fn news(a: &Seen, b: &Seen) -> Vec<String> {
    let mut all = vec![];
    if a.patch != b.patch { all.push(format!("patch {}", b.patch)) }
    if a.phase != b.phase { all.push(match b.phase { Phase::NoClient => "League closed".into(), Phase::Idle => "League open".into(), Phase::Select => format!("champ select, {}", if b.mode.is_empty() { "a mode without builds" } else { &b.mode }), Phase::Game => "in game".into() }) }
    if let (true, Some((c, lane))) = (a.locked != b.locked, &b.locked) { all.push(format!("locked in champion {c} {lane}").trim_end().into()) }
    if let (true, Some((fine, n))) = (a.note != b.note, &b.note) { all.push(format!("{}: {n}", if *fine { "ok" } else { "failed" })) }
    all
}

fn write(home: &Path, line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(home);
    // One write a line, so two processes never mix theirs.
    if let Ok(mut f) = std::fs::File::options().create(true).append(true).open(home.join("log.txt")) { let _ = f.write_all(format!("{} {}\n", time(cache::now()), clean(line)).as_bytes()); }
}

fn trim(home: &Path) {
    let Ok(all) = std::fs::read(home.join("log.txt")) else { return };
    if all.len() <= KEEP { return }
    let half = &all[all.len() - KEEP / 2..];
    let _ = cache::write(&home.join("log.txt"), &half[half.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1)..]);
}

/// Without the name of the Windows user, and without anything long enough to be a password or an account's id.
fn clean(line: &str) -> String {
    let mut s = line.replace(['\r', '\n'], " ");
    if let Some(me) = std::env::var("USERPROFILE").ok().filter(|p| p.len() > 3) { for p in [me.replace('\\', "/"), me.replace('\\', "\\\\"), me] { s = s.replace(&p, "~") } }
    let secret = |w: &str| w.len() >= 9 && w.bytes().all(|b| b.is_ascii_digit()) || w.len() >= 20 && w.bytes().any(|b| b.is_ascii_digit());
    let (mut out, mut word) = (String::new(), String::new());
    for c in s.chars().chain(['\n']) {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '=') { word.push(c); continue }
        out += if secret(&word) { "[removed]" } else { &word };
        word.clear();
        if c != '\n' { out.push(c) }
    }
    out
}

/// `2026-12-26 12:01:09`, in UTC.
fn time(secs: u64) -> String {
    let (days, s) = ((secs / 86400) as i64, secs % 86400);
    // Counted from 1 March of year 0, so that a leap day is always the last day of a year.
    let z = days + 719_468;
    let (era, day) = (z / 146_097, z % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let left = day - (365 * year + year / 4 - year / 100);
    let m = (5 * left + 2) / 153;
    let (d, month) = (left - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    format!("{:04}-{month:02}-{d:02} {:02}:{:02}:{:02}", year + era * 400 + (month <= 2) as i64, s / 3600, s / 60 % 60, s % 60)
}

/// Everything to know about a problem, for the player to read and send.
pub fn text(v: &View, s: &Settings, newer: Option<&str>) -> String { about(&statics::dir(), &crate::lcu::install_dir(), v, s, newer) }

fn about(home: &Path, league: &Path, v: &View, s: &Settings, newer: Option<&str>) -> String {
    let yes = |b: bool| if b { "yes" } else { "no" };
    let all = std::fs::read_to_string(home.join("log.txt")).unwrap_or_default();
    let lines: Vec<&str> = all.lines().collect();
    format!("hexlite {}{}\nWindows {}\nLeague found: {}, running: {}, connected: {}\nPatch: {}\nImports runes: {}, items: {}, spells: {}. Opens in champ select: {}. Accepts matches: {}. Marks in game: {}. Builds from: {:?}\n\n{}\n",
        env!("CARGO_PKG_VERSION"), newer.map_or(String::new(), |n| format!(" ({n} is out)")), crate::win::version(),
        yes(league.is_dir()), yes(league.join("lockfile").is_file()), yes(v.phase != Phase::NoClient), v.statics.as_ref().map_or("not loaded", |s| &s.version),
        yes(s.runes), yes(s.items), yes(s.spells), yes(s.popup), yes(s.accept), yes(s.show), s.rank, lines[lines.len().saturating_sub(LINES)..].join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::home;

    #[test]
    fn a_failed_import_is_in_the_report_and_who_you_are_is_not() {
        let d = home("report");
        let user = std::env::var("USERPROFILE").unwrap();
        let before = Seen { phase: Phase::Select, mode: "ranked".into(), ..Default::default() };
        let after = Seen { locked: Some((103, "mid".into())), note: Some((false, format!("Couldn't import runes: League client: 500 in {user}\\x for 2f1c9a64-5d0b-4b6e-9d1c-0a1b2c3d4e5f 123456789"))), ..before.clone() };
        for l in news(&Seen::default(), &before).iter().chain(&news(&before, &after)) { write(&d, l) }
        let r = about(&d, &d, &View::default(), &Settings::load(), Some("9.9.9"));
        for has in ["(9.9.9 is out)", "League found: yes, running: no, connected: no", "champ select, ranked\n", "locked in champion 103 mid\n", "failed: Couldn't import runes: League client: 500 in ~\\x for [removed] [removed]\n"] { assert!(r.contains(has), "{has}\n{r}") }
        assert!(!r.contains(&user));
        assert!(news(&after, &after).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_file_stays_small_and_keeps_the_end() {
        let d = home("log");
        cache::write(&d.join("log.txt"), "a line that is thrown away in the end\n".repeat(3000)).unwrap();
        write(&d, "the newest");
        trim(&d);
        let all = std::fs::read_to_string(d.join("log.txt")).unwrap();
        assert!(all.len() < KEEP && all.starts_with("a line") && all.ends_with(" the newest\n"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn times_read_as_dates() {
        for (s, t) in [(0, "1970-01-01 00:00:00"), (951_782_400, "2000-02-29 00:00:00"), (1_798_286_469, "2026-12-26 12:01:09"), (1_772_323_200, "2026-03-01 00:00:00")] { assert_eq!(time(s), t) }
    }
}
