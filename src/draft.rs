//! Who you'll meet in lane. League doesn't say which lane an enemy plays, so this works it out from
//! where each champion is usually played. No network here.

use serde_json::{Value, json};
use std::collections::HashMap;

pub const LANES: [&str; 5] = ["top", "mid", "jungle", "adc", "support"];

pub fn lane(name: &str) -> Option<usize> { LANES.iter().position(|l| *l == name) }

/// Champion → (games, wins) in each of `LANES`.
#[derive(Default)]
pub struct Lanes(pub HashMap<i64, [(i64, i64); 5]>);

impl Lanes {
    /// From OP.GG's lane list, which knows champions by name.
    pub fn read(v: &Value, id: impl Fn(&str) -> Option<i64>) -> Option<Lanes> {
        let mut out = Lanes::default();
        for (l, name) in LANES.iter().enumerate() {
            for c in v["data"]["positions"][name].as_array()? {
                let (Some(id), Some(games), Some(wins)) = (c["champion"].as_str().and_then(&id), c["play"].as_i64(), c["win"].as_i64()) else { continue };
                out.0.entry(id).or_default()[l] = (games, wins);
            }
        }
        (!out.0.is_empty()).then_some(out)
    }

    pub fn save(&self) -> String { json!(self.0.iter().map(|(c, l)| json!([c, l])).collect::<Vec<_>>()).to_string() }

    pub fn load(text: &str) -> Option<Lanes> {
        let list: Vec<(i64, [(i64, i64); 5])> = serde_json::from_str(text).ok()?;
        (!list.is_empty()).then(|| Lanes(list.into_iter().collect()))
    }

    /// The share of this champion's games played in each lane. Never quite zero: people play odd things.
    fn shares(&self, champion: i64) -> [f64; 5] {
        let Some(l) = self.0.get(&champion) else { return [0.2; 5] };
        let all = l.iter().map(|x| x.0).sum::<i64>().max(1) as f64;
        l.map(|x| (x.0 as f64 / all).max(0.003))
    }

    pub fn win_rate(&self, champion: i64, lane: usize) -> Option<f64> {
        let (games, wins) = self.0.get(&champion)?[lane];
        (games > 0).then(|| wins as f64 / games as f64)
    }
}

/// The enemy champions shown so far in champ select.
pub fn enemies(session: &Value) -> Vec<i64> {
    session["theirTeam"].as_array().into_iter().flatten().filter_map(|p| p["championId"].as_i64()).filter(|&c| c > 0).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laner { pub champion: i64, /** There's a clear winner; otherwise it's a "maybe". */ pub likely: bool }

/// The enemy most likely in `lane`: every way to spread the enemies over the lanes counts for as
/// much as those champions are really played there. `None` while their laner probably hasn't picked.
pub fn laner(enemies: &[i64], lane: usize, lanes: &Lanes) -> Option<Laner> {
    fn spread(at: usize, used: u8, weight: f64, who: usize, lane: usize, shares: &[[f64; 5]], out: &mut (f64, Vec<f64>)) {
        if at == shares.len() {
            out.0 += weight;
            if who < shares.len() { out.1[who] += weight }
            return
        }
        for l in (0..5).filter(|l| used & 1 << l == 0) {
            spread(at + 1, used | 1 << l, weight * shares[at][l], if l == lane { at } else { who }, lane, shares, out);
        }
    }
    if enemies.is_empty() || enemies.len() > 5 { return None }
    let shares: Vec<_> = enemies.iter().map(|&c| lanes.shares(c)).collect();
    let mut out = (0.0, vec![0.0; enemies.len()]);
    spread(0, 0, 1.0, usize::MAX, lane, &shares, &mut out);
    let (who, weight) = out.1.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let sure = weight / out.0;
    (sure >= 0.4 || enemies.len() == 5).then_some(Laner { champion: enemies[who], likely: sure >= 0.8 })
}

/// The other half of a bot lane.
pub fn partner_lane(lane: usize) -> Option<usize> { match lane { 3 => Some(4), 4 => Some(3), _ => None } }

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const AATROX: i64 = 266;
    pub const YASUO: i64 = 157;
    pub const SYLAS: i64 = 517;
    pub const LEE: i64 = 64;
    pub const PANTHEON: i64 = 80;
    pub const AHRI: i64 = 103;
    pub const SWAIN: i64 = 50;
    pub const ZED: i64 = 238;
    pub const JINX: i64 = 222;
    pub const THRESH: i64 = 412;
    pub const SION: i64 = 14;

    /// Games per lane from OP.GG, 23 December 2026.
    pub fn real() -> Lanes {
        Lanes([
            (AATROX, [140053, 0, 23703, 0, 0]), (YASUO, [62172, 166583, 0, 47326, 0]), (SYLAS, [23116, 139182, 129948, 0, 26597]),
            (LEE, [0, 0, 283098, 0, 0]), (PANTHEON, [70307, 19702, 18026, 0, 69439]), (AHRI, [0, 232093, 0, 0, 0]),
            (SWAIN, [11822, 14108, 0, 23441, 61696]), (ZED, [20286, 163581, 53227, 0, 0]), (JINX, [0, 0, 0, 214250, 0]),
            (THRESH, [0, 0, 0, 0, 281477]), (SION, [74883, 15172, 120625, 0, 0]),
        ].map(|(c, l)| (c, l.map(|g: i64| (g, g / 2)))).into())
    }

    fn who(enemies: &[i64], name: &str) -> Option<(i64, bool)> { laner(enemies, lane(name).unwrap(), &real()).map(|l| (l.champion, l.likely)) }

    #[test]
    fn a_full_team_sorts_itself_out() {
        let team = [JINX, AHRI, AATROX, THRESH, LEE];
        for (l, c) in [("top", AATROX), ("mid", AHRI), ("jungle", LEE), ("adc", JINX), ("support", THRESH)] { assert_eq!(who(&team, l), Some((c, true)), "{l}") }
    }

    #[test]
    fn flex_picks_go_where_the_others_leave_room() {
        // Yasuo is mostly mid, but Ahri only plays mid; with Aatrox top and no marksman, he's bot.
        assert_eq!(who(&[YASUO, AHRI, AATROX, THRESH, LEE], "adc"), Some((YASUO, true)));
        assert_eq!(who(&[YASUO, AHRI, SION, THRESH, LEE], "mid"), Some((AHRI, true)));
        // Sylas with Lee Sin in the jungle is mid; without, he can be either.
        assert_eq!(who(&[SYLAS, LEE], "mid"), Some((SYLAS, false)));
        assert_eq!(who(&[SYLAS, LEE, AATROX, JINX, THRESH], "mid"), Some((SYLAS, true)));
    }

    #[test]
    fn it_says_nothing_until_the_laner_has_probably_picked() {
        assert_eq!(who(&[], "top"), None);
        assert_eq!(who(&[THRESH, JINX], "top"), None);
        assert_eq!(who(&[SWAIN], "mid"), None);
        assert_eq!(who(&[YASUO], "mid"), Some((YASUO, false)));
        // A champion released today: no games anywhere, so only the last free lane tells.
        assert_eq!(who(&[9999], "top"), None);
        assert_eq!(who(&[9999, AHRI, LEE, JINX, THRESH], "top"), Some((9999, true)));
    }

    /// 90 real ranked teams. Shares come from all ranked games that day, not from these.
    #[test]
    fn it_finds_about_nine_in_ten_laners_in_real_games() {
        let v: Value = serde_json::from_str(include_str!("../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        let teams: Vec<[i64; 5]> = serde_json::from_value(v["teams"].clone()).unwrap();
        // (right, said) for "likely" and "maybe", with the whole team known and with every set of three.
        let (mut full, mut early) = ([(0, 0); 2], [(0, 0); 2]);
        for t in &teams { for l in 0..5 {
            let mut ask = |seen: &[i64], out: &mut [(i32, i32); 2]| if let Some(x) = laner(seen, l, &lanes) {
                let o = &mut out[!x.likely as usize];
                o.1 += 1;
                if x.champion == t[l] { o.0 += 1 }
            };
            ask(t, &mut full);
            for a in 0..5 { for b in a + 1..5 { ask(&(0..5).filter(|&i| i != a && i != b).map(|i| t[i]).collect::<Vec<_>>(), &mut early) } }
        } }
        let rate = |o: &[(i32, i32)]| o.iter().map(|x| x.0).sum::<i32>() as f64 / o.iter().map(|x| x.1).sum::<i32>() as f64;
        // Measured 404 of 450, and 375 of 392 when it says "likely".
        assert!(rate(&full) >= 0.89, "{full:?} {early:?}");
        assert!(rate(&full[..1]) >= 0.95 && rate(&early[..1]) >= 0.9, "{full:?} {early:?}");
    }

    #[test]
    fn enemies_come_from_the_session_and_lanes_survive_saving() {
        assert_eq!(enemies(&json!({"theirTeam": [{"championId": 0}, {"championId": 103}, {"championId": -1}]})), [103]);
        assert!(enemies(&json!({})).is_empty());
        let l = Lanes::load(&real().save()).unwrap();
        assert_eq!(l.0[&ZED], real().0[&ZED]);
        assert!(Lanes::load("[]").is_none() && Lanes::load("junk").is_none());
    }
}
