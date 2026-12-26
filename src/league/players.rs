//! Who's in this game: the rank and form of all ten, for the loading screen (F16). Read from the League
//! client on this PC. Names are never read, and nothing here is ever written to disk.

use crate::lcu::{Lcu, Rank};
use serde_json::Value;

/// What stands on one loading screen card. Empty text is not drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player { pub champion: i64, /** "Emerald IV" */ pub rank: String, /** "Won 58% of 311" */ pub form: String, /** "Only plays Zed" */ pub fact: String }

/// Blue's five and red's five, in the order League draws them.
pub type Teams = [Vec<Player>; 2];

/// Champion and account of everyone, top lane first. A bot, or someone who hides who they are, has no account.
fn who(flow: &Value) -> [Vec<(i64, String)>; 2] {
    let game = &flow["gameData"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    ["teamOne", "teamTwo"].map(|team| {
        let mut all: Vec<(Option<usize>, i64, String)> = game[team].as_array().into_iter().flatten().map(|p| {
            let puuid = text(&p["puuid"]);
            let picked = || game["playerChampionSelections"].as_array()?.iter().find(|s| !puuid.is_empty() && s["puuid"] == puuid.as_str())?["championId"].as_i64();
            let champion = p["championId"].as_i64().filter(|c| *c > 0).or_else(picked).unwrap_or(0);
            (["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().position(|l| p["selectedPosition"] == *l), champion, puuid)
        }).collect();
        if all.iter().all(|p| p.0.is_some()) { all.sort_by_key(|p| p.0) }
        all.into_iter().map(|p| (p.1, p.2)).collect()
    })
}

/// The champion and lane `me` was dealt in the game that's starting, and the enemies with theirs. Empty lanes aren't said.
/// `None` while the client doesn't know yet.
pub type Dealt = ((i64, String), Vec<(i64, String)>);
pub fn dealt(flow: &Value, me: &str) -> Option<Dealt> {
    let lane = |id: &str| ["teamOne", "teamTwo"].iter().flat_map(|t| flow["gameData"][*t].as_array().into_iter().flatten()).find(|p| !id.is_empty() && p["puuid"] == id).map_or("", |p| crate::lcu::position(&p["selectedPosition"])).to_string();
    let teams = who(flow);
    let ours = teams.iter().position(|t| t.iter().any(|p| !me.is_empty() && p.1 == me))?;
    let mine = teams[ours].iter().find(|p| p.1 == me).filter(|p| p.0 > 0)?;
    Some(((mine.0, lane(me)), teams[1 - ours].iter().filter(|p| p.0 > 0).map(|p| (p.0, lane(&p.1))).collect()))
}

/// One finished game on the Rift: champion, won, minions a minute, minutes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Past { champion: i64, won: bool, cs: f64, minutes: f64 }

/// The newest first. Remakes and other modes don't count.
fn past(v: &Value) -> Vec<Past> {
    v["games"]["games"].as_array().into_iter().flatten().filter(|g| g["gameMode"] == "CLASSIC").filter_map(|g| {
        let (p, minutes) = (&g["participants"][0], g["gameDuration"].as_f64()? / 60.0);
        let n = |k: &str| p["stats"][k].as_f64().unwrap_or(0.0);
        (minutes >= 5.0).then_some(Past { champion: p["championId"].as_i64()?, won: p["stats"]["win"].as_bool()?, cs: (n("totalMinionsKilled") + n("neutralMinionsKilled")) / minutes, minutes })
    }).collect()
}

fn form(queue: &Value, past: &[Past]) -> String {
    let n = |k: &str| queue[k].as_i64().unwrap_or(0);
    let (won, lost) = (n("wins"), n("losses"));
    // The client often says nobody else ever lost. Then only their last games tell.
    if lost > 0 && won + lost >= 10 { return format!("Won {:.0}% of {}", 100.0 * won as f64 / (won + lost) as f64, won + lost) }
    if past.len() < 5 { return String::new() }
    format!("Won {} of last {}", past.iter().filter(|g| g.won).count(), past.len())
}

/// The one thing about them that changes how you play the lane.
fn fact(champion: i64, name: &str, past: &[Past]) -> String {
    if past.len() < 5 || name.is_empty() { return String::new() }
    let (on, all) = (past.iter().filter(|g| g.champion == champion).count(), past.len());
    let run = past.iter().take_while(|g| g.won == past[0].won).count();
    let streak = || format!("{} last {run}", if past[0].won { "Won" } else { "Lost" });
    if all >= 10 && on * 10 >= all * 7 { format!("Only plays {name}") }
    else if run >= 4 && run < all { streak() }
    else if all >= 10 && on * 10 >= all * 4 { format!("{name} main") }
    else if run == 3 { streak() }
    else if all >= 15 && on == 0 { "Not played lately".into() }
    else { String::new() }
}

fn history(lcu: &Lcu, whose: &str) -> Vec<Past> { lcu.get(&format!("/lol-match-history/v1/products/lol/{whose}/matches?begIndex=0&endIndex=19")).map(|v| past(&v)).unwrap_or_default() }

/// Ask about everyone and `tell` whenever something new is known: loading screens can be short.
/// Whether there was anyone to ask about.
pub fn read(lcu: &Lcu, name: &(dyn Fn(i64) -> String + Sync), tell: &(dyn Fn(&Teams) + Sync)) -> bool {
    let Ok(flow) = lcu.get("/lol-gameflow/v1/session") else { return false };
    let who = who(&flow);
    let teams = std::sync::Mutex::new(who.each_ref().map(|t| t.iter().map(|p| Player { champion: p.0, ..Default::default() }).collect::<Vec<_>>()));
    let everyone: Vec<(usize, usize)> = (0..5).flat_map(|i| [(0, i), (1, i)]).filter(|&(t, i)| who[t].get(i).is_some_and(|p| !p.1.is_empty())).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // A few at a time: the client is busy starting the game.
    std::thread::scope(|s| for _ in 0..3 {
        s.spawn(|| while let Some(&(t, i)) = everyone.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
            let (champion, puuid) = &who[t][i];
            let set = |f: &dyn Fn(&mut Player)| { let mut all = teams.lock().unwrap_or_else(|p| p.into_inner()); f(&mut all[t][i]); tell(&all) };
            let queue = lcu.get(&format!("/lol-ranked/v1/ranked-stats/{puuid}")).ok().map(|v| v["queueMap"]["RANKED_SOLO_5x5"].clone());
            if let Some(q) = &queue { set(&|p| p.rank = Rank::read(q).map_or("Unranked".into(), |r| r.name())) }
            let past = history(lcu, puuid);
            set(&|p| (p.form, p.fact) = (form(queue.as_ref().unwrap_or(&Value::Null), &past), fact(*champion, &name(*champion), &past)));
        });
    });
    !everyone.is_empty()
}

/// How many minions a minute this player usually gets, on this champion if they play it.
pub fn usual(lcu: &Lcu, champion: i64) -> Option<f64> { mean(&history(lcu, "current-summoner"), champion) }

fn mean(past: &[Past], champion: i64) -> Option<f64> {
    // Support games, and those given up early, say nothing about a lane.
    let of = |same: bool| { let all: Vec<f64> = past.iter().filter(|g| g.minutes >= 15.0 && g.cs >= 3.5 && (!same || g.champion == champion)).map(|g| g.cs).collect(); (all.len() >= 3).then(|| all.iter().sum::<f64>() / all.len() as f64) };
    of(true).or_else(|| of(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn games(list: &[(i64, bool)]) -> Vec<Past> { list.iter().map(|&(champion, won)| Past { champion, won, cs: 7.0, minutes: 30.0 }).collect() }

    #[test]
    fn everyone_is_listed_top_lane_first() {
        let p = |c: i64, id: &str, lane: &str| json!({"championId": c, "puuid": id, "selectedPosition": lane});
        let flow = json!({"gameData": {"teamOne": [p(103, "a", "MIDDLE"), p(266, "b", "TOP")], "teamTwo": [p(0, "c", ""), p(122, "", "")], "playerChampionSelections": [{"championId": 238, "puuid": "c"}]}});
        assert_eq!(who(&flow), [vec![(266, "b".into()), (103, "a".into())], vec![(238, "c".into()), (122, String::new())]], "without lanes the client's order stays, and a bot has no account");
        assert_eq!(who(&Value::Null), [vec![], vec![]]);
        assert_eq!(dealt(&flow, "c"), Some(((238, String::new()), vec![(266, "top".into()), (103, "mid".into())])));
        assert_eq!((dealt(&flow, "x"), dealt(&flow, ""), dealt(&Value::Null, "a")), (None, None, None));
    }

    #[test]
    fn what_a_card_says() {
        let zed: Vec<(i64, bool)> = (0..20).map(|i| (if i % 5 == 0 { 103 } else { 238 }, i % 2 == 0)).collect();
        assert_eq!(fact(238, "Zed", &games(&zed)), "Only plays Zed");
        assert_eq!(fact(122, "Darius", &games(&zed)), "Not played lately");
        assert_eq!(fact(103, "Ahri", &games(&zed)), "", "now and then is nothing special");
        let mut run = zed.clone();
        for g in &mut run[..4] { *g = (1, false) }
        run[4] = (1, true);
        assert_eq!(fact(103, "Ahri", &games(&run)), "Lost last 4");
        assert_eq!(fact(238, "Zed", &games(&zed[..4])), "", "too few games to say anything");
        assert_eq!(form(&json!({"wins": 180, "losses": 131}), &[]), "Won 58% of 311");
        assert_eq!(form(&json!({"wins": 180, "losses": 0}), &games(&zed)), "Won 10 of last 20");
        assert_eq!(form(&Value::Null, &games(&zed[..4])), "");
    }

    #[test]
    fn your_usual_minions_come_from_whole_lane_games() {
        let g = |champion: i64, cs: i64, seconds: i64, mode: &str| json!({"gameMode": mode, "gameDuration": seconds, "participants": [{"championId": champion, "stats": {"win": true, "totalMinionsKilled": cs, "neutralMinionsKilled": 0}}]});
        let all = past(&json!({"games": {"games": [g(103, 180, 1800, "CLASSIC"), g(103, 210, 1800, "CLASSIC"), g(238, 240, 1800, "CLASSIC"), g(412, 30, 1800, "CLASSIC"), g(1, 900, 1200, "ARAM"), g(1, 5, 200, "CLASSIC")]}}));
        assert_eq!(all.len(), 4, "neither ARAM nor a remake");
        assert_eq!(mean(&all, 103), Some(7.0), "two on Ahri are too few, so all three lane games");
        assert_eq!(mean(&all[..2], 103), None);
    }

    #[test]
    fn a_silent_client_leaves_the_loading_screen_alone() {
        let told = std::sync::Mutex::new(vec![]);
        let base = crate::lcu::tests::serve(|what, _| match what.strip_prefix("GET ").unwrap() {
            "/lol-gameflow/v1/session" => (200, "", json!({"gameData": {"teamOne": [{"championId": 103, "puuid": "a"}], "teamTwo": [{"championId": 238, "puuid": "z"}]}}).to_string()),
            u if u.ends_with("/ranked-stats/z") => (200, "", json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "EMERALD", "division": "IV", "wins": 180, "losses": 131}}}).to_string()),
            _ => (500, "", "{}".into()),
        });
        assert!(read(&Lcu::test(base), &|_| "Zed".into(), &|t| told.lock().unwrap().push(t.clone())));
        let last = told.lock().unwrap().pop().unwrap();
        assert_eq!(last[1], [Player { champion: 238, rank: "Emerald IV".into(), form: "Won 58% of 311".into(), fact: String::new() }]);
        assert_eq!(last[0], [Player { champion: 103, ..Default::default() }]);
    }
}
