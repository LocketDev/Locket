//! Champion, item and rune names and icons from Riot's Data Dragon, kept on disk per patch.

use crate::{cache, otel::span};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const CDN: &str = "https://ddragon.leagueoflegends.com";
/// How long Riot may take to answer, our own site, which Riot stands in for, and either to send all of a picture or data file.
const ANSWER: Duration = Duration::from_secs(12);
const OURS: Duration = Duration::from_secs(4);
const WHOLE: Duration = Duration::from_secs(45);

#[derive(Default)]
pub struct Statics {
    pub version: String,
    /// Champion id → (name, image file).
    pub champions: HashMap<i64, (String, String)>,
    /// Champions Riot calls tanks: they can take hits for the team.
    pub tanks: HashSet<i64>,
    /// Only for hover text, so loaded after the rest (`load_items`): it is by far the largest file.
    pub items: OnceLock<HashMap<i64, String>>,
    /// Item id → Riot's tags, such as `Armor` and `SpellBlock`. Comes with `items`.
    pub item_tags: OnceLock<HashMap<i64, Vec<String>>>,
    /// Item id → price, and the items it's built from. Come with `items`.
    pub item_gold: OnceLock<HashMap<i64, i64>>,
    pub item_parts: OnceLock<HashMap<i64, Vec<i64>>>,
    /// The item.json download started beside the other three files, which `load_items` joins.
    pub(crate) items_inflight: Mutex<Option<std::thread::JoinHandle<Result<Value, String>>>>,
    /// Item id → Riot's description of it, for the hover card. Not packed, it is most of item.json.
    pub item_words: OnceLock<HashMap<i64, String>>,
    /// Rune or style id → (name, icon path, slot row).
    pub runes: HashMap<i64, (String, String, usize)>,
    /// Rune id → its place in the row, as League draws it.
    pub rune_place: HashMap<i64, usize>,
    pub spells: HashMap<i64, (String, String)>,
}

pub fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("locket")
}

fn text(agent: &ureq::Agent, url: &str, secs: u64) -> Result<String, String> {
    agent.get(url).config().timeout_connect(Some(ANSWER)).timeout_recv_response(Some(ANSWER)).timeout_global(Some(Duration::from_secs(secs))).build().call().and_then(|mut r| r.body_mut().with_config().limit(32 << 20).read_to_string())
        .map_err(|e| format!("Couldn't download game data: {e}"))
}

/// One of a patch's data files, from disk or else Riot's CDN.
fn file(agent: &ureq::Agent, version: &str, name: &str) -> Result<Value, String> {
    match saved(&dir(), version, name) { Some(v) => Ok(v), None => fetch(agent, version, name) }
}

pub fn fetch(agent: &ureq::Agent, version: &str, name: &str) -> Result<Value, String> {
    let _sp = span("statics.fetch");
    let t = text(agent, &format!("{CDN}/cdn/{version}/data/en_US/{name}"), WHOLE.as_secs())?;
    let mut v: Value = serde_json::from_str(&t).map_err(|e| format!("Bad game data: {e}"))?;
    // Two thirds of the download is this file, and half of it is never used.
    if name == "item.json" {
        for i in v["data"].as_object_mut().into_iter().flat_map(|m| m.values_mut()) { *i = json!({"name": i["name"], "description": i["description"], "tags": i["tags"], "gold": {"total": i["gold"]["total"]}, "from": i["from"]}) }
    }
    let _ = cache::write(&dir().join(version).join(name), &v.to_string());
    Ok(v)
}

pub fn saved(home: &Path, version: &str, name: &str) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(home.join(version).join(name)).ok()?).ok() }

/// A patch number we can safely use as a folder name.
fn is_patch(v: &str) -> bool { v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') }

impl Statics {
    /// The last patch saved in full, without touching the network.
    pub fn saved(home: &Path) -> Option<Statics> {
        let _sp = span("statics.saved");
        let version = std::fs::read_to_string(home.join("patch.txt")).ok().filter(|v| is_patch(v))?;
        let short = home.join(&version).join("names.json");
        if let Some(s) = std::fs::read_to_string(&short).ok().and_then(|t| Statics::unpack(&version, &t)) { return Some(s) }
        let s = Statics::read(&version, |name| saved(home, &version, name).ok_or_else(String::new)).ok()?;
        if let Some(v) = saved(home, &version, "item.json") { s.set_items(&v); let _ = cache::write(&short, s.pack()); }
        Some(s)
    }

    /// Only what's in here, for the next start: Riot's files are nearly a megabyte, and most of that is hover text.
    fn pack(&self) -> String {
        let champions: Vec<_> = self.champions.iter().map(|(id, c)| (id, &c.0, &c.1, self.tanks.contains(id))).collect();
        let spells: Vec<_> = self.spells.iter().map(|(id, s)| (id, &s.0, &s.1)).collect();
        let runes: Vec<_> = self.runes.iter().map(|(id, r)| (id, &r.0, &r.1, r.2, self.rune_place.get(id))).collect();
        json!([champions, spells, runes, self.items.get(), self.item_tags.get(), self.item_gold.get(), self.item_parts.get()]).to_string()
    }

    fn unpack(version: &str, text: &str) -> Option<Statics> {
        type Champion = (i64, String, String, bool);
        type Rune = (i64, String, String, usize, Option<usize>);
        type All = (Vec<Champion>, Vec<(i64, String, String)>, Vec<Rune>, HashMap<i64, String>, HashMap<i64, Vec<String>>, HashMap<i64, i64>, HashMap<i64, Vec<i64>>);
        let (champions, spells, runes, items, tags, gold, parts): All = serde_json::from_str(text).ok()?;
        Some(Statics {
            version: version.into(),
            tanks: champions.iter().filter(|c| c.3).map(|c| c.0).collect(),
            champions: champions.into_iter().map(|c| (c.0, (c.1, c.2))).collect(),
            spells: spells.into_iter().map(|s| (s.0, (s.1, s.2))).collect(),
            rune_place: runes.iter().filter_map(|r| Some((r.0, r.4?))).collect(),
            runes: runes.into_iter().map(|r| (r.0, (r.1, r.2, r.3))).collect(),
            items: items.into(), item_tags: tags.into(), item_gold: gold.into(), item_parts: parts.into(),
            items_inflight: Mutex::new(None), item_words: Default::default(),
        })
    }

    /// The saved patch, or on the first run the newest one.
    pub fn load(agent: &ureq::Agent) -> Result<Statics, String> {
        if let Some(s) = Statics::saved(&dir()) { return Ok(s) }
        Statics::newer(agent, "")?.ok_or_else(|| "Riot sent no patch version".into())
    }

    /// The newest patch, downloaded, unless it's the one we `have`. It only counts as saved once `load_items` has the rest of it.
    pub fn newer(agent: &ureq::Agent, have: &str) -> Result<Option<Statics>, String> {
        let _sp = span("statics.newer");
        let list: Vec<String> = serde_json::from_str(&text(agent, &format!("{CDN}/api/versions.json"), 5)?).unwrap_or_default();
        let version = list.into_iter().next().filter(|v| is_patch(v)).ok_or("Riot sent no patch version")?;
        if version == have { return Ok(None) }
        // The largest file goes down beside the other three, not after them; `load_items` joins it.
        let items = {
            let (agent, version) = (agent.clone(), version.clone());
            std::thread::spawn(move || file(&agent, &version, "item.json"))
        };
        let s = Statics::read(&version, |name| file(agent, &version, name))?;
        *s.items_inflight.lock().unwrap_or_else(|p| p.into_inner()) = Some(items);
        Ok(Some(s))
    }

    /// All of this patch is on disk: from now on it's the one a start reads, and those before the last one go.
    fn settle(&self, home: &Path) {
        let mark = home.join("patch.txt");
        let had = std::fs::read_to_string(&mark).unwrap_or_default();
        if had == self.version || cache::write(&mark, &self.version).is_err() { return }
        // They're only ever ours: folders named by version inside our own folder.
        for d in std::fs::read_dir(home).into_iter().flatten().flatten() {
            let name = d.file_name().to_string_lossy().into_owned();
            if name.contains('.') && name.chars().all(|c| c.is_ascii_digit() || c == '.') && name != self.version && name != had && d.path().is_dir() { let _ = std::fs::remove_dir_all(d.path()); }
        }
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
        let champions = champions?;
        s.tanks = champions["data"].as_object().into_iter().flat_map(|m| m.values()).filter(|c| c["tags"].as_array().is_some_and(|t| t.iter().any(|t| t == "Tank"))).filter_map(|c| c["key"].as_str()?.parse().ok()).collect();
        s.champions = keyed(&champions);
        s.spells = keyed(&spells?);
        for style in runes?.as_array().into_iter().flatten() {
            let mut add = |v: &Value, row| if let Some(id) = v["id"].as_i64() { s.runes.insert(id, (str(&v["name"]), str(&v["icon"]), row)); };
            add(style, 0);
            for (row, slot) in style["slots"].as_array().into_iter().flatten().enumerate() {
                for (place, r) in slot["runes"].as_array().into_iter().flatten().enumerate() { add(r, row); if let Some(id) = r["id"].as_i64() { s.rune_place.insert(id, place); } }
            }
        }
        if s.champions.is_empty() || s.runes.is_empty() { return Err("Riot's game data came back empty".into()) }
        Ok(s)
    }

    /// The last and largest part of a patch. False when it couldn't be had: ask again later.
    pub fn load_items(&self, agent: &ureq::Agent) -> bool {
        let there = self.take_items(agent);
        if there { self.settle(&dir()) }
        there
    }

    fn take_items(&self, agent: &ureq::Agent) -> bool {
        if self.items.get().is_some() { return true }
        let _sp = span("statics.take_items");
        let started = self.items_inflight.lock().unwrap_or_else(|p| p.into_inner()).take();
        let v = match started { Some(h) => h.join().ok().and_then(|r| r.ok()), None => file(agent, &self.version, "item.json").ok() };
        if let Some(v) = v { self.set_items(&v) }
        self.items.get().is_some()
    }

    pub(crate) fn set_items(&self, v: &Value) {
        let each = || v["data"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse::<i64>().ok()?, v)));
        // Each map is built only while it is still empty: after a names.json start, four of them are already full.
        if self.item_gold.get().is_none() { let _ = self.item_gold.set(each().filter_map(|(id, v)| Some((id, v["gold"]["total"].as_i64()?))).collect()); }
        if self.item_parts.get().is_none() { let _ = self.item_parts.set(each().filter_map(|(id, v)| Some((id, v["from"].as_array()?.iter().filter_map(|f| f.as_str()?.parse().ok()).collect()))).collect()); }
        if self.item_tags.get().is_none() { let _ = self.item_tags.set(each().filter_map(|(id, v)| Some((id, v["tags"].as_array()?.iter().filter_map(|t| Some(t.as_str()?.to_string())).collect()))).collect()); }
        if self.items.get().is_none() { let _ = self.items.set(each().filter_map(|(id, v)| Some((id, v["name"].as_str()?.to_string()))).collect()); }
        if self.item_words.get().is_none() { let _ = self.item_words.set(each().filter_map(|(id, v)| Some((id, v["description"].as_str()?.to_string()))).collect()); }
    }

    pub fn item(&self, id: i64) -> &str { self.items.get().and_then(|m| m.get(&id)).map_or("Item", String::as_str) }
    pub fn champion(&self, id: i64) -> &str { self.champions.get(&id).map_or("", |c| &c.0) }
    pub fn champion_id(&self, name: &str) -> Option<i64> { self.champions.iter().find(|c| c.1.0 == name).map(|c| *c.0) }
    /// By Riot's own key for it, such as `MonkeyKing`.
    pub fn champion_key(&self, key: &str) -> Option<i64> { self.champions.iter().find(|c| c.1.1.strip_suffix(".png").is_some_and(|k| k.eq_ignore_ascii_case(key))).map(|c| *c.0) }
    pub fn champion_icon(&self, id: i64) -> Option<String> { self.champions.get(&id).map(|c| format!("cdn/{}/img/champion/{}", self.version, c.1)) }
    /// The art of a skin, about 110 KB from Riot. A skin is its champion times 1000, plus which one it is; 0 is the champion as it comes.
    /// Riot writes one champion's name differently there than everywhere else, and capitals count.
    pub fn art(&self, skin: i64) -> Option<String> {
        let key = self.champions.get(&(skin / 1000))?.1.strip_suffix(".png")?;
        Some(format!("cdn/img/champion/centered/{}_{}.jpg", if key == "Fiddlesticks" { "FiddleSticks" } else { key }, skin % 1000))
    }
    pub fn profile_icon(&self, id: i64) -> String { format!("cdn/{}/img/profileicon/{id}.png", self.version) }
    pub fn item_icon(&self, id: i64) -> String { format!("cdn/{}/img/item/{id}.png", self.version) }
    pub fn spell_icon(&self, id: i64) -> Option<String> { self.spells.get(&id).map(|s| format!("cdn/{}/img/spell/{}", self.version, s.1)) }
    pub fn rune_icon(&self, id: i64) -> Option<String> { self.runes.get(&id).map(|r| format!("cdn/img/{}", r.1)) }
    /// The icon of an ability that's on the champion's card.
    pub fn ability(&self, champion: i64, key: char) -> Option<String> { crate::cards::icon(&self.version, champion, key) }
    pub fn gold(&self, item: i64) -> Option<i64> { self.item_gold.get()?.get(&item).copied() }
    pub fn parts(&self, item: i64) -> &[i64] { self.item_parts.get().and_then(|m| m.get(&item)).map_or(&[], |v| v) }
    /// Everything the shop sells outside Arena, whose items have ids of their own.
    pub fn shop(&self) -> Vec<i64> {
        let mut all: Vec<i64> = self.item_gold.get().into_iter().flatten().filter(|g| *g.0 < 10_000 && *g.1 > 0).map(|g| *g.0).collect();
        all.sort_unstable();
        all
    }
    /// The order the client wants runes in: by row.
    pub fn by_row(&self, ids: &[i64]) -> Vec<i64> {
        let mut v = ids.to_vec();
        v.sort_by_key(|id| self.runes.get(id).map_or(0, |r| r.2));
        v
    }
}

fn flat(path: &str) -> String { path.replace(['/', '\\', ':'], "_") }

/// An icon's file has no patch in its name: nearly all of them stay the same, so on patch day the last one is there at once.
pub fn icon_name(path: &str) -> String {
    match path.strip_prefix("cdn/").and_then(|p| p.split_once('/')) { Some((v, rest)) if is_patch(v) => format!("cdn_{}", flat(rest)), _ => flat(path) }
}

/// The path that such a name is of in this patch. `None` for what has no patch, like art and runes.
fn icon_path(name: &str, version: &str) -> Option<String> {
    let rest = name.strip_prefix("cdn_img_").filter(|r| !r.starts_with("champion_centered_"))?;
    let kind = ["item", "champion", "spell", "passive", "profileicon"].into_iter().find(|k| rest.strip_prefix(k).is_some_and(|r| r.starts_with('_')))?;
    Some(format!("cdn/{version}/img/{kind}/{}", &rest[kind.len() + 1..]))
}

fn icons() -> PathBuf { dir().join("icons") }

/// An icon that's already on disk.
pub fn saved_icon(path: &str) -> Option<Vec<u8>> {
    let _sp = span("statics.saved_icon");
    let file = icons().join(icon_name(path));
    // One from before they lost their patch gets its new name on the way; the second read only when the rename brought it.
    std::fs::read(&file).ok().or_else(|| {
        let old = icons().join(flat(path));
        (old != file && std::fs::rename(old, &file).is_ok()).then(|| std::fs::read(&file).ok()).flatten()
    })
}

pub fn has_icon(path: &str) -> bool {
    let file = icons().join(icon_name(path));
    file.is_file() || { let old = icons().join(flat(path)); old != file && old.is_file() }
}

/// An icon's bytes, from disk or else Riot's CDN.
pub fn icon(agent: &ureq::Agent, path: &str) -> Option<Vec<u8>> {
    saved_icon(path).or_else(|| {
        struct Waited;
        impl Drop for Waited { fn drop(&mut self) { WAITED.fetch_sub(1, SeqCst); } }
        WAITED.fetch_add(1, SeqCst);
        let _waited = Waited;
        new_icon(agent, path).ok().flatten()
    })
}

/// How many pictures the window is waiting for right now.
static WAITED: AtomicUsize = AtomicUsize::new(0);

/// What's fetched ahead leaves the line to what the window waits for, for as long as it's `going` on at all.
pub fn give_way(going: &dyn Fn() -> bool) { while WAITED.load(SeqCst) > 0 && going() { std::thread::sleep(Duration::from_millis(50)) } }

/// Each picture comes down once: whoever wants one that's already on its way waits for that, and only gets it anew if it isn't `there` then.
/// On a slow line the window otherwise starts over on an art that was nearly here.
fn once<T>(name: &str, there: impl Fn() -> Option<T>, get: impl FnOnce() -> T) -> T {
    static COMING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    static CAME: Condvar = Condvar::new();
    struct Done<'a>(&'a str);
    impl Drop for Done<'_> { fn drop(&mut self) { COMING.lock().unwrap_or_else(|p| p.into_inner()).remove(self.0); CAME.notify_all(); } }
    let mut coming = COMING.lock().unwrap_or_else(|p| p.into_inner());
    let mut waited = false;
    while coming.contains(name) { waited = true; coming = CAME.wait(coming).unwrap_or_else(|p| p.into_inner()); }
    if waited && let Some(t) = there() { return t }
    coming.insert(name.into());
    drop(coming);
    let _done = Done(name);
    get()
}

/// From Riot's CDN, and kept. `None` is one it doesn't have.
fn new_icon(agent: &ureq::Agent, path: &str) -> Result<Option<Vec<u8>>, ()> { once(&icon_name(path), || saved_icon(path).map(|b| Ok(Some(b))), || download(agent, path)) }

/// Our own copy of an art, in the size the window keeps: a third of Riot's. Only of champions as they come, other skins are Riot's alone.
fn small(path: &str) -> Option<String> { Some(format!("{}art/{}.jpg", crate::update::SITE, path.strip_prefix("cdn/img/champion/centered/")?.strip_suffix("_0.jpg")?)) }

/// That copy. `None` for whatever reason means asking Riot: a champion of today isn't there yet, and our site can be down.
fn from_us(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    // After trouble it's left alone for a while, or every art would first wait for it.
    static REST: Mutex<Option<Instant>> = Mutex::new(None);
    let rest = || REST.lock().unwrap_or_else(|p| p.into_inner());
    if rest().is_some_and(|t| t.elapsed() < Duration::from_secs(300)) { return None }
    let got = agent.get(url).config().http_status_as_error(false).timeout_connect(Some(OURS)).timeout_recv_response(Some(OURS)).timeout_global(Some(WHOLE)).build().call();
    let Ok(mut r) = got else { *rest() = Some(Instant::now()); return None };
    if r.status() != 200 { return None }
    // Anything but a JPEG, such as the login page of a hotel's Wi-Fi, would stay for good.
    r.body_mut().with_config().limit(1 << 20).read_to_vec().ok().filter(|b| b.starts_with(&[0xff, 0xd8, 0xff]))
}

fn download(agent: &ureq::Agent, path: &str) -> Result<Option<Vec<u8>>, ()> {
    let _sp = span("statics.download");
    if let Some(b) = small(path).and_then(|url| from_us(agent, &url)) {
        let _ = cache::write(&icons().join(icon_name(path)), &b);
        return Ok(Some(b))
    }
    // A dead line shows within seconds, but a slow one gets the time to finish: cut off, all that came was for nothing.
    let mut r = agent.get(format!("{CDN}/{path}")).config().http_status_as_error(false).timeout_connect(Some(ANSWER)).timeout_recv_response(Some(ANSWER)).timeout_global(Some(WHOLE)).build().call().map_err(|_| ())?;
    if matches!(r.status().as_u16(), 403 | 404) { return Ok(None) }
    if r.status() != 200 { return Err(()) }
    let b = r.body_mut().with_config().limit(4 << 20).read_to_vec().map_err(|_| ())?;
    let _ = cache::write(&icons().join(icon_name(path)), &b);
    Ok(Some(b))
}

/// Gets an icon ahead of when it's drawn. An error means the line or Riot is down.
pub fn get_icon(agent: &ureq::Agent, path: &str) -> Result<(), ()> { if has_icon(path) { Ok(()) } else { new_icon(agent, path).map(drop) } }

/// Gets these ahead, `many` at a time, for as long as it's `going` on. One that fails is passed over; three in a row are the line.
/// `None` when it was cut short, else whether all of them came.
pub fn get_ahead(paths: Vec<String>, many: usize, pause: Duration, going: &(dyn Fn() -> bool + Sync), get: &(dyn Fn(&str) -> Result<(), ()> + Sync)) -> Option<bool> {
    let (many, next) = (paths.len().min(many), Mutex::new(paths.into_iter()));
    let (cut, row, missed) = (AtomicBool::new(false), AtomicUsize::new(0), AtomicBool::new(false));
    std::thread::scope(|t| for _ in 0..many {
        t.spawn(|| while !cut.load(SeqCst) {
            give_way(going);
            if !going() { return cut.store(true, SeqCst) }
            let Some(path) = next.lock().unwrap_or_else(|p| p.into_inner()).next() else { return };
            if get(&path).is_ok() { row.store(0, SeqCst) } else {
                missed.store(true, SeqCst);
                if row.fetch_add(1, SeqCst) >= 2 { cut.store(true, SeqCst) }
            }
            std::thread::sleep(pause);
        });
    });
    (!cut.load(SeqCst)).then(|| !missed.load(SeqCst))
}

/// Whether Riot has an icon of another size than the one on disk. Only asks, which is a hundredth of getting it.
pub fn is_other(agent: &ureq::Agent, path: &str, size: u64) -> Result<bool, ()> {
    let r = agent.head(format!("{CDN}/{path}")).config().http_status_as_error(false).build().call().map_err(|_| ())?;
    if r.status().as_u16() >= 500 { return Err(()) }
    Ok(r.status() != 200 || r.headers().get("content-length").and_then(|l| l.to_str().ok()?.parse().ok()) != Some(size))
}

/// Whether the icons on disk are this patch's own, which without a mark they are.
pub fn icons_are_of(version: &str) -> bool { std::fs::read_to_string(icons().join("patch.txt")).map_or(true, |v| v == version) }

/// After a new patch, get the icons that did change while nothing is going on: that's a few of hundreds,
/// looked at a few at a time, as the window fetches them. `patch.txt` beside them says which patch they're all of.
pub fn renew_icons(agent: &ureq::Agent, version: &str, idle: &(dyn Fn() -> bool + Sync)) {
    let mark = icons().join("patch.txt");
    let (of, since) = (std::fs::read_to_string(&mark).ok(), std::fs::metadata(dir().join("patch.txt")).and_then(|m| m.modified()).ok());
    if of.as_deref() == Some(version) { return }
    // Without a mark they're from when each patch had its own.
    if of.is_some() {
        let mut todo = vec![];
        for f in std::fs::read_dir(icons()).into_iter().flatten().flatten() {
            let Some(path) = f.file_name().to_str().and_then(|n| icon_path(n, version)) else { continue };
            let Ok(now) = f.metadata() else { continue };
            if now.modified().ok() > since { continue }
            todo.push((f.path(), path, now.len()));
        }
        if !todo.is_empty() {
            let many = todo.len().min(AT_ONCE / 2);
            let next = Mutex::new(todo.into_iter());
            let stopped = AtomicBool::new(false);
            std::thread::scope(|t| for _ in 0..many {
                let (next, stopped) = (&next, &stopped);
                t.spawn(move || loop {
                    if stopped.load(SeqCst) { return }
                    if !idle() { stopped.store(true, SeqCst); return }
                    let Some((file, path, len)) = next.lock().unwrap_or_else(|p| p.into_inner()).next() else { return };
                    let changed = match is_other(agent, &path, len) {
                        Err(()) => { stopped.store(true, SeqCst); return }
                        // Looked at: the next time starts after it.
                        Ok(false) => { let _ = std::fs::File::options().write(true).open(&file).and_then(|f| f.set_modified(std::time::SystemTime::now())); false }
                        Ok(true) => true,
                    };
                    if changed {
                        // Another worker may have stopped the pass while this one was asking.
                        if stopped.load(SeqCst) || !idle() { stopped.store(true, SeqCst); return }
                        // As it's drawn it's in there too.
                        let _ = std::fs::remove_file(icons().join("ready.bin"));
                        match new_icon(agent, &path) { Err(()) => { stopped.store(true, SeqCst); return } Ok(None) => { let _ = std::fs::remove_file(&file); } Ok(Some(_)) => {} }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                });
            });
            // The mark says all were looked at, so a pass cut short leaves it for the next one.
            if stopped.load(SeqCst) { return }
        }
    }
    let _ = cache::write(&mark, version);
}

/// How many icons are fetched at a time: 28 took 2.6 s with 4 and 1.4 s with 8.
pub const AT_ONCE: usize = 8;

/// League's own fonts, for the marks over the game. They're Riot's, so they're fetched once and never shipped.
pub const FONTS: [&str; 3] = ["beaufortforlol-bold.otf", "spiegel-semibold.otf", "spiegel-regular.otf"];

pub fn saved_font(name: &str) -> Option<Vec<u8>> { std::fs::read(dir().join("hud").join(name)).ok() }

/// Whether one of League's own fonts is already on disk, without reading it.
pub fn has_font(name: &str) -> bool { dir().join("hud").join(name).is_file() }

/// One of those, from disk or else CommunityDragon, which publishes the game's files.
pub fn font(agent: &ureq::Agent, name: &str) -> Option<Vec<u8>> {
    if let Some(b) = saved_font(name) { return Some(b) }
    let b = agent.get(format!("https://raw.communitydragon.org/latest/game/assets/ux/fonts/{name}")).call().ok()?.body_mut().with_config().limit(1 << 20).read_to_vec().ok()?;
    // An error page isn't a font, and would stay.
    if !b.starts_with(b"OTTO") { return None }
    cache::write(&dir().join("hud").join(name), &b).ok()?;
    Some(b)
}

/// One of League's own layout files in this patch, from the same place: 10 to 20 KB each on the line.
pub fn layout(agent: &ureq::Agent, patch: &str, name: &str) -> Option<Value> {
    if !is_patch(patch) { return None }
    serde_json::from_str(&text(agent, &format!("https://raw.communitydragon.org/{patch}/game/clientstates/gameplay/ux/{name}.cdtb.bin.json"), 20).ok()?).ok()
}

/// The client for everything but League itself: Windows' own TLS and certificate store.
pub fn web() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .max_idle_age(std::time::Duration::from_secs(180)) // All of champ select, with its pauses. Our cache keeps one open that long too.
        .max_idle_connections_per_host(AT_ONCE).max_idle_connections(2 * AT_ONCE) // Making a new one costs more than an icon.
        .timeout_global(Some(std::time::Duration::from_secs(20))).user_agent("locket").build().new_agent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_words_come_out_of_item_json_and_stay_out_of_the_short_file() {
        let s = Statics::default();
        let v = serde_json::json!({"data": {"1001": {"name": "Boots", "description": "<mainText><stats><attention>25</attention> Move Speed</stats></mainText>", "gold": {"total": 300}}, "1055": {"name": "Doran's Blade", "gold": {"total": 450}}}});
        s.set_items(&v);
        let words = s.item_words.get().unwrap();
        assert_eq!(words.get(&1001).map(String::as_str), Some("<mainText><stats><attention>25</attention> Move Speed</stats></mainText>"));
        assert_eq!(words.get(&1055), None, "an item without a description has no words");
        assert!(!s.pack().contains("Move Speed"), "hover text stays out of the short file");
    }

    #[test]
    fn an_icons_file_is_the_same_in_every_patch() {
        for path in ["cdn/16.24.1/img/item/3071.png", "cdn/16.24.1/img/champion/Aatrox.png", "cdn/16.24.1/img/spell/Aatrox_Q_x.png", "cdn/16.24.1/img/passive/A.png", "cdn/16.24.1/img/profileicon/12.png"] {
            assert_eq!(icon_name(path), icon_name(&path.replace("16.24.1", "17.1.1")));
            assert_eq!(icon_path(&icon_name(path), "16.24.1").as_deref(), Some(path));
        }
        for path in ["cdn/img/champion/centered/Aatrox_0.jpg", "cdn/img/perk-images/Styles/7201_Precision.png"] { assert_eq!((icon_name(path), icon_path(&icon_name(path), "17.1.1")), (flat(path), None)) }
        assert_eq!(icon_path("patch.txt", "17.1.1"), None);
    }

    #[test]
    fn fiddlesticks_art_is_asked_for_as_riot_spells_it_there() {
        let s = Statics { version: "1.1".into(), champions: [(9, ("Fiddlesticks".into(), "Fiddlesticks.png".into())), (103, ("Ahri".into(), "Ahri.png".into()))].into(), ..Default::default() };
        assert_eq!([s.art(9000), s.art(9027), s.art(103_000)].map(Option::unwrap), ["FiddleSticks_0", "FiddleSticks_27", "Ahri_0"].map(|n| format!("cdn/img/champion/centered/{n}.jpg")));
        assert_eq!(s.champion_icon(9).unwrap(), "cdn/1.1/img/champion/Fiddlesticks.png");
    }

    #[test]
    fn a_champions_own_art_comes_from_us_and_the_rest_from_riot() {
        assert_eq!(small("cdn/img/champion/centered/MonkeyKing_0.jpg").as_deref(), Some("https://gspil.dev/locket/art/MonkeyKing.jpg"));
        for path in ["cdn/img/champion/centered/Ahri_10.jpg", "cdn/img/champion/centered/Ahri_66.jpg", "cdn/16.24.1/img/champion/Ahri.png", "cdn/img/perk-images/Styles/7201_Precision.png"] { assert_eq!(small(path), None, "{path}") }
    }

    /// The first lines of what our site says, each on a server of its own.
    #[test]
    fn only_a_real_picture_from_our_site_is_kept() {
        let jpeg = "HTTP/1.1 200 OK\r\ncontent-length: 4\r\nconnection: close\r\n\r\n".bytes().chain([0xff, 0xd8, 0xff, 0xe0]).collect::<Vec<u8>>();
        let ask = |answer: Vec<u8>| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/art/Ahri.jpg", l.local_addr().unwrap());
            let t = std::thread::spawn(move || { use std::io::{Read, Write}; let (mut s, _) = l.accept().unwrap(); let _ = s.read(&mut [0; 2048]); let _ = s.write_all(&answer); });
            let got = from_us(&web(), &url);
            t.join().unwrap();
            got
        };
        assert_eq!(ask(jpeg), Some(vec![0xff, 0xd8, 0xff, 0xe0]));
        assert_eq!(ask(b"HTTP/1.1 200 OK\r\ncontent-length: 6\r\nconnection: close\r\n\r\n<html>".to_vec()), None, "a login page");
        assert_eq!(ask(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_vec()), None, "a new champion");
        // Nobody answers there: from now on it isn't even asked.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/art/Ahri.jpg", l.local_addr().unwrap());
        drop(l);
        assert_eq!(from_us(&web(), &url), None);
        let at = Instant::now();
        assert!(from_us(&web(), "http://10.255.255.1/art/Ahri.jpg").is_none() && at.elapsed() < Duration::from_millis(200));
    }

    /// The enemy picks the champion whose art is just being fetched ahead.
    #[test]
    fn a_picture_on_its_way_is_waited_for_and_not_fetched_twice() {
        let (kept, asked) = (Mutex::new(None), AtomicUsize::new(0));
        let get = |came: Option<i32>| once("test-once", || *kept.lock().unwrap(), || {
            asked.fetch_add(1, SeqCst);
            std::thread::sleep(Duration::from_millis(150));
            *kept.lock().unwrap() = came;
            came.unwrap_or(0)
        });
        std::thread::scope(|t| {
            t.spawn(|| get(Some(7)));
            std::thread::sleep(Duration::from_millis(40));
            assert_eq!(get(Some(8)), 7, "the first one's");
        });
        assert_eq!(asked.load(SeqCst), 1);
        // That one failed: whoever waited asks for it itself.
        *kept.lock().unwrap() = None;
        std::thread::scope(|t| {
            t.spawn(|| get(None));
            std::thread::sleep(Duration::from_millis(40));
            assert_eq!(get(Some(9)), 9);
        });
        assert_eq!(asked.load(SeqCst), 3);
    }

    #[test]
    fn a_lost_picture_does_not_end_the_rest_but_a_dead_line_does() {
        let paths = || (0..12).map(|n| n.to_string()).collect::<Vec<_>>();
        let run = |many, going: &(dyn Fn() -> bool + Sync), fails: &(dyn Fn(&str) -> bool + Sync)| {
            let asked = AtomicUsize::new(0);
            let all = get_ahead(paths(), many, Duration::ZERO, going, &|p| { asked.fetch_add(1, SeqCst); if fails(p) { Err(()) } else { Ok(()) } });
            (all, asked.load(SeqCst))
        };
        assert_eq!(run(4, &|| true, &|_| false), (Some(true), 12));
        assert_eq!(run(1, &|| true, &|p| p == "3" || p == "7"), (Some(false), 12), "the others came all the same");
        assert_eq!(run(1, &|| true, &|_| true), (None, 3));
        assert_eq!(run(4, &|| false, &|_| false), (None, 0), "champ select");
        assert_eq!(get_ahead(vec![], 4, Duration::ZERO, &|| true, &|_| Err(())), Some(true));
    }

    #[test]
    fn items_come_from_the_download_started_beside_the_others() {
        let s = Statics { version: "16.24.1".into(), ..Default::default() };
        *s.items_inflight.lock().unwrap() = Some(std::thread::spawn(|| Ok(json!({"data": {"1055": {"name": "Doran's Blade", "gold": {"total": 450}, "tags": ["Armor"], "from": ["1036"]}}}))));
        assert!(s.take_items(&web()));
        assert_eq!((s.item(1055), s.gold(1055), s.parts(1055)), ("Doran's Blade", Some(450), &[1036][..]));
        // A failed download says so, to be tried again.
        let s = Statics { version: "16.24.1".into(), ..Default::default() };
        *s.items_inflight.lock().unwrap() = Some(std::thread::spawn(|| Err("line down".into())));
        assert!(!s.take_items(&web()));
        assert_eq!(s.item(1055), "Item");
    }

    #[test]
    fn a_new_patch_takes_over_only_once_it_is_whole() {
        let d = cache::tests::home("settle");
        for v in ["16.22.1", "16.23.1", "16.24.1"] { cache::write(&d.join(v).join("champion.json"), "{}").unwrap() }
        cache::write(&d.join("patch.txt"), "16.23.1").unwrap();
        let there = || (std::fs::read_to_string(d.join("patch.txt")).unwrap(), ["16.22.1", "16.23.1", "16.24.1"].map(|v| d.join(v).is_dir()));
        let s = Statics { version: "16.24.1".into(), ..Default::default() };
        assert_eq!(there(), ("16.23.1".into(), [true; 3]), "until then the last one stays");
        s.settle(&d);
        assert_eq!(there(), ("16.24.1".into(), [false, true, true]), "and the one before it is kept");
        s.settle(&d);
        assert_eq!(there().1, [false, true, true], "again changes nothing");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_last_full_patch_is_read_from_disk() {
        let d = cache::tests::home("statics");
        let put = |n: &str, t: &str| cache::write(&d.join(n), t).unwrap();
        assert!(Statics::saved(&d).is_none());
        put("16.24.1/champion.json", r#"{"data": {"Aatrox": {"key": "266", "name": "Aatrox", "image": {"full": "Aatrox.png"}}}}"#);
        put("16.24.1/summoner.json", r#"{"data": {}}"#);
        put("16.24.1/runesReforged.json", r#"[{"id": 8000, "name": "Precision", "icon": "p.png", "slots": []}]"#);
        put("16.24.1/item.json", r#"{"data": {"1055": {"name": "Doran's Blade", "gold": {"total": 450}}, "3071": {"name": "Black Cleaver", "gold": {"total": 3000}, "from": ["3133", "3044"]}, "3599": {"name": "Not sold", "gold": {"total": 0}}, "223071": {"name": "Arena's", "gold": {"total": 3000}}}}"#);
        put("patch.txt", "16.24.1");
        let s = Statics::saved(&d).unwrap();
        assert_eq!((s.champion(266), s.item(1055), s.version.as_str()), ("Aatrox", "Doran's Blade", "16.24.1"));
        assert_eq!((s.gold(1055), s.gold(1), s.parts(3071), s.parts(1055)), (Some(450), None, &[3133, 3044][..], &[][..]));
        assert_eq!(s.shop(), [1055, 3071]);
        // The second time it's read from the short file, with everything still in it.
        let again = Statics::saved(&d).unwrap();
        assert_eq!((again.pack().len(), again.champion(266), again.item(3071), &again.runes, &again.spells, &again.rune_place, &again.tanks), (s.pack().len(), "Aatrox", "Black Cleaver", &s.runes, &s.spells, &s.rune_place, &s.tanks));
        assert_eq!((again.gold(1055), again.parts(3071), again.parts(1055)), (Some(450), &[3133, 3044][..], &[][..]));
        put("16.24.1/names.json", "[[[266,");
        assert_eq!(Statics::saved(&d).unwrap().champion(266), "Aatrox", "a damaged one is made again");
        put("16.24.1/names.json", "[[[266,");
        put("16.24.1/champion.json", "{\"data\": ");
        assert!(Statics::saved(&d).is_none(), "damaged files are not used");
        put("patch.txt", "../elsewhere");
        assert!(Statics::saved(&d).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
