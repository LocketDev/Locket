//! Champion, item and rune names and icons from Riot's Data Dragon, kept on disk per patch.

use crate::cache;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const CDN: &str = "https://ddragon.leagueoflegends.com";

#[derive(Default)]
pub struct Statics {
    pub version: String,
    /// Champion id → (name, image file).
    pub champions: HashMap<i64, (String, String)>,
    /// Only for hover text, so loaded after the rest (`load_items`): it is by far the largest file.
    pub items: OnceLock<HashMap<i64, String>>,
    /// Rune or style id → (name, icon path, slot row).
    pub runes: HashMap<i64, (String, String, usize)>,
    pub spells: HashMap<i64, (String, String)>,
}

pub fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hexlite")
}

fn text(agent: &ureq::Agent, url: &str, secs: u64) -> Result<String, String> {
    agent.get(url).config().timeout_global(Some(std::time::Duration::from_secs(secs))).build().call().and_then(|mut r| r.body_mut().with_config().limit(32 << 20).read_to_string())
        .map_err(|e| format!("Couldn't download game data: {e}"))
}

/// One of a patch's data files, from disk or else Riot's CDN.
fn file(agent: &ureq::Agent, version: &str, name: &str) -> Result<Value, String> {
    if let Some(v) = saved(&dir(), version, name) { return Ok(v) }
    let t = text(agent, &format!("{CDN}/cdn/{version}/data/en_US/{name}"), 20)?;
    let mut v: Value = serde_json::from_str(&t).map_err(|e| format!("Bad game data: {e}"))?;
    // Two thirds of the download is this file, and nearly all of it is text we never show.
    if name == "item.json" {
        for i in v["data"].as_object_mut().into_iter().flat_map(|m| m.values_mut()) { *i = json!({"name": i["name"], "tags": i["tags"]}) }
    }
    let _ = cache::write(&dir().join(version).join(name), &v.to_string());
    Ok(v)
}

fn saved(home: &Path, version: &str, name: &str) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(home.join(version).join(name)).ok()?).ok() }

/// A patch number we can safely use as a folder name.
fn is_patch(v: &str) -> bool { v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') }

impl Statics {
    /// The last patch saved in full, without touching the network.
    pub fn saved(home: &Path) -> Option<Statics> {
        let version = std::fs::read_to_string(home.join("patch.txt")).ok().filter(|v| is_patch(v))?;
        let s = Statics::read(&version, |name| saved(home, &version, name).ok_or_else(String::new)).ok()?;
        if let Some(v) = saved(home, &version, "item.json") { s.set_items(&v) }
        Some(s)
    }

    /// The saved patch, or on the first run the newest one.
    pub fn load(agent: &ureq::Agent) -> Result<Statics, String> {
        if let Some(s) = Statics::saved(&dir()) { return Ok(s) }
        Statics::newer(agent, "")?.ok_or_else(|| "Riot sent no patch version".into())
    }

    /// The newest patch, downloaded, unless it's the one we `have`.
    pub fn newer(agent: &ureq::Agent, have: &str) -> Result<Option<Statics>, String> {
        let list: Vec<String> = serde_json::from_str(&text(agent, &format!("{CDN}/api/versions.json"), 5)?).unwrap_or_default();
        let version = list.into_iter().next().filter(|v| is_patch(v)).ok_or("Riot sent no patch version")?;
        if version == have { return Ok(None) }
        let s = Statics::read(&version, |name| file(agent, &version, name))?;
        cache::write(&dir().join("patch.txt"), &version).map_err(|e| format!("Couldn't save game data: {e}"))?;
        // Patches before the last one are only ever ours: folders named by version inside our own folder.
        for d in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
            let name = d.file_name().to_string_lossy().into_owned();
            if name.contains('.') && name.chars().all(|c| c.is_ascii_digit() || c == '.') && name != version && name != have && d.path().is_dir() { let _ = std::fs::remove_dir_all(d.path()); }
        }
        Ok(Some(s))
    }

    fn read(version: &str, file: impl Fn(&str) -> Result<Value, String> + Sync) -> Result<Statics, String> {
        let mut s = Statics { version: version.into(), ..Default::default() };
        let str = |v: &Value| v.as_str().unwrap_or("").to_string();
        let keyed = |v: &Value| -> HashMap<i64, (String, String)> {
            v["data"].as_object().into_iter().flat_map(|m| m.values())
                .filter_map(|c| Some((c["key"].as_str()?.parse().ok()?, (str(&c["name"]), str(&c["image"]["full"]))))).collect()
        };
        let [champions, spells, runes] = std::thread::scope(|t| {
            ["champion.json", "summoner.json", "runesReforged.json"].map(|n| { let file = &file; t.spawn(move || file(n)) })
                .map(|j| j.join().unwrap_or_else(|_| Err("Couldn't read game data".into())))
        });
        s.champions = keyed(&champions?);
        s.spells = keyed(&spells?);
        for style in runes?.as_array().into_iter().flatten() {
            let mut add = |v: &Value, row| if let Some(id) = v["id"].as_i64() { s.runes.insert(id, (str(&v["name"]), str(&v["icon"]), row)); };
            add(style, 0);
            for (row, slot) in style["slots"].as_array().into_iter().flatten().enumerate() {
                for r in slot["runes"].as_array().into_iter().flatten() { add(r, row) }
            }
        }
        if s.champions.is_empty() || s.runes.is_empty() { return Err("Riot's game data came back empty".into()) }
        Ok(s)
    }

    pub fn load_items(&self, agent: &ureq::Agent) {
        if self.items.get().is_none() && let Ok(v) = file(agent, &self.version, "item.json") { self.set_items(&v) }
    }

    fn set_items(&self, v: &Value) {
        let _ = self.items.set(v["data"].as_object().into_iter().flatten()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v["name"].as_str()?.to_string()))).collect());
    }

    pub fn item(&self, id: i64) -> &str { self.items.get().and_then(|m| m.get(&id)).map_or("Item", String::as_str) }
    pub fn champion(&self, id: i64) -> &str { self.champions.get(&id).map_or("", |c| &c.0) }
    pub fn champion_id(&self, name: &str) -> Option<i64> { self.champions.iter().find(|c| c.1.0 == name).map(|c| *c.0) }
    pub fn champion_icon(&self, id: i64) -> Option<String> { self.champions.get(&id).map(|c| format!("cdn/{}/img/champion/{}", self.version, c.1)) }
    pub fn item_icon(&self, id: i64) -> String { format!("cdn/{}/img/item/{id}.png", self.version) }
    pub fn spell_icon(&self, id: i64) -> Option<String> { self.spells.get(&id).map(|s| format!("cdn/{}/img/spell/{}", self.version, s.1)) }
    pub fn rune_icon(&self, id: i64) -> Option<String> { self.runes.get(&id).map(|r| format!("cdn/img/{}", r.1)) }
    /// The order the client wants runes in: by row.
    pub fn by_row(&self, ids: &[i64]) -> Vec<i64> {
        let mut v = ids.to_vec();
        v.sort_by_key(|id| self.runes.get(id).map_or(0, |r| r.2));
        v
    }
}

/// An icon's bytes, from disk or else Riot's CDN.
pub fn icon(agent: &ureq::Agent, path: &str) -> Option<Vec<u8>> {
    let file = dir().join("icons").join(path.replace(['/', '\\', ':'], "_"));
    if let Ok(b) = std::fs::read(&file) { return Some(b) }
    let b = agent.get(format!("{CDN}/{path}")).call().ok()?.body_mut().with_config().limit(4 << 20).read_to_vec().ok()?;
    let _ = std::fs::create_dir_all(file.parent()?);
    let _ = std::fs::write(&file, &b);
    Some(b)
}

/// The client for everything but League itself: Windows' own TLS and certificate store.
pub fn web() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .max_idle_age(std::time::Duration::from_secs(90)) // Champ select has pauses longer than the usual 15 s.
        .timeout_global(Some(std::time::Duration::from_secs(20))).user_agent("hexlite").build().new_agent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_full_patch_is_read_from_disk() {
        let d = cache::tests::home("statics");
        let put = |n: &str, t: &str| cache::write(&d.join(n), t).unwrap();
        assert!(Statics::saved(&d).is_none());
        put("16.24.1/champion.json", r#"{"data": {"Aatrox": {"key": "266", "name": "Aatrox", "image": {"full": "Aatrox.png"}}}}"#);
        put("16.24.1/summoner.json", r#"{"data": {}}"#);
        put("16.24.1/runesReforged.json", r#"[{"id": 8000, "name": "Precision", "icon": "p.png", "slots": []}]"#);
        put("16.24.1/item.json", r#"{"data": {"1055": {"name": "Doran's Blade"}}}"#);
        put("patch.txt", "16.24.1");
        let s = Statics::saved(&d).unwrap();
        assert_eq!((s.champion(266), s.item(1055), s.version.as_str()), ("Aatrox", "Doran's Blade", "16.24.1"));
        put("16.24.1/champion.json", "{\"data\": ");
        assert!(Statics::saved(&d).is_none(), "damaged files are not used");
        put("patch.txt", "../elsewhere");
        assert!(Statics::saved(&d).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
