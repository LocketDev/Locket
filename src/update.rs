//! Whether a newer hexlite is out, and getting it. Nothing is downloaded until the player presses the button, and
//! nothing runs that isn't signed with our key. The rest is up to the download, which is our installer.

use crate::{cache, signed};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

pub const SITE: &str = "https://gspil.dev/hexlite/";
/// Written by tools/release.js when the website is deployed: `{"version": "0.2.0"}`.
const URL: &str = "https://gspil.dev/hexlite/version.json";
/// Seconds an answer is good for.
const FRESH: u64 = 6 * 3600;

/// `0.10.2` as numbers; nothing for anything else, so an odd answer never reaches the screen.
fn parts(v: &str) -> Option<[u16; 3]> {
    let all: Vec<u16> = v.split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<_>>()?;
    all.try_into().ok()
}

fn newer(v: &str) -> Option<String> { (parts(v)? > parts(env!("CARGO_PKG_VERSION"))?).then(|| v.to_string()) }

/// The newer version known from last time, so the notice doesn't wait for the internet.
pub fn known(home: &Path) -> Option<String> { newer(&cache::load(home, "update")?.text) }

/// Ask the website, unless that was done lately. When it can't be reached, what's known stays.
pub fn check(web: &ureq::Agent, home: &Path) -> Option<String> { ask(web, home, URL) }

fn ask(web: &ureq::Agent, home: &Path, url: &str) -> Option<String> {
    if cache::load(home, "update").is_none_or(|s| s.age >= FRESH) {
        let text = web.get(url).config().timeout_global(Some(Duration::from_secs(10))).build().header("user-agent", concat!("hexlite/", env!("CARGO_PKG_VERSION")))
            .call().ok().and_then(|mut r| r.body_mut().with_config().limit(1024).read_to_string().ok());
        let v: serde_json::Value = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if let Some(v) = v["version"].as_str().filter(|v| parts(v).is_some()) { cache::save(home, "update", "", v) }
    }
    known(home)
}

/// How far an update the player asked for is.
#[derive(Clone, Default, PartialEq)]
pub enum Update { #[default] No, /** Percent, in steps of 5. */ Getting(u64), Ready(Vec<u8>), Installing, Failed }

const EXE: &str = "hexlite.exe";
/// Ours are about 10 MB. A site that sends more than this isn't sending hexlite.
const MOST: u64 = 100 << 20;

/// The new installer, once it's checked. `None` when it can't be had or isn't ours.
pub fn get(web: &ureq::Agent, far: impl FnMut(u64)) -> Option<Vec<u8>> { fetch(web, SITE, signed::ours, far) }

fn fetch(web: &ureq::Agent, site: &str, ours: impl Fn(&str, &[u8], &str, &str) -> bool, mut far: impl FnMut(u64)) -> Option<Vec<u8>> {
    // Ten minutes is 10 MB on a line so slow that League hardly runs on it.
    let ask = |name: &str, secs| web.get(format!("{site}{name}")).config().timeout_global(Some(Duration::from_secs(secs))).build().header("user-agent", concat!("hexlite/", env!("CARGO_PKG_VERSION"))).call().ok();
    let text = |name: &str| ask(name, 20)?.body_mut().with_config().limit(1024).read_to_string().ok();
    let (sums, sig) = (text("hexlite.exe.sha256")?, text("hexlite.exe.sha256.sig")?);
    let mut res = ask(EXE, 600)?;
    let size = res.body().content_length();
    let (mut from, mut all, mut part, mut said) = (res.body_mut().with_config().limit(MOST).reader(), vec![], vec![0; 64 << 10], 0);
    loop {
        match from.read(&mut part).ok()? { 0 => break, n => all.extend_from_slice(&part[..n]) }
        let now = size.map_or(0, |s| all.len() as u64 * 20 / s.max(1) * 5);
        if now > said { said = now; far(now) }
    }
    ours(EXE, &all, &sums, &sig).then_some(all)
}

const FILE: &str = "hexlite-update.exe";

/// Run it. It closes hexlite, takes its place and opens it again, so this only comes back when that failed.
pub fn install(home: &Path, installer: &[u8]) {
    let file = home.join(FILE);
    if cache::write(&file, installer).is_err() { return }
    rune::allow_foreground(None);
    let _ = std::process::Command::new(&file).args(["/S", "/OPEN"]).current_dir(home).status();
}

/// The installer that did the last update.
pub fn tidy(home: &Path) { let _ = std::fs::remove_file(home.join(FILE)); }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::{home, save_old};
    use crate::lcu::tests::serve;
    use crate::statics::web;

    #[test]
    fn only_a_newer_version_counts() {
        for (v, new) in [("99.0.0", true), ("0.0.9", false), (env!("CARGO_PKG_VERSION"), false), ("99.0", false), ("99.0.0-beta", false), ("+99.0.0", false), ("", false)] { assert_eq!(newer(v).is_some(), new, "{v}") }
        assert!(parts("0.10.0") > parts("0.9.9"));
    }

    #[test]
    fn a_new_version_is_found_and_remembered_and_a_broken_site_changes_nothing() {
        let d = home("update");
        let good = serve(|_, _| (200, "", r#"{"version": "99.1.0"}"#.into()));
        let bad = serve(|_, _| (403, "", "<h1>Just a moment...</h1>".into()));
        assert_eq!(ask(&web(), &d, &bad), None);
        assert_eq!(ask(&web(), &d, &good).as_deref(), Some("99.1.0"));
        assert_eq!(known(&d).as_deref(), Some("99.1.0"));
        // A day later the site is broken: still known, and asked again next time.
        save_old(&d, "update", "", "99.1.0", 24 * 3600);
        assert_eq!(ask(&web(), &d, &bad).as_deref(), Some("99.1.0"));
        assert!(cache::load(&d, "update").unwrap().age >= FRESH);
        // Once the player has it, there's nothing to say.
        save_old(&d, "update", "", env!("CARGO_PKG_VERSION"), 60);
        assert_eq!(ask(&web(), &d, &good), None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn an_update_is_only_taken_when_it_is_the_signed_one() {
        use crate::signed::tests::{SIG, SUMS, theirs};
        let site = |exe: &'static str, sig: &'static str| serve(move |what, _| match what.rsplit('/').next().unwrap() {
            "hexlite.exe" if exe.is_empty() => (0, "", String::new()),
            "hexlite.exe" => (200, "", exe.into()), "hexlite.exe.sha256" => (200, "", SUMS.into()), "hexlite.exe.sha256.sig" => (200, "", sig.into()), _ => (404, "", String::new()),
        }) + "/";
        let mut far = vec![];
        assert_eq!(fetch(&web(), &site("MZ a program", SIG), theirs, |n| far.push(n)).as_deref(), Some(&b"MZ a program"[..]));
        assert_eq!(far.last(), Some(&100));
        for (exe, sig) in [("MZ another", SIG), ("MZ a program", "<h1>Just a moment...</h1>"), ("", SIG)] { assert_eq!(fetch(&web(), &site(exe, sig), theirs, |_| {}), None, "{exe}") }
        assert_eq!(fetch(&web(), &site("MZ a program", SIG), signed::ours, |_| {}), None, "signed with another key than ours");
    }
}
