//! How a lane usually goes, judged from OP.GG's games. No network here.

use crate::draft::Laner;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict { Good, Even, Hard }

/// Fewer games than this never get a verdict.
const ENOUGH: i64 = 100;
/// How many games' worth of "as you'd expect of these two" is mixed in, so that small samples don't shout.
/// Matchups really differ by 1.7 (mid) to 2.0 (top) points, and 0.25 / spread² is the best pull for that.
const PULL: f64 = 750.0;

/// The real games, for showing, and what to make of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matchup { pub games: i64, pub wins: i64, pub verdict: Option<Verdict> }

impl Matchup {
    /// `mine` and `theirs` are both champions' overall win rates in this lane.
    pub fn new(games: i64, wins: i64, mine: Option<f64>, theirs: Option<f64>) -> Matchup {
        let rate = adjusted(games, wins, mine, theirs);
        let verdict = (games >= ENOUGH).then_some(if rate >= 0.52 { Verdict::Good } else if rate >= 0.48 { Verdict::Even } else { Verdict::Hard });
        Matchup { games, wins, verdict }
    }

    /// How much more of these lanes you win than half, with a small sample pulled to nothing.
    pub fn edge(&self) -> f64 { (self.wins as f64 + PULL / 2.0) / (self.games as f64 + PULL) - 0.5 }

    /// The verdict rests mostly on how strong the two champions are, not on this matchup.
    pub fn unsure(&self) -> bool { self.verdict.is_some() && self.games < 250 }
}

/// What to expect from the two champions' overall strength alone.
pub fn expected(mine: Option<f64>, theirs: Option<f64>) -> f64 { mine.zip(theirs).map_or(0.5, |(m, t)| m - t + 0.5) }

/// The win rate behind the verdict.
pub fn adjusted(games: i64, wins: i64, mine: Option<f64>, theirs: Option<f64>) -> f64 {
    (wins as f64 + PULL * expected(mine, theirs)) / (games as f64 + PULL)
}

/// Everything known about your lane opponent.
#[derive(Clone, Debug, PartialEq)]
pub struct Versus {
    pub enemy: Laner,
    /// In a bot lane, the other one you'll face.
    pub partner: Option<Laner>,
    /// `None` until you have a champion, and when these two hardly ever meet.
    pub matchup: Option<Matchup>,
    /// OP.GG's advice for this matchup, where it has any.
    pub tip: Option<String>,
}

/// The parts of OP.GG's matchup guide used here: a champion's results against everyone in a lane.
#[derive(Debug, Default, PartialEq)]
pub struct Guide { /** (enemy, games, wins); the wins are your champion's. */ pub counters: Vec<(i64, i64, i64)>, pub tip: String }

impl Guide {
    pub fn read(text: &str) -> Option<Guide> {
        let v: Value = serde_json::from_str(text).ok()?;
        let d = &v["data"];
        let counters: Vec<_> = d["counters"].as_array()?.iter().filter_map(|c| Some((c["champion_id"].as_i64()?, c["play"].as_i64()?, c["win"].as_i64()?))).collect();
        (!counters.is_empty()).then(|| Guide { counters, tip: d["opponent_champion_tip"].as_str().unwrap_or("").trim().into() })
    }
}

pub fn save_counters(c: &[(i64, i64, i64)]) -> String { json!(c).to_string() }
pub fn load_counters(text: &str) -> Option<Vec<(i64, i64, i64)>> { serde_json::from_str(text).ok() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_match_the_examples_worked_out_by_hand() {
        // Swain into Katarina: 43.8% of 176 games is mostly luck. With their real lane win rates it's about 49%.
        assert!((adjusted(176, 77, Some(0.5136), Some(0.5080)) - 0.4927).abs() < 0.0001);
        assert_eq!(Matchup::new(176, 77, Some(0.5136), Some(0.5080)).verdict, Some(Verdict::Even));
        // The same result over 3,000 games is a hard lane.
        assert_eq!(Matchup::new(3000, 1313, Some(0.5136), Some(0.5080)).verdict, Some(Verdict::Hard));
        // Ahri into Zed, 51.1% of 4,119, with their real lane win rates: (2104 + 750 × 0.523) / 4869 = 51.3%.
        assert_eq!(Matchup::new(4119, 2104, Some(0.513), Some(0.490)).verdict, Some(Verdict::Even));
        // The same 53% is noise in 100 games and a good lane in 3,000.
        assert_eq!(Matchup::new(100, 53, None, None).verdict, Some(Verdict::Even));
        assert_eq!(Matchup::new(3000, 1590, None, None).verdict, Some(Verdict::Good));
    }

    #[test]
    fn too_few_games_never_get_a_verdict() {
        for games in [0, 1, 29, 99] { assert_eq!(Matchup::new(games, games, Some(0.6), Some(0.4)).verdict, None) }
        assert!(Matchup::new(100, 100, None, None).verdict.is_some());
    }

    #[test]
    fn a_guide_keeps_the_table_and_the_tip() {
        let g = Guide::read(r#"{"data": {"counters": [{"champion_id": 517, "champion_name": "Sylas", "play": 5383, "win": 2784}, {"play": 1}], "opponent_champion_tip": null}}"#).unwrap();
        assert_eq!(g, Guide { counters: vec![(517, 5383, 2784)], tip: String::new() });
        assert_eq!(load_counters(&save_counters(&g.counters)), Some(g.counters));
        assert!(Guide::read("{}").is_none() && Guide::read("Ahri(").is_none());
    }
}
