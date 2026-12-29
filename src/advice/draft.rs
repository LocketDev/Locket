//! Who you'll meet in lane. League doesn't say which lane an enemy plays, so this works it out from
//! where each champion is usually played. No network here.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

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

    /// The share of this champion's games played in each lane. OP.GG leaves out the lanes a champion is rarely played in,
    /// so those come from counted games. Never quite zero: people play odd things.
    fn shares(&self, champion: i64) -> [f64; 5] {
        let listed = self.0.get(&champion).map_or([0.0; 5], |l| l.map(|x| x.0 as f64));
        let all: f64 = listed.iter().sum();
        // What's listed counts for as much as ten games, so that a handful of counted ones can't run off with it.
        let main = if all > 0.0 { listed.map(|n| (n / all).max(RARE)) } else { [0.2; 5] };
        let scale = 10.0 / main.iter().sum::<f64>();
        let games = counted().get(&champion);
        let seen: [f64; 5] = std::array::from_fn(|l| games.map_or(0.0, |g| g[l] as f64) + main[l] * scale);
        let total: f64 = seen.iter().sum();
        let seen = seen.map(|n| n / total * (1.0 - 5.0 * RARE) + RARE);
        if all <= 0.0 { return seen }
        let gap = |l: usize| if games.is_some() { seen[l] } else { 0.01 };
        let gaps: f64 = (0..5).filter(|&l| listed[l] <= 0.0).map(gap).sum();
        std::array::from_fn(|l| if listed[l] > 0.0 { listed[l] / all * (1.0 - gaps) } else { gap(l) })
    }

    pub fn win_rate(&self, champion: i64, lane: usize) -> Option<f64> {
        let (games, wins) = self.0.get(&champion)?[lane];
        (games > 0).then(|| wins as f64 / games as f64)
    }

    /// Its lane with games and wins there: `here` if one in ten of its games is played in it, else its main one.
    pub fn usual(&self, champion: i64, here: Option<usize>) -> Option<(usize, i64, i64)> {
        let all = self.0.get(&champion)?;
        let sum: i64 = all.iter().map(|g| g.0).sum();
        let lane = here.filter(|&l| all[l].0 * 10 >= sum).or_else(|| (0..5).max_by_key(|&l| all[l].0))?;
        (sum > 0).then(|| (lane, all[lane].0, all[lane].1))
    }

    /// All games played in a lane, 0 for a lane out of range.
    pub fn total(&self, lane: usize) -> i64 { self.0.values().filter_map(|l| l.get(lane)).map(|x| x.0).sum() }

    /// How often this champion is played in `lane`, among all games in that lane.
    pub fn share(&self, champion: i64, lane: usize) -> f64 {
        let all = self.total(lane);
        let games = self.0.get(&champion).and_then(|l| l.get(lane)).map_or(0, |x| x.0);
        if all <= 0 { 0.0 } else { games as f64 / all as f64 }
    }
}

/// How much a champion is played in each lane, compared with its main lane: 1.0 there, less in the others.
/// OP.GG's lane list first, else the counted games. All zero when nothing is known.
pub fn lane_prior(lanes: Option<&Lanes>, champion: i64) -> [f64; 5] {
    let listed = lanes.and_then(|l| l.0.get(&champion)).map(|l| l.map(|x| x.0 as f64)).filter(|g| g.iter().any(|n| *n > 0.0));
    let Some(g) = listed.or_else(|| counted().get(&champion).map(|g| g.map(|n| n as f64))) else { return [0.0; 5] };
    let max = g.iter().copied().fold(0.0, f64::max);
    if max <= 0.0 { return [0.0; 5] }
    g.map(|n| n / max)
}

/// The lane most people play a champion in: OP.GG's lane list when it's there, else the counted games.
pub fn main_lane(lanes: Option<&Lanes>, champion: i64) -> Option<usize> {
    if let Some((lane, _, _)) = lanes.and_then(|l| l.usual(champion, None)) { return Some(lane) }
    let g = counted().get(&champion)?;
    let max = g.iter().copied().max()?;
    (max > 0).then(|| g.iter().position(|n| *n == max).unwrap_or(0))
}

/// No lane is less likely than this.
const RARE: f64 = 0.002;

/// Champion → how often it turned up in each lane, out of 6,611 ranked games (`tools/lanes.js`).
fn counted() -> &'static HashMap<i64, [u32; 5]> {
    static ALL: OnceLock<HashMap<i64, [u32; 5]>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../assets/lanes.json")).unwrap_or_default())
}

/// How much of this champion's counted games were in this lane.
pub fn played_in(champion: i64, lane: usize) -> f64 { counted().get(&champion).map_or(0.0, |g| g[lane] as f64 / g.iter().sum::<u32>().max(1) as f64) }

/// Who's really played in a lane by those games, the most played first: for before OP.GG has said it.
pub fn usual_in(lane: usize) -> Vec<i64> {
    let all: u32 = counted().values().map(|g| g[lane]).sum();
    let mut list: Vec<(i64, u32)> = counted().iter().map(|(c, g)| (*c, g[lane])).filter(|g| g.1 * 200 > all).collect();
    list.sort_by_key(|g| (std::cmp::Reverse(g.1), g.0));
    list.into_iter().map(|g| g.0).collect()
}

/// The enemy champions locked in so far. One they only hover may still change, so it doesn't count.
/// Where nobody picks in turns, as in blind pick or ARAM, there's nothing to go by and all of them count.
pub fn enemies(session: &Value) -> Vec<i64> {
    let picks: Vec<&Value> = session["actions"].as_array().into_iter().flatten().flat_map(|r| r.as_array().into_iter().flatten()).filter(|a| a["type"] == "pick").collect();
    let hovering = |p: &Value| {
        let mut own = picks.iter().filter(|a| p["cellId"].is_i64() && a["actorCellId"] == p["cellId"]).peekable();
        own.peek().is_some() && own.all(|a| a["completed"] != true)
    };
    session["theirTeam"].as_array().into_iter().flatten().filter(|p| !hovering(p)).filter_map(|p| p["championId"].as_i64()).filter(|&c| c > 0).collect()
}

/// What League lets you do right now: show whom you want, which can change, or ban or lock in, which can't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act { Declare, Ban, Lock }

/// What stands in the way of doing that with a champion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snag { Banned, Taken, /** Not among those League lets you pick. */ NotOwned, /** A teammate shows they want them. */ Wanted, /** You show it yourself, and would ban them. */ Yours, /** A teammate is on the same ban. */ Twice }

impl Snag {
    /// Whether it can't be done at all. The rest only has to be known first. League refuses to ban whom a teammate shows.
    pub fn stops(self, act: Act) -> bool { match self { Snag::Banned | Snag::Taken | Snag::NotOwned => true, Snag::Wanted => act == Act::Ban, Snag::Yours | Snag::Twice => false } }
}

fn actions(session: &Value) -> impl Iterator<Item = &Value> { session["actions"].as_array().into_iter().flatten().flat_map(|r| r.as_array().into_iter().flatten()) }

/// What it's your turn for, and League's own entry for it.
pub fn turn(session: &Value) -> Option<(Act, &Value)> {
    let me = session["localPlayerCellId"].as_i64()?;
    let phase = session["timer"]["phase"].as_str().unwrap_or("");
    let open = |kind: &str, now: bool| actions(session).find(|a| a["type"] == kind && a["actorCellId"].as_i64() == Some(me) && a["completed"] != true && a["id"].is_i64() && (!now || a["isInProgress"] == true));
    match phase {
        "PLANNING" => open("pick", false).map(|a| (Act::Declare, a)),
        "BAN_PICK" => open("pick", true).map(|a| (Act::Lock, a)).or_else(|| open("ban", true).map(|a| (Act::Ban, a))),
        _ => None,
    }
}

/// What champ select says about both teams, besides your own pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board { pub act: Option<Act>, /** Whom you show you want, 0 for nobody. */ pub shown: i64, /** What your teammates are about to ban. */ pub aimed: Vec<i64>, /** You still have a ban to make. */ pub banning: bool, pub banned: Vec<i64>, pub taken: Vec<i64>, pub wanted: Vec<i64>, /** Your teammates' picks, locked in. */ pub allies: Vec<i64>, /** Locked teammates with the lane League assigned them; none where it names none. Never you. */ pub roles: Vec<(i64, usize)>, /** The same for whatever a teammate picked, hovers or wants. */ pub spots: Vec<(i64, usize)>, /** ARAM: what you could swap to. */ pub bench: Vec<i64> }

impl Board {
    /// What stands in the way of this. `own` is whom League lets you pick; unknown stops nobody.
    pub fn snag(&self, act: Act, champion: i64, own: Option<&[i64]>) -> Option<Snag> {
        let c = &champion;
        if self.banned.contains(c) { return Some(Snag::Banned) }
        if self.taken.contains(c) { return Some(Snag::Taken) }
        if act != Act::Ban && own.is_some_and(|o| !o.contains(c)) { return Some(Snag::NotOwned) }
        if self.wanted.contains(c) { return Some(Snag::Wanted) }
        if act != Act::Ban { return None }
        if self.shown == champion { Some(Snag::Yours) } else { self.aimed.contains(c).then_some(Snag::Twice) }
    }
}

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
    b.act = turn(session).map(|t| t.0);
    // Before the bans you show whom you want, so that's still about picking.
    b.banning = phase == "BAN_PICK" && actions.iter().copied().any(|a| a["type"] == "ban" && actor_mine(a) && a["completed"] != true);
    for a in actions.iter().copied().filter(|a| a["type"] == "ban" && a["completed"] == true) {
        if let Some(id) = a["championId"].as_i64() { add(&mut b.banned, id) }
    }
    for key in ["myTeamBans", "theirTeamBans"] {
        for id in session["bans"][key].as_array().into_iter().flatten().filter_map(Value::as_i64) { add(&mut b.banned, id) }
    }
    for c in session["benchChampions"].as_array().into_iter().flatten() { if let Some(id) = c["championId"].as_i64() { add(&mut b.bench, id) } }
    let empty: &[Value] = &[];
    let my = session["myTeam"].as_array().map_or(empty, Vec::as_slice);
    for id in enemies(session) { add(&mut b.taken, id) }
    let picks: Vec<&Value> = actions.iter().copied().filter(|a| a["type"] == "pick").collect();
    let hover = picks.iter().copied().filter(|a| actor_mine(a)).map(|a| &a["championId"]);
    if let Some(me) = my.iter().find(|p| mine(p)).filter(|_| !picks.is_empty()) { b.shown = hover.chain([&me["championId"], &me["championPickIntent"]]).filter_map(Value::as_i64).find(|c| *c > 0).unwrap_or(0) }
    for p in my.iter().filter(|p| !mine(p)) {
        let cell = p["cellId"].as_i64();
        for a in actions.iter().filter(|a| a["type"] == "ban" && a["completed"] != true && cell.is_some() && a["actorCellId"].as_i64() == cell) { if let Some(id) = a["championId"].as_i64() { add(&mut b.aimed, id) } }
        let done: Vec<&&Value> = cell.map_or_else(Vec::new, |c| picks.iter()
            .filter(|a| a["completed"] == true && a["actorCellId"].as_i64() == Some(c)).collect());
        let role = lane(crate::lcu::position(&p["assignedPosition"]));
        let own = picks.iter().filter(|a| cell.is_some() && a["actorCellId"].as_i64() == cell).map(|a| a["championId"].as_i64());
        for id in [p["championId"].as_i64(), p["championPickIntent"].as_i64()].into_iter().chain(own).flatten().filter(|id| *id > 0) {
            if let Some(l) = role { if !b.spots.iter().any(|r| r.0 == id) { b.spots.push((id, l)) } }
        }
        if picks.is_empty() || !done.is_empty() {
            for id in [p["championId"].as_i64()].into_iter().chain(done.iter().map(|a| a["championId"].as_i64())).flatten() {
                add(&mut b.taken, id); add(&mut b.allies, id);
                if let Some(l) = role { if id > 0 && !b.roles.iter().any(|r| r.0 == id) { b.roles.push((id, l)) } }
            }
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

/// How sure it has to be who the enemy laner is before they're named.
const CLEAR: f64 = 0.8;
/// Under this it's not worth showing: more likely they haven't picked yet.
pub const MAYBE: f64 = 0.1;

/// How likely each of these enemies is to be in `lane`: every way to spread them over the lanes counts for as
/// much as those champions are really played there. What's missing from 1 is the chance that their laner hasn't picked.
pub fn chances(enemies: &[i64], lane: usize, lanes: &Lanes) -> Vec<f64> {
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
    if enemies.is_empty() || enemies.len() > 5 { return vec![0.0; enemies.len()] }
    let shares: Vec<_> = enemies.iter().map(|&c| lanes.shares(c)).collect();
    let mut out = (0.0, vec![0.0; enemies.len()]);
    spread(0, 0, 1.0, usize::MAX, lane, &shares, &mut out);
    out.1.iter().map(|w| w / out.0).collect()
}

/// The enemy in `lane`, once it's clear who that is.
pub fn laner(enemies: &[i64], lane: usize, lanes: &Lanes) -> Option<i64> {
    enemies.iter().copied().zip(chances(enemies, lane, lanes)).find(|c| c.1 >= CLEAR).map(|c| c.0)
}

/// Where a lane stands in a team, from top to support.
pub fn place(lane: usize) -> usize { [0, 2, 1, 3, 4].get(lane).copied().unwrap_or(4) }

/// The lane of a place in a team.
pub fn lane_at(place: usize) -> &'static str { LANES[[0, 2, 1, 3, 4].get(place).copied().unwrap_or(4)] }

/// Your teammates by their places, with yours at `mine`: who has no lane of their own, or yours, gets one that's left. 0 hasn't shown anything.
pub fn beside(mates: &[i64], spots: &[(i64, usize)], mine: usize) -> [i64; 5] {
    let mut all = [0; 5];
    let mut rest = vec![];
    for &c in mates {
        match spots.iter().find(|s| s.0 == c).map(|s| (s.1, place(s.1))) {
            // Somebody who hovers one champion and wants another stands there once, with what comes first.
            Some((l, p)) if p != mine => if spots.iter().find(|s| s.1 == l && mates.contains(&s.0)).is_some_and(|s| s.0 == c) { all[p] = c },
            _ => rest.push(c),
        }
    }
    for c in rest { if let Some(p) = (0..5).find(|&p| p != mine && all[p] == 0) { all[p] = c } }
    all
}

/// The enemies from top to support, each where they fit best beside the others. `known` is one whose lane is clear.
pub fn seated(enemies: &[i64], known: Option<(i64, usize)>, lanes: &Lanes) -> Vec<i64> {
    if enemies.len() > 5 { return enemies.to_vec() }
    seats(enemies, known, lanes).into_iter().filter(|c| *c != 0).collect()
}

/// The same with a place for all five; 0 hasn't picked.
pub fn seats(enemies: &[i64], known: Option<(i64, usize)>, lanes: &Lanes) -> [i64; 5] {
    fn best(at: usize, used: u8, weight: f64, shares: &[[f64; 5]], now: &mut Vec<usize>, top: &mut (f64, Vec<usize>)) {
        if at == shares.len() { if weight > top.0 { *top = (weight, now.clone()) } return }
        for l in (0..5).filter(|l| used & 1 << l == 0) {
            now.push(l);
            best(at + 1, used | 1 << l, weight * shares[at][l], shares, now, top);
            now.pop();
        }
    }
    let enemies = &enemies[..enemies.len().min(5)];
    let shares: Vec<_> = enemies.iter().map(|&c| match known { Some((k, lane)) if k == c => std::array::from_fn(|l| if l == lane { 1.0 } else { 0.0 }), _ => lanes.shares(c) }).collect();
    let mut top = (0.0, vec![]);
    best(0, 0, 1.0, &shares, &mut vec![], &mut top);
    let mut all = [0; 5];
    for (c, l) in enemies.iter().zip(top.1) { all[place(l)] = *c }
    all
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

    fn who(enemies: &[i64], name: &str) -> Option<i64> { laner(enemies, lane(name).unwrap(), &real()) }
    fn odds(enemies: &[i64], name: &str) -> Vec<f64> { chances(enemies, lane(name).unwrap(), &real()) }

    #[test]
    fn a_full_team_sorts_itself_out() {
        let team = [JINX, AHRI, AATROX, THRESH, LEE];
        for (l, c) in [("top", AATROX), ("mid", AHRI), ("jungle", LEE), ("adc", JINX), ("support", THRESH)] { assert_eq!(who(&team, l), Some(c), "{l}") }
    }

    #[test]
    fn flex_picks_go_where_the_others_leave_room() {
        // Yasuo is mostly mid, but Ahri only plays mid; with Aatrox top and no marksman, he's bot.
        assert_eq!(who(&[YASUO, AHRI, AATROX, THRESH, LEE], "adc"), Some(YASUO));
        assert_eq!(who(&[YASUO, AHRI, SION, THRESH, LEE], "mid"), Some(AHRI));
        // Sylas with Lee Sin in the jungle is mid; without, he can be either.
        assert_eq!(who(&[SYLAS, LEE], "mid"), None);
        assert_eq!(who(&[SYLAS, LEE, AATROX, JINX, THRESH], "mid"), Some(SYLAS));
    }

    #[test]
    fn it_says_nothing_until_the_laner_has_probably_picked() {
        assert_eq!(who(&[], "top"), None);
        assert_eq!(who(&[THRESH, JINX], "top"), None);
        assert_eq!(who(&[SWAIN], "mid"), None);
        assert_eq!(who(&[YASUO], "mid"), None);
        // A champion released today: no games anywhere, so only the last free lane tells.
        assert_eq!(who(&[9999], "top"), None);
        assert_eq!(who(&[9999, AHRI, LEE, JINX, THRESH], "top"), Some(9999));
    }

    #[test]
    fn everyone_has_a_chance_and_the_rest_is_that_nobody_picked_yet() {
        let few = odds(&[YASUO, LEE], "mid");
        assert!(few[0] > 0.4 && few[0] < 0.8 && few[1] < 0.02, "{few:?}");
        assert!(few.iter().sum::<f64>() < 0.8, "mid may still be open: {few:?}");
        let all = odds(&[YASUO, SYLAS, SION, SWAIN, JINX], "mid");
        assert!((all.iter().sum::<f64>() - 1.0).abs() < 1e-9 && all.iter().all(|c| *c > 0.0), "{all:?}");
        assert!(odds(&[], "mid").is_empty());
    }

    #[test]
    fn a_lane_opgg_leaves_out_comes_from_counted_games() {
        let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        for c in lanes.0.keys() {
            let s = lanes.shares(*c);
            assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-9 && s.iter().all(|x| *x >= 0.0015), "{c} {s:?}");
        }
        // OP.GG lists Ahri in mid only. Counted: now and then top, never in the jungle.
        let ahri = real().shares(AHRI);
        assert!(ahri[1] > 0.9 && ahri[0] > 0.02 && ahri[2] < 0.005, "{ahri:?}");
        // Nobody has counted a champion that came out later, so its other lanes get a hundredth each.
        let new = Lanes([(9999, [(0, 0), (500, 250), (0, 0), (0, 0), (0, 0)])].into()).shares(9999);
        assert!(new[0] == 0.01 && (new[1] - 0.96).abs() < 1e-9);
        assert!(counted().len() > 150 && counted().values().all(|l| l.iter().sum::<u32>() > 0));
    }

    #[test]
    fn every_lane_has_its_own_champions_before_opgg_says_anything() {
        for (name, there, not) in [("top", AATROX, JINX), ("mid", AHRI, THRESH), ("jungle", LEE, AHRI), ("adc", JINX, LEE), ("support", THRESH, AATROX)] {
            let all = usual_in(lane(name).unwrap());
            assert!(all.contains(&there) && !all.contains(&not) && (20..90).contains(&all.len()), "{name}: {}", all.len());
        }
    }

    /// 90 real ranked teams. Shares come from all ranked games that day, not from these.
    #[test]
    fn it_finds_about_nine_in_ten_laners_in_real_games() {
        let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        let teams: Vec<[i64; 5]> = serde_json::from_value(v["teams"].clone()).unwrap();
        // The likeliest of the whole team, and (right, said) for the ones it names, with the whole team known and with every set of three.
        let (mut best, mut full, mut early) = (0, (0, 0), (0, 0));
        for t in &teams { for l in 0..5 {
            let odds = chances(t, l, &lanes);
            if (0..5).max_by(|&a, &b| odds[a].total_cmp(&odds[b])) == Some(l) { best += 1 }
            let ask = |seen: &[i64], out: &mut (i32, i32)| if let Some(c) = laner(seen, l, &lanes) { out.1 += 1; if c == t[l] { out.0 += 1 } };
            ask(t, &mut full);
            for a in 0..5 { for b in a + 1..5 { ask(&(0..5).filter(|&i| i != a && i != b).map(|i| t[i]).collect::<Vec<_>>(), &mut early) } }
        } }
        let rate = |o: (i32, i32)| o.0 as f64 / o.1 as f64;
        // Measured 406 of 450. It names 370 of them and is right for 362, and with three enemies showing for 1731 of 1833.
        assert!(best >= 404 && rate(full) >= 0.95 && full.1 >= 360 && rate(early) >= 0.93, "{best} {full:?} {early:?}");
    }

    #[test]
    fn an_enemy_who_only_hovers_is_neither_an_opponent_nor_taken() {
        let pick = |cell: i64, champion: i64, completed: bool| json!({"actorCellId": cell, "type": "pick", "completed": completed, "championId": champion});
        let s = json!({"localPlayerCellId": 0, "myTeam": [{"cellId": 0}],
            "theirTeam": [{"cellId": 5, "championId": YASUO}, {"cellId": 6, "championId": ZED}, {"cellId": 7, "championId": LEE}],
            "actions": [[{"actorCellId": 6, "type": "ban", "completed": true, "championId": SION}], [pick(5, YASUO, true)], [pick(6, ZED, false)]]});
        // Lee Sin has no turn of his own, as in blind pick.
        assert_eq!((enemies(&s), board(&s).taken), (vec![YASUO, LEE], vec![YASUO, LEE]));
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
    fn a_champion_is_told_about_in_this_lane_unless_its_rare_there() {
        let l = Lanes([(1i64, [(100, 52), (900, 460), (99, 40), (0, 0), (0, 0)]), (2, [(0, 0); 5])].into());
        assert_eq!((l.usual(1, None), l.usual(1, Some(1))), (Some((1, 900, 460)), Some((1, 900, 460))));
        assert_eq!((l.usual(1, Some(0)), l.usual(1, Some(2))), (Some((1, 900, 460)), Some((1, 900, 460))), "under one in ten");
        let l = Lanes([(1i64, [(100, 52), (900, 460), (0, 0), (0, 0), (0, 0)])].into());
        assert_eq!(l.usual(1, Some(0)), Some((0, 100, 52)));
        assert_eq!((l.usual(2, Some(0)), Lanes([(2, [(0, 0); 5])].into()).usual(2, Some(0))), (None, None));
    }

    #[test]
    fn a_lane_prior_is_its_share_of_the_main_lane() {
        let l = Lanes([(1i64, [(25, 0), (100, 0), (0, 0), (0, 0), (50, 0)])].into());
        assert_eq!(lane_prior(Some(&l), 1), [0.25, 1.0, 0.0, 0.0, 0.5]);
        assert_eq!(main_lane(Some(&l), 1), Some(1));
        // Without OP.GG's lane list: the counted games, and a champion nothing knows has no lane.
        let a = lane_prior(Some(&Lanes::default()), 103);
        assert_eq!((a[1], a.iter().copied().fold(0.0, f64::max)), (1.0, 1.0));
        assert_eq!(main_lane(Some(&Lanes::default()), 103), Some(1));
        assert_eq!((lane_prior(Some(&Lanes::default()), 9999), main_lane(None, 9999)), ([0.0; 5], None));
    }

    #[test]
    fn a_champions_lane_share_is_against_the_whole_lane() {
        let l = Lanes([(1i64, [(10, 5), (0, 0), (0, 0), (0, 0), (0, 0)]), (2, [(30, 15), (0, 0), (0, 0), (0, 0), (0, 0)]), (3, [(0, 0); 5])].into());
        assert_eq!((l.share(1, 0), l.share(2, 0)), (0.25, 0.75));
        assert_eq!((l.share(1, 1), l.share(3, 0), l.share(99, 0), l.share(1, 9)), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(Lanes::default().share(1, 0), 0.0);
    }

    /// The total, added up once, and the share built on it give exactly what the old formula gave.
    #[test]
    fn a_lanes_total_and_share_match_the_old_formula() {
        let old = |l: &Lanes, c: i64, lane: usize| {
            let all: i64 = l.0.values().filter_map(|x| x.get(lane)).map(|x| x.0).sum();
            let games = l.0.get(&c).and_then(|x| x.get(lane)).map_or(0, |x| x.0);
            if all <= 0 { 0.0 } else { games as f64 / all as f64 }
        };
        let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        for lane in 0..5 {
            let all: i64 = lanes.0.values().filter_map(|x| x.get(lane)).map(|x| x.0).sum();
            assert_eq!(lanes.total(lane), all, "lane {lane}");
            for c in [AATROX, YASUO, SYLAS, LEE, AHRI, ZED, JINX, THRESH, 9999] {
                assert_eq!(lanes.share(c, lane).to_bits(), old(&lanes, c, lane).to_bits(), "{c} in lane {lane}");
            }
        }
        // A lane out of range and an empty list have no games in them.
        assert_eq!(lanes.total(9), 0);
        assert_eq!(lanes.share(AHRI, 9).to_bits(), old(&lanes, AHRI, 9).to_bits());
        let empty = Lanes::default();
        assert_eq!(empty.total(0), 0);
        assert_eq!(empty.share(1, 0).to_bits(), old(&empty, 1, 0).to_bits());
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
        assert!(!b.banning, "the bans come after it");
        assert_eq!((b.shown, b.act), (266, None), "no entry of your own to declare with");
        assert_eq!(b.banned, [24, 50]);
        assert_eq!(b.taken, [238]);
        assert_eq!(b.wanted, [103]);
    }

    /// You're in cell 0 with a ban and a pick to make, and Ahri as whom you want.
    fn yours(phase: &str, ban: bool, pick: bool) -> Value {
        json!({"localPlayerCellId": 0, "timer": {"phase": phase}, "myTeam": [{"cellId": 0, "championId": 0, "championPickIntent": AHRI}, {"cellId": 1, "championPickIntent": LEE}], "theirTeam": [],
            "actions": [[{"id": 1, "actorCellId": 0, "type": "ban", "completed": false, "isInProgress": ban, "championId": 0}, {"id": 2, "actorCellId": 1, "type": "ban", "completed": false, "isInProgress": true, "championId": ZED}],
                [{"id": 3, "actorCellId": 0, "type": "pick", "completed": false, "isInProgress": pick, "championId": 0}, {"id": 4, "actorCellId": 1, "type": "pick", "completed": false, "isInProgress": true, "championId": LEE}]],
            "bans": {"myTeamBans": [SION], "theirTeamBans": []}})
    }

    #[test]
    fn your_turn_is_only_ever_one_thing_and_never_a_teammates() {
        let is = |phase: &str, ban, pick| turn(&yours(phase, ban, pick)).map(|(a, v)| (a, v["id"].as_i64().unwrap()));
        assert_eq!(is("PLANNING", false, false), Some((Act::Declare, 3)));
        assert_eq!((is("BAN_PICK", true, false), is("BAN_PICK", false, true)), (Some((Act::Ban, 1)), Some((Act::Lock, 3))));
        assert_eq!([is("BAN_PICK", false, false), is("FINALIZATION", true, true), is("", true, true)], [None; 3]);
        let mut s = yours("BAN_PICK", true, false);
        s["actions"][0][0]["completed"] = json!(true);
        assert_eq!(turn(&s), None, "you've banned");
        assert!(board(&yours("BAN_PICK", false, false)).banning, "your ban is still to come");
    }

    #[test]
    fn what_stands_in_the_way_of_a_ban_and_of_a_pick() {
        use Snag::*;
        let mut b = board(&yours("BAN_PICK", true, false));
        b.taken.push(JINX);
        assert_eq!((b.shown, &b.aimed[..]), (AHRI, &[ZED][..]));
        let own = [AHRI, LEE, SION, JINX];
        let is = |act, c| b.snag(act, c, Some(&own));
        assert_eq!([SION, JINX, LEE, AHRI, ZED, YASUO].map(|c| is(Act::Ban, c)), [Some(Banned), Some(Taken), Some(Wanted), Some(Yours), Some(Twice), None], "you can ban whom you don't own");
        for act in [Act::Declare, Act::Lock] { assert_eq!([SION, JINX, LEE, AHRI, ZED].map(|c| is(act, c)), [Some(Banned), Some(Taken), Some(Wanted), None, Some(NotOwned)]) }
        assert_eq!(b.snag(Act::Lock, YASUO, None), None, "League hasn't said whom you own");
        assert_eq!([Banned, Taken, NotOwned, Wanted, Yours, Twice].map(|s| (s.stops(Act::Ban), s.stops(Act::Lock))), [(true, true), (true, true), (true, true), (true, false), (false, false), (false, false)]);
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
    fn locked_teammates_bring_their_lane_and_never_yours() {
        let s = json!({
            "localPlayerCellId": 0,
            "timer": {"phase": "BAN_PICK"},
            "myTeam": [
                {"cellId": 0, "championId": 266, "assignedPosition": "TOP"},
                {"cellId": 1, "championId": 103, "assignedPosition": "MIDDLE"},
                {"cellId": 2, "championId": 64, "assignedPosition": "JUNGLE"},
                {"cellId": 3, "championId": 222, "assignedPosition": ""},
                {"cellId": 4, "championId": 0, "assignedPosition": "BOTTOM"},
            ],
            "theirTeam": [],
            "actions": [
                [{"actorCellId": 1, "type": "pick", "completed": true, "championId": 103}],
                [{"actorCellId": 2, "type": "pick", "completed": true, "championId": 64}],
                [{"actorCellId": 4, "type": "pick", "completed": false, "championId": 412}],
            ],
            "bans": {"myTeamBans": [], "theirTeamBans": []},
        });
        let b = board(&s);
        assert_eq!(b.roles, [(103, 1), (64, 2)], "locked teammates with a named lane; never you, none where League names none, none while only hovering");
        assert_eq!(b.allies, [103, 64]);
        assert_eq!(b.spots, [(103, 1), (64, 2), (412, 3)], "one who only hovers has a place in the team too");
    }

    #[test]
    fn the_enemies_stand_from_top_to_support_however_they_picked() {
        let sit = |all: &[i64], known| seated(all, known, &real());
        assert_eq!(sit(&[AATROX, JINX, LEE], None), [AATROX, LEE, JINX], "the third to pick is the jungler");
        assert_eq!(sit(&[JINX, THRESH, LEE, AATROX, ZED], None), [AATROX, LEE, ZED, JINX, THRESH]);
        // Sion could be the jungler, until Lee Sin shows up: then he's top.
        assert_eq!((sit(&[AHRI, SION], None), sit(&[AHRI, SION, LEE], None)), (vec![SION, AHRI], vec![SION, LEE, AHRI]));
        // The one you say is in your lane is.
        assert_eq!(sit(&[YASUO, ZED], Some((ZED, 0))), [ZED, YASUO]);
        assert!(sit(&[], None).is_empty());
        assert_eq!(seats(&[JINX, LEE], None, &real()), [0, LEE, 0, JINX, 0], "each at once where they'll be when all five are there");
    }

    #[test]
    fn your_teammates_leave_your_place_free_and_the_empty_ones_open() {
        let spots = [(THRESH, 4), (LEE, 2), (SION, 0)];
        assert_eq!(beside(&[SION, THRESH, LEE], &spots, 2), [SION, LEE, 0, 0, THRESH]);
        assert_eq!(beside(&[], &[], 2), [0; 5]);
        assert_eq!(beside(&[SION, LEE], &[], 0), [0, SION, LEE, 0, 0], "a custom game, where nobody has a lane");
        assert_eq!(beside(&[SION, THRESH, LEE], &spots, 0), [0, LEE, SION, 0, THRESH], "you swapped with the top laner, and League doesn't know yet");
        // One teammate who hovers Thresh and wanted Swain.
        assert_eq!(beside(&[SWAIN, THRESH], &[(THRESH, 4), (SWAIN, 4)], 2), [0, 0, 0, 0, THRESH]);
        assert_eq!((0..5).map(|p| place(lane(lane_at(p)).unwrap())).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }

    /// Every seat of the 90 teams, and how often the one with the outline sits in your lane.
    #[test]
    fn most_enemies_sit_where_they_really_played() {
        let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&v["lanes"].to_string()).unwrap();
        let teams: Vec<[i64; 5]> = serde_json::from_value(v["teams"].clone()).unwrap();
        let (mut right, mut agree) = (0, 0);
        for t in &teams {
            let row = seated(t, None, &lanes);
            right += (0..5).filter(|&l| row[place(l)] == t[l]).count();
            for l in 0..5 { let odds = chances(t, l, &lanes); agree += (row[place(l)] == t[(0..5).max_by(|&a, &b| odds[a].total_cmp(&odds[b])).unwrap()]) as i32 }
        }
        assert!(right >= 404 && agree >= 440, "{right} {agree}");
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
