//! Champion, item and rune names and icons from Riot's Data Dragon, kept on disk per patch.

use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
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

fn text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent.get(url).call().and_then(|mut r| r.body_mut().with_config().limit(32 << 20).read_to_string())
        .map_err(|e| format!("Couldn't download game data: {e}"))
}

/// One of a patch's data files, from disk or else Riot's CDN.
fn file(agent: &ureq::Agent, version: &str, name: &str) -> Result<Value, String> {
    let home = dir().join(version);
    let path = home.join(name);
    if let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()) { return Ok(v) }
    let t = text(agent, &format!("{CDN}/cdn/{version}/data/en_US/{name}"))?;
    let v = serde_json::from_str(&t).map_err(|e| format!("Bad game data: {e}"))?;
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::write(&path, t);
    Ok(v)
}

impl Statics {
    /// The newest patch's data; the last downloaded patch's when offline.
    pub fn load(agent: &ureq::Agent) -> Result<Statics, String> {
        let mark = dir().join("patch.txt");
        let version = match text(agent, &format!("{CDN}/api/versions.json")) {
            Ok(t) => serde_json::from_str::<Vec<String>>(&t).ok().and_then(|v| v.into_iter().next()).ok_or("Riot sent no patch version")?,
            Err(e) => std::fs::read_to_string(&mark).map_err(|_| e)?,
        };
        if !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') { return Err("Riot sent an odd patch version".into()) }
        let file = |name: &str| file(agent, &version, name);
        let mut s = Statics { version: version.clone(), ..Default::default() };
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
        // Older patches' files are only ever ours: folders named by version inside our own folder.
        if let Some(old) = std::fs::read_to_string(&mark).ok().filter(|o| *o != version && !o.is_empty() && o.chars().all(|c| c.is_ascii_digit() || c == '.') && o.starts_with(|c: char| c.is_ascii_digit())) {
            let _ = std::fs::remove_dir_all(dir().join(old));
        }
        let _ = std::fs::write(&mark, &version);
        Ok(s)
    }

    pub fn load_items(&self, agent: &ureq::Agent) {
        let Ok(v) = file(agent, &self.version, "item.json") else { return };
        let _ = self.items.set(v["data"].as_object().into_iter().flatten()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v["name"].as_str()?.to_string()))).collect());
    }

    pub fn item(&self, id: i64) -> &str { self.items.get().and_then(|m| m.get(&id)).map_or("Item", String::as_str) }
    pub fn champion(&self, id: i64) -> &str { self.champions.get(&id).map_or("", |c| &c.0) }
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
        .timeout_global(Some(std::time::Duration::from_secs(20))).user_agent("hexlite").build().new_agent()
}
