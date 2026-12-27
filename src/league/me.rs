//! Who you are, for the first screen: your name, rank, mastery and the skins you wear. Only you, and only on this PC.

use crate::cache;
use crate::lcu::{Lcu, Rank};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

pub const FILE: &str = "me.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Me { pub name: String, pub level: i64, /** Riot's number for your profile picture. */ pub icon: i64, /** `None` is unranked, once your name is known. */ pub rank: Option<Rank>, /** Champion → mastery level. */ pub mastery: HashMap<i64, i64>, /** Champion → the skin you last took into a game. */ pub skins: HashMap<i64, i64> }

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
        if name != self.name { self.mastery.clear() }
        (self.name, self.level, self.icon, self.rank) = (name.into(), v["summonerLevel"].as_i64().unwrap_or(0), v["profileIconId"].as_i64().unwrap_or(0), rank);
    }

    pub fn master(&mut self, list: &Value) {
        let all: HashMap<i64, i64> = list.as_array().into_iter().flatten().filter_map(|m| Some((m["championId"].as_i64()?, m["championLevel"].as_i64()?))).collect();
        if !all.is_empty() { self.mastery = all }
    }

    /// The crest for a champion you've played a lot. Riot draws none under 5, and none above 10.
    pub fn crest(&self, champion: i64) -> Option<String> { self.mastery.get(&champion).filter(|l| **l >= 5).map(|l| format!("mastery-{}", l.min(&10))) }

    pub fn wear(&mut self, skin: i64) { if skin > 0 { self.skins.insert(skin / 1000, skin); } }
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
    fn a_colour_of_a_skin_has_that_skins_art() {
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().skins = json!({"skins": [{"id": 103_000}, {"id": 103_027, "chromas": [{"id": 103_028}, {"id": 103_029}]}, {"id": 103_042, "chromas": null}]});
        let all = arts(&lcu, 103);
        assert_eq!((all[&103_029], all[&103_027], all[&103_042], all.len()), (103_027, 103_027, 103_042, 5));
    }
}
