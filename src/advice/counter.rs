//! Items that suit this enemy and why, the enemy team's damage, and the choice of rune pages (F7, F12, F14). No network here.

use serde_json::{Value, json};

/// How often an item is bought in one matchup: `share` is 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buy { pub item: i64, pub games: i64, pub share: f64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Damage { Physical, Magic, Mixed }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason { /** Armour into physical damage. */ Armour, /** Magic resist into magic damage. */ MagicResist, /** Cuts healing. */ AntiHeal }

/// An item bought clearly more into this enemy than into others.
#[derive(Clone, Debug, PartialEq)]
pub struct Good { pub item: i64, pub games: i64, pub reason: Option<Reason> }

/// The enemy team at a glance: "4 physical, 1 magic", and who heals a lot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Team { pub physical: usize, pub magic: usize, pub mixed: usize, pub healers: Vec<i64> }

/// A whole rune page as played in one matchup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page { pub primary_style: i64, pub sub_style: i64, pub primary: Vec<i64>, pub secondary: Vec<i64>, pub shards: Vec<i64>, pub games: i64, pub wins: i64 }

/// Fewer games than this is too few to show.
const ENOUGH: i64 = 100;
/// How much more often an item is bought here than into the others.
const RATIO: f64 = 1.25;
/// And how many percentage points more.
const POINTS: f64 = 0.03;
const MAX: usize = 3;
const EPS: f64 = 1e-9;

/// Starters, boots and finished items as OP.GG's guide gives them. `None` when there are no item slots.
pub fn buys(guide: &str) -> Option<Vec<Buy>> {
    let v: Value = serde_json::from_str(guide).ok()?;
    let d = &v["data"];
    let singles = d["single_items"].as_array()?;
    let total = singles.iter()
        .filter(|s| s["depth"].as_i64() == Some(1))
        .flat_map(|s| s["items"].as_array().into_iter().flatten())
        .filter_map(|i| Some((i["play"].as_i64()?, i["pick_rate"].as_f64()?)))
        .filter(|&(_, rate)| rate > 0.0)
        .max_by_key(|&(play, _)| play)
        .map_or(0.0, |(play, rate)| play as f64 / rate);
    let mut out: Vec<Buy> = Vec::new();
    let mut push = |item: i64, games: i64, share: f64| {
        if let Some(b) = out.iter_mut().find(|b| b.item == item) { b.games += games; b.share += share }
        else { out.push(Buy { item, games, share }) }
    };
    for b in d["boots"].as_array().into_iter().flatten() {
        if let Some(id) = b["ids"][0].as_i64() {
            push(id, b["play"].as_i64().unwrap_or(0), b["pick_rate"].as_f64().unwrap_or(0.0));
        }
    }
    let mut finished: Vec<(i64, i64)> = Vec::new();
    for s in singles {
        for it in s["items"].as_array().into_iter().flatten() {
            let Some(id) = it["ids"][0].as_i64() else { continue };
            let play = it["play"].as_i64().unwrap_or(0);
            if let Some(e) = finished.iter_mut().find(|e| e.0 == id) { e.1 += play }
            else { finished.push((id, play)) }
        }
    }
    for (item, games) in finished {
        push(item, games, if total > 0.0 { games as f64 / total } else { 0.0 });
    }
    Some(out)
}

pub fn save_buys(b: &[Buy]) -> String {
    json!(b.iter().map(|x| (x.item, x.games, x.share)).collect::<Vec<_>>()).to_string()
}

pub fn load_buys(text: &str) -> Option<Vec<Buy>> {
    let rows: Vec<(i64, i64, f64)> = serde_json::from_str(text).ok()?;
    Some(rows.into_iter().map(|(item, games, share)| Buy { item, games, share }).collect())
}

/// Riot's match data now and then has a stat shard where a rune belongs (RiotGames/developer-relations#947), and so can what's counted from it.
pub fn is_shard(id: i64) -> bool { (5000..6000).contains(&id) }

/// Whether these can be a rune page: two trees, and six runes that are runes, each once.
pub fn sound(tree: i64, second: i64, primary: &[i64], secondary: &[i64]) -> bool {
    let all = [primary, secondary].concat();
    tree != second && all.iter().enumerate().all(|(n, r)| *r > 0 && !is_shard(*r) && !all[..n].contains(r))
}

/// OP.GG's two or three most-used whole rune pages, one per keystone and second tree.
pub fn pages(guide: &str) -> Vec<Page> {
    let Ok(v) = serde_json::from_str::<Value>(guide) else { return Vec::new() };
    let Some(runes) = v["data"]["runes"].as_array() else { return Vec::new() };
    let ids = |r: &Value, key: &str| r[key].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect::<Vec<_>>());
    let mut all: Vec<Page> = runes.iter().filter_map(|r| {
        let (primary, secondary, shards) = (ids(r, "primary_rune_ids")?, ids(r, "secondary_rune_ids")?, ids(r, "stat_mod_ids")?);
        if primary.len() != 4 || secondary.len() != 2 || shards.len() != 3 { return None }
        Some(Page {
            primary_style: r["primary_page_id"].as_i64()?,
            sub_style: r["secondary_page_id"].as_i64()?,
            primary, secondary, shards,
            games: r["play"].as_i64()?,
            wins: r["win"].as_i64()?,
        })
    }).filter(|p| sound(p.primary_style, p.sub_style, &p.primary, &p.secondary)).collect();
    all.sort_by(|a, b| b.games.cmp(&a.games));
    let mut out: Vec<Page> = Vec::new();
    for p in all {
        if !out.is_empty() && p.games < ENOUGH { continue }
        if out.iter().any(|o| o.primary[0] == p.primary[0] && o.sub_style == p.sub_style) { continue }
        out.push(p);
        if out.len() == MAX { break }
    }
    out
}

pub fn save_pages(p: &[Page]) -> String {
    let rows: Vec<_> = p.iter().map(|x| (x.primary_style, x.sub_style, &x.primary, &x.secondary, &x.shards, x.games, x.wins)).collect();
    json!(rows).to_string()
}

pub fn load_pages(text: &str) -> Option<Vec<Page>> {
    let rows: Vec<(i64, i64, Vec<i64>, Vec<i64>, Vec<i64>, i64, i64)> = serde_json::from_str(text).ok()?;
    Some(rows.into_iter().map(|(primary_style, sub_style, primary, secondary, shards, games, wins)| Page { primary_style, sub_style, primary, secondary, shards, games, wins }).collect())
}

/// Items worth adding for this enemy. `compared` is false when there are too few other matchups to claim they are special.
pub fn good_into(here: &[Buy], others: &[Vec<Buy>], skip: &[i64], reason: &dyn Fn(i64) -> Option<Reason>) -> (Vec<Good>, bool) {
    let compared = others.len() >= 3;
    let mut scored: Vec<(f64, Buy)> = here.iter()
        .filter(|b| b.games >= ENOUGH && !skip.contains(&b.item))
        .filter_map(|b| {
            let margin = if compared {
                let avg = others.iter().map(|o| o.iter().find(|x| x.item == b.item).map_or(0.0, |x| x.share)).sum::<f64>() / others.len() as f64;
                (b.share + EPS >= RATIO * avg && b.share - avg + EPS >= POINTS).then_some(b.share - avg)?
            } else {
                b.share
            };
            Some((margin, *b))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let out = scored.into_iter().take(MAX).map(|(_, b)| Good { item: b.item, games: b.games, reason: reason(b.item) }).collect();
    (out, compared)
}

const ANTI_HEAL: [i64; 8] = [3123, 3916, 3165, 3075, 3076, 3033, 6609, 3011];

/// Whether this item cuts healing.
pub fn is_anti_heal(item: i64) -> bool { ANTI_HEAL.contains(&item) }

/// Why this item suits the enemy, but only when a simple rule supports it.
pub fn reason(item: i64, tags: &[String], enemy: Option<Damage>, team: &Team) -> Option<Reason> {
    let has = |tag: &str| tags.iter().any(|t| t == tag);
    if ANTI_HEAL.contains(&item) && !team.healers.is_empty() { return Some(Reason::AntiHeal) }
    if has("Armor") && (enemy == Some(Damage::Physical) || team.physical >= 3) { return Some(Reason::Armour) }
    if has("SpellBlock") && (enemy == Some(Damage::Magic) || team.magic >= 3) { return Some(Reason::MagicResist) }
    None
}

/// Reviewed by hand: Riot's own attack and magic ratings are wrong for some champions.
/// A champion in no list makes no claim.
const MAGIC: [i64; 83] = [1, 3, 4, 7, 8, 9, 12, 13, 16, 17, 20, 25, 26, 27, 28, 30, 31, 32, 33, 34, 37, 38, 40, 43, 44, 45, 50, 53, 54, 57, 60, 61, 63, 68, 69, 74, 76, 79, 82, 84, 85, 89, 90, 99, 101, 103, 105, 111, 112, 113, 115, 117, 127, 131, 134, 136, 142, 143, 147, 154, 161, 163, 201, 223, 245, 267, 268, 350, 412, 427, 432, 497, 517, 518, 526, 711, 800, 876, 887, 888, 893, 902, 910];
const MIXED: [i64; 21] = [10, 19, 24, 29, 35, 36, 39, 42, 55, 77, 81, 96, 98, 102, 106, 110, 145, 516, 777, 897, 901];
const PHYSICAL: [i64; 68] = [2, 5, 6, 11, 14, 15, 18, 21, 22, 23, 41, 48, 51, 56, 58, 59, 62, 64, 67, 72, 75, 78, 80, 83, 86, 91, 92, 104, 107, 114, 119, 120, 121, 122, 126, 133, 141, 150, 157, 164, 166, 200, 202, 203, 221, 222, 233, 234, 235, 236, 238, 240, 246, 254, 266, 360, 420, 421, 429, 498, 523, 555, 799, 804, 875, 895, 904, 950];

/// What a champion mostly deals, or `None` when not reviewed.
pub fn damage(champion: i64) -> Option<Damage> {
    if MAGIC.contains(&champion) { Some(Damage::Magic) }
    else if MIXED.contains(&champion) { Some(Damage::Mixed) }
    else if PHYSICAL.contains(&champion) { Some(Damage::Physical) }
    else { None }
}

const HEALS: [i64; 16] = [2, 8, 9, 16, 19, 36, 37, 48, 50, 114, 154, 233, 266, 267, 420, 517];

/// Whether a champion heals a lot in fights. Reviewed by hand; shields don't count, so Yuumi isn't here.
pub fn heals(champion: i64) -> bool { HEALS.contains(&champion) }

/// What a support starts with, and the item it grows into before the upgrade is chosen.
pub const ATLAS: i64 = 3865;
const ENCHANTERS: [i64; 13] = [16, 26, 37, 40, 43, 44, 117, 147, 267, 350, 427, 888, 902];
const ENGAGE: [i64; 14] = [12, 53, 54, 57, 78, 79, 89, 98, 111, 201, 412, 432, 497, 526];

/// The World Atlas upgrade that fits how a support plays. By hand and no statistic: builds don't say which one is taken.
pub fn quest(support: i64, tank: bool) -> i64 {
    if ENCHANTERS.contains(&support) { 3870 } // Dream Maker: your heals and shields protect more.
    else if tank || ENGAGE.contains(&support) { 3869 } // Celestial Opposition: you go in first and take less.
    else if damage(support) == Some(Damage::Physical) { 3877 } // Bloodsong: your hits make them take more.
    else { 3871 } // Zaz'Zak's Realmspike: more damage with abilities.
}

/// Swiftplay sells no Doran's items; the Guardian's ones take their place.
pub fn swift(start: i64) -> i64 { match start { 1055 => 3184, 1056 => 3112, 1054 => 2051, i => i } }

/// Sum up the enemy team's damage and healers.
pub fn team(enemies: &[i64]) -> Team {
    let mut t = Team::default();
    for &c in enemies {
        match damage(c) {
            Some(Damage::Physical) => t.physical += 1,
            Some(Damage::Magic) => t.magic += 1,
            Some(Damage::Mixed) => t.mixed += 1,
            None => {}
        }
        if heals(c) { t.healers.push(c) }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guide() -> Value { serde_json::from_str(include_str!("../../tests/guides.json")).unwrap() }
    fn text(v: &Value, key: &str) -> String { v[key].to_string() }
    fn buy(item: i64, games: i64, share: f64) -> Buy { Buy { item, games, share } }
    fn tags(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn buys_sum_items_over_depths_and_scale_by_the_first_slot() {
        let g = r#"{"data": {
            "boots": [{"ids": [3006], "play": 900, "win": 450, "pick_rate": 0.9}, {"ids": [3111], "play": 100, "win": 50, "pick_rate": 0.1}],
            "single_items": [
                {"depth": 1, "items": [{"ids": [100], "play": 800, "win": 400, "pick_rate": 0.8}, {"ids": [101], "play": 200, "win": 100, "pick_rate": 0.2}]},
                {"depth": 2, "items": [{"ids": [100], "play": 100, "win": 50, "pick_rate": 0.1}, {"ids": [102], "play": 300, "win": 100, "pick_rate": 0.3}]}
            ]
        }}"#;
        let b = buys(g).unwrap();
        // The depth-1 total comes from the most played entry: 800 / 0.8 = 1000.
        assert_eq!(b[0], Buy { item: 3006, games: 900, share: 0.9 });
        assert_eq!(b[1], Buy { item: 3111, games: 100, share: 0.1 });
        assert_eq!(b[2], Buy { item: 100, games: 900, share: 0.9 });
        assert_eq!(b[3], Buy { item: 101, games: 200, share: 0.2 });
        assert_eq!(b[4], Buy { item: 102, games: 300, share: 0.3 });
        assert!(buys(r#"{"data": {}}"#).is_none());
        assert!(buys(r#"{"data": {"single_items": null}}"#).is_none());
        assert!(buys("not json").is_none());
    }

    #[test]
    fn bought_items_survive_saving() {
        let b = vec![buy(3006, 900, 0.9), buy(3157, 5045, 0.57372)];
        assert_eq!(load_buys(&save_buys(&b)), Some(b.clone()));
        assert_eq!(save_buys(&b), "[[3006,900,0.9],[3157,5045,0.57372]]");
        assert!(load_buys("oops").is_none());
    }

    fn rune(keystone: i64, primary_page: i64, sub: i64, play: i64, shape: (usize, usize, usize)) -> Value {
        let (p, s, m) = shape;
        let primary: Vec<i64> = (0..p).map(|i| if i == 0 { keystone } else { 9000 + i as i64 }).collect();
        let secondary: Vec<i64> = (0..s).map(|i| 8000 + i as i64).collect();
        let shards: Vec<i64> = (0..m).map(|i| 5000 + i as i64).collect();
        json!({"primary_page_id": primary_page, "primary_rune_ids": primary, "secondary_page_id": sub,
            "secondary_rune_ids": secondary, "stat_mod_ids": shards, "play": play, "win": play / 2, "pick_rate": 0.1})
    }

    #[test]
    fn pages_keep_the_three_most_played_rune_plans() {
        let full = (4, 2, 3);
        let g = json!({"data": {"runes": [
            rune(8112, 8100, 8200, 500, full),
            rune(8112, 8100, 8200, 900, full),   // same keystone and sub, more played: wins
            rune(8112, 8100, 8300, 400, full),
            rune(8992, 8200, 8100, 300, full),
            rune(8214, 8000, 8400, 200, full),   // fourth different plan: dropped
            rune(8437, 8400, 8000, 90, full),    // too few games
            rune(9999, 8100, 8200, 800, (3, 2, 3)), // incomplete page
            rune(9998, 8100, 8200, 800, (4, 1, 3)),
            rune(9997, 8100, 8200, 800, (4, 2, 2)),
        ]}}).to_string();
        let p = pages(&g);
        assert_eq!(p.len(), 3);
        assert_eq!(p.iter().map(|x| x.primary[0]).collect::<Vec<_>>(), [8112, 8112, 8992]);
        assert_eq!(p[0].games, 900);
        assert_eq!(p[1].sub_style, 8300);
        assert_eq!(p[2].primary_style, 8200);
        assert_eq!(p[0].primary.len(), 4);
        assert_eq!(p[0].secondary.len(), 2);
        assert_eq!(p[0].shards.len(), 3);
        // The most played page is kept even under 100 games.
        let low = json!({"data": {"runes": [rune(8112, 8100, 8200, 80, full), rune(8992, 8200, 8100, 70, full)]}}).to_string();
        let p = pages(&low);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].games, 80);
        assert!(pages(r#"{"data": {}}"#).is_empty());
        assert!(pages("nope").is_empty());
    }

    #[test]
    fn a_page_with_a_shard_for_a_rune_is_never_offered() {
        assert!(sound(8000, 8400, &[8010, 9111, 9105, 8299], &[8453, 8473]));
        for (second, primary, secondary) in [(8400, [8010, 5008, 9105, 8299], [8453, 8473]), (8400, [8010, 9111, 9105, 8299], [8453, 5001]), (8400, [8010, 9111, 9111, 8299], [8453, 8473]), (8400, [8010, 0, 9105, 8299], [8453, 8473]), (8000, [8010, 9111, 9105, 8299], [8453, 8473])] {
            assert!(!sound(8000, second, &primary, &secondary), "{second} {primary:?} {secondary:?}");
        }
        let mut broken = rune(8112, 8100, 8200, 900, (4, 2, 3));
        broken["primary_rune_ids"][2] = json!(5008);
        let p = pages(&json!({"data": {"runes": [broken, rune(8112, 8100, 8200, 500, (4, 2, 3))]}}).to_string());
        assert_eq!(p.iter().map(|p| p.games).collect::<Vec<_>>(), [500], "the next one takes its place");
    }

    #[test]
    fn rune_pages_survive_saving() {
        let p = vec![Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8140, 8106], secondary: vec![8210, 8226], shards: vec![5005, 5008, 5001], games: 2372, wins: 1186 }];
        assert_eq!(load_pages(&save_pages(&p)), Some(p.clone()));
        assert!(save_pages(&p).starts_with("[[8100,8200,[8112"));
        assert!(load_pages("nope").is_none());
    }

    #[test]
    fn good_items_are_clearly_more_common_here_than_into_others() {
        let here = vec![
            buy(1, 1000, 0.40), // avg 0.30: 1.33x and 10 points yes
            buy(2, 500, 0.20),  // avg 0.10: 2x and 10 points yes
            buy(3, 100, 0.30),  // avg 0.24: exactly 1.25x and 6 points yes
            buy(4, 99, 0.50),   // too few games
            buy(5, 900, 0.60),  // in the build already
            buy(6, 900, 0.25),  // avg 0.21: 1.19x no
            buy(7, 900, 0.30),  // avg 0.28: only 2 points no
            buy(8, 900, 0.00),  // the others also 0: no
        ];
        let one = vec![buy(1, 500, 0.30), buy(2, 500, 0.10), buy(3, 500, 0.24), buy(5, 500, 0.1), buy(6, 500, 0.21), buy(7, 500, 0.28)];
        let others = vec![one.clone(), one.clone(), one];
        let (good, compared) = good_into(&here, &others, &[5], &|i| (i == 1).then_some(Reason::Armour));
        assert!(compared);
        assert_eq!(good, vec![
            Good { item: 1, games: 1000, reason: Some(Reason::Armour) },
            Good { item: 2, games: 500, reason: None },
            Good { item: 3, games: 100, reason: None },
        ]);
        // Missing from an other matchup counts as a zero share.
        let sparse = vec![vec![buy(9, 500, 0.05)], vec![], vec![]];
        let (good, _) = good_into(&[buy(9, 100, 0.05)], &sparse, &[], &|_| None);
        assert_eq!(good, vec![Good { item: 9, games: 100, reason: None }]);
        // At most three.
        let many: Vec<Buy> = (1..=5).map(|i| buy(i, 500, 0.5)).collect();
        let (good, _) = good_into(&many, &vec![vec![], vec![], vec![]], &[], &|_| None);
        assert_eq!(good.len(), 3);
        assert_eq!(good.iter().map(|g| g.item).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn fewer_than_three_others_is_plain_popularity() {
        let here = vec![buy(1, 1000, 0.20), buy(2, 100, 0.50), buy(3, 99, 0.90), buy(4, 200, 0.30), buy(5, 300, 0.25)];
        let others = vec![vec![buy(1, 100, 0.01)], vec![buy(1, 100, 0.01)]];
        let (good, compared) = good_into(&here, &others, &[], &|_| None);
        assert!(!compared);
        assert_eq!(good.iter().map(|g| g.item).collect::<Vec<_>>(), [2, 4, 5]);
        let (good, compared) = good_into(&here, &[], &[], &|_| None);
        assert!(!compared);
        assert_eq!(good.len(), 3);
    }

    #[test]
    fn reasons_only_when_a_rule_fits() {
        let physical = Team { physical: 1, magic: 0, mixed: 0, healers: vec![] };
        let healing = Team { physical: 0, magic: 1, mixed: 0, healers: vec![16] };
        let physical3 = Team { physical: 3, magic: 1, mixed: 1, healers: vec![] };
        let all_magic = Team { physical: 1, magic: 3, mixed: 1, healers: vec![] };
        let armor = tags(&["Armor", "Boots"]);
        let mr = tags(&["SpellBlock"]);
        assert_eq!(reason(3157, &armor, Some(Damage::Physical), &physical), Some(Reason::Armour));
        assert_eq!(reason(3157, &armor, Some(Damage::Magic), &physical), None);
        assert_eq!(reason(3157, &armor, Some(Damage::Mixed), &physical), None);
        assert_eq!(reason(3157, &armor, None, &physical), None);
        assert_eq!(reason(3157, &armor, Some(Damage::Magic), &physical3), Some(Reason::Armour));
        assert_eq!(reason(3102, &mr, Some(Damage::Magic), &all_magic), Some(Reason::MagicResist));
        assert_eq!(reason(3102, &mr, Some(Damage::Physical), &all_magic), Some(Reason::MagicResist));
        assert_eq!(reason(3102, &mr, Some(Damage::Mixed), &physical), None);
        assert_eq!(reason(3102, &tags(&["Health"]), Some(Damage::Magic), &all_magic), None);
        // Anti-heal wins over the resist reason when both fit.
        assert_eq!(reason(3075, &armor, Some(Damage::Physical), &healing), Some(Reason::AntiHeal));
        assert_eq!(reason(3123, &[], Some(Damage::Magic), &healing), Some(Reason::AntiHeal));
        assert_eq!(reason(3123, &[], Some(Damage::Magic), &physical), None);
        assert_eq!(reason(3075, &armor, Some(Damage::Magic), &physical3), Some(Reason::Armour));
        assert_eq!(reason(3075, &armor, None, &all_magic), None);
        // The laner is magic, but the whole team is physical.
        assert_eq!(reason(3157, &armor, Some(Damage::Magic), &Team { physical: 5, magic: 0, mixed: 0, healers: vec![] }), Some(Reason::Armour));
    }

    #[test]
    fn a_supports_upgrade_fits_how_they_play() {
        // Leona, Lulu, Lux, Pyke, and a tank nobody listed.
        assert_eq!([(89, true), (117, false), (99, false), (555, false), (36, true)].map(|(c, t)| quest(c, t)), [3869, 3870, 3871, 3877, 3869]);
        assert!(ENCHANTERS.iter().all(|c| !ENGAGE.contains(c)));
    }

    #[test]
    fn team_summary_counts_damage_and_names_healers() {
        // Aatrox, Lee Sin, Zed, Soraka, Ahri
        let t = team(&[266, 64, 238, 16, 103]);
        assert_eq!(t, Team { physical: 3, magic: 2, mixed: 0, healers: vec![266, 16] });
        assert_eq!(team(&[350, 117, 267]).healers, [267], "Yuumi and Lulu mostly shield, Nami heals");
        assert_eq!(team(&[154, 48, 114, 23]).healers, [154, 48, 114], "Zac, Trundle and Fiora heal in the fight, Tryndamere with one button");
        // Kayle, Garen, Ahri
        assert_eq!(team(&[10, 11, 103]), Team { physical: 1, magic: 1, mixed: 1, healers: vec![] });
        assert_eq!(team(&[805]), Team::default());
    }

    #[test]
    fn real_guides_buy_more_into_zed_than_into_syndra_yasuo_and_galio() {
        let v = guide();
        let keys = ["ahri-zed", "ahri-syndra", "ahri-yasuo", "ahri-galio"];
        let all: Vec<Vec<Buy>> = keys.iter().map(|k| buys(&text(&v, k)).unwrap()).collect();
        for (k, b) in keys.iter().zip(&all) {
            for x in b { assert!((0.0..=1.0).contains(&x.share), "{k} {} share {}", x.item, x.share) }
        }
        let others = all[1..].to_vec();
        let reason = |item: i64| match item {
            3157 | 3047 => Some(Reason::Armour),
            _ => None,
        };
        let (good, compared) = good_into(&all[0], &others, &[], &reason);
        assert!(compared);
        assert_eq!(good.iter().map(|g| g.item).collect::<Vec<_>>(), [3157, 3047]);
        assert_eq!(good.iter().map(|g| g.games).collect::<Vec<_>>(), [5045, 467]);
        assert!(good.iter().all(|g| g.reason == Some(Reason::Armour)));
        // Fewer than three saved matches: popularity, no claim.
        let (open, compared) = good_into(&all[0], &others[..2], &[], &|_| None);
        assert!(!compared);
        assert_eq!(open.len(), 3);
        assert_eq!(open[0].item, 3118); // Malignance, the most bought
        // Yasuo into Ahri still parses.
        assert!(!buys(&text(&v, "yasuo-ahri")).unwrap().is_empty());
    }

    #[test]
    fn real_pages_and_saves() {
        let v = guide();
        let p = pages(&text(&v, "ahri-zed"));
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].primary[0], 8112);
        assert_eq!(p[0].games, 2372);
        assert_eq!(p.iter().map(|x| (x.primary[0], x.sub_style)).collect::<Vec<_>>(), [(8112, 8200), (8992, 8100), (8112, 8300)]);
        assert_eq!(load_pages(&save_pages(&p)), Some(p));
        for k in ["ahri-zed", "ahri-syndra", "ahri-yasuo", "ahri-galio", "yasuo-ahri"] {
            let b = buys(&text(&v, k)).unwrap();
            let back = load_buys(&save_buys(&b)).unwrap();
            assert_eq!(back.len(), b.len(), "{k}");
            for (x, y) in b.iter().zip(&back) {
                assert_eq!((x.item, x.games), (y.item, y.games), "{k}");
                assert!((x.share - y.share).abs() < 1e-12, "{k} {} {} vs {}", x.item, x.share, y.share);
            }
            let p = pages(&text(&v, k));
            assert!(!p.is_empty() && p.len() <= 3, "{k}");
            assert_eq!(load_pages(&save_pages(&p)), Some(p), "{k}");
        }
    }
}
