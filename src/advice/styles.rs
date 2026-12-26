//! Champions with two real ways to play (F14). Top players' games told us which champions have them, which
//! keystones and which items go with each (December 2026). What is bought when, and the whole rune page, come
//! from the matchup guide, so they stay up to date. For everyone else a keystone moves the items that are bought
//! more, or less, with it than with the others. No network here.

use crate::counter::{Buy, Page};
use crate::draft;
use crate::opgg::Build;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// (item, games) for the first, second, … finished item, the most bought first.
pub type Slots = Vec<Vec<(i64, i64)>>;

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
}

/// Name, keystones best first, boots best first (empty: no difference), and the items that belong to it.
type Known = (&'static str, &'static [i64], &'static [i64], &'static [i64]);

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

/// What goes with which runes in a sample of real games, made by `tools/fits.js`: champion and lane → `items`, and
/// how many in a hundred have each of them with a keystone, or keystone and second tree. `0` is everyone.
/// The first `clear` of the items differ for certain. The rest only tell what doesn't belong in a build that changed.
type Fits = HashMap<String, HashMap<String, Vec<i64>>>;

/// How many times as often as in the whole matchup items are bought with some runes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Times { clear: Vec<(i64, f64)>, rest: Vec<(i64, f64)>, /** The Doran's item to start with. */ start: Option<i64> }

const DORANS: [i64; 3] = [1054, 1055, 1056];

impl Times {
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
        if let (true, Some(start)) = (was != now, times.start) { for i in &mut b.starter { if DORANS.contains(i) { *i = start } } }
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

/// Both styles of this champion in this lane, or nothing: one alone is no choice.
pub fn of(champion: i64, lane: &str, slots: &Slots, buys: &[Buy], pages: &[Page]) -> Vec<Style> {
    let Some((_, _, known)) = KNOWN.iter().find(|k| k.0 == champion && draft::lane(k.1) == draft::lane(lane)) else { return vec![] };
    let all: Vec<Style> = known.iter().filter_map(|&(name, keys, shoes, items)| {
        let core = core(slots, |i| items.contains(i))?;
        let mut late: [Vec<i64>; 3] = Default::default();
        for (out, slot) in late.iter_mut().zip(&slots[3..]) {
            *out = slot.iter().map(|s| s.0).filter(|i| items.contains(i) && !core.contains(i)).take(3).collect();
        }
        let page = keys.iter().find_map(|&k| pages.iter().find(|p| p.primary.first() == Some(&k))).cloned();
        let boots = buys.iter().filter(|b| shoes.contains(&b.item)).max_by_key(|b| b.games).map(|b| vec![b.item]).unwrap_or_default();
        Some(Style { name, page, core, boots, late })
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

/// Games and wins with a style's runes. Nothing where both have the same page: that says nothing about either.
pub fn won(styles: &[Style], name: &str) -> Option<(i64, i64)> {
    let page = styles.iter().find(|s| s.name == name)?.page.as_ref()?;
    let shared = styles.iter().any(|s| s.name != name && s.page.as_ref() == Some(page));
    (!shared).then_some((page.games, page.wins))
}

/// What the player last chose for a champion and lane, so the next game starts with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Chosen { Style(String), /** Keystone and second tree. */ Page(i64, i64) }

pub const FILE: &str = "chosen.json";

fn all_chosen(home: &Path) -> Map<String, Value> {
    std::fs::read_to_string(home.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn chosen(home: &Path, champion: i64, lane: &str) -> Option<Chosen> {
    match all_chosen(home).get(&format!("{champion}-{lane}"))? {
        Value::String(s) => Some(Chosen::Style(s.clone())),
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
        None => if all.remove(&key).is_none() { return },
    }
    let _ = crate::cache::write(&home.join(FILE), &Value::Object(all).to_string());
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

    fn kayn(lane: &str) -> Vec<Style> { of(141, lane, &slots(KAYN), &counter::buys(KAYN).unwrap(), &counter::pages(KAYN)) }

    #[test]
    fn kayn_is_blue_or_red_with_runes_items_and_boots_that_belong_together() {
        let s = kayn("jungle");
        let row = |s: &Style| (s.name, s.page.as_ref().unwrap().primary[0], s.core.clone(), s.boots.clone(), s.late[0].clone());
        assert_eq!(row(&s[0]), ("Blue", 8128, vec![6699, 6696, 3814], vec![3158], vec![6694]));
        assert_eq!(row(&s[1]), ("Red", 8010, vec![6692, 3071, 6333], vec![3047], vec![3065]));
    }

    #[test]
    fn no_styles_in_another_lane_or_without_the_items() {
        assert!(kayn("top").is_empty());
        assert!(of(141, "jungle", &vec![], &[], &[]).is_empty());
        assert!(of(103, "mid", &slots(KAYN), &[], &[]).is_empty());
    }

    #[test]
    fn the_popular_build_belongs_to_the_style_with_its_runes() {
        let s = kayn("jungle");
        assert_eq!(popular(&s, 8128, &[6699, 3071, 6696]), Some(0));
        assert_eq!(popular(&s, 8010, &[6699, 3071, 6333]), Some(1));
    }

    #[test]
    fn a_style_shows_its_own_games_or_none() {
        let mut s = kayn("jungle");
        assert_eq!((won(&s, "Blue"), won(&s, "Red")), (Some((949, 470)), Some((706, 350))));
        s[1].page = s[0].page.clone();
        assert_eq!((won(&s, "Blue"), won(&s, "Red")), (None, None), "the same runes for both");
        s[1].page = None;
        assert_eq!((won(&s, "Blue"), won(&s, "Red")), (Some((949, 470)), None));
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
        let d = std::env::temp_dir().join(format!("hexlite-styles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        choose(&d, 141, "jungle", Some(Chosen::Style("Red".into())));
        choose(&d, 103, "mid", Some(Chosen::Page(8112, 8200)));
        assert_eq!(chosen(&d, 141, "jungle"), Some(Chosen::Style("Red".into())));
        assert_eq!((chosen(&d, 103, "mid"), chosen(&d, 103, "top")), (Some(Chosen::Page(8112, 8200)), None));
        choose(&d, 141, "jungle", None);
        assert_eq!(chosen(&d, 141, "jungle"), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
