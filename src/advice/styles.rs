//! Champions with more than one real way to play, each named after what it is (F14). Top players' games told us which
//! champions have them, which keystones and which items go with each (December 2026). What is bought when, and the whole
//! rune page, come from the matchup guide, so they stay up to date. For everyone else a keystone moves the items that are
//! bought more, or less, with it than with the others. No network here.

use crate::counter::{Buy, Page};
use crate::draft;
use crate::opgg::Build;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// (item, games) for the first, second, … finished item, the most bought first.
pub type Slots = Vec<Vec<(i64, i64)>>;
/// (item, games, wins) for the first and second finished item.
pub type Firsts = Vec<Vec<(i64, i64, i64)>>;

/// One way to play the champion, ready to import.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub name: &'static str,
    /// Its rune page. `None` keeps the build's own.
    pub page: Option<Page>,
    pub core: Vec<i64>,
    /// Empty keeps the build's own.
    pub boots: Vec<i64>,
    pub late: [Vec<i64>; 3],
    /// Games and wins of those who play it, as far as their items tell.
    pub played: Option<(i64, i64)>,
    /// Everything that belongs to it.
    pub items: &'static [i64],
}

/// Name, keystones best first, boots best first (empty: no difference), and the items that belong to it.
type Known = (&'static str, &'static [i64], &'static [i64], &'static [i64]);

/// The same for every other champion and lane with builds of more than one kind, made by `tools/styles.js`.
type Found = HashMap<String, Vec<(String, Vec<i64>, Vec<i64>, Vec<i64>)>>;

fn known(champion: i64, lane: &str) -> Vec<Known> {
    static FOUND: OnceLock<Found> = OnceLock::new();
    let Some(l) = draft::lane(lane) else { return vec![] };
    if let Some(k) = KNOWN.iter().find(|k| k.0 == champion && draft::lane(k.1) == Some(l)) { return k.2.to_vec() }
    let all = FOUND.get_or_init(|| serde_json::from_str(include_str!("../../assets/styles.json")).unwrap_or_default());
    all.get(&format!("{champion}-{l}")).into_iter().flatten().map(|(name, keys, shoes, items)| (name.as_str(), &keys[..], &shoes[..], &items[..])).collect()
}

/// Whether this champion and lane have styles to tell apart, so their guides are worth reading for them.
pub fn styled(champion: i64, lane: &str) -> bool { !known(champion, lane).is_empty() }

const KNOWN: [(i64, &str, [Known; 2]); 8] = [
    (141, "jungle", [ // Kayn
        ("Blue", &[8128, 9923, 8112], &[3158], &[6699, 6697, 6696, 3814, 6694, 6695, 3142, 2520, 3179, 3026]),
        ("Red", &[8010], &[3047, 3111], &[6692, 3071, 6333, 3161, 3065, 2517, 3053, 3742, 3026]),
    ]),
    (35, "jungle", [ // Shaco
        ("AD", &[9923], &[3006, 3009], &[3142, 6699, 3179, 6697, 6676, 6698, 3036, 3031, 6695, 3033, 3814, 3026]),
        ("AP", &[8229, 8128], &[3020, 3158], &[2503, 6653, 4005, 3137, 4645, 3089, 3165, 3157]),
    ]),
    (110, "adc", [ // Varus
        ("On-hit", &[8008, 8005], &[], &[3087, 3124, 3302, 6665, 3153, 6672, 3091, 3157, 3143, 3026]),
        ("Crit", &[8005, 8008], &[], &[3032, 2501, 3085, 3053, 3036, 3031, 3072, 3026]),
    ]),
    (67, "adc", [ // Vayne
        ("On-hit", &[8008], &[], &[3153, 6672, 3124, 3302, 6665, 3091, 3143, 3139, 3026]),
        ("Crit", &[8005], &[], &[3508, 3095, 2512, 3031, 3036, 3046, 3032, 3033, 3072, 3139, 3026]),
    ]),
    (77, "jungle", [ // Udyr
        ("AD", &[8005], &[], &[3161, 3073, 6333, 3071, 3078, 6631, 3748, 3053, 3065, 3026]),
        ("AP", &[8010], &[], &[6653, 3742, 4633, 3065, 4401, 2502, 3143, 2504, 6665, 3075]),
    ]),
    (56, "jungle", [ // Nocturne
        ("Assassin", &[8010, 9923], &[], &[6698, 6696, 6699, 6676, 3036, 6695, 3814, 3033, 6694, 3026]),
        ("Bruiser", &[8008], &[], &[3073, 6631, 3071, 6333, 3156, 3143, 3110, 2504, 3026]),
    ]),
    (21, "adc", [ // Miss Fortune
        ("Crit", &[8369, 8005], &[], &[3072, 6676, 3031, 3036, 3033, 3094, 3508, 6673, 2523, 3139, 3026]),
        ("Lethality", &[8369], &[], &[6697, 3142, 6676, 3814, 3042, 6694, 6695, 3179]),
    ]),
    (54, "top", [ // Malphite
        ("Tank", &[8229, 8437], &[3047, 3111], &[3068, 3075, 3110, 2504, 6665, 3143, 2502, 6664, 3084, 6662]),
        ("AP", &[8229], &[3020], &[3118, 4646, 4645, 3089, 3157]),
    ]),
];

/// A core item needs this many games in its slot.
const ENOUGH: i64 = 30;

/// What is bought first, second and so on, as OP.GG's guide gives it.
pub fn slots(guide: &str) -> Slots {
    let v: Value = serde_json::from_str(guide).unwrap_or_default();
    let mut all: Vec<(i64, Vec<(i64, i64)>)> = v["data"]["single_items"].as_array().into_iter().flatten().filter_map(|s| {
        let mut items: Vec<_> = s["items"].as_array()?.iter().filter_map(|i| Some((i["ids"][0].as_i64()?, i["play"].as_i64()?))).collect();
        items.sort_by_key(|i| -i.1);
        Some((s["depth"].as_i64()?, items))
    }).collect();
    all.sort_by_key(|s| s.0);
    all.into_iter().map(|s| s.1).collect()
}

/// The first two of those with their wins.
pub fn firsts(guide: &str) -> Firsts {
    let v: Value = serde_json::from_str(guide).unwrap_or_default();
    let slot = |depth| v["data"]["single_items"].as_array().into_iter().flatten().find(|s| s["depth"] == depth).and_then(|s| s["items"].as_array());
    [1, 2].map(|d| slot(d).into_iter().flatten().filter_map(|i| Some((i["ids"][0].as_i64()?, i["play"].as_i64()?, i["win"].as_i64()?))).collect()).into()
}

/// Games and wins for each way to play, by what only that one buys, at whichever of the first two items tells them apart best.
fn played(ways: &[Known], firsts: &Firsts) -> Vec<Option<(i64, i64)>> {
    let sum = |all: &[(i64, i64, i64)], fine: &dyn Fn(i64) -> bool| all.iter().filter(|x| fine(x.0)).fold((0, 0), |t, x| (t.0 + x.1, t.1 + x.2));
    let told: Vec<Vec<(i64, i64)>> = firsts.iter().map(|slot| (0..ways.len()).map(|n| sum(slot, &|i| ways[n].3.contains(&i) && !ways.iter().enumerate().any(|(m, w)| m != n && w.3.contains(&i)))).collect()).collect();
    let least = |n: usize| told.get(n).and_then(|t| t.iter().map(|x| x.0).min()).unwrap_or(0);
    let at = (least(1) > least(0)) as usize;
    if least(at) == 0 { return vec![None; ways.len()] }
    // Whoever gets to a second item wins more often, whichever it is. That much comes off again.
    let rate = |n: usize| { let (g, w) = sum(&firsts[n], &|_| true); w as f64 / g.max(1) as f64 };
    let more = if at == 1 { rate(1) - rate(0) } else { 0.0 };
    told[at].iter().map(|&(g, w)| Some((g, (w as f64 - more * g as f64).round() as i64))).collect()
}

/// What goes with which runes in a sample of real games, made by `tools/fits.js`: champion and lane → `items`, and
/// how many in a hundred have each of them with a keystone, or keystone and second tree. `0` is everyone.
/// The first `clear` of the items differ for certain. The rest only tell what doesn't belong in a build that changed.
type Fits = HashMap<String, HashMap<String, Vec<i64>>>;

/// How many times as often as in the whole matchup items are bought with some runes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Times { clear: Vec<(i64, f64)>, rest: Vec<(i64, f64)>, /** The Doran's item to start with. */ start: Option<i64> }

const DORANS: [i64; 3] = [1054, 1055, 1056];

impl Times {
    /// Puts the Doran's item that goes with these runes in the place of another.
    pub fn begin(&self, starter: &mut [i64]) { if let Some(start) = self.start { for i in starter { if DORANS.contains(i) { *i = start } } } }
    /// 1 where nothing says otherwise.
    pub fn of(&self, item: i64) -> f64 { self.clear.iter().find(|x| x.0 == item).map_or(1.0, |x| x.1) }
    fn find(&self, item: i64) -> Option<f64> { self.clear.iter().chain(&self.rest).find(|x| x.0 == item).map(|x| x.1) }
    /// Nothing says that it doesn't go with these runes.
    pub fn allows(&self, item: i64) -> bool { self.find(item).is_none_or(|t| t > 0.6) }
    /// People with these runes do buy it.
    pub fn suits(&self, item: i64) -> bool { self.find(item).is_some_and(|t| t > 0.6) }
}

/// For runes given as keystone and second tree. The matchup's own pages say how common each is there.
pub fn times(champion: i64, lane: &str, pages: &[Page], runes: (i64, i64)) -> Times {
    static FITS: OnceLock<Fits> = OnceLock::new();
    let all = FITS.get_or_init(|| serde_json::from_str(include_str!("../../assets/fits.json")).unwrap_or_default());
    draft::lane(lane).and_then(|l| all.get(&format!("{champion}-{l}"))).map_or_else(Times::default, |f| compare(f, pages, runes))
}

fn compare(f: &HashMap<String, Vec<i64>>, pages: &[Page], runes: (i64, i64)) -> Times {
    let row = |(key, sub): (i64, i64)| f.get(&format!("{key}/{sub}")).or_else(|| f.get(&key.to_string()));
    let (Some(items), Some(mine), Some(everyone)) = (f.get("items"), row(runes), f.get("0")) else { return Times::default() };
    let mut there: Vec<_> = pages.iter().map(|p| ((p.primary.first().copied().unwrap_or(0), p.sub_style), p.games.max(1))).collect();
    if there.is_empty() { there.push((runes, 1)) }
    let games: i64 = there.iter().map(|p| p.1).sum();
    let mut clear: Vec<_> = items.iter().enumerate().filter_map(|(n, &item)| {
        let usual = there.iter().map(|&(r, g)| row(r).unwrap_or(everyone).get(n).copied().unwrap_or(1) * g).sum::<i64>() as f64 / games as f64;
        Some((item, *mine.get(n)? as f64 / usual.max(1.0)))
    }).collect();
    let rest = clear.split_off(f.get("clear").and_then(|c| c.first()).map_or(clear.len(), |&n| (n as usize).min(clear.len())));
    Times { clear, rest, start: f.get(&format!("start {}", runes.0)).and_then(|s| s.first().copied()) }
}

const BOOTS: [i64; 8] = [3006, 3008, 3009, 3010, 3020, 3047, 3111, 3158];

pub fn shoes(buys: &[Buy]) -> Vec<(i64, i64)> { buys.iter().filter(|b| BOOTS.contains(&b.item)).map(|b| (b.item, b.games)).collect() }

/// What's bought at each point by those who play these runes, the most bought first.
pub fn weigh(slots: &[Vec<(i64, i64)>], times: &Times) -> Slots {
    slots.iter().map(|slot| {
        let mut s: Vec<_> = slot.iter().map(|&(i, n)| (i, (n as f64 * times.of(i)).round() as i64)).collect();
        s.sort_by_key(|x| -x.1);
        s
    }).collect()
}

/// The most bought of the first three items, among those that are `fine`.
fn core(slots: &Slots, fine: impl Fn(&i64) -> bool) -> Option<Vec<i64>> {
    let mut core = vec![];
    for slot in slots.get(..3)? { core.push(slot.iter().find(|(i, n)| *n >= ENOUGH && fine(i) && !core.contains(i))?.0) }
    Some(core)
}

fn late(slots: &Slots, core: &[i64]) -> Vec<Vec<i64>> {
    slots.iter().skip(3).take(3).map(|s| s.iter().map(|x| x.0).filter(|i| !BOOTS.contains(i) && !core.contains(i)).take(3).collect()).collect()
}

/// Changes the items that other runes change. The rest of the build stays as it is.
pub fn suit(b: &mut Build, slots: &Slots, shoes: &[(i64, i64)], times: &Times) {
    let mut new = weigh(slots, times);
    let shoeless = |i: &i64| !BOOTS.contains(i);
    if let (Some(was), Some(now)) = (core(slots, shoeless), core(&new, shoeless)) && b.core.len() == 3 {
        let mut mixed = b.core.clone();
        for n in 0..3 { if was[n] != now[n] { mixed[n] = now[n] } }
        let twice = (1..3).any(|n| mixed[..n].contains(&mixed[n]));
        b.core = if twice { now.clone() } else { mixed };
        if was != now { times.begin(&mut b.starter) }
        // Another build doesn't end with what belongs to the first one.
        let suits = |i: &i64| was == now || times.suits(*i);
        for s in &mut new { s.retain(|x| suits(&x.0)) }
        for l in &mut b.late { l.retain(suits) }
        let (was, now) = (late(slots, &b.core), late(&new, &b.core));
        for (n, l) in now.into_iter().enumerate() { if was[n] != l && !l.is_empty() { b.late[n] = l } }
        for l in &mut b.late { l.retain(|i| !b.core.contains(i)) }
    }
    let best = |s: &Slots| s[0].first().map(|x| x.0);
    let shoes = [shoes.to_vec()];
    if let (was, Some(now)) = (best(&weigh(&shoes, &Times::default())), best(&weigh(&shoes, times))) && was != Some(now) {
        b.boots.retain(|x| *x != now);
        b.boots.insert(0, now);
    }
}

/// Every style of this champion in this lane, or nothing: one alone is no choice.
pub fn of(champion: i64, lane: &str, slots: &Slots, firsts: &Firsts, buys: &[Buy], pages: &[Page]) -> Vec<Style> {
    let known = known(champion, lane);
    let all: Vec<Style> = known.iter().zip(played(&known, firsts)).filter_map(|(&(name, keys, shoes, items), played)| {
        let core = core(slots, |i| items.contains(i))?;
        let mut late: [Vec<i64>; 3] = Default::default();
        for (out, slot) in late.iter_mut().zip(&slots[3..]) {
            *out = slot.iter().map(|s| s.0).filter(|i| items.contains(i) && !core.contains(i)).take(3).collect();
        }
        let page = keys.iter().find_map(|&k| pages.iter().find(|p| p.primary.first() == Some(&k))).cloned();
        let boots = buys.iter().filter(|b| shoes.contains(&b.item)).max_by_key(|b| b.games).map(|b| vec![b.item]).unwrap_or_default();
        Some(Style { name, page, core, boots, late, played, items })
    }).collect();
    if all.len() == known.len() { all } else { vec![] }
}

/// The style the popular build is closest to: the runes say more than the items.
pub fn popular(styles: &[Style], keystone: i64, core: &[i64]) -> Option<usize> {
    let score = |s: &Style| {
        let runes = s.page.as_ref().is_some_and(|p| p.primary.first() == Some(&keystone));
        s.core.iter().filter(|i| core.contains(i)).count() + if runes { 2 } else { 0 }
    };
    (0..styles.len()).rev().max_by_key(|&i| score(&styles[i]))
}

/// The style played with this keystone and second tree, if that's only one.
pub fn with(styles: &[Style], key: i64, sub: i64) -> Option<Style> {
    let mut all = styles.iter().filter(|s| s.page.as_ref().is_some_and(|p| p.primary.first() == Some(&key) && p.sub_style == sub));
    all.next().filter(|_| all.next().is_none()).cloned()
}

/// The first two items that only this style buys.
pub fn tells(styles: &[Style], one: &Style) -> Vec<i64> {
    one.core.iter().copied().filter(|i| !styles.iter().any(|s| s.name != one.name && s.core.contains(i))).take(2).collect()
}

/// What runes are for, in a word or two. A second page with the same keystone says what its other tree adds. `all` are
/// keystones and second trees, the most used first.
pub fn meaning(all: &[(i64, i64)], n: usize) -> &'static str {
    let (key, sub) = all[n];
    if all[..n].iter().any(|x| x.0 == key) { return match sub { 8000 => "Finish kills", 8100 => "More damage", 8200 => "Late game", 8300 => "Easier lane", 8400 => "Tougher", _ => "" } }
    match key {
        8112 => "Burst", 8128 => "Scaling", 9923 => "Fast trades",
        8351 => "Slows", 8360 => "More spells", 8369 => "Gold",
        8005 => "Duels", 8008 => "Attack speed", 8021 => "Healing", 8010 => "Long fights",
        8437 => "Short trades", 8439 => "Engage", 8465 => "Protect",
        8214 => "Easy poke", 8229 => "Poke", 8230 => "Speed", 8992 => "Burn",
        _ => "",
    }
}

/// What the player last chose for a champion and lane, so the next game starts with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen { Style(String), /** Keystone and second tree. */ Page(i64, i64), /** The build they made themselves. */ Yours }

pub const FILE: &str = "chosen.json";

/// One of the player's own files, read again only when it has changed; one that can't be read just now is tried again next time.
fn read_home(home: &Path, name: &str, last: &Mutex<Option<(PathBuf, Option<SystemTime>, u64, Map<String, Value>)>>) -> Map<String, Value> {
    let path = home.join(name);
    let meta = std::fs::metadata(&path).ok();
    let (at, len) = meta.as_ref().map_or((None, 0), |m| (m.modified().ok(), m.len()));
    let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((f, t, n, all)) = &*last && *f == path && *t == at && *n == len { return all.clone() }
    let read = std::fs::read_to_string(&path);
    let ok = read.is_ok();
    let all: Map<String, Value> = read.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // One that can't be read just now is tried again next time; a file created between the stat and the read is not cached under the wrong stamp.
    if ok == meta.is_some() { *last = Some((path, at, len, all.clone())); }
    all
}

static CHOSEN_READ: Mutex<Option<(PathBuf, Option<SystemTime>, u64, Map<String, Value>)>> = Mutex::new(None);
static OWN_READ: Mutex<Option<(PathBuf, Option<SystemTime>, u64, Map<String, Value>)>> = Mutex::new(None);

/// Forget the last read of chosen.json: the file was removed.
pub(crate) fn forget_read() { *CHOSEN_READ.lock().unwrap_or_else(|p| p.into_inner()) = None; }

fn all_chosen(home: &Path) -> Map<String, Value> { read_home(home, FILE, &CHOSEN_READ) }

pub fn chosen(home: &Path, champion: i64, lane: &str) -> Option<Chosen> {
    match all_chosen(home).get(&format!("{champion}-{lane}"))? {
        Value::String(s) => Some(Chosen::Style(s.clone())),
        Value::Bool(_) => Some(Chosen::Yours),
        v => Some(Chosen::Page(v[0].as_i64()?, v[1].as_i64()?)),
    }
}

/// `None` goes back to the popular build.
pub fn choose(home: &Path, champion: i64, lane: &str, what: Option<Chosen>) {
    let mut all = all_chosen(home);
    let key = format!("{champion}-{lane}");
    match what {
        Some(Chosen::Style(s)) => { all.insert(key, json!(s)); }
        Some(Chosen::Page(a, b)) => { all.insert(key, json!([a, b])); }
        Some(Chosen::Yours) => { all.insert(key, json!(true)); }
        None => if all.remove(&key).is_none() { return },
    }
    // The file changed under the last read.
    if crate::cache::write(&home.join(FILE), &Value::Object(all).to_string()).is_ok() { *CHOSEN_READ.lock().unwrap_or_else(|p| p.into_inner()) = None; }
}

/// A build the player made: their runes, and the items of the way to play it came from. One for each champion and lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own { /** Empty until they give it one. */ pub name: String, pub page: Page, pub style: Option<String> }

const OWN: &str = "yours.json";

fn all_own(home: &Path) -> Map<String, Value> { read_home(home, OWN, &OWN_READ) }

pub fn own(home: &Path, champion: i64, lane: &str) -> Option<Own> {
    let v = all_own(home).remove(&format!("{champion}-{lane}"))?;
    let page = own_page(v["trees"][0].as_i64()?, v["trees"][1].as_i64()?, &crate::lcu::ids(&v["runes"]))?;
    Some(Own { name: v["name"].as_str().unwrap_or("").into(), page, style: v["style"].as_str().map(Into::into) })
}

/// `None` deletes it.
pub fn keep(home: &Path, champion: i64, lane: &str, own: Option<&Own>) {
    let (mut all, key) = (all_own(home), format!("{champion}-{lane}"));
    match own {
        Some(o) => { all.insert(key, json!({"name": o.name, "trees": [o.page.primary_style, o.page.sub_style], "runes": runes(&o.page), "style": o.style})); }
        None => if all.remove(&key).is_none() { return },
    }
    // The file changed under the last read.
    if crate::cache::write(&home.join(OWN), &Value::Object(all).to_string()).is_ok() { *OWN_READ.lock().unwrap_or_else(|p| p.into_inner()) = None; }
}

/// The nine as League lists them: four, two and the shards.
pub fn runes(p: &Page) -> Vec<i64> { [&p.primary[..], &p.secondary, &p.shards].concat() }

/// Only a whole page is one.
pub fn own_page(tree: i64, second: i64, runes: &[i64]) -> Option<Page> {
    (runes.len() == 9 && !runes.contains(&0)).then(|| Page { primary_style: tree, sub_style: second, primary: runes[..4].into(), secondary: runes[4..6].into(), shards: runes[6..].into(), games: 0, wins: 0 })
}

/// Real numbers for Kayn into Lee Sin (OP.GG, patch 16.24), cut to what matters.
#[cfg(test)]
pub const KAYN: &str = r#"{"data":{"counters":[{"champion_id":64,"play":4000,"win":1980}],"single_items":[
{"depth":1,"items":[{"ids":[6699],"play":2771,"pick_rate":0.41},{"ids":[6697],"play":2199,"pick_rate":0.33},{"ids":[6692],"play":1310,"pick_rate":0.19},{"ids":[3071],"play":130,"pick_rate":0.02}]},
{"depth":2,"items":[{"ids":[3071],"play":1840,"pick_rate":0.3},{"ids":[6699],"play":1328,"pick_rate":0.21},{"ids":[6696],"play":696,"pick_rate":0.11},{"ids":[6333],"play":440,"pick_rate":0.07}]},
{"depth":3,"items":[{"ids":[6333],"play":1161,"pick_rate":0.24},{"ids":[3036],"play":764,"pick_rate":0.16},{"ids":[3814],"play":450,"pick_rate":0.09}]},
{"depth":4,"items":[{"ids":[3814],"play":392,"pick_rate":0.15},{"ids":[3065],"play":232,"pick_rate":0.09},{"ids":[6694],"play":220,"pick_rate":0.08}]}],
"boots":[{"ids":[3158],"play":1110,"pick_rate":0.37},{"ids":[3047],"play":1061,"pick_rate":0.35}],
"runes":[{"primary_page_id":8100,"secondary_page_id":8300,"primary_rune_ids":[8128,8143,8140,8105],"secondary_rune_ids":[8304,8347],"stat_mod_ids":[5008,5008,5001],"play":949,"win":470},
{"primary_page_id":8000,"secondary_page_id":8200,"primary_rune_ids":[8010,9111,9105,8299],"secondary_rune_ids":[8234,8236],"stat_mod_ids":[5008,5008,5001],"play":706,"win":350}]}}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::counter;

    #[test]
    fn the_chosen_file_is_read_again_only_when_it_changes() {
        let d = crate::cache::tests::home("styles-cache");
        assert_eq!(chosen(&d, 266, "top"), None, "nothing chosen yet");
        choose(&d, 266, "top", Some(Chosen::Style("Burst".into())));
        assert_eq!(chosen(&d, 266, "top"), Some(Chosen::Style("Burst".into())));
        assert_eq!(chosen(&d, 266, "top"), Some(Chosen::Style("Burst".into())), "an unchanged file gives the same answer");
        std::thread::sleep(std::time::Duration::from_millis(20));
        choose(&d, 266, "top", Some(Chosen::Page(8112, 8000)));
        assert_eq!(chosen(&d, 266, "top"), Some(Chosen::Page(8112, 8000)), "a changed file is read again");
        let _ = std::fs::remove_dir_all(d);
    }

    fn kayn(lane: &str) -> Vec<Style> { of(141, lane, &slots(KAYN), &firsts(KAYN), &counter::buys(KAYN).unwrap(), &counter::pages(KAYN)) }

    #[test]
    fn kayn_is_blue_or_red_with_runes_items_and_boots_that_belong_together() {
        let s = kayn("jungle");
        let row = |s: &Style| (s.name, s.page.as_ref().unwrap().primary[0], s.core.clone(), s.boots.clone(), s.late[0].clone());
        assert_eq!(row(&s[0]), ("Blue", 8128, vec![6699, 6696, 3814], vec![3158], vec![6694]));
        assert_eq!(row(&s[1]), ("Red", 8010, vec![6692, 3071, 6333], vec![3047], vec![3065]));
    }

    #[test]
    fn a_rune_page_says_what_its_for_and_no_two_the_same() {
        let all = [(8112, 8200), (8992, 8100), (8112, 8300)];
        assert_eq!([0, 1, 2].map(|n| meaning(&all, n)), ["Burst", "Burn", "Easier lane"]);
        assert_eq!(meaning(&[(1, 8200)], 0), "", "a keystone of a later patch");
    }

    #[test]
    fn no_styles_in_another_lane_or_without_the_items() {
        assert!(kayn("top").is_empty());
        assert!(of(141, "jungle", &vec![], &vec![], &[], &[]).is_empty());
        assert!(of(103, "mid", &slots(KAYN), &vec![], &[], &[]).is_empty());
    }

    #[test]
    fn only_champions_with_styles_are_styled() {
        assert!(styled(141, "jungle") && styled(24, "top"));
        assert!(!styled(103, "mid") && !styled(141, "top"));
    }

    #[test]
    fn the_popular_build_belongs_to_the_style_with_its_runes() {
        let s = kayn("jungle");
        assert_eq!(popular(&s, 8128, &[6699, 3071, 6696]), Some(0));
        assert_eq!(popular(&s, 8010, &[6699, 3071, 6333]), Some(1));
    }

    /// Real numbers for Jax into Renekton (OP.GG, patch 16.24): the same runes, and other items from the second one on.
    #[test]
    fn builds_with_the_same_runes_have_their_own_name_items_and_games() {
        let slots: Slots = vec![vec![(3078, 3614), (2510, 664), (3153, 158)], vec![(6610, 1116), (3153, 647), (3146, 368), (4633, 319), (3078, 106)], vec![(3157, 870), (6333, 519), (3053, 301), (4633, 130)], vec![]];
        let firsts: Firsts = vec![vec![(3078, 3614, 1880), (2510, 664, 360), (3153, 158, 80)], vec![(6610, 1116, 610), (3153, 647, 340), (3146, 368, 200), (4633, 319, 175), (3078, 106, 50)]];
        let pages = [Page { primary: vec![8008, 9111, 9104, 8299], games: 1500, wins: 760, ..Default::default() }];
        let s = of(24, "top", &slots, &firsts, &[], &pages);
        assert_eq!(s.iter().map(|s| (s.name, s.core.clone(), tells(&[], s).len())).collect::<Vec<_>>(), [("Bruiser", vec![3078, 6610, 6333], 2), ("AP", vec![2510, 3146, 3157], 2)]);
        assert_eq!((tells(&s, &s[0]), s[0].page == s[1].page), (vec![3078, 6610], true));
        // Second items win 53.8% and first ones 52.3%, so 1.5% comes off what's told by the second.
        assert_eq!((s[0].played, s[1].played), (Some((1222, 642)), Some((687, 365))));
        assert!(of(24, "top", &slots, &vec![], &[], &pages).iter().all(|s| s.played.is_none()), "a guide saved before the wins were");
        assert!(of(24, "jungle", &slots, &firsts, &[], &pages).is_empty());
    }

    #[test]
    fn every_way_to_play_can_be_told_from_the_others() {
        let all: Found = serde_json::from_str(include_str!("../../assets/styles.json")).unwrap();
        assert!(all.len() > 20);
        for (k, ways) in &all {
            assert!(ways.len() > 1, "{k}");
            for (n, w) in ways.iter().enumerate() {
                assert!(!w.0.is_empty() && !w.1.is_empty() && w.3.len() >= 3, "{k} {}", w.0);
                assert!(w.3.iter().any(|i| !ways.iter().enumerate().any(|(m, o)| m != n && o.3.contains(i))), "{k} {}", w.0);
            }
            let (c, l) = k.split_once('-').unwrap();
            assert!(!KNOWN.iter().any(|x| x.0.to_string() == c && draft::lane(x.1).unwrap().to_string() == l), "{k} is in both lists");
        }
    }

    /// One keystone whose players buy 3 twice as often and 1 hardly at all.
    fn other() -> Times { Times { clear: vec![(1, 0.2), (6, 0.2), (3020, 0.2), (2, 2.0), (7, 2.0), (3006, 2.0)], rest: vec![(8, 0.1)], start: Some(1055) } }

    #[test]
    fn other_runes_change_the_items_that_go_with_them_and_leave_the_rest() {
        let slots: Slots = vec![vec![(1, 1000), (2, 700)], vec![(3, 900), (2, 200), (1, 100)], vec![(4, 500), (5, 400)], vec![(6, 90), (7, 50)]];
        let build = || Build { starter: vec![1056, 2003], core: vec![1, 3, 4], boots: vec![3020, 3006], late: [vec![6, 2], vec![8], vec![]], ..Default::default() };
        let mut b = build();
        suit(&mut b, &slots, &[(3020, 800), (3006, 300)], &other());
        assert_eq!(b.starter, [1055, 2003]);
        assert_eq!((&b.core, &b.boots, &b.late), (&vec![2, 3, 4], &vec![3006, 3020], &[vec![7], vec![], vec![]]), "6 and 8 belong to the first build");
        assert!(other().allows(9) && !other().suits(9) && !other().allows(8));
        let mut b = build();
        suit(&mut b, &slots, &[(3020, 800), (3006, 300)], &Times::default());
        assert_eq!(b, build(), "the same items where the runes don't change them");
        let mut b = build();
        suit(&mut b, &vec![], &[], &other());
        assert_eq!(b, build(), "nothing known about this matchup");
        assert_eq!(times(0, "mid", &[], (8112, 8200)).of(3118), 1.0);
    }

    #[test]
    fn an_item_counts_against_how_common_the_runes_are_in_this_matchup() {
        let f = [("items", vec![1, 2]), ("0", vec![50, 50]), ("8112", vec![90, 10]), ("8010", vec![10, 90])].map(|(k, v)| (k.to_string(), v)).into();
        let page = |key, games| Page { primary: vec![key], sub_style: 8000, games, ..Default::default() };
        let pages = [page(8112, 900), page(8010, 100)];
        let near = |t: Times| t.clear.into_iter().map(|(i, t)| (i, (t * 100.0).round())).collect::<Vec<_>>();
        assert_eq!(near(compare(&f, &pages, (8010, 8000))), [(1, 12.0), (2, 500.0)]);
        assert_eq!(near(compare(&f, &pages, (8112, 8000))), [(1, 110.0), (2, 56.0)]);
        assert_eq!(compare(&f, &pages, (9923, 8000)), Times::default(), "too few games with these to say");
    }

    #[test]
    fn a_choice_is_kept_per_champion_and_lane_until_taken_back() {
        let d = std::env::temp_dir().join(format!("locket-styles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        choose(&d, 141, "jungle", Some(Chosen::Style("Red".into())));
        choose(&d, 103, "mid", Some(Chosen::Page(8112, 8200)));
        assert_eq!(chosen(&d, 141, "jungle"), Some(Chosen::Style("Red".into())));
        assert_eq!((chosen(&d, 103, "mid"), chosen(&d, 103, "top")), (Some(Chosen::Page(8112, 8200)), None));
        choose(&d, 141, "jungle", None);
        assert_eq!(chosen(&d, 141, "jungle"), None);
        let mine = Own { name: "Zed killer".into(), page: own_page(8100, 8200, &[8112, 8126, 8140, 8106, 8226, 8237, 5008, 5008, 5001]).unwrap(), style: None };
        choose(&d, 103, "mid", Some(Chosen::Yours));
        keep(&d, 103, "mid", Some(&mine));
        assert_eq!((chosen(&d, 103, "mid"), own(&d, 103, "mid"), own(&d, 103, "top")), (Some(Chosen::Yours), Some(mine), None));
        keep(&d, 103, "mid", None);
        assert_eq!(own(&d, 103, "mid"), None);
        assert_eq!(own_page(8100, 8200, &[8112, 8126, 0, 8106, 8226, 8237, 5008, 5008, 5001]), None, "a rune still to be filled in");
        let _ = std::fs::remove_dir_all(&d);
    }
}
