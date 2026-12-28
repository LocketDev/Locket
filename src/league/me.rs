//! Who you are, for the first screen: your name, rank, mastery and the skins you wear. Only you, and only on this PC.

use crate::cache;
use crate::lcu::{Lcu, Rank};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

pub const FILE: &str = "me.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Me { pub name: String, pub level: i64, /** Riot's number for your profile picture. */ pub icon: i64, /** `None` is unranked, once your name is known. */ pub rank: Option<Rank>, /** Champion → mastery level. */ pub mastery: HashMap<i64, i64>, /** Champion → the skin you last took into a game, or before that one you own. */ pub skins: HashMap<i64, i64> }

/// `{"103": 10}`
fn numbers(v: &Value) -> HashMap<i64, i64> { v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_i64()?))).collect() }

impl Me {
    pub fn load(home: &Path) -> Me {
        let v: Value = std::fs::read_to_string(home.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let n = |k: &str| v[k].as_i64().unwrap_or(0);
        Me { name: v["name"].as_str().unwrap_or("").into(), level: n("level"), icon: n("icon"), rank: Rank::read(&v["rank"]), mastery: numbers(&v["mastery"]), skins: numbers(&v["skins"]) }
    }

    pub fn save(&self, home: &Path) {
        // As League writes a rank, so it's read the same way.
        let rank = self.rank.as_ref().map(|r| json!({"tier": r.tier.to_uppercase(), "division": r.division, "leaguePoints": r.points}));
        let _ = cache::write(&home.join(FILE), &json!({"name": self.name, "level": self.level, "icon": self.icon, "rank": rank, "mastery": self.mastery, "skins": self.skins}).to_string());
    }

    /// What the client says about you now. When it doesn't answer, what was known stays.
    pub fn meet(&mut self, lcu: &Lcu, rank: Option<Rank>) {
        let Ok(v) = lcu.get("/lol-summoner/v1/current-summoner") else { return };
        let Some(name) = ["gameName", "displayName"].iter().find_map(|k| v[k].as_str().filter(|n| !n.is_empty())) else { return };
        // Another account has champions of its own.
        if name != self.name { self.mastery.clear(); if !self.name.is_empty() { self.skins.clear() } }
        (self.name, self.level, self.icon, self.rank) = (name.into(), v["summonerLevel"].as_i64().unwrap_or(0), v["profileIconId"].as_i64().unwrap_or(0), rank);
    }

    pub fn master(&mut self, list: &Value) {
        let all: HashMap<i64, i64> = list.as_array().into_iter().flatten().filter_map(|m| Some((m["championId"].as_i64()?, m["championLevel"].as_i64()?))).collect();
        if !all.is_empty() { self.mastery = all }
    }

    /// The crest for a champion you've played a lot. Riot draws none under 5, and none above 10.
    pub fn crest(&self, champion: i64) -> Option<String> { self.mastery.get(&champion).filter(|l| **l >= 5).map(|l| format!("mastery-{}", l.min(&10))) }

    pub fn wear(&mut self, skin: i64) { if skin > 0 { self.skins.insert(skin / 1000, skin); } }

    /// League only says which skin you have on in champ select. A champion you haven't been seen with yet stands in one you own.
    pub fn own(&mut self, skins: &HashMap<i64, i64>) { for (&c, &s) in skins { self.skins.entry(c).or_insert(s); } }
}

/// The skin you got last for each champion you own any for. Colours come as skins of their own.
pub fn owned(lcu: &Lcu, but: &HashMap<i64, i64>) -> HashMap<i64, i64> {
    let v = lcu.get("/lol-inventory/v2/inventory/CHAMPION_SKIN").unwrap_or_default();
    let mut all: HashMap<i64, Vec<(&str, i64)>> = HashMap::new();
    for s in v.as_array().into_iter().flatten().filter(|s| s["owned"] == true && s["ownershipType"] == "OWNED") {
        let Some(id) = s["itemId"].as_i64().filter(|i| i % 1000 != 0 && *i < 1_000_000 && !but.contains_key(&(i / 1000))) else { continue };
        all.entry(id / 1000).or_default().push((s["purchaseDate"].as_str().unwrap_or(""), id));
    }
    // Each champion's own skins are their own question: a few at a time, not one after another.
    let mut champions = all.into_iter();
    let mut out = HashMap::new();
    loop {
        let chunk: Vec<(i64, Vec<(&str, i64)>)> = champions.by_ref().take(4).collect();
        if chunk.is_empty() { break }
        let known: Vec<HashMap<i64, i64>> = std::thread::scope(|t| chunk.iter().map(|(c, _)| {
            let (lcu, c) = (lcu.clone(), *c);
            t.spawn(move || arts(&lcu, c))
        }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or_default()).collect());
        for ((c, mut l), known) in chunk.into_iter().zip(known) {
            l.sort_unstable();
            // One the client's own game data doesn't know has no art either.
            if let Some(a) = l.iter().rev().find_map(|s| known.get(&s.1).copied().filter(|a| a % 1000 != 0)) { out.insert(c, a); }
        }
    }
    out
}

/// The skins of a champion and their colours, each with the skin whose art it has: Riot has none for a colour alone.
pub fn arts(lcu: &Lcu, champion: i64) -> HashMap<i64, i64> {
    let v = lcu.get(&format!("/lol-game-data/assets/v1/champions/{champion}.json")).unwrap_or_default();
    v["skins"].as_array().into_iter().flatten().filter_map(|s| Some((s["id"].as_i64()?, s))).flat_map(|(id, s)| {
        [id].into_iter().chain(s["chromas"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_i64())).map(move |c| (c, id)).collect::<Vec<_>>()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcu::tests::Client;

    #[test]
    fn you_are_remembered_while_league_is_closed() {
        let d = cache::tests::home("me");
        assert_eq!(Me::load(&d), Me::default());
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().ranked = json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "GOLD", "division": "II", "leaguePoints": 64}}});
        let mut me = Me::default();
        me.meet(&lcu, lcu.rank());
        me.master(&json!([{"championId": 103, "championLevel": 24}, {"championId": 45, "championLevel": 4}]));
        me.wear(103_027);
        me.save(&d);
        let back = Me::load(&d);
        assert_eq!((back.name.as_str(), back.level, back.icon, back.rank.as_ref().unwrap().name().as_str()), ("Me", 214, 4568, "Gold II"));
        assert_eq!((back.crest(103).as_deref(), back.crest(45), back.skins[&103]), (Some("mastery-10"), None, 103_027));
        assert_eq!(back, me);
        // A client that doesn't answer takes nothing away.
        me.meet(&Lcu::test("http://127.0.0.1:1".into()), None);
        me.master(&Value::Null);
        assert_eq!(back, me);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_champion_never_seen_in_champ_select_stands_in_a_skin_you_own() {
        let (lcu, c) = Client::start(vec![], 3);
        let skin = |id: i64, day: &str, how: &str| json!({"itemId": id, "owned": how == "OWNED", "ownershipType": how, "purchaseDate": format!("202612{day}T142012.000Z")});
        { let mut c = c.lock().unwrap();
          c.inventory = json!([skin(103_015, "20", "OWNED"), skin(103_028, "24", "OWNED"), skin(103_042, "25", "LOYALTY"), skin(103_000, "26", "OWNED"), skin(60_081_301, "26", "OWNED"), skin(266_002, "01", "OWNED")]);
          c.skins = json!({"skins": [{"id": 103_000}, {"id": 103_015}, {"id": 103_027, "chromas": [{"id": 103_028}]}, {"id": 103_042}]}); }
        let mut me = Me::default();
        me.wear(266_001);
        let all = owned(&lcu, &me.skins);
        assert_eq!(all, [(103, 103_027)].into(), "the newest that's yours, in the art of its skin, and only where none is known");
        me.own(&all);
        assert_eq!((me.skins[&103], me.skins[&266]), (103_027, 266_001));
        me.wear(103_042);
        me.own(&all);
        assert_eq!(me.skins[&103], 103_042, "what you wear counts more");
        assert!(owned(&Lcu::test("http://127.0.0.1:1".into()), &HashMap::new()).is_empty());
        // Somebody else signs in on this PC.
        me.name = "Other".into();
        me.meet(&lcu, None);
        assert!(me.skins.is_empty());
    }

    #[test]
    fn a_colour_of_a_skin_has_that_skins_art() {
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().skins = json!({"skins": [{"id": 103_000}, {"id": 103_027, "chromas": [{"id": 103_028}, {"id": 103_029}]}, {"id": 103_042, "chromas": null}]});
        let all = arts(&lcu, 103);
        assert_eq!((all[&103_029], all[&103_027], all[&103_042], all.len()), (103_027, 103_027, 103_042, 5));
    }
}
