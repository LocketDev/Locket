//! Answers saved on disk, so champ select doesn't wait for the internet.
//! A file is `<unix time> <patch>` on the first line, then OP.GG's answer as it came.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Saved { pub age: u64, pub patch: String, pub text: String }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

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
    let _ = write(&file(home, key), &format!("{} {patch}\n{text}", now()));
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

pub fn load(home: &Path, key: &str) -> Option<Saved> {
    let all = std::fs::read_to_string(file(home, key)).ok()?;
    let (head, text) = all.split_once('\n')?;
    let (at, patch) = head.split_once(' ')?;
    Some(Saved { age: now().saturating_sub(at.parse().ok()?), patch: patch.into(), text: text.into() })
}

/// `3 hours ago`, `2 days ago`.
pub fn ago(secs: u64) -> String {
    let (n, unit) = match secs / 3600 { 0 => return "less than an hour ago".into(), h @ 1..24 => (h, "hour"), h => (h / 24, "day") };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An empty folder of its own for one test.
    pub fn home(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("locket-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Save an answer as if `age` seconds had passed since.
    pub fn save_old(home: &Path, key: &str, patch: &str, text: &str, age: u64) { write(&file(home, key), &format!("{} {patch}\n{text}", now() - age)).unwrap(); }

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
    fn ages_read_well() {
        for (s, t) in [(60, "less than an hour ago"), (3600, "1 hour ago"), (23 * 3600, "23 hours ago"), (47 * 3600, "1 day ago"), (50 * 3600, "2 days ago")] { assert_eq!(ago(s), t) }
    }
}
