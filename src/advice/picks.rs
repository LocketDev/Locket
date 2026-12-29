//! Which of your champions to pick, and what to ban (F6, F9). No network and no files here.

use crate::history::Killer;
use crate::draft::Lanes;
use crate::matchup::{self, Matchup, Verdict};
use std::collections::{HashMap, HashSet};

/// Champion → its results in your lane: (enemy, games, wins), the wins being that champion's.
pub type Tables = HashMap<i64, Vec<(i64, i64, i64)>>;

/// Below this many games a table is too thin to rate how safe a blind pick is.
const ENOUGH_BLIND: i64 = 30_000;
/// An opponent needs this share of a lane's games to be named a common fear.
const COMMON: f64 = 0.03;
/// A spread this wide means the champion depends on its matchup.
const LATE_SPREAD: f64 = 2.2;
/// How much safer another champion must be before suggesting it instead.
const SAFER: f64 = 0.10;
/// F4's Hard cutoff.
const HARD_BELOW: f64 = 0.48;
/// F9 shows at most this many bans.
const MAX_BANS: usize = 3;

/// How a champion does when picked before the enemy laner is known.
#[derive(Clone, Debug, PartialEq)]
pub struct Blind { /** Chance of a Hard lane, 0 to 1. */ pub chance: f64, /** How much its matchups differ, in points: 1.7 is typical. */ pub spread: f64, /** Common and Hard, the worst first; two at most. */ pub fears: Vec<i64> }

/// One of your champions. `matchup` is set when the enemy laner is known, `blind` when not.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub champion: i64, pub matchup: Option<Matchup>, pub blind: Option<Blind> }

#[derive(Clone, Debug, PartialEq)]
pub enum Why { /** Your lane opponent, killing you this often per game before 14 minutes, against your usual. */ KillsYou { deaths: f64, usual: f64 }, /** The same from outside your lane. */ GanksYou { deaths: f64, usual: f64 }, /** They beat you in `lost` of `games`. */ BeatYou { lost: u32, games: u32 }, /** Hard for this champion of yours, and common. */ HardFor(i64), /** Wins more than its share in this lane, and common: where none of your champions tells what's hard. */ Strong { rate: f64 } }

#[derive(Clone, Debug, PartialEq)]
pub struct Ban { pub champion: i64, pub why: Why }

fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t) * (-x * x).exp();
    if x < 0.0 { -y } else { y }
}

fn normal_below(z: f64) -> f64 { 0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2)) }

fn lane_total(lanes: &Lanes, lane: usize) -> f64 { lanes.total(lane) as f64 }

fn share_of(enemy: i64, lane: usize, lanes: &Lanes, total: f64) -> f64 {
    if total <= 0.0 { return 0.0 }
    lanes.0.get(&enemy).and_then(|l| l.get(lane)).map_or(0.0, |x| x.0 as f64 / total)
}

/// How likely a Hard lane is when this champion is picked before the enemy is known (F6).
pub fn blind(champion: i64, lane: usize, table: &[(i64, i64, i64)], lanes: &Lanes) -> Option<Blind> {
    if table.iter().map(|x| x.1).sum::<i64>() < ENOUGH_BLIND { return None }
    let mine = lanes.win_rate(champion, lane)?;
    struct Row { enemy: i64, games: i64, wins: i64, theirs: f64, expected: f64, weight: f64, share: f64 }
    let total = lane_total(lanes, lane);
    let mut rows = Vec::new();
    for &(enemy, games, wins) in table {
        let Some(theirs) = lanes.win_rate(enemy, lane) else { continue };
        let weight = lanes.0.get(&enemy).map_or(0, |l| l[lane].0);
        if games <= 0 || weight <= 0 { continue }
        let expected = matchup::expected(Some(mine), Some(theirs));
        rows.push(Row { enemy, games, wins, theirs, expected, weight: weight as f64, share: weight as f64 / total });
    }
    let weight: f64 = rows.iter().map(|r| r.weight).sum();
    if weight <= 0.0 { return None }
    let rate = |r: &Row| r.wins as f64 / r.games as f64;
    let mean = rows.iter().map(|r| r.weight * (rate(r) - r.expected)).sum::<f64>() / weight;
    let off2 = rows.iter().map(|r| { let off = rate(r) - r.expected - mean; r.weight * off * off }).sum::<f64>() / weight;
    let luck2 = rows.iter().map(|r| r.weight * r.expected * (1.0 - r.expected) / r.games as f64).sum::<f64>() / weight;
    let spread = (off2 - luck2).max(0.0).sqrt() * 100.0;
    let chance = if spread <= 0.0 { if mine < HARD_BELOW { 1.0 } else { 0.0 } } else { normal_below((HARD_BELOW - mine) / (spread / 100.0)) };
    let mut fears: Vec<(i64, f64)> = rows.iter().filter(|r| r.share >= COMMON).filter_map(|r| {
        let verdict = Matchup::new(r.games, r.wins, Some(mine), Some(r.theirs)).verdict;
        let adjusted = matchup::adjusted(r.games, r.wins, Some(mine), Some(r.theirs));
        (verdict == Some(Verdict::Hard)).then(|| (r.enemy, r.share * (0.5 - adjusted)))
    }).collect();
    fears.sort_by(|a, b| b.1.total_cmp(&a.1));
    fears.truncate(2);
    Some(Blind { chance, spread, fears: fears.into_iter().map(|f| f.0).collect() })
}

/// Whom you'd least like to meet with this champion: how often they're met times how badly it goes. The hardest first.
pub fn hardest(champion: i64, lane: usize, table: &[(i64, i64, i64)], lanes: &Lanes, n: usize) -> Vec<(i64, i64, i64)> {
    let mine = lanes.win_rate(champion, lane);
    let total = lane_total(lanes, lane);
    let mut all: Vec<_> = table.iter().filter(|t| t.1 >= 30).filter_map(|&t| {
        let cost = share_of(t.0, lane, lanes, total) * (0.5 - matchup::adjusted(t.1, t.2, mine, lanes.win_rate(t.0, lane)));
        (cost > 0.0).then_some((t, cost))
    }).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.truncate(n);
    let mut all: Vec<_> = all.into_iter().map(|a| a.0).collect();
    all.sort_by(|a, b| rate(a).total_cmp(&rate(b)));
    all
}

/// The best and the hardest matchups of a champion, among those with enough games to say so.
pub fn extremes(table: &[(i64, i64, i64)], n: usize) -> [Vec<(i64, i64, i64)>; 2] {
    let mut all: Vec<_> = table.iter().copied().filter(|t| t.1 >= 500).collect();
    all.sort_by(|a, b| rate(b).total_cmp(&rate(a)));
    if all.len() < 2 * n { return Default::default() }
    [all[..n].to_vec(), all.iter().rev().take(n).copied().collect()]
}

fn rate(t: &(i64, i64, i64)) -> f64 { t.2 as f64 / t.1.max(1) as f64 }

/// A champion is met in one of this many games in a lane.
pub fn met(champion: i64, lane: usize, lanes: &Lanes) -> Option<i64> {
    let share = lanes.share(champion, lane);
    (share > 0.001).then(|| (1.0 / share).round() as i64)
}

/// Your champions into a known enemy laner: best adjusted win rate first (F6).
pub fn against(pool: &[i64], enemy: i64, lane: usize, tables: &Tables, lanes: &Lanes) -> Vec<Choice> {
    let theirs = lanes.win_rate(enemy, lane);
    let (mut rated, mut unrated) = (Vec::new(), Vec::new());
    for &champion in pool {
        let mine = lanes.win_rate(champion, lane);
        let entry = tables.get(&champion).and_then(|t| t.iter().find(|x| x.0 == enemy)).copied();
        let choice = Choice { champion, matchup: entry.map(|(_, games, wins)| Matchup::new(games, wins, mine, theirs)), blind: None };
        match (entry, &choice.matchup) {
            (Some((_, games, wins)), Some(m)) if m.verdict.is_some() => {
                rated.push((choice, matchup::adjusted(games, wins, mine, theirs), games));
            }
            _ => unrated.push(choice),
        }
    }
    rated.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
    let mut out: Vec<Choice> = rated.into_iter().map(|x| x.0).collect();
    out.extend(unrated);
    out
}

/// Your champions before the enemy laner is known: lowest chance of a Hard lane first (F6).
pub fn early(pool: &[i64], lane: usize, tables: &Tables, lanes: &Lanes) -> Vec<Choice> {
    let (mut rated, mut unrated) = (Vec::new(), Vec::new());
    for &champion in pool {
        let blind = tables.get(&champion).and_then(|t| blind(champion, lane, t, lanes));
        let choice = Choice { champion, matchup: None, blind };
        if choice.blind.is_some() { rated.push(choice) } else { unrated.push(choice) }
    }
    rated.sort_by(|a, b| a.blind.as_ref().unwrap().chance.total_cmp(&b.blind.as_ref().unwrap().chance));
    rated.extend(unrated);
    rated
}

/// How a champion does in this lane, on average over whoever may turn up there.
fn usual(champion: i64, lane: usize, table: &[(i64, i64, i64)], lanes: &Lanes) -> Option<f64> {
    let mine = lanes.win_rate(champion, lane)?;
    let total = lane_total(lanes, lane);
    let (sum, all) = table.iter().fold((0.0, 0.0), |(sum, all), &(enemy, games, wins)| {
        let often = share_of(enemy, lane, lanes, total);
        (sum + often * matchup::adjusted(games, wins, Some(mine), lanes.win_rate(enemy, lane)), all + often)
    });
    (all > 0.0).then(|| sum / all)
}

/// The win rate to expect while it isn't clear who the enemy laner is (F6): every enemy counts for as much as they're
/// likely to be the one, and someone who hasn't picked yet for the rest.
pub fn weighed(champion: i64, chances: &[(i64, f64)], lane: usize, tables: &Tables, lanes: &Lanes) -> Option<f64> {
    let table = tables.get(&champion)?;
    let (usual, mine) = (usual(champion, lane, table, lanes)?, lanes.win_rate(champion, lane));
    let into = |enemy: i64| { let (games, wins) = table.iter().find(|x| x.0 == enemy).map_or((0, 0), |x| (x.1, x.2)); matchup::adjusted(games, wins, mine, lanes.win_rate(enemy, lane).or(mine)) };
    let known: f64 = chances.iter().map(|c| c.1).sum();
    Some(chances.iter().map(|&(enemy, chance)| chance * into(enemy)).sum::<f64>() + (1.0 - known).max(0.0) * usual)
}

/// One champion for your lane in this draft: the chance to win, and what speaks for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Odds { pub champion: i64, pub chance: f64, /** Into the enemy laner, once that's clear. */ pub matchup: Option<Matchup>, /** The teammate it goes best with, if that's worth a point or more. */ pub with: Option<With> }

#[derive(Clone, Debug, PartialEq)]
pub struct With { pub ally: i64, pub games: i64, pub wins: i64 }

/// What the draft knows, for ranking every champion of the role against both teams.
pub struct Facing<'a> {
    pub lane: usize,
    pub lanes: &'a Lanes,
    /// Own tables: a candidate's own where saved, and each possible laner's, turned round.
    pub tables: &'a Tables,
    /// The enemy laner, once it's clear.
    pub laner: Option<i64>,
    /// Every possible laner with his chance; the known one has 1.
    pub chances: &'a [(i64, f64)],
    /// Every locked enemy.
    pub foes: &'a [i64],
    /// Locked teammates with their lane.
    pub mates: &'a [(i64, usize)],
    /// Each teammate's commonest partners in this lane: (partner, games, wins), the wins the pair's.
    pub pairs: &'a HashMap<i64, Vec<(i64, i64, i64)>>,
}

fn logit(p: f64) -> f64 { let p = p.clamp(1e-9, 1.0 - 1e-9); (p / (1.0 - p)).ln() }

/// A champion's rate in a lane, pulled towards even so that small samples don't shout.
fn smoothed(lanes: &Lanes, champion: i64, lane: usize) -> Option<f64> {
    let (games, wins) = lanes.0.get(&champion)?[lane];
    (games > 0).then(|| (wins as f64 + 375.0) / (games as f64 + 750.0))
}

/// A candidate's games and wins into an enemy: its own table where saved, else the enemy's turned round.
fn row(tables: &Tables, champion: i64, enemy: i64) -> Option<(i64, i64)> {
    if let Some(&(_, games, wins)) = tables.get(&champion).and_then(|t| t.iter().find(|x| x.0 == enemy)) { return Some((games, wins)) }
    tables.get(&enemy).and_then(|t| t.iter().find(|x| x.0 == champion)).map(|&(_, games, wins)| (games, games - wins))
}

/// Every candidate for the lane, best first, ties by champion id. Under 100 games in the lane gets no Odds.
pub fn odds(candidates: &[i64], f: &Facing) -> Vec<Odds> {
    let mut out = Vec::new();
    for &c in candidates {
        let Some(mine) = smoothed(f.lanes, c, f.lane) else { continue };
        if f.lanes.0.get(&c).map_or(0, |l| l[f.lane].0) < 100 { continue }
        let mut score = logit(mine);
        // Teammates lift everyone equally, enemies lower everyone equally.
        for &(t, tl) in f.mates { if let Some(s) = smoothed(f.lanes, t, tl) { score += logit(s) } }
        for &e in f.foes {
            let el = if Some(e) == f.laner { Some(f.lane) } else { f.lanes.usual(e, None).map(|u| u.0) };
            if let Some(s) = el.and_then(|l| smoothed(f.lanes, e, l)) { score -= logit(s) }
        }
        // The matchup into each possible laner, weighed by how likely they are.
        for &(e, chance) in f.chances {
            if chance <= 0.0 { continue }
            let Some(theirs) = smoothed(f.lanes, e, f.lane) else { continue };
            let Some((games, wins)) = row(f.tables, c, e) else { continue };
            score += chance * (logit(matchup::adjusted(games, wins, Some(mine), Some(theirs))) - logit(matchup::expected(Some(mine), Some(theirs))));
        }
        // Its word comes from the same rates as everywhere else.
        let matchup = f.laner.and_then(|e| row(f.tables, c, e).map(|(games, wins)| Matchup::new(games, wins, f.lanes.win_rate(c, f.lane), f.lanes.win_rate(e, f.lane))));
        // The teammates it goes best with.
        let mut with: Option<(f64, With)> = None;
        for &(t, tl) in f.mates {
            let Some(rows) = f.pairs.get(&t) else { continue };
            let Some(&(_, games, wins)) = rows.iter().find(|r| r.0 == c) else { continue };
            let Some(theirs) = smoothed(f.lanes, t, tl) else { continue };
            let expected = mine + theirs - 0.5;
            let adjusted = (wins as f64 + 2100.0 * expected) / (games as f64 + 2100.0);
            score += logit(adjusted) - logit(expected);
            if with.as_ref().is_none_or(|(edge, _)| adjusted - expected > *edge) { with = Some((adjusted - expected, With { ally: t, games, wins })) }
        }
        out.push(Odds { champion: c, chance: 1.0 / (1.0 + (-score).exp()), matchup, with: with.and_then(|(edge, w)| (edge >= 0.01).then_some(w)) });
    }
    out.sort_by(|a, b| b.chance.total_cmp(&a.chance).then(a.champion.cmp(&b.champion)));
    out
}

/// Champions you know come first (F6): an unfamiliar one loses up to ten points of win rate, as in `design/ui.html`.
/// `score` is the adjusted win rate, or the same scale for an early pick. Unrated ones stay last.
pub fn known_first(list: &mut [Choice], games: &HashMap<i64, i64>, score: &dyn Fn(&Choice) -> Option<f64>) {
    if games.is_empty() { return }
    let rank = |c: &Choice| score(c).map_or(f64::NEG_INFINITY, |s| s - 0.1 * (1.0 - games.get(&c.champion).copied().unwrap_or(0).min(20) as f64 / 20.0));
    list.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
}

/// The safer champion to take later, if this one depends on its matchup (F6).
pub fn late_pick(choice: &Choice, all: &[Choice]) -> Option<i64> {
    let blind = choice.blind.as_ref()?;
    if blind.spread < LATE_SPREAD { return None }
    let safest = all.iter().filter(|c| c.champion != choice.champion)
        .filter_map(|c| c.blind.as_ref().map(|b| (c.champion, b.chance)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (blind.chance - safest.1 >= SAFER - 1e-12).then_some(safest.0)
}

/// What to pick in a lane you have no champion for: those you know that others really play there, the most played first,
/// then the ones that win most among the common ones.
pub fn fill(lane: usize, games: &HashMap<i64, i64>, lanes: &Lanes, can: &dyn Fn(i64) -> bool, n: usize) -> Vec<i64> {
    let here = |c: i64| lanes.0.get(&c).map_or(0.0, |l| l[lane].0 as f64 / l.iter().map(|x| x.0).sum::<i64>().max(1) as f64);
    let mut all: Vec<i64> = games.iter().filter(|&(&c, &g)| g >= KNOWN && here(c) >= 0.1 && can(c)).map(|g| *g.0).collect();
    all.sort_by_key(|c| (std::cmp::Reverse(games[c]), *c));
    for (c, _) in strong(lane, lanes) { if can(c) && !all.contains(&c) { all.push(c) } }
    all.truncate(n);
    all
}

/// About this many games and you know a champion.
const KNOWN: i64 = 5;

/// The common champions of a lane that win more than half, the best first.
fn strong(lane: usize, lanes: &Lanes) -> Vec<(i64, f64)> {
    let total = lane_total(lanes, lane);
    let mut all: Vec<(i64, f64)> = lanes.0.keys().filter(|&&c| share_of(c, lane, lanes, total) >= COMMON).filter_map(|&c| Some((c, lanes.win_rate(c, lane)?))).filter(|c| c.1 > 0.5).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// Bans for a lane you have no champion for. Your own losses there still come first.
pub fn fill_bans(mut bans: Vec<Ban>, lane: usize, lanes: &Lanes, skip: &[i64]) -> Vec<Ban> {
    for (champion, rate) in strong(lane, lanes) {
        if bans.len() >= MAX_BANS { break }
        if !skip.contains(&champion) && !bans.iter().any(|b| b.champion == champion) { bans.push(Ban { champion, why: Why::Strong { rate } }) }
    }
    bans
}

/// What to ban, from your own losses first, then matchups (F9).
pub fn bans(hovered: i64, pool: &[i64], lane: usize, tables: &Tables, lanes: &Lanes, beaten_by: &[(i64, u32, u32)], killers: &[Killer], skip: &[i64]) -> Vec<Ban> {
    let total = lane_total(lanes, lane);
    let blocked = |c: i64| skip.contains(&c) || (hovered != 0 && c == hovered);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    // How a lane went says more about one enemy than who won with nine others playing.
    for k in killers {
        if out.len() == MAX_BANS { break }
        if blocked(k.champion) || !seen.insert(k.champion) { continue }
        let (deaths, usual) = (k.deaths, k.usual);
        out.push(Ban { champion: k.champion, why: if k.laner { Why::KillsYou { deaths, usual } } else { Why::GanksYou { deaths, usual } } });
    }
    let mut yours: Vec<_> = beaten_by.iter().copied().filter(|&(_, lost, games)| lost >= 2 && lost as u64 * 2 > games as u64).collect();
    yours.sort_by(|a, b| b.1.cmp(&a.1));
    for (enemy, lost, games) in yours {
        if out.len() == MAX_BANS { break }
        if blocked(enemy) || !seen.insert(enemy) { continue }
        out.push(Ban { champion: enemy, why: Why::BeatYou { lost, games } });
    }
    if out.len() == MAX_BANS { return out }
    let share = |enemy: i64| share_of(enemy, lane, lanes, total);
    let mut found: Vec<(i64, f64, i64, f64)> = Vec::new(); // enemy, score, worst champion, worst value
    let mut at: HashMap<i64, usize> = HashMap::new();
    // For the champion you're on, else for all of yours together.
    let one = [hovered];
    let champs: Vec<i64> = if hovered != 0 { &one[..] } else { pool }.iter().copied().filter(|c| tables.get(c).is_some_and(|t| !t.is_empty())).collect();
    for &c in &champs {
        let mine = lanes.win_rate(c, lane);
        for &(enemy, games, wins) in &tables[&c] {
            if blocked(enemy) || seen.contains(&enemy) { continue }
            let theirs = lanes.win_rate(enemy, lane);
            if Matchup::new(games, wins, mine, theirs).verdict != Some(Verdict::Hard) { continue }
            let value = 0.5 - matchup::adjusted(games, wins, mine, theirs);
            let score = share(enemy) * value;
            match at.get(&enemy).copied() {
                Some(i) => {
                    found[i].1 += score;
                    if value > found[i].3 { found[i].2 = c; found[i].3 = value }
                }
                None => { at.insert(enemy, found.len()); found.push((enemy, score, c, value)); }
            }
        }
    }
    found.retain(|f| f.1 > 0.0); // Nobody plays it here, so a ban would be wasted.
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.extend(found.into_iter().take(MAX_BANS - out.len()).map(|(enemy, _, who, _)| Ban { champion: enemy, why: Why::HardFor(who) }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::lane;

    const MID: usize = 1;

    fn lanes_mid(rows: &[(i64, i64, i64)]) -> Lanes {
        Lanes(rows.iter().map(|&(c, g, w)| {
            let mut a = [(0, 0); 5];
            a[MID] = (g, w);
            (c, a)
        }).collect())
    }

    fn tables_mid(rows: &[(i64, Vec<(i64, i64, i64)>)]) -> Tables { rows.iter().cloned().collect() }

    #[test]
    fn whom_to_fear_weighs_how_often_you_meet_them() {
        let lanes = lanes_mid(&[(1, 1000, 500), (2, 6000, 3000), (3, 200, 100), (4, 2800, 1400)]);
        // The rare one is the worst lane, but the common one costs more games.
        let table = [(2, 4000, 1800), (3, 4000, 1600), (4, 4000, 2200)];
        assert_eq!(hardest(1, MID, &table, &lanes, 1), [(2, 4000, 1800)]);
        assert_eq!(hardest(1, MID, &table, &lanes, 4), [(3, 4000, 1600), (2, 4000, 1800)], "shown the hardest first, without the good ones");
        assert_eq!((met(4, MID, &lanes), met(99, MID, &lanes)), (Some(4), None));
        assert_eq!(extremes(&table, 1), [vec![(4, 4000, 2200)], vec![(3, 4000, 1600)]]);
        assert_eq!(extremes(&table, 2), [vec![], vec![]], "three can't be two best and two worst");
    }

    #[test]
    fn a_champion_you_know_beats_a_slightly_better_stranger() {
        let score = |c: &Choice| c.blind.as_ref().map(|b| 1.0 - b.chance / 2.0);
        let order = |games: &[(i64, i64)]| { let mut l = vec![choice(1, 0.10, 1.0), choice(2, 0.15, 1.0), choice(3, 0.60, 1.0)]; known_first(&mut l, &games.iter().copied().collect(), &score); l.iter().map(|c| c.champion).collect::<Vec<_>>() };
        assert_eq!(order(&[]), [1, 2, 3], "nothing known about the player: as rated");
        assert_eq!(order(&[(2, 140), (3, 140)]), [2, 1, 3], "knowing it doesn't save a bad pick");
        assert_eq!(order(&[(1, 20), (2, 900)]), [1, 2, 3], "past twenty games it no longer matters");
    }

    fn choice(champion: i64, chance: f64, spread: f64) -> Choice {
        Choice { champion, matchup: None, blind: Some(Blind { chance, spread, fears: vec![] }) }
    }

    #[test]
    fn blind_needs_enough_games_and_a_lane_win_rate() {
        let lanes = lanes_mid(&[(1, 100_000, 50_000), (2, 100_000, 50_000)]);
        assert!(blind(1, MID, &[(2, 29_999, 15_000)], &lanes).is_none());
        let b = blind(1, MID, &[(2, 30_000, 15_000)], &lanes).unwrap();
        assert_eq!((b.spread, b.chance), (0.0, 0.0));
        assert!(blind(99, MID, &[(2, 30_000, 15_000)], &lanes).is_none());
        // All opponents missing from the lane list leave no weights to average.
        let empty = lanes_mid(&[(1, 100_000, 50_000)]);
        assert!(blind(1, MID, &[(2, 30_000, 15_000)], &empty).is_none());
        // A zero-game row is ignored rather than dividing by zero.
        let both = lanes_mid(&[(1, 100_000, 50_000), (2, 100_000, 50_000), (3, 100_000, 50_000)]);
        let b = blind(1, MID, &[(2, 0, 0), (3, 30_000, 15_000)], &both).unwrap();
        assert!(b.spread.is_finite() && b.chance.is_finite());
    }

    #[test]
    fn blind_weights_by_pick_share_and_centres_off() {
        let lanes = lanes_mid(&[
            (1, 100_000, 50_000), // mine 50%
            (2, 30_000, 15_000), (3, 10_000, 5_000),
        ]);
        let table = [(2, 20_000, 12_000), (3, 10_000, 3_000), (4, 50_000, 0)];
        let b = blind(1, MID, &table, &lanes).unwrap();
        assert!((b.spread - 12.984).abs() < 0.01, "{b:?}");
        assert!((b.chance - 0.4388).abs() < 0.001, "{b:?}");
    }

    #[test]
    fn blind_chance_is_zero_without_spread_and_uses_the_normal_curve() {
        assert!((normal_below(0.0) - 0.5).abs() < 1e-9);
        assert!((normal_below(1.96) - 0.975).abs() < 1e-4);
        assert!((normal_below(-1.96) - 0.025).abs() < 1e-4);
        let lanes = lanes_mid(&[
            (1, 100_000, 40_000), // 40%
            (2, 100_000, 50_000), // 50%
            (3, 100_000, 50_000),
            (4, 100_000, 50_000),
        ]);
        // All offs are equal, so centring gives 0 spread: each is a point mass at its win rate.
        let low = blind(1, MID, &[(2, 30_000, 12_000)], &lanes).unwrap();
        assert_eq!((low.spread, low.chance), (0.0, 1.0));
        let high = blind(3, MID, &[(4, 30_000, 15_000)], &lanes).unwrap();
        assert_eq!((high.spread, high.chance), (0.0, 0.0));
        let at = blind(2, MID, &[(3, 30_000, 15_000)], &lanes).unwrap();
        assert_eq!((at.spread, at.chance), (0.0, 0.0));
    }

    #[test]
    fn blind_names_common_hard_fears_worst_first_and_at_most_two() {
        let lanes = lanes_mid(&[
            (1, 133_000, 66_500), // 50%
            (10, 20_000, 10_000), (11, 10_000, 5_000), (12, 12_000, 6_000),
            (13, 5_000, 2_500), (14, 20_000, 10_000),
        ]); // 200,000 games in mid
        let table = [
            (10, 20_000, 6_000), // common, very hard
            (11, 10_000, 3_500), // less common, hard
            (12, 12_000, 4_320), // commoner than 11 and hard: ranks above it
            (13, 5_000, 500),    // hard but only 2.5%, not common
            (14, 10_000, 5_000), // common but Even
        ];
        let b = blind(1, MID, &table, &lanes).unwrap();
        assert_eq!(b.fears, vec![10, 12]);

        let edge = lanes_mid(&[(1, 97_000, 48_500), (20, 3_000, 1_500)]);
        let b = blind(1, MID, &[(20, 30_000, 0)], &edge).unwrap();
        assert_eq!(b.fears, vec![20]); // exactly 3% is common
    }

    #[test]
    fn against_sorts_by_adjusted_then_games_and_puts_unrated_last() {
        let lanes = lanes_mid(&[
            (99, 100_000, 50_000),
            (1, 100_000, 50_000), (2, 100_000, 50_000), (3, 100_000, 50_000),
            (4, 100_000, 50_000), (5, 100_000, 50_000),
        ]);
        let tables = tables_mid(&[
            (1, vec![(99, 3_000, 1_500)]), // 50%, 3,000 games
            (2, vec![(99, 1_000, 500)]),   // 50%, 1,000 games
            (3, vec![(99, 1_000, 600)]),   // Good
            (4, vec![(99, 90, 90)]),       // under 100 games: no verdict
            // 5: no table at all
            (6, vec![(99, 500, 200)]),     // Hard
        ]);
        let got = against(&[1, 2, 3, 4, 5, 6], 99, MID, &tables, &lanes);
        assert_eq!(got.iter().map(|c| c.champion).collect::<Vec<_>>(), vec![3, 1, 2, 6, 4, 5]);
        assert!(got.iter().all(|c| c.blind.is_none() && c.matchup.is_some() || c.champion == 5));
        assert_eq!(got.iter().find(|c| c.champion == 4).unwrap().matchup.unwrap().verdict, None);
        assert_eq!(got.iter().find(|c| c.champion == 5).unwrap().matchup, None);
        assert_eq!(got.iter().find(|c| c.champion == 6).unwrap().matchup.unwrap().verdict, Some(Verdict::Hard));
        assert!(against(&[], 99, MID, &tables, &lanes).is_empty());
        let got = against(&[3, 2], 99, MID, &Tables::default(), &lanes);
        assert_eq!(got.iter().map(|c| c.champion).collect::<Vec<_>>(), vec![3, 2]);
        assert!(got.iter().all(|c| c.matchup.is_none()));
    }

    #[test]
    fn early_puts_the_lowest_hard_chance_first_and_unrated_last_in_pool_order() {
        let lanes = lanes_mid(&[
            (1, 100_000, 40_000), // 40%: chance 1
            (2, 100_000, 50_000), // 50%: chance 0
            (3, 100_000, 45_000), // 45%: chance 1
            (4, 100_000, 50_000),
            (5, 100_000, 50_000),
            (99, 100_000, 50_000),
        ]);
        let good = vec![(99, 30_000, 15_000)];
        let tables = tables_mid(&[
            (1, good.clone()),
            (2, good.clone()),
            (3, good),
            (4, vec![(99, 29_999, 15_000)]), // under 30,000 games: unrated
            // 5: no table: unrated
            // 6: table but no lane win rate: unrated
            (6, vec![(99, 30_000, 15_000)]),
        ]);
        let got = early(&[1, 2, 3, 4, 5, 6], MID, &tables, &lanes);
        assert_eq!(got.iter().map(|c| c.champion).collect::<Vec<_>>(), vec![2, 1, 3, 4, 5, 6]);
        assert_eq!(got[0].blind.as_ref().unwrap().chance, 0.0);
        assert_eq!(got[1].blind.as_ref().unwrap().chance, 1.0);
        assert_eq!(got[5].blind, None);
        assert_eq!(got[0].matchup, None);
        assert!(early(&[], MID, &tables, &lanes).is_empty());
    }

    #[test]
    fn late_pick_suggests_the_safest_champion_when_this_one_depends_on_matchup() {
        let risky = choice(10, 0.50, 2.2);
        let all = vec![
            risky.clone(),
            choice(20, 0.45, 1.0),
            choice(30, 0.40, 1.0),
            choice(31, 0.30, 9.0),
            Choice { champion: 40, matchup: None, blind: None },
        ];
        assert_eq!(late_pick(&risky, &all), Some(31));
        let narrow = vec![risky.clone(), choice(20, 0.45, 1.0), choice(31, 0.41, 1.0)];
        assert_eq!(late_pick(&risky, &narrow), None); // 0.09 safer is not clear enough
        let only_self = vec![risky.clone()];
        assert_eq!(late_pick(&risky, &only_self), None);
        let steady = choice(10, 0.50, 2.19);
        assert_eq!(late_pick(&steady, &all), None);
        let no_rating = Choice { champion: 10, matchup: None, blind: None };
        assert_eq!(late_pick(&no_rating, &all), None);
        let all_risky = vec![risky.clone(), choice(20, 0.50, 1.0)];
        assert_eq!(late_pick(&risky, &all_risky), None);
    }

    #[test]
    fn bans_start_with_your_own_losses_filtered_sorted_and_capped() {
        let beaten_by = [
            (10, 3, 4), (11, 2, 3), (12, 2, 4), (13, 1, 3),
            (14, 4, 5), (15, 2, 5), (10, 5, 6),
        ];
        let got = bans(0, &[], MID, &Tables::default(), &Lanes::default(), &beaten_by, &[], &[]);
        assert_eq!(got, vec![
            Ban { champion: 10, why: Why::BeatYou { lost: 5, games: 6 } },
            Ban { champion: 14, why: Why::BeatYou { lost: 4, games: 5 } },
            Ban { champion: 11, why: Why::BeatYou { lost: 2, games: 3 } },
        ]);
    }

    #[test]
    fn bans_respect_skip_hovered_and_never_duplicate() {
        let lanes = lanes_mid(&[
            (1, 100_000, 50_000), (20, 100_000, 50_000), (21, 20_000, 10_000),
            (22, 20_000, 10_000), (23, 20_000, 10_000), (24, 20_000, 10_000),
        ]);
        let tables = tables_mid(&[(
            1,
            vec![
                (20, 1_000, 300), // very common and Hard
                (21, 1_000, 100), // Hard
                (22, 1_000, 200), // Hard
                (23, 1_000, 500), // Even
                (24, 90, 0),      // too few games
                (1, 1_000, 0),    // own hovered champion: never ban it
                (25, 1_000, 0),   // nobody plays it here: never worth a ban
            ],
        )]);
        let beaten_by = [(21, 3, 4), (30, 3, 4), (1, 2, 3)];
        let got = bans(1, &[1], MID, &tables, &lanes, &beaten_by, &[], &[30, 22]);
        assert_eq!(got, vec![
            Ban { champion: 21, why: Why::BeatYou { lost: 3, games: 4 } },
            Ban { champion: 20, why: Why::HardFor(1) },
        ]);
        // 22 is skipped, and 25 has no games in this lane.
        let got = bans(1, &[1], MID, &tables, &lanes, &[], &[], &[30, 22]);
        assert_eq!(got.iter().map(|b| b.champion).collect::<Vec<_>>(), vec![20, 21]);
        // No table for the hovered champion leaves only personal bans.
        let got = bans(99, &[], MID, &tables, &lanes, &beaten_by, &[], &[30]);
        assert_eq!(got, vec![Ban { champion: 21, why: Why::BeatYou { lost: 3, games: 4 } }, Ban { champion: 1, why: Why::BeatYou { lost: 2, games: 3 } }]);
    }

    #[test]
    fn bans_without_hover_average_the_pool_and_name_the_worst_champion() {
        let lanes = lanes_mid(&[
            (1, 100_000, 50_000), (2, 100_000, 50_000), (3, 100_000, 50_000), (4, 100_000, 50_000),
            (10, 100_000, 50_000), (11, 60_000, 30_000), (12, 40_000, 20_000),
        ]);
        let tables = tables_mid(&[
            (1, vec![(10, 1_000, 300), (11, 1_000, 100), (12, 1_000, 500)]),
            (2, vec![(10, 1_000, 400), (11, 1_000, 500), (12, 1_000, 0)]),
            (3, vec![(10, 1_000, 500), (11, 1_000, 350), (12, 1_000, 600)]),
            // 4 has no table and is left out of the pool average.
        ]);
        let got = bans(0, &[1, 2, 3, 4], MID, &tables, &lanes, &[], &[], &[]);
        assert_eq!(got, vec![
            Ban { champion: 11, why: Why::HardFor(1) },
            Ban { champion: 10, why: Why::HardFor(1) },
            Ban { champion: 12, why: Why::HardFor(2) },
        ]);
        assert!(bans(0, &[], MID, &tables, &lanes, &[], &[], &[]).is_empty());
        assert!(bans(0, &[4], MID, &tables, &lanes, &[], &[], &[]).is_empty());
    }

    #[test]
    fn while_its_unclear_every_enemy_counts_for_their_chance() {
        let lanes = lanes_mid(&[(1, 10_000, 5_000), (2, 10_000, 5_000), (3, 10_000, 5_000), (4, 10_000, 5_000)]);
        let flat = |c: i64, wins: [i64; 2]| (c, vec![(3, 100_000, wins[0]), (4, 100_000, wins[1])]);
        // One is great into the likelier enemy and awful into the other; two is a little good into both.
        let tables: Tables = [flat(1, [56_000, 40_000]), flat(2, [51_000, 51_000])].into();
        let best = |chances: &[(i64, f64)]| [1, 2].into_iter().max_by(|&a, &b| { let w = |c| weighed(c, chances, MID, &tables, &lanes).unwrap(); w(a).total_cmp(&w(b)) }).unwrap();
        assert_eq!(best(&[(3, 0.79), (4, 0.01)]), 1, "it's likely enough");
        assert_eq!(best(&[(3, 0.55), (4, 0.45)]), 2, "going by the likeliest alone would say one");
        // Nobody of these is in the lane: what's left is how it does against anyone.
        let anyone = weighed(1, &[], MID, &tables, &lanes).unwrap();
        assert!((anyone - 0.48).abs() < 0.002, "{anyone}");
        // An enemy it has no games against counts as average, and without a table there's nothing to say.
        assert!((weighed(2, &[(2, 1.0)], MID, &tables, &lanes).unwrap() - 0.5).abs() < 0.001);
        assert_eq!(weighed(9, &[(3, 1.0)], MID, &tables, &lanes), None);
    }

    #[test]
    fn real_guides_match_the_spec_spreads() {
        let g: serde_json::Value = serde_json::from_str(include_str!("../../tests/guides.json")).unwrap();
        let d: serde_json::Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
        let lanes = Lanes::load(&d["lanes"].to_string()).unwrap();
        let mid = lane("mid").unwrap();
        let ahri = matchup::Guide::read(&g["ahri-zed"].to_string()).unwrap().counters;
        let yasuo = matchup::Guide::read(&g["yasuo-ahri"].to_string()).unwrap().counters;
        let a = blind(103, mid, &ahri, &lanes).unwrap();
        let y = blind(157, mid, &yasuo, &lanes).unwrap();
        assert!((a.spread - 1.2).abs() < 0.5, "{a:?}");
        assert!((y.spread - 2.6).abs() < 0.5, "{y:?}");
        assert!(y.chance > a.chance, "{y:?} {a:?}");
    }

    #[test]
    fn autofilled_you_get_what_you_know_there_and_then_whats_strong() {
        // 5 is played here only now and then, and 6 is strong but rare.
        let mut lanes = lanes_mid(&[(1, 30_000, 15_600), (2, 30_000, 14_000), (3, 20_000, 10_600), (4, 10_000, 5_100), (5, 9_000, 5_000), (6, 1_000, 700)]);
        lanes.0.get_mut(&5).unwrap()[0] = (200_000, 100_000);
        let games: HashMap<i64, i64> = [(2, 40), (4, 90), (5, 300), (1, 2)].into();
        assert_eq!(fill(MID, &games, &lanes, &|_| true, 5), [4, 2, 5, 3, 1], "known ones first; 5 shows only as a strong one");
        assert_eq!(fill(MID, &games, &lanes, &|c| c != 4, 2), [2, 5]);
        let mine = vec![Ban { champion: 3, why: Why::BeatYou { lost: 2, games: 2 } }];
        let bans = fill_bans(mine, MID, &lanes, &[5]);
        assert_eq!(bans.iter().map(|b| b.champion).collect::<Vec<_>>(), [3, 1, 4], "your own loss first, and nothing twice");
        assert_eq!(bans[1].why, Why::Strong { rate: 0.52 });
    }

    #[test]
    fn who_kills_you_early_comes_first_and_only_once() {
        let k = |champion, laner| Killer { champion, laner, deaths: 2.0, usual: 0.5, games: 3 };
        let b = bans(0, &[], 0, &Tables::new(), &Lanes::default(), &[(122, 2, 2), (58, 2, 3)], &[k(122, true), k(254, false), k(24, true)], &[24]);
        assert_eq!(b, [Ban { champion: 122, why: Why::KillsYou { deaths: 2.0, usual: 0.5 } }, Ban { champion: 254, why: Why::GanksYou { deaths: 2.0, usual: 0.5 } }, Ban { champion: 58, why: Why::BeatYou { lost: 2, games: 3 } }]);
    }

    fn facing<'a>(lanes: &'a Lanes, tables: &'a Tables, laner: Option<i64>, chances: &'a [(i64, f64)], foes: &'a [i64], mates: &'a [(i64, usize)], pairs: &'a HashMap<i64, Vec<(i64, i64, i64)>>) -> Facing<'a> {
        Facing { lane: MID, lanes, tables, laner, chances, foes, mates, pairs }
    }

    #[test]
    fn with_only_the_laner_known_the_chance_is_the_adjusted_win_rate() {
        let lanes = lanes_mid(&[(1, 10_000, 5_100), (2, 10_000, 4_900)]);
        let tables = tables_mid(&[(1, vec![(2, 2_000, 1_100)])]);
        let pairs = HashMap::new();
        let o = odds(&[1], &facing(&lanes, &tables, Some(2), &[(2, 1.0)], &[2], &[], &pairs));
        assert_eq!(o.len(), 1);
        let (mine, theirs) = (smoothed(&lanes, 1, MID).unwrap(), smoothed(&lanes, 2, MID).unwrap());
        let adjusted = matchup::adjusted(2_000, 1_100, Some(mine), Some(theirs));
        assert!((o[0].chance - adjusted).abs() < 0.003, "{} against {adjusted}", o[0].chance);
        assert_eq!(o[0].matchup, against(&[1], 2, MID, &tables, &lanes)[0].matchup, "the same word as in your own list");
        assert_eq!(o[0].with, None);
    }

    #[test]
    fn the_enemys_table_turned_round_gives_the_same_odds_as_the_own_table() {
        let lanes = lanes_mid(&[(1, 10_000, 5_100), (2, 10_000, 4_900)]);
        let own = tables_mid(&[(1, vec![(2, 2_000, 1_100)])]);
        let turned = tables_mid(&[(2, vec![(1, 2_000, 900)])]); // his wins; 2,000 - 900 are ours
        let pairs = HashMap::new();
        let own_odds = odds(&[1], &facing(&lanes, &own, Some(2), &[(2, 1.0)], &[2], &[], &pairs));
        let turned_odds = odds(&[1], &facing(&lanes, &turned, Some(2), &[(2, 1.0)], &[2], &[], &pairs));
        assert_eq!(own_odds, turned_odds);
    }

    #[test]
    fn an_unclear_laner_is_weighed_by_his_chance() {
        // 3 and 4 may be the laner; 1 is strong into 3 and weak into 4, 2 is even into both.
        let lanes = lanes_mid(&[(1, 10_000, 5_000), (2, 10_000, 5_000), (3, 10_000, 5_000), (4, 10_000, 5_000)]);
        let tables = tables_mid(&[
            (1, vec![(3, 2_000, 1_200), (4, 2_000, 800)]),
            (2, vec![(3, 2_000, 1_000), (4, 2_000, 1_000)]),
            (3, vec![(1, 2_000, 800), (2, 2_000, 1_000)]),
            (4, vec![(1, 2_000, 1_200), (2, 2_000, 1_000)]),
        ]);
        let pairs = HashMap::new();
        let order = |chances: &[(i64, f64)]| odds(&[1, 2], &facing(&lanes, &tables, None, chances, &[3, 4], &[], &pairs)).iter().map(|o| o.champion).collect::<Vec<_>>();
        assert_eq!(order(&[(3, 0.7), (4, 0.2)]), [1, 2], "the likelier laner is the one it beats");
        assert_eq!(order(&[(3, 0.2), (4, 0.7)]), [2, 1], "and the other way round");
        assert_eq!(odds(&[1, 2], &facing(&lanes, &tables, None, &[], &[3, 4], &[], &pairs)).iter().map(|o| o.champion).collect::<Vec<_>>(), [1, 2], "no laner in sight: ties by champion id");
    }

    #[test]
    fn a_strong_teammate_lifts_everyone_equally_and_keeps_the_order() {
        let lanes = lanes_mid(&[(1, 10_000, 5_000), (2, 10_000, 5_200), (9, 10_000, 6_000)]);
        let tables = tables_mid(&[(1, vec![]), (2, vec![])]);
        let pairs = HashMap::new();
        let alone = odds(&[1, 2], &facing(&lanes, &tables, None, &[], &[], &[], &pairs));
        let lifted = odds(&[1, 2], &facing(&lanes, &tables, None, &[], &[], &[(9, MID)], &pairs));
        assert_eq!(alone.iter().map(|o| o.champion).collect::<Vec<_>>(), lifted.iter().map(|o| o.champion).collect::<Vec<_>>(), "the order doesn't change");
        let logit_of = |o: &Odds| (o.chance / (1.0 - o.chance)).ln();
        let lift = logit_of(&lifted[0]) - logit_of(&alone[0]);
        assert!(lift > 0.0, "a strong teammate lifts the chance");
        for (a, b) in alone.iter().zip(&lifted) { assert!((logit_of(b) - logit_of(a) - lift).abs() < 1e-9, "everyone by the same amount") }
    }

    #[test]
    fn a_pair_row_with_a_teammate_changes_the_order() {
        let lanes = lanes_mid(&[(1, 10_000, 5_000), (2, 10_000, 5_000), (9, 10_000, 5_000)]);
        let tables = tables_mid(&[(1, vec![]), (2, vec![])]);
        let pairs: HashMap<i64, Vec<(i64, i64, i64)>> = [(9, vec![(1, 4_000, 2_400), (2, 4_000, 1_900)])].into();
        let mates = [(9, MID)];
        let without = odds(&[1, 2], &facing(&lanes, &tables, None, &[], &[], &mates, &HashMap::new()));
        assert_eq!(without[0].chance, without[1].chance, "equal without the pair rows");
        let with = odds(&[1, 2], &facing(&lanes, &tables, None, &[], &[], &mates, &pairs));
        assert_eq!(with.iter().map(|o| o.champion).collect::<Vec<_>>(), [1, 2]);
        assert!(with[0].chance > with[1].chance, "{with:?}");
        assert_eq!(with[0].with, Some(With { ally: 9, games: 4_000, wins: 2_400 }), "worth a point or more");
        assert_eq!(with[1].with, None, "under a point above what both win rates predict");
    }

    #[test]
    fn under_a_hundred_games_in_the_lane_gets_no_odds() {
        let lanes = lanes_mid(&[(1, 99, 50), (2, 100, 50), (3, 10_000, 5_500)]);
        let tables = tables_mid(&[]);
        let pairs = HashMap::new();
        let o = odds(&[1, 2, 3, 99], &facing(&lanes, &tables, None, &[], &[], &[], &pairs));
        assert_eq!(o.iter().map(|o| o.champion).collect::<Vec<_>>(), [3, 2], "99 games and unknown champions are left out: {o:?}");
    }
}
