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

    /// How often this champion is played in `lane`, among all games in that lane.
    pub fn share(&self, champion: i64, lane: usize) -> f64 {
        let all: i64 = self.0.values().filter_map(|l| l.get(lane)).map(|x| x.0).sum();
        let games = self.0.get(&champion).and_then(|l| l.get(lane)).map_or(0, |x| x.0);
        if all <= 0 { 0.0 } else { games as f64 / all as f64 }
    }
}

/// The enemy champions shown so far in champ select.
pub fn enemies(session: &Value) -> Vec<i64> {
    session["theirTeam"].as_array().into_iter().flatten().filter_map(|p| p["championId"].as_i64()).filter(|&c| c > 0).collect()
}

/// What champ select says about both teams, besides your own pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board { pub banning: bool, pub banned: Vec<i64>, pub taken: Vec<i64>, pub wanted: Vec<i64>, /** Your teammates' picks, locked in. */ pub allies: Vec<i64>, /** ARAM: what you could swap to. */ pub bench: Vec<i64> }

/// Read the session without trusting any field: missing or odd values are simply ignored.
pub fn board(session: &Value) -> Board {
    let local = session["localPlayerCellId"].as_i64();
    let actions: Vec<&Value> = session["actions"].as_array().into_iter().flatten()
        .flat_map(|r| r.as_array().into_iter().flatten()).collect();
    let phase = session["timer"]["phase"].as_str().unwrap_or("");
    let mine = |p: &Value| local.is_some() && p["cellId"].as_i64() == local;
    let actor_mine = |a: &Value| local.is_some() && a["actorCellId"].as_i64() == local;
    let mut b = Board::default();
    let add = |list: &mut Vec<i64>, id: i64| if id > 0 && !list.contains(&id) { list.push(id) };
    b.banning = matches!(phase, "PLANNING" | "BAN_PICK")
        && actions.iter().copied().any(|a| a["type"] == "ban" && actor_mine(a) && a["completed"] != true);
    for a in actions.iter().copied().filter(|a| a["type"] == "ban" && a["completed"] == true) {
        if let Some(id) = a["championId"].as_i64() { add(&mut b.banned, id) }
    }
    for key in ["myTeamBans", "theirTeamBans"] {
        for id in session["bans"][key].as_array().into_iter().flatten().filter_map(Value::as_i64) { add(&mut b.banned, id) }
    }
    for c in session["benchChampions"].as_array().into_iter().flatten() { if let Some(id) = c["championId"].as_i64() { add(&mut b.bench, id) } }
    let empty: &[Value] = &[];
    let their = session["theirTeam"].as_array().map_or(empty, Vec::as_slice);
    let my = session["myTeam"].as_array().map_or(empty, Vec::as_slice);
    for p in their { if let Some(id) = p["championId"].as_i64() { add(&mut b.taken, id) } }
    let picks: Vec<&Value> = actions.iter().copied().filter(|a| a["type"] == "pick").collect();
    for p in my.iter().filter(|p| !mine(p)) {
        let cell = p["cellId"].as_i64();
        let done: Vec<&&Value> = cell.map_or_else(Vec::new, |c| picks.iter()
            .filter(|a| a["completed"] == true && a["actorCellId"].as_i64() == Some(c)).collect());
        if picks.is_empty() || !done.is_empty() {
            for id in [p["championId"].as_i64()].into_iter().chain(done.iter().map(|a| a["championId"].as_i64())).flatten() { add(&mut b.taken, id); add(&mut b.allies, id) }
        }
        for id in [p["championPickIntent"].as_i64(), p["championId"].as_i64()].into_iter().flatten() {
            if !b.taken.contains(&id) { add(&mut b.wanted, id) }
        }
        if let Some(c) = cell {
            for a in picks.iter().filter(|a| a["completed"] != true && a["actorCellId"].as_i64() == Some(c)) {
                if let Some(id) = a["championId"].as_i64().filter(|id| !b.taken.contains(id)) { add(&mut b.wanted, id) }
            }
        }
    }
    b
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
        let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        let teams: Vec<[i64; 5]> = serde_json::from_value(v["teams"].clone()).unwrap();
        // (right, said) for "likely" and "maybe", with the whole team known and with every set of three.
        let (mut full, mut early) = ([(0, 0); 2], [(0, 0); 2]);
        for t in &teams { for l in 0..5 {
            let ask = |seen: &[i64], out: &mut [(i32, i32); 2]| if let Some(x) = laner(seen, l, &lanes) {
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

    #[test]
    fn a_champions_lane_share_is_against_the_whole_lane() {
        let l = Lanes([(1i64, [(10, 5), (0, 0), (0, 0), (0, 0), (0, 0)]), (2, [(30, 15), (0, 0), (0, 0), (0, 0), (0, 0)]), (3, [(0, 0); 5])].into());
        assert_eq!((l.share(1, 0), l.share(2, 0)), (0.25, 0.75));
        assert_eq!((l.share(1, 1), l.share(3, 0), l.share(99, 0), l.share(1, 9)), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(Lanes::default().share(1, 0), 0.0);
    }

    #[test]
    fn planning_shows_your_ban_and_teammates_hovers() {
        let s = json!({
            "localPlayerCellId": 1,
            "timer": {"phase": "PLANNING"},
            "myTeam": [
                {"cellId": 1, "championId": 0, "championPickIntent": 266},
                {"cellId": 2, "championId": 103, "championPickIntent": 103},
                {"cellId": 3, "championId": 0, "championPickIntent": 0},
            ],
            "theirTeam": [{"cellId": 10, "championId": 238}, {"cellId": 11, "championId": 0}],
            "actions": [
                [{"actorCellId": 1, "type": "ban", "completed": false, "championId": 0, "isInProgress": true}],
                [{"actorCellId": 2, "type": "pick", "completed": false, "championId": 0}],
            ],
            "bans": {"myTeamBans": [24, 0, -1], "theirTeamBans": [50, 50]},
        });
        let b = board(&s);
        assert!(b.banning);
        assert_eq!(b.banned, [24, 50]);
        assert_eq!(b.taken, [238]);
        assert_eq!(b.wanted, [103]);
    }

    #[test]
    fn a_completed_ban_ends_your_banning_and_both_sides_count() {
        let s = json!({
            "localPlayerCellId": 0,
            "timer": {"phase": "BAN_PICK"},
            "myTeam": [
                {"cellId": 0, "championId": 0},
                {"cellId": 1, "championId": 266},
                {"cellId": 2, "championId": 0, "championPickIntent": 222},
            ],
            "theirTeam": [],
            "actions": [
                [
                    {"actorCellId": 0, "type": "ban", "completed": true, "championId": 50},
                    {"actorCellId": 1, "type": "ban", "completed": false, "championId": 0},
                    {"actorCellId": 2, "type": "ban", "completed": false, "championId": 0},
                ],
                [
                    {"actorCellId": 1, "type": "pick", "completed": true, "championId": 266},
                    {"actorCellId": 2, "type": "pick", "completed": false, "championId": 222},
                ],
            ],
            "bans": {"myTeamBans": [50, 64], "theirTeamBans": [157]},
        });
        let b = board(&s);
        assert!(!b.banning);
        assert_eq!(b.banned, [50, 64, 157]);
        assert_eq!(b.taken, [266]);
        assert_eq!(b.wanted, [222]);
    }

    #[test]
    fn picks_split_into_taken_and_wanted_without_your_own() {
        let s = json!({
            "localPlayerCellId": 0,
            "timer": {"phase": "BAN_PICK"},
            "myTeam": [
                {"cellId": 0, "championId": 266},
                {"cellId": 1, "championId": 103},
                {"cellId": 2, "championId": 0, "championPickIntent": 157},
            ],
            "theirTeam": [
                {"cellId": 10, "championId": 238},
                {"cellId": 11, "championId": 0},
                {"cellId": 12, "championId": -5},
            ],
            "actions": [
                [{"actorCellId": 1, "type": "pick", "completed": true, "championId": 103}],
                [{"actorCellId": 2, "type": "pick", "completed": false, "championId": 157}],
                [{"actorCellId": 0, "type": "pick", "completed": true, "championId": 266}],
            ],
            "bans": {"myTeamBans": [], "theirTeamBans": []},
        });
        let b = board(&s);
        assert!(!b.banning);
        assert!(b.banned.is_empty());
        assert_eq!(b.taken, [238, 103]);
        assert_eq!(b.wanted, [157]);
    }

    #[test]
    fn finalization_has_no_ban_left_even_with_an_unfinished_one() {
        let s = json!({
            "localPlayerCellId": 0,
            "timer": {"phase": "FINALIZATION"},
            "myTeam": [
                {"cellId": 0, "championId": 266},
                {"cellId": 1, "championId": 103},
                {"cellId": 2, "championId": 157},
            ],
            "theirTeam": [{"cellId": 10, "championId": 238}],
            "actions": [
                [{"actorCellId": 0, "type": "ban", "completed": false, "championId": 0}],
                [{"actorCellId": 1, "type": "pick", "completed": true, "championId": 103}],
                [{"actorCellId": 2, "type": "pick", "completed": true, "championId": 157}],
                [{"actorCellId": 0, "type": "pick", "completed": true, "championId": 266}],
            ],
            "bans": {"myTeamBans": [50], "theirTeamBans": [64]},
        });
        let b = board(&s);
        assert!(!b.banning);
        assert_eq!(b.banned, [50, 64]);
        assert_eq!(b.taken, [238, 103, 157]);
        assert!(!b.allies.contains(&238), "an enemy is no teammate");
        assert!(b.allies.iter().all(|c| b.taken.contains(c)) && !b.allies.is_empty());
        assert!(b.wanted.is_empty());
    }

    #[test]
    fn the_aram_bench_is_read() {
        let s = json!({"localPlayerCellId": 0, "benchEnabled": true, "benchChampions": [{"championId": 103, "isPriority": false}, {"championId": 0}, {"championId": 22}, "odd"], "myTeam": [{"cellId": 0, "championId": 50}]});
        assert_eq!(board(&s).bench, [103, 22]);
    }

    #[test]
    fn aram_has_champions_without_any_actions() {
        let s = json!({
            "localPlayerCellId": 0,
            "timer": {"phase": "FINALIZATION"},
            "myTeam": [
                {"cellId": 0, "championId": 22},
                {"cellId": 1, "championId": 103},
                {"cellId": 2, "championId": 0},
            ],
            "theirTeam": [{"cellId": 10, "championId": 238}, {"cellId": 11, "championId": 0}],
            "actions": [],
        });
        let b = board(&s);
        assert!(!b.banning && b.banned.is_empty() && b.wanted.is_empty());
        assert_eq!(b.taken, [238, 103]);
    }

    #[test]
    fn an_empty_or_odd_session_is_an_empty_board() {
        assert_eq!(board(&json!({})), Board::default());
        let odd = json!({"timer": "soon", "actions": "none", "bans": [], "myTeam": [{"cellId": "x"}], "theirTeam": [{}]});
        assert_eq!(board(&odd), Board::default());
    }
}
