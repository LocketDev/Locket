//! Whether a newer hexlite is out. It only says so: getting it is up to the player, and nothing is downloaded here.

use crate::cache;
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
}
