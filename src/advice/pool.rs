//! The champions this player plays, and where: League's own mastery to begin with, then the picks
//! hexlite has seen. It decides what to have ready before champ select. It never leaves this PC.

use crate::cache;
use crate::history::Game;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DAY: f64 = 24.0 * 3600.0;
/// How many picks are remembered; old ones hardly count anyway.
const KEEP: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct Played { pub champion: i64, pub lane: String, pub at: u64 }

fn file(home: &Path) -> PathBuf { home.join("picks.json") }

pub fn load(home: &Path) -> Vec<Played> {
    let list: Vec<(i64, String, u64)> = std::fs::read_to_string(file(home)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    list.into_iter().map(|(champion, lane, at)| Played { champion, lane, at }).collect()
}

/// Remember a champion taken into a game. `lane` is empty when none was assigned or chosen.
pub fn add(home: &Path, champion: i64, lane: &str, at: u64) {
    let mut all = load(home);
    all.push(Played { champion, lane: lane.into(), at });
    let list: Vec<_> = all.iter().skip(all.len().saturating_sub(KEEP)).map(|p| json!([p.champion, p.lane, p.at])).collect();
    let _ = cache::write(&file(home), &json!(list).to_string());
}

/// What was really played: the games, and the picks from before the first of them. A later pick without a game was a
/// remake, or the Practice Tool when that still counted.
pub fn real(mut picks: Vec<Played>, games: &[Game]) -> Vec<Played> {
    let Some(first) = games.iter().map(|g| g.at.saturating_sub(g.minutes.unwrap_or(60) as u64 * 60 + 900)).min() else { return picks };
    picks.retain(|p| p.at < first);
    picks.extend(games.iter().map(|g| Played { champion: g.champion, lane: g.lane.clone(), at: g.at }));
    picks
}

/// How many games of today your top champion's mastery counts for: a real main isn't pushed aside by one odd game.
const MAIN: f64 = 2.5;

/// A pick counts for half after a month.
fn weight(at: u64, now: u64) -> f64 { 0.5f64.powf(now.saturating_sub(at) as f64 / DAY / 30.0) }

/// Roughly how many games a mastery score stands for: 12,000 points come with about 20.
pub fn games(points: i64) -> i64 { points.max(0) / 600 }

/// The lane this player usually takes the champion to.
pub fn usual_lane(picks: &[Played], champion: i64, now: u64) -> Option<String> {
    let mut lanes: Vec<(&str, f64)> = vec![];
    for p in picks.iter().filter(|p| p.champion == champion && !p.lane.is_empty()) {
        let w = weight(p.at, now);
        match lanes.iter_mut().find(|l| l.0 == p.lane) { Some(l) => l.1 += w, None => lanes.push((&p.lane, w)) }
    }
    lanes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|l| l.0.into())
}

/// The `n` champion and lane pairs most likely to come next, best first. An empty lane means their main one.
/// `mastery` is the client's list. Someone's top champion there counts for `MAIN` picks made today.
pub fn likely(picks: &[Played], mastery: &Value, now: u64, n: usize) -> Vec<(i64, String)> {
    let mut all: Vec<((i64, String), f64)> = vec![];
    let mut add = |champion: i64, lane: &str, w: f64| match all.iter_mut().find(|a| a.0.0 == champion && a.0.1 == lane) { Some(a) => a.1 += w, None => all.push(((champion, lane.into()), w)) };
    // A champion's usual lane cannot change during the call, so it is worked out once.
    let mut usual = HashMap::new();
    let mut lane_of = |champion: i64| usual.entry(champion).or_insert_with(|| usual_lane(picks, champion, now).unwrap_or_default()).clone();
    // A pick without a lane belongs to the lane they usually play.
    for p in picks {
        if p.lane.is_empty() { let lane = lane_of(p.champion); add(p.champion, &lane, weight(p.at, now)) } else { add(p.champion, &p.lane, weight(p.at, now)) }
    }
    let points = |m: &Value| m["championPoints"].as_f64().unwrap_or(0.0);
    let list = mastery.as_array().map_or(&[][..], |l| l);
    let top = list.iter().map(points).fold(1.0, f64::max);
    for m in list {
        let Some(champion) = m["championId"].as_i64().filter(|&c| c > 0) else { continue };
        let last = m["lastPlayTime"].as_u64().map_or(now, |ms| ms / 1000);
        // Mastery lasts longer than a pick: half after about six months away.
        add(champion, &lane_of(champion), MAIN * points(m) / top * weight(last, now).powf(1.0 / 6.0));
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.truncate(n);
    all.into_iter().map(|a| a.0).collect()
}

/// Champions the player added themselves (`true`) or took off the list, each for one lane.
pub const OWN: &str = "own.json";
pub type Own = Vec<(i64, String, bool)>;

pub fn own(home: &Path) -> Own { std::fs::read_to_string(home.join(OWN)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }

/// The likely ones without those taken off. Added ones come right after the favourite and are never left out; the rest fill up to `n`.
pub fn yours(likely: &[(i64, String)], own: &Own, n: usize) -> Vec<(i64, String)> {
    let said = |p: &(i64, String)| own.iter().any(|o| (o.0, &o.1) == (p.0, &p.1));
    let mut all: Vec<_> = likely.iter().filter(|p| !said(p)).cloned().collect();
    let added: Vec<_> = own.iter().filter(|o| o.2).map(|o| (o.0, o.1.clone())).collect();
    all.truncate(n.saturating_sub(added.len()).max(1));
    let at = all.len().min(1);
    all.splice(at..at, added);
    all
}

/// Put a champion on the list or take it off. Only what differs from the likely ones is kept.
pub fn keep(home: &Path, likely: &[(i64, String)], champion: i64, lane: &str, on: bool, n: usize) {
    let mut all = own(home);
    all.retain(|o| (o.0, o.1.as_str()) != (champion, lane));
    if yours(likely, &all, n).contains(&(champion, lane.into())) != on { all.push((champion, lane.into(), on)) }
    let _ = cache::write(&home.join(OWN), &json!(all).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn champions_of_your_own_stay_until_you_take_them_off() {
        let d = cache::tests::home("own");
        let likely: Vec<(i64, String)> = (1..=4).map(|c| (c, "mid".into())).collect();
        let list = || yours(&likely, &own(&d), 3).into_iter().map(|p| p.0).collect::<Vec<_>>();
        let set = |c, on| keep(&d, &likely, c, "mid", on, 3);
        assert_eq!(list(), [1, 2, 3]);
        set(9, true);
        assert_eq!(list(), [1, 9, 2], "seen at once, after the favourite");
        set(1, false);
        assert_eq!(list(), [2, 9, 3]);
        set(1, true);
        assert_eq!((list(), own(&d).len()), (vec![1, 9, 2], 1), "back in its old place");
        for c in [7, 8] { set(c, true) }
        assert_eq!(list(), [1, 9, 7, 8], "none you added is left out");
        // The same champion elsewhere is another matter.
        keep(&d, &likely, 1, "top", true, 3);
        set(1, false);
        assert!(yours(&likely, &own(&d), 3).contains(&(1, "top".into())) && !list()[..1].contains(&1));
        for c in [7, 8, 9] { set(c, false) }
        assert_eq!(own(&d).iter().filter(|o| o.2).count(), 1);
        std::fs::write(d.join(OWN), "[[1,").unwrap();
        assert_eq!(list(), [1, 2, 3], "a damaged file");
        let _ = std::fs::remove_dir_all(d);
    }

    const NOW: u64 = 1_800_000_000;
    fn days_ago(d: u64) -> u64 { NOW - d * 24 * 3600 }
    fn played(champion: i64, lane: &str, days: u64) -> Played { Played { champion, lane: lane.into(), at: days_ago(days) } }

    #[test]
    fn a_new_favourite_passes_old_mastery() {
        let mastery = json!([{"championId": 1, "championPoints": 500_000}, {"championId": 2, "championPoints": 400_000}, {"championId": 3, "championPoints": 900}]);
        let list = |picks: &[Played]| likely(picks, &mastery, NOW, 3).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(list(&[]), [1, 2, 3], "works before hexlite has seen a game");
        assert_eq!(list(&[played(9, "top", 0)]), [1, 2, 9], "one odd game doesn't make a main");
        assert_eq!(list(&[played(9, "top", 0), played(9, "top", 1), played(9, "top", 2)]), [9, 1, 2]);
        assert_eq!(list(&[played(9, "top", 90)]), [1, 2, 9], "one game three months ago isn't a favourite");
        // Not played for two years.
        let old = json!([{"championId": 1, "championPoints": 500_000, "lastPlayTime": days_ago(730) * 1000}, {"championId": 2, "championPoints": 400_000, "lastPlayTime": days_ago(3) * 1000}]);
        assert_eq!(likely(&[], &old, NOW, 2)[0].0, 2);
        assert!(likely(&[], &Value::Null, NOW, 10).is_empty());
    }

    #[test]
    fn a_pick_without_a_game_says_nothing_once_the_games_are_known() {
        let picks = vec![played(1, "mid", 40), played(17, "top", 1), played(17, "mid", 0)];
        assert_eq!(real(picks.clone(), &[]), picks);
        let game = Game { champion: 2, lane: "adc".into(), at: days_ago(20), minutes: Some(30), ..Game::default() };
        assert_eq!(real(picks, &[game]), [played(1, "mid", 40), played(2, "adc", 20)], "two tries in the Practice Tool");
    }

    #[test]
    fn the_usual_lane_follows_the_player() {
        let picks = [played(50, "support", 200), played(50, "support", 190), played(50, "mid", 2), played(50, "mid", 1), played(50, "", 0)];
        assert_eq!(usual_lane(&picks, 50, NOW).as_deref(), Some("mid"));
        assert_eq!(usual_lane(&picks, 51, NOW), None);
        // Both lanes are worth having ready, the current one first.
        assert_eq!(likely(&picks, &Value::Null, NOW, 5), [(50, "mid".into()), (50, "support".into())]);
    }

    #[test]
    fn the_likely_list_merges_picks_and_mastery() {
        let picks = [
            played(1, "mid", 0),
            played(1, "mid", 30),
            played(1, "", 0),
            played(2, "top", 0),
            played(4, "top", 90),
            played(4, "jungle", 0),
        ];
        let mastery = json!([
            {"championId": 1, "championPoints": 600, "lastPlayTime": NOW * 1000},
            {"championId": 2, "championPoints": 300, "lastPlayTime": NOW * 1000},
            {"championId": 3, "championPoints": 300},
            {"championId": 4, "championPoints": 600, "lastPlayTime": NOW * 1000}
        ]);
        // Picks and mastery for the same champion and lane add up; a laneless pick takes the usual lane.
        assert_eq!(
            likely(&picks, &mastery, NOW, 5),
            [(1, "mid".into()), (4, "jungle".into()), (2, "top".into()), (3, "".into()), (4, "top".into())]
        );
        assert_eq!(likely(&picks, &mastery, NOW, 3), [(1, "mid".into()), (4, "jungle".into()), (2, "top".into())]);
    }

    #[test]
    fn picks_survive_a_restart_and_a_damaged_file() {
        let d = cache::tests::home("picks");
        for n in 0..KEEP as u64 + 5 { add(&d, 266, "top", n) }
        let all = load(&d);
        assert_eq!((all.len(), all.last().unwrap().at), (KEEP, KEEP as u64 + 4));
        std::fs::write(file(&d), "[[1,").unwrap();
        assert!(load(&d).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }
}
