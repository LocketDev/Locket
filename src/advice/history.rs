//! Your own results, kept on this PC only (F10). Never any player's name.

use crate::{cache, draft};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// One finished game. `id` is League's number for it, so that none is counted twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game { pub id: i64, pub at: u64, pub champion: i64, pub lane: String, /** 0 when unknown. */ pub enemy: i64, /** In a bot lane, the other one there. 0 when unknown. */ pub partner: i64, pub won: bool, /** The keystone played, 0 when unknown. */ pub keystone: i64, pub patch: String, /** Who killed you before the lanes broke up; `None` when the panel wasn't there to see it. */ pub early: Option<Vec<i64>>, /** Kills, deaths and assists. */ pub score: Option<[i64; 3]>, /** Minions a minute. */ pub cs: Option<f64>, /** What you carried at the end, in League's order and without the ward. */ pub items: Vec<i64>, pub minutes: Option<i64>, /** The first big item and the second you had it; `None` when the panel wasn't there to see it. */ pub first: Option<(i64, i64)> }

impl Game {
    /// They stood across from you in your lane.
    fn faced(&self, champion: i64) -> bool { champion > 0 && (self.enemy == champion || self.partner == champion) }
}

/// Someone who mostly beats you, and what you play into them.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat { pub enemy: i64, pub lane: String, pub lost: u32, pub games: u32, pub with: i64 }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record { pub wins: u32, pub losses: u32 }

const HISTORY: &str = "history.json";
const BAD: &str = "history.bad.json";

fn file(home: &Path, name: &str) -> PathBuf { home.join(name) }

fn parse(v: &Value) -> Option<Game> {
    Some(Game {
        id: v["id"].as_i64()?,
        at: v["at"].as_u64()?,
        champion: v["champion"].as_i64()?,
        lane: v["lane"].as_str()?.into(),
        enemy: v["enemy"].as_i64()?,
        partner: v["partner"].as_i64().unwrap_or(0),
        won: v["won"].as_bool()?,
        keystone: v["keystone"].as_i64()?,
        patch: v["patch"].as_str()?.into(),
        early: v["early"].as_array().map(|l| l.iter().filter_map(Value::as_i64).collect()),
        score: v["score"].as_array().and_then(|l| l.iter().map(Value::as_i64).collect::<Option<Vec<_>>>()?.try_into().ok()),
        cs: v["cs"].as_f64(),
        // Games kept by an older hexlite don't have these.
        items: v["items"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect(),
        minutes: v["minutes"].as_i64(),
        first: first(&v["first"]),
    })
}

/// `[item, second]`, as saved.
pub fn first(v: &Value) -> Option<(i64, i64)> { Some((v[0].as_i64()?, v[1].as_i64()?)) }

fn value(g: &Game) -> Value {
    json!({"id": g.id, "at": g.at, "champion": g.champion, "lane": g.lane, "enemy": g.enemy, "partner": g.partner, "won": g.won, "keystone": g.keystone, "patch": g.patch, "early": g.early, "score": g.score, "cs": g.cs, "items": g.items, "minutes": g.minutes, "first": g.first})
}

pub fn load(home: &Path) -> Vec<Game> {
    let text = std::fs::read_to_string(file(home, HISTORY)).unwrap_or_default();
    serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_array().map(|l| l.iter().filter_map(parse).collect())).unwrap_or_default()
}

/// Keep an unreadable file beside the new one, never throw it away.
fn set_aside(home: &Path, path: &Path) -> bool {
    let bad = file(home, BAD);
    let _ = std::fs::remove_file(&bad);
    std::fs::rename(path, bad).is_ok()
}

pub fn add(home: &Path, game: Game) -> bool {
    let path = file(home, HISTORY);
    let mut all: Vec<Game> = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => vec![],
        Err(_) => return false,
        Ok(text) => match serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_array().cloned()) {
            Some(list) => list.iter().filter_map(parse).collect(),
            None => { if !set_aside(home, &path) { return false } vec![] }
        },
    };
    if all.iter().any(|g| g.id == game.id) { return false }
    all.push(game);
    let list: Vec<Value> = all.iter().map(value).collect();
    cache::write(&path, &json!(list).to_string()).is_ok()
}

/// Wins and losses of this champion into this enemy, any lane. Enemy 0 is unknown.
pub fn record(games: &[Game], champion: i64, enemy: i64) -> Record {
    let mut r = Record::default();
    if enemy == 0 { return r }
    for g in games.iter().filter(|g| g.champion == champion && g.enemy == enemy) {
        if g.won { r.wins += 1 } else { r.losses += 1 }
    }
    r
}

/// Wins and losses with each champion.
pub fn records(games: &[Game]) -> HashMap<i64, Record> {
    let mut all: HashMap<i64, Record> = HashMap::new();
    for g in games { let r = all.entry(g.champion).or_default(); if g.won { r.wins += 1 } else { r.losses += 1 } }
    all
}

/// How the last few games with a champion went, the newest last.
pub fn form(games: &[Game], champion: i64) -> Vec<bool> {
    let mut all: Vec<&Game> = games.iter().filter(|g| g.champion == champion).collect();
    all.sort_by_key(|g| g.at);
    all[all.len().saturating_sub(7)..].iter().map(|g| g.won).collect()
}

/// When you usually have your first big item, in seconds, for each lane with at least three games to go by.
pub fn usual_first(games: &[Game]) -> HashMap<String, i64> {
    let mut all: HashMap<String, Vec<i64>> = HashMap::new();
    for g in games { if let Some((_, at)) = g.first { all.entry(g.lane.clone()).or_default().push(at) } }
    all.into_iter().filter(|(_, l)| l.len() >= 3).map(|(lane, l)| (lane, l.iter().sum::<i64>() / l.len() as i64)).collect()
}

/// Who beats you in any lane, the worst first. Once is bad luck.
pub fn beats(games: &[Game]) -> Vec<Beat> {
    let mut all: Vec<Beat> = crate::draft::LANES.iter().flat_map(|lane| lost_to(games, lane, |g| [g.enemy, 0]).into_iter().filter(|b| b.1 >= 2 && b.1 * 2 > b.2).map(|(enemy, lost, n)| {
        let mut with: Vec<(i64, usize)> = vec![];
        for g in games.iter().filter(|g| g.enemy == enemy && g.lane == *lane) { match with.iter_mut().find(|w| w.0 == g.champion) { Some(w) => w.1 += 1, None => with.push((g.champion, 1)) } }
        Beat { enemy, lane: lane.to_string(), lost, games: n, with: with.into_iter().max_by_key(|w| w.1).map_or(0, |w| w.0) }
    })).collect();
    all.sort_by_key(|b| (std::cmp::Reverse(b.lost), b.games));
    all
}

/// Enemies in this lane who have beaten the player, worst first. A bot lane has two of them.
pub fn beaten_by(games: &[Game], lane: &str) -> Vec<(i64, u32, u32)> { lost_to(games, lane, |g| [g.enemy, g.partner]) }

fn lost_to(games: &[Game], lane: &str, who: impl Fn(&Game) -> [i64; 2]) -> Vec<(i64, u32, u32)> {
    let mut out: Vec<(i64, u32, u32)> = vec![];
    for g in games.iter().filter(|g| g.lane == lane) {
        for enemy in who(g).into_iter().filter(|c| *c != 0) {
            match out.iter_mut().find(|e| e.0 == enemy) {
                Some(e) => { e.2 += 1; if !g.won { e.1 += 1 } }
                None => out.push((enemy, u32::from(!g.won), 1)),
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
    out
}

/// An enemy who kills you early: how often per game, and how often others in the same place do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Killer { pub champion: i64, /** From your lane, and not someone passing by. */ pub laner: bool, pub deaths: f64, pub usual: f64, pub games: usize }

/// Who stands out from your usual game, the worst first. Dying early to everyone says nothing about one champion.
pub fn killers(games: &[Game], lane: &str) -> Vec<Killer> {
    let seen: Vec<(&Game, &Vec<i64>)> = games.iter().filter(|g| g.lane == lane).filter_map(|g| Some((g, g.early.as_ref()?))).collect();
    let by = |early: &[i64], c: i64| early.iter().filter(|k| **k == c).count() as f64;
    let mean = |v: Vec<f64>| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
    let mut names: Vec<i64> = seen.iter().flat_map(|(g, e)| e.iter().copied().chain([g.enemy, g.partner])).filter(|c| *c > 0).collect();
    names.sort_unstable();
    names.dedup();
    let mut out: Vec<Killer> = names.iter().flat_map(|&c| {
        let (lost, other): (Vec<_>, Vec<_>) = seen.iter().filter(|(g, _)| g.enemy > 0).partition(|(g, _)| g.faced(c));
        // Of two in the lane, the worse one is what you're used to.
        let lane = Killer { champion: c, laner: true, games: lost.len(), deaths: mean(lost.iter().map(|(_, e)| by(e, c)).collect()), usual: mean(other.iter().map(|(g, e)| by(e, g.enemy).max(if g.partner > 0 { by(e, g.partner) } else { 0.0 })).collect()) };
        // Whether they were in the other games isn't saved, so only games with a gank can count.
        let ganked: Vec<_> = seen.iter().filter(|(g, e)| !g.faced(c) && e.contains(&c)).collect();
        let calm = seen.iter().filter(|(g, e)| g.faced(c) || !e.contains(&c)).map(|(g, e)| e.iter().filter(|k| !g.faced(**k)).count() as f64).collect();
        [lane, Killer { champion: c, laner: false, games: ganked.len(), deaths: mean(ganked.iter().map(|(_, e)| by(e, c)).collect()), usual: mean(calm) }]
    }).filter(|k| k.games >= 2 && k.deaths >= k.usual + 1.0).collect();
    out.sort_by(|a, b| (b.deaths - b.usual).total_cmp(&(a.deaths - a.usual)).then(a.champion.cmp(&b.champion)));
    out
}

/// "Delete my history": every saved personal file, missing ones are fine.
pub fn forget(home: &Path) -> std::io::Result<()> {
    let mut first = None;
    for name in [HISTORY, BAD, "picks.json", "plan.json", crate::styles::FILE, crate::pool::OWN, crate::me::FILE] {
        if let Err(e) = std::fs::remove_file(file(home, name)) {
            if e.kind() != ErrorKind::NotFound && first.is_none() { first = Some(e) }
        }
    }
    match first { Some(e) => Err(e), None => Ok(()) }
}

fn pos_lane(pos: &str) -> Option<&'static str> {
    match pos {
        "TOP" => Some("top"),
        "JUNGLE" => Some("jungle"),
        "MIDDLE" => Some("mid"),
        "BOTTOM" => Some("adc"),
        "UTILITY" => Some("support"),
        _ => None,
    }
}

/// Read League's end-of-game block. Only champions, lanes and the result; never a name or id.
pub fn finished(stats: &Value, lane: &str, laner: i64, keystone: i64, patch: &str, at: u64) -> Option<Game> {
    let id = stats["gameId"].as_i64().filter(|&n| n != 0)?;
    let mode = stats["gameMode"].as_str()?;
    if !mode.eq_ignore_ascii_case("CLASSIC") && !mode.eq_ignore_ascii_case("SWIFTPLAY") { return None }
    if stats["gameEndedInEarlySurrender"].as_bool().unwrap_or(false) { return None }
    let me = &stats["localPlayer"];
    let champion = me["championId"].as_i64().filter(|&n| n != 0)?;
    let teams = stats["teams"].as_array()?;
    let ours = teams.iter().find(|t| t["isPlayerTeam"].as_bool() == Some(true))?;
    let won = ours["isWinningTeam"].as_bool()?; // Not said is not lost.
    let lane = pos_lane(me["detectedTeamPosition"].as_str().unwrap_or("")).unwrap_or(lane);
    let theirs = teams.iter().find(|t| t["isPlayerTeam"].as_bool() == Some(false));
    let players = theirs.and_then(|t| t["players"].as_array()).map_or(&[][..], |p| p);
    let only = |lane: &str| {
        let same: Vec<i64> = players.iter().filter(|p| pos_lane(p["detectedTeamPosition"].as_str().unwrap_or("")) == Some(lane)).filter_map(|p| p["championId"].as_i64()).filter(|&c| c != 0).collect();
        (same.len() == 1).then(|| same[0])
    };
    let enemy = only(lane).or_else(|| (laner != 0 && players.iter().any(|p| p["championId"].as_i64() == Some(laner))).then_some(laner)).unwrap_or(0);
    let partner = draft::lane(lane).and_then(draft::partner_lane).and_then(|l| only(draft::LANES[l])).filter(|p| *p != enemy).unwrap_or(0);
    let count = |k: &str| me["stats"][k].as_i64();
    let score = (|| Some([count("CHAMPIONS_KILLED")?, count("NUM_DEATHS")?, count("ASSISTS")?]))();
    let minutes = stats["gameLength"].as_f64().filter(|s| *s >= 60.0).map(|s| s / 60.0);
    let cs = count("MINIONS_KILLED").zip(minutes).map(|(n, m)| ((n + count("NEUTRAL_MINIONS_KILLED").unwrap_or(0)) as f64 / m * 10.0).round() / 10.0);
    let items = me["items"].as_array().into_iter().flatten().take(6).filter_map(Value::as_i64).filter(|i| *i > 0).collect();
    Some(Game { id, at, champion, lane: lane.into(), enemy, partner, won, keystone, patch: patch.into(), early: None, score, cs, items, minutes: minutes.map(|m| m as i64), first: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: i64, champion: i64, enemy: i64, lane: &str, won: bool) -> Game {
        Game { id, at: 1_800_000_000 + id as u64, champion, lane: lane.into(), enemy, won, keystone: 8005, patch: "16.24".into(), ..Game::default() }
    }

    #[test]
    fn an_early_killer_has_to_stand_out_from_your_usual_game() {
        const DARIUS: i64 = 122;
        const VI: i64 = 254;
        let early = |id, enemy, killers: &[i64]| Game { early: Some(killers.to_vec()), ..game(id, 266, enemy, "top", false) };
        let calm = [early(1, 157, &[]), early(2, 58, &[58]), early(3, 24, &[])];
        let bad = [early(4, DARIUS, &[DARIUS, DARIUS]), early(5, DARIUS, &[DARIUS])];
        let all = [&calm[..], &bad].concat();
        let k = killers(&all, "top");
        assert_eq!((k.len(), k[0].champion, k[0].laner, k[0].deaths, k[0].games), (1, DARIUS, true, 1.5, 2));
        assert!((k[0].usual - 1.0 / 3.0).abs() < 1e-9);
        assert!(killers(&all, "mid").is_empty());
        assert!(killers(&all[..4], "top").is_empty(), "one bad game is one bad game");
        // Someone who dies twice to everyone has a habit, not a nemesis.
        let habit: Vec<Game> = [157, 58, 24, DARIUS, DARIUS].iter().enumerate().map(|(n, &e)| early(n as i64, e, &[e, e])).collect();
        assert!(killers(&habit, "top").is_empty());
        let ganked = [&calm[..], &[early(6, 157, &[VI]), early(7, 24, &[VI, VI])]].concat();
        let k = killers(&ganked, "top");
        assert_eq!((k.len(), k[0].champion, k[0].laner), (1, VI, false));
        assert!(killers(&[game(8, 266, DARIUS, "top", false), game(9, 266, DARIUS, "top", false)], "top").is_empty(), "games the panel didn't see don't count");
        let d = cache::tests::home("history-early");
        add(&d, all[3].clone());
        assert_eq!(load(&d), [all[3].clone()]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn in_a_bot_lane_both_enemies_count_as_yours() {
        const DRAVEN: i64 = 119;
        const LEONA: i64 = 89;
        let bot = |id, enemy, partner, killers: &[i64]| Game { partner, early: Some(killers.to_vec()), ..game(id, 222, enemy, "adc", false) };
        let all = [bot(1, 51, 117, &[]), bot(2, 22, 16, &[]), bot(3, DRAVEN, LEONA, &[LEONA, LEONA]), bot(4, 51, LEONA, &[LEONA])];
        let k = killers(&all, "adc");
        assert_eq!((k.len(), k[0].champion, k[0].laner, k[0].games), (1, LEONA, true, 2), "she kills you from your lane, not as a gank");
        assert_eq!(beaten_by(&all, "adc")[..2], [(51, 2, 2), (LEONA, 2, 2)]);
        assert_eq!(beats(&all).iter().map(|b| b.enemy).collect::<Vec<_>>(), [51], "the home screen opens a lane, so only its opponent");
        assert_eq!(parse(&value(&all[2])), Some(all[2].clone()));
    }

    #[test]
    fn results_survive_a_restart_and_duplicates_are_skipped() {
        let d = cache::tests::home("history-save");
        assert!(load(&d).is_empty());
        let a = game(1, 266, 157, "top", true);
        let b = game(2, 266, 157, "top", false);
        assert!(add(&d, a.clone()));
        assert!(add(&d, b.clone()));
        let before = std::fs::read_to_string(file(&d, HISTORY)).unwrap();
        assert!(!add(&d, a.clone()), "same game twice");
        assert_eq!(std::fs::read_to_string(file(&d, HISTORY)).unwrap(), before);
        assert_eq!(load(&d), [a, b], "read back from disk");
        // One more on top of many. Adding them all one by one rewrote the file 400 times.
        let many: Vec<Value> = (3..403).map(|n| value(&game(n, 1, 2, "mid", true))).collect();
        cache::write(&file(&d, HISTORY), &json!(many).to_string()).unwrap();
        assert!(add(&d, game(403, 1, 2, "mid", true)));
        assert_eq!(load(&d).len(), 401, "no cap on kept games");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_damaged_entry_does_not_hide_the_others_and_a_broken_file_is_kept() {
        let d = cache::tests::home("history-damage");
        add(&d, game(1, 266, 157, "top", true));
        add(&d, game(2, 266, 103, "mid", false));
        let path = file(&d, HISTORY);
        let mut list: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        list[0]["at"] = json!("yesterday");
        list.insert(1, json!({"id": 99, "won": "yes"}));
        std::fs::write(&path, json!(list).to_string()).unwrap();
        assert_eq!(load(&d), [game(2, 266, 103, "mid", false)], "only the good entry comes back");
        std::fs::write(&path, "not json").unwrap();
        assert!(load(&d).is_empty());
        assert!(add(&d, game(3, 10, 20, "adc", true)));
        assert_eq!(std::fs::read_to_string(file(&d, BAD)).unwrap(), "not json");
        assert_eq!(load(&d), [game(3, 10, 20, "adc", true)]);
        std::fs::write(&path, "[oops").unwrap();
        assert!(add(&d, game(4, 10, 20, "adc", false)));
        assert_eq!(std::fs::read_to_string(file(&d, BAD)).unwrap(), "[oops");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn games_from_an_older_hexlite_still_load() {
        let g = parse(&json!({"id": 1, "at": 2, "champion": 266, "lane": "top", "enemy": 157, "won": true, "keystone": 0, "patch": "16.24"})).unwrap();
        assert_eq!((g.items.len(), g.minutes, g.first, g.score), (0, None, None, None));
    }

    #[test]
    fn your_usual_first_item_needs_three_games_in_the_lane() {
        let had = |id, lane, at| Game { first: Some((3118, at)), ..game(id, 103, 238, lane, true) };
        let mut all = vec![had(1, "mid", 600), had(2, "mid", 660), game(3, 103, 238, "mid", true), had(4, "top", 700)];
        assert!(usual_first(&all).is_empty());
        all.push(had(5, "mid", 690));
        assert_eq!(usual_first(&all), [("mid".to_string(), 650)].into());
    }

    #[test]
    fn form_is_the_last_seven_games_in_order() {
        let mut all: Vec<Game> = (1..=9).map(|n| game(n, 103, 238, "mid", n == 9 || n == 2)).collect();
        all.push(game(10, 45, 238, "mid", true));
        all.reverse();
        assert_eq!(form(&all, 103), [false, false, false, false, false, false, true]);
        assert!(form(&all, 1).is_empty());
    }

    #[test]
    fn record_counts_only_this_matchup_and_ignores_unknown_enemies() {
        let games = [
            game(1, 266, 157, "top", true),
            game(2, 266, 157, "top", false),
            game(3, 266, 157, "mid", true),
            game(4, 266, 103, "top", true),
            game(5, 266, 0, "top", false),
            game(6, 157, 266, "top", true),
        ];
        assert_eq!(record(&games, 266, 157), Record { wins: 2, losses: 1 });
        assert_eq!(record(&games, 266, 0), Record::default());
        assert_eq!(record(&games, 266, 999), Record::default());
    }

    #[test]
    fn beaten_by_orders_by_losses_then_fewest_games_then_id() {
        let games = [
            game(1, 1, 20, "top", false),
            game(2, 2, 20, "top", false),
            game(3, 3, 20, "top", false),
            game(4, 1, 10, "top", false),
            game(5, 2, 10, "top", false),
            game(6, 1, 30, "top", false),
            game(7, 2, 30, "top", true),
            game(8, 1, 40, "top", false),
            game(9, 1, 11, "top", false),
            game(10, 1, 0, "top", false),
            game(11, 1, 50, "mid", false),
        ];
        assert_eq!(beaten_by(&games, "top"), [(20, 3, 3), (10, 2, 2), (11, 1, 1), (40, 1, 1), (30, 1, 2)]);
        assert!(beaten_by(&games, "jungle").is_empty());
    }

    #[test]
    fn forget_deletes_every_file_and_keeps_going_on_an_error() {
        let d = cache::tests::home("history-forget");
        add(&d, game(1, 266, 157, "top", true));
        std::fs::write(file(&d, BAD), "bad").unwrap();
        std::fs::write(file(&d, "picks.json"), "[]").unwrap();
        forget(&d).unwrap();
        for name in [HISTORY, BAD, "picks.json"] { assert!(!file(&d, name).exists(), "{name} removed") }
        forget(&d).unwrap();
        std::fs::create_dir_all(file(&d, HISTORY)).unwrap();
        std::fs::write(file(&d, "picks.json"), "[]").unwrap();
        assert!(forget(&d).is_err());
        assert!(!file(&d, "picks.json").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn who_beats_you_needs_more_than_one_lost_game() {
        let games = [game(1, 103, 55, "mid", false), game(2, 103, 55, "mid", false), game(3, 103, 55, "mid", true), game(4, 134, 238, "mid", false), game(5, 103, 157, "mid", false), game(6, 103, 157, "mid", true), game(7, 103, 0, "mid", false)];
        assert_eq!(beats(&games), [Beat { enemy: 55, lane: "mid".into(), lost: 2, games: 3, with: 103 }]);
        assert_eq!(records(&games)[&103], Record { wins: 2, losses: 4 });
    }

    fn eog() -> Value {
        json!({
            "gameId": 747001,
            "gameMode": "CLASSIC",
            "gameEndedInEarlySurrender": false,
            "gameLength": 1800,
            "localPlayer": {"championId": 266, "detectedTeamPosition": "MIDDLE", "items": [6692, 3047, 0, 3071, 0, 1036, 3340], "stats": {"CHAMPIONS_KILLED": 8, "NUM_DEATHS": 3, "ASSISTS": 7, "MINIONS_KILLED": 210, "NEUTRAL_MINIONS_KILLED": 12}, "summonerName": "MeSecret", "puuid": "puuid-mine", "riotIdGameName": "MeRiot"},
            "teams": [
                {"isPlayerTeam": false, "isWinningTeam": false, "players": [
                    {"championId": 103, "detectedTeamPosition": "MIDDLE", "summonerName": "EnemyOne", "puuid": "puuid-enemy", "riotIdGameName": "EnemyRiot"},
                    {"championId": 22, "detectedTeamPosition": "BOTTOM"}
                ]},
                {"isPlayerTeam": true, "isWinningTeam": true, "players": [
                    {"championId": 266, "detectedTeamPosition": "MIDDLE"}
                ]}
            ]
        })
    }

    #[test]
    fn finished_reads_the_result_and_never_names_anyone() {
        let d = cache::tests::home("history-finished");
        let g = finished(&eog(), "mid", 999, 8214, "16.24", 1_800_000_000).unwrap();
        assert_eq!(g, Game { id: 747001, at: 1_800_000_000, champion: 266, lane: "mid".into(), enemy: 103, partner: 0, won: true, keystone: 8214, patch: "16.24".into(), early: None, score: Some([8, 3, 7]), cs: Some(7.4), items: vec![6692, 3047, 3071, 1036], minutes: Some(30), first: None });
        let g = Game { first: Some((6692, 612)), ..g };
        assert!(add(&d, g.clone()));
        assert_eq!(load(&d), [g]);
        let saved = std::fs::read_to_string(file(&d, HISTORY)).unwrap();
        for name in ["MeSecret", "puuid-mine", "MeRiot", "EnemyOne", "puuid-enemy", "EnemyRiot", "summonerName", "puuid", "riotIdGameName"] {
            assert!(!saved.contains(name), "{name} leaked");
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn finished_picks_the_lane_and_laner_with_fallbacks() {
        let mut s = eog();
        s["localPlayer"]["detectedTeamPosition"] = json!("");
        let g = finished(&s, "mid", 999, 0, "16.24", 1).unwrap();
        assert_eq!((g.lane.as_str(), g.enemy), ("mid", 103));
        s["localPlayer"]["detectedTeamPosition"] = json!("BOTTOM");
        s["teams"][0]["players"][1]["championId"] = json!(81);
        let g = finished(&s, "top", 999, 0, "p", 1).unwrap();
        assert_eq!((g.lane.as_str(), g.enemy), ("adc", 81));
        s["teams"][0]["players"][0]["detectedTeamPosition"] = json!("BOTTOM");
        assert_eq!(finished(&s, "top", 81, 0, "p", 1).unwrap().enemy, 81, "two in the lane: use laner");
        assert_eq!(finished(&s, "top", 999, 0, "p", 1).unwrap().enemy, 0, "laner not on the enemy team");
        s["localPlayer"]["detectedTeamPosition"] = json!("UTILITY");
        s["teams"][0]["players"][0]["detectedTeamPosition"] = json!("UTILITY");
        s["teams"][0]["players"][1]["detectedTeamPosition"] = json!("JUNGLE");
        let g = finished(&s, "top", 999, 0, "p", 1).unwrap();
        assert_eq!((g.lane.as_str(), g.enemy), ("support", 103));
        assert_eq!(g.partner, 0, "nobody was seen in the bot lane");
        let mut bot = s.clone();
        bot["teams"][0]["players"][1]["detectedTeamPosition"] = json!("BOTTOM");
        let g = finished(&bot, "top", 999, 0, "p", 1).unwrap();
        assert_eq!((g.lane.as_str(), g.enemy, g.partner), ("support", 103, 81));
        s["localPlayer"]["detectedTeamPosition"] = json!("JUNGLE");
        let g = finished(&s, "top", 999, 0, "p", 1).unwrap();
        assert_eq!((g.lane.as_str(), g.enemy), ("jungle", 81));
        let mut lost = eog();
        lost["teams"][1]["isWinningTeam"] = json!(false);
        lost["teams"][0]["isWinningTeam"] = json!(true);
        assert!(!finished(&lost, "mid", 0, 0, "p", 1).unwrap().won);
    }

    #[test]
    fn finished_rejects_remakes_bad_ids_and_other_modes() {
        let ok = eog();
        assert!(finished(&ok, "mid", 0, 0, "p", 1).is_some());
        let mut s = ok.clone();
        s["gameEndedInEarlySurrender"] = json!(true);
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "remake");
        let mut s = ok.clone();
        s["gameMode"] = json!("SWIFTPLAY");
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_some());
        for mode in ["ARAM", "URF", "PRACTICETOOL", ""] {
            s["gameMode"] = json!(mode);
            assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "mode {mode}");
        }
        let mut s = ok.clone();
        s["gameId"] = json!(0);
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none());
        s["gameId"] = json!("747001");
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "id must be a number");
        s.as_object_mut().unwrap().remove("gameId");
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "missing id");
        let mut s = ok.clone();
        s["localPlayer"]["championId"] = json!(0);
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none());
        s["localPlayer"].as_object_mut().unwrap().remove("championId");
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "missing champion");
        let mut s = ok.clone();
        s["teams"][1]["isPlayerTeam"] = json!(false);
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none(), "no player team");
        let mut s = ok.clone();
        s.as_object_mut().unwrap().remove("teams");
        assert!(finished(&s, "mid", 0, 0, "p", 1).is_none());
    }
}
