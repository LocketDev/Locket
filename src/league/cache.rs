//! Answers saved on disk, so champ select doesn't wait for the internet.
//! A file is `<unix time> <patch>` on the first line, then OP.GG's answer as it came. What isn't there, or is older, can be in
//! today's file of everything: `ahead.rs`.

use crate::ahead;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Saved { pub age: u64, pub patch: String, pub text: String }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Which day that is where the player lives, counted from 1970: a day in UTC ends in the middle of an evening somewhere.
pub fn day(at: u64) -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetTimeZoneInformation(zone: *mut [i32; 43]) -> u32; }
    // Minutes behind UTC, then what winter and summer add to that at 21 and 42.
    let mut zone = [0; 43];
    // SAFETY: TIME_ZONE_INFORMATION is 172 bytes, aligned to 4, as this is.
    let behind = zone_minutes(unsafe { GetTimeZoneInformation(&mut zone) }, &zone);
    (at as i64 - behind * 60).max(0) as u64 / 86_400
}
fn zone_minutes(season: u32, zone: &[i32; 43]) -> i64 { (zone[0] + match season { 1 => zone[21], 2 => zone[42], _ => 0 }) as i64 }

/// Write a whole file or nothing: a crash or full disk leaves the old one.
pub fn write(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    static N: AtomicU32 = AtomicU32::new(0);
    if let Some(d) = path.parent() && !d.is_dir() { std::fs::create_dir_all(d)? }
    let tmp = path.with_extension(format!("{}-{}.tmp", std::process::id(), N.fetch_add(1, Relaxed)));
    let done = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path));
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done
}

fn file(home: &Path, key: &str) -> PathBuf { home.join("builds").join(format!("{key}.txt")) }

/// The keys of saved answers that start with `start`.
pub fn keys(home: &Path, start: &str) -> Vec<String> {
    std::fs::read_dir(home.join("builds")).into_iter().flatten().flatten()
        .filter_map(|f| f.file_name().to_str()?.strip_suffix(".txt").filter(|k| k.starts_with(start)).map(Into::into)).collect()
}

pub fn save(home: &Path, key: &str, patch: &str, text: &str) {
    let path = file(home, key);
    let _ = write(&path, &format!("{} {patch}\n{text}", now()));
    // The file changed under the last read.
    READ.lock().unwrap_or_else(|p| p.into_inner()).remove(&path);
    // Walking the listing of every saved answer is the expensive part of a save, so trimming is now and then.
    static SAVES: AtomicU32 = AtomicU32::new(0);
    if SAVES.fetch_add(1, Relaxed) % 16 == 0 { trim(&home.join("builds"), KEEP); }
}

/// About 2 MB of builds.
const KEEP: usize = 800;

/// Delete the oldest files over `keep`.
fn trim(dir: &Path, keep: usize) {
    let all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    if all.len() <= keep { return }
    let mut dated: Vec<_> = all.into_iter().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    // Finding the cutoff is enough; sorting the whole listing is not.
    let old = dated.len().saturating_sub(keep);
    if old > 0 && old < dated.len() { dated.select_nth_unstable_by_key(old, |&(t, _)| t); }
    for (_, path) in &dated[..old] { let _ = std::fs::remove_file(path); }
}

/// The answers last read, so a draft full of events doesn't re-read the same files. Bounded; a save drops its file.
static READ: LazyLock<Mutex<HashMap<PathBuf, (Option<SystemTime>, u64, u64, String, String)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
const READ_KEEP: usize = 128;

/// What today's file from our site has, if nothing newer is `saved` here.
fn ahead(home: &Path, key: &str, saved: Option<&std::fs::Metadata>) -> Option<ahead::Found> {
    ahead::find(home, key).filter(|a| saved.and_then(|m| m.modified().ok()).is_none_or(|t| a.after(t)))
}

pub fn load(home: &Path, key: &str) -> Option<Saved> {
    let path = file(home, key);
    let meta = std::fs::metadata(&path).ok();
    if let Some(a) = ahead(home, key, meta.as_ref()) && let Some(text) = a.text() { return Some(Saved { age: now().saturating_sub(a.at), patch: a.patch, text }) }
    let meta = meta?;
    let (stamp, len) = (meta.modified().ok(), meta.len());
    {
        let read = READ.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((t, n, at, patch, text)) = read.get(&path) && *t == stamp && *n == len {
            return Some(Saved { age: now().saturating_sub(*at), patch: patch.clone(), text: text.clone() });
        }
    }
    let all = std::fs::read_to_string(&path).ok()?;
    let (head, text) = all.split_once('\n')?;
    let (at, patch) = head.split_once(' ')?;
    let at: u64 = at.parse().ok()?;
    let saved = Saved { age: now().saturating_sub(at), patch: patch.into(), text: text.into() };
    let mut read = READ.lock().unwrap_or_else(|p| p.into_inner());
    if read.len() >= READ_KEEP && !read.contains_key(&path) { read.clear(); }
    read.insert(path, (stamp, len, at, saved.patch.clone(), saved.text.clone()));
    Some(saved)
}

/// When a saved answer's file last changed and how large it is, so a parse of it can be kept while the file is unchanged.
pub fn modified(home: &Path, key: &str) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(file(home, key)).ok();
    if let Some(a) = ahead(home, key, m.as_ref()) { return Some(a.stamp) }
    let m = m?;
    Some((m.modified().ok()?, m.len()))
}

/// `3 hours ago`, `2 days ago`.
pub fn ago(secs: u64) -> String {
    let (n, unit) = match secs / 3600 { 0 => return "less than an hour ago".into(), h @ 1..24 => (h, "hour"), h => (h / 24, "day") };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// All folders created by `home` in this test process, so any whose `Engine` still has a
    /// detached background thread at process exit are still removed.
    static CREATED: LazyLock<Mutex<Vec<PathBuf>>> = LazyLock::new(|| {
        unsafe extern "C" { fn atexit(f: extern "C" fn()) -> i32; }
        extern "C" fn sweep() {
            if let Ok(paths) = CREATED.try_lock() {
                for p in paths.iter() { let _ = std::fs::remove_dir_all(p); }
            }
        }
        // SAFETY: `sweep` is a plain `extern "C" fn()` registered once for process exit.
        unsafe { atexit(sweep); }
        Mutex::new(Vec::new())
    });

    /// An empty folder of its own for one test, removed automatically when the last handle drops.
    #[derive(Clone)]
    pub struct Home(std::sync::Arc<TempDir>);

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
            if !self.0.exists() && let Ok(mut paths) = CREATED.lock() { paths.retain(|p| p != &self.0); }
        }
    }

    impl std::ops::Deref for Home {
        type Target = Path;
        fn deref(&self) -> &Path { &self.0.0 }
    }

    impl AsRef<Path> for Home {
        fn as_ref(&self) -> &Path { &self.0.0 }
    }

    impl From<&Home> for PathBuf {
        fn from(h: &Home) -> PathBuf { h.0.0.clone() }
    }

    /// An empty folder of its own for one test.
    pub fn home(name: &str) -> Home {
        let d = std::env::temp_dir().join(format!("locket-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        CREATED.lock().unwrap_or_else(|p| p.into_inner()).push(d.clone());
        Home(std::sync::Arc::new(TempDir(d)))
    }

    #[test]
    fn temp_home_cleans_up_on_drop() {
        let path = {
            let d = home("drop-guard");
            save(&d, "a", "16.24.1", "ok");
            assert!(d.is_dir());
            d.to_path_buf()
        };
        assert!(!path.exists(), "temp test folder should be removed on drop");
    }

    #[test]
    fn days_follow_the_clock_on_the_wall() {
        // Athens: two hours ahead of UTC in winter, three in summer.
        let mut zone = [0; 43];
        (zone[0], zone[42]) = (-120, -60);
        assert_eq!([0, 1, 2].map(|season| zone_minutes(season, &zone)), [-120, -120, -180]);
        assert_eq!(day(now() + 86_400), day(now()) + 1);
    }

    /// Save an answer as if `age` seconds had passed since.
    pub fn save_old(home: &Path, key: &str, patch: &str, text: &str, age: u64) {
        let path = file(home, key);
        write(&path, &format!("{} {patch}\n{text}", now() - age)).unwrap();
        READ.lock().unwrap_or_else(|p| p.into_inner()).remove(&path);
    }

    #[test]
    fn saved_answers_come_back_and_damaged_ones_do_not() {
        let d = home("cache");
        assert!(load(&d, "a").is_none());
        save(&d, "a", "16.24.1", "one\ntwo");
        save(&d, "a", "16.24.1", "one\nthree");
        let s = load(&d, "a").unwrap();
        assert_eq!((s.patch.as_str(), s.text.as_str(), s.age < 5), ("16.24.1", "one\nthree", true));
        assert_eq!(std::fs::read_dir(d.join("builds")).unwrap().count(), 1, "no temporary files left");
        std::thread::sleep(std::time::Duration::from_millis(20));
        save(&d, "b", "16.24.1", "new");
        trim(&d.join("builds"), 1);
        assert!(load(&d, "a").is_none() && load(&d, "b").is_some(), "the oldest goes first");
        for bad in ["", "junk", "x 16.24\ntext"] { std::fs::write(file(&d, "a"), bad).unwrap(); assert!(load(&d, "a").is_none()) }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn saves_under_the_limit_keep_every_answer() {
        let d = home("trim");
        for n in 0..50 { save(&d, &format!("k{n}"), "16.24.1", "text"); }
        assert_eq!(std::fs::read_dir(d.join("builds")).unwrap().count(), 50, "nothing trimmed under the limit");
        for n in 0..50 { assert!(load(&d, &format!("k{n}")).is_some()) }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn at_the_limit_nothing_goes_and_one_over_loses_one() {
        let d = home("limit");
        for n in 0..50 { save_old(&d, &format!("k{n}"), "16.24.1", "text", 0); }
        trim(&d.join("builds"), 50);
        assert_eq!(std::fs::read_dir(d.join("builds")).unwrap().count(), 50, "at the limit nothing goes");
        trim(&d.join("builds"), 49);
        assert_eq!(std::fs::read_dir(d.join("builds")).unwrap().count(), 49, "one over the limit loses one");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn an_answer_is_read_again_only_when_its_file_changes() {
        let d = home("load-cache");
        save(&d, "a", "16.24.1", "one");
        assert_eq!(load(&d, "a").map(|s| s.text), Some("one".into()));
        assert_eq!(load(&d, "a").map(|s| s.text), Some("one".into()), "an unchanged file gives the same answer");
        save(&d, "a", "16.24.1", "two");
        assert_eq!(load(&d, "a").map(|s| s.text), Some("two".into()), "a saved file is read again");
        std::fs::write(file(&d, "a"), format!("{} 16.24.1\nthree", now())).unwrap();
        assert_eq!(load(&d, "a").map(|s| s.text), Some("three".into()), "a file written behind the cache is noticed");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_newer_of_todays_file_and_what_was_saved_goes_first() {
        let d = home("ahead");
        let text = |key: &str| load(&d, key).map(|s| (s.text, s.patch));
        let said = |text: &str, patch: &str| Some((text.to_string(), patch.to_string()));
        ahead::tests::save(&d, 7200, "16.25.1", &[("vs-1-top", "[[1,2,3]]"), ("ranked-1-top-emerald_plus", "a \"build\"\nin lines"), ("lanes", "[]")]);
        // Never asked for here.
        assert_eq!((text("vs-1-top"), text("ranked-1-top-emerald_plus")), (said("[[1,2,3]]", "16.25.1"), said("a \"build\"\nin lines", "16.25.1")));
        assert!((7200..7210).contains(&load(&d, "vs-1-top").unwrap().age) && modified(&d, "vs-1-top").is_some());
        assert!(text("vs-2-top").is_none() && modified(&d, "vs-2-top").is_none());
        // Asked for since: that one.
        let file_of_all = modified(&d, "vs-1-top");
        save(&d, "vs-1-top", "16.25.1", "[[1,5,5]]");
        assert_eq!(text("vs-1-top"), said("[[1,5,5]]", "16.25.1"));
        assert_ne!(modified(&d, "vs-1-top"), file_of_all, "a parse kept of the other one is dropped");
        // The next day's file is newer than that.
        let saved = std::fs::File::options().write(true).open(file(&d, "vs-1-top")).unwrap();
        saved.set_modified(SystemTime::now() - std::time::Duration::from_secs(9000)).unwrap();
        assert_eq!((text("vs-1-top"), modified(&d, "vs-1-top")), (said("[[1,2,3]]", "16.25.1"), file_of_all));
        // Nothing of the player's own is looked for in it, and the keys saved here stay those.
        assert_eq!(keys(&d, "vs-"), ["vs-1-top"]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ages_read_well() {
        for (s, t) in [(60, "less than an hour ago"), (3600, "1 hour ago"), (23 * 3600, "23 hours ago"), (47 * 3600, "1 day ago"), (50 * 3600, "2 days ago")] { assert_eq!(ago(s), t) }
    }
}
