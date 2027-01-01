//! Who's in this game: the rank and form of all ten, for the loading screen (F16). Read from the League
//! client on this PC. Names are never read, and nothing here is ever written to disk.

use crate::advice::habits::{Deed, Spot, Track};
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

/// One enemy in a running game, for the in-game scouting row and the player page.
/// `name` is empty when streamer mode hides it or the player is a bot: no profile opens then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnemyScout {
    pub champion: i64,
    pub puuid: String,
    /** The visible Riot ID ("Name#Tag"); empty when hidden or a bot. */
    pub name: String,
    pub lane: String,
    pub rank: String,
    pub form: String,
    pub fact: String,
    /** True for a bot: no account, no profile, ever. */
    pub bot: bool,
}

impl EnemyScout {
    /// Whether a profile may be opened for this enemy: not hidden, not a bot.
    pub fn visible(&self) -> bool { !self.name.is_empty() && !self.puuid.is_empty() && !self.bot }
}

/// The five enemies of a running game, read from the client's session. Names are read only in game,
/// never in champ select, and only where the client itself shows them.
pub fn enemies(lcu: &Lcu, me: &str) -> Vec<EnemyScout> {
    let Ok(flow) = lcu.get("/lol-gameflow/v1/session") else { return vec![] };
    let game = &flow["gameData"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mine = ["teamOne", "teamTwo"].iter().position(|t| game[*t].as_array().into_iter().flatten().any(|p| !me.is_empty() && p["puuid"] == me));
    let Some(ours) = mine else { return vec![] };
    let theirs = &game[["teamOne", "teamTwo"][1 - ours]];
    theirs.as_array().into_iter().flatten().map(|p| {
        let puuid = text(&p["puuid"]);
        let bot = puuid.is_empty();
        // The client hides the name under streamer mode; it says so in summonerName.
        let hidden = p["summonerName"].as_str().is_none_or(|n| n.is_empty()) && !bot;
        let name = if bot || hidden { String::new() } else { format!("{}#{}", text(&p["summonerName"]), text(&p["summonerTag"])).trim_end_matches('#').to_string() };
        let champion = p["championId"].as_i64().filter(|c| *c > 0).unwrap_or(0);
        EnemyScout { champion, puuid, name, lane: crate::lcu::position(&p["selectedPosition"]).into(), bot, ..Default::default() }
    }).collect()
}

/// Fill in rank, form and fact for each enemy that has an account. Asked a few at a time; the client is busy in game.
/// `tell` gets a snapshot of them all whenever one is known; it must not lock anything `all` borrows.
pub fn scout(lcu: &Lcu, name: &(dyn Fn(i64) -> String + Sync), all: &mut [EnemyScout], tell: &(dyn Fn(&[EnemyScout]) + Sync)) {
    // What each thread needs, copied out so the slice isn't held across threads.
    let jobs: Vec<(usize, String, i64)> = all.iter().enumerate().filter(|(_, e)| e.visible()).map(|(i, e)| (i, e.puuid.clone(), e.champion)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // The answers collect here, under a lock of their own: `tell` never waits on the caller's.
    let shared = std::sync::Mutex::new(all.to_vec());
    std::thread::scope(|s| for _ in 0..3 {
        let (jobs, shared, next) = (&jobs, &shared, &next);
        s.spawn(move || loop {
            let Some(&(i, ref puuid, champion)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) else { break };
            let queue = lcu.get(&format!("/lol-ranked/v1/ranked-stats/{puuid}")).ok().map(|v| v["queueMap"]["RANKED_SOLO_5x5"].clone());
            let past = history(lcu, puuid);
            let rank = queue.as_ref().and_then(Rank::read).map_or("Unranked".into(), |r| r.name());
            let form = form(queue.as_ref().unwrap_or(&Value::Null), &past);
            let fact = fact(champion, &name(champion), &past);
            let snap = {
                let mut all = shared.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(e) = all.get_mut(i) { (e.rank, e.form, e.fact) = (rank, form, fact); }
                all.clone()
            };
            tell(&snap);
        });
    });
    let done = shared.into_inner().unwrap_or_else(|p| p.into_inner());
    all.clone_from_slice(&done);
}

/// A player looked up by PUUID, for the player page. Everything is kept in memory only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub puuid: String,
    /** "Name#Tag"; empty when the client hides it. */
    pub name: String,
    pub icon: i64,
    pub level: i64,
    pub solo: crate::advice::profile::RankSummary,
    pub flex: crate::advice::profile::RankSummary,
    /** The highest rank this split, when a full tier above the current one. */
    pub peak: String,
    pub games: Vec<crate::advice::profile::RawGame>,
}

/// Read a player's profile by PUUID. `None` when the client won't say who that is (hidden or unknown).
/// Names are never written to disk or logged.
pub fn profile(lcu: &Lcu, puuid: &str) -> Option<Profile> {
    if puuid.is_empty() { return None }
    // At once: for somebody the client hasn't met, these take seconds.
    let (who, ranked, matches) = std::thread::scope(|s| {
        let ranked = s.spawn(|| lcu.get(&format!("/lol-ranked/v1/ranked-stats/{puuid}")).unwrap_or_default());
        let matches = s.spawn(|| lcu.get(&format!("/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=19")).unwrap_or_default());
        (lcu.get(&format!("/lol-summoner/v1/summoners-by-puuid-cached/{puuid}")), ranked.join().unwrap_or_default(), matches.join().unwrap_or_default())
    });
    let who = who.ok()?;
    let name = format!("{}#{}", who["gameName"].as_str()?, who["tagLine"].as_str()?);
    if who["gameName"].as_str().is_none_or(|n| n.is_empty()) { return None }
    let q =&ranked["queueMap"];
    let read_rank = |queue: &str| {
        let v = &q[queue];
        let r = Rank::read(v);
        crate::advice::profile::RankSummary {
            name: r.as_ref().map_or("Unranked".into(), |r| r.name()),
            points: r.as_ref().map_or(0, |r| r.points),
            wins: v["wins"].as_u64().unwrap_or(0) as u32,
            losses: v["losses"].as_u64().unwrap_or(0) as u32,
        }
    };
    let solo = read_rank("RANKED_SOLO_5x5");
    let flex = read_rank("RANKED_FLEX_SR");
    // The highest rank of the split, from the client's own record, when it's a full tier above now.
    // Read as a Rank so it comes out in title case ("Diamond II"), from whichever field the client fills.
    let solo_q = &ranked["queueMap"]["RANKED_SOLO_5x5"];
    let peak_at = |tier: &Value, division: &Value| Rank::read(&serde_json::json!({ "tier": tier, "division": division })).map(|r| r.name());
    let peak = peak_at(&ranked["highestPreviousSeasonEndTier"], &ranked["highestPreviousSeasonEndDivision"])
        .or_else(|| peak_at(&solo_q["highestTier"], &solo_q["highestDivision"]))
        .or_else(|| peak_at(&solo_q["previousSeasonEndTier"], &solo_q["previousSeasonEndDivision"]))
        .unwrap_or_default();
    let peak = crate::advice::profile::tier_above(&peak, &solo.name).then_some(peak).unwrap_or_default();
    let games = raw_games(&matches);
    Some(Profile {
        puuid: puuid.into(),
        name,
        icon: who["profileIconId"].as_i64().unwrap_or(0),
        level: who["summonerLevel"].as_i64().unwrap_or(0),
        solo, flex, peak, games,
    })
}

/// The client's match list as raw games for the profile page.
pub fn raw_games(v: &Value) -> Vec<crate::advice::profile::RawGame> {
    v["games"]["games"].as_array().into_iter().flatten().filter_map(|g| {
        let p = &g["participants"][0];
        let stats = &p["stats"];
        let n = |k: &str| stats[k].as_f64().unwrap_or(0.0);
        let items: Vec<i64> = (0..7).filter_map(|i| stats[&format!("item{}", i)].as_i64()).collect();
        let mut items6 = [0; 6];
        for (i, &it) in items.iter().take(6).enumerate() { items6[i] = it; }
        Some(crate::advice::profile::RawGame {
            id: g["gameId"].as_i64().unwrap_or(0),
            me: (p["participantId"].as_u64().unwrap_or(1).clamp(1, 10) - 1) as usize,
            champion: p["championId"].as_i64()?,
            won: stats["win"].as_bool()?,
            seconds: g["gameDuration"].as_f64()?,
            queue: g["queueId"].as_i64().unwrap_or(0),
            game_mode: g["gameMode"].as_str().unwrap_or("").into(),
            score: [n("kills") as i64, n("deaths") as i64, n("assists") as i64],
            cs: n("totalMinionsKilled") + n("neutralMinionsKilled"),
            control_wards: n("visionWardsBoughtInGame") as i64,
            damage: n("totalDamageDealtToChampions") as i64,
            gold: n("goldEarned") as i64,
            vision: n("visionScore"),
            items: items6,
            spells: [p["spell1Id"].as_i64().unwrap_or(0), p["spell2Id"].as_i64().unwrap_or(0)],
            keystone: stats["perk0"].as_i64().unwrap_or(0),
            age: g["gameCreation"].as_u64().map(|at| crate::cache::now().saturating_sub(at / 1000)).unwrap_or(0),
        })
    }).collect()
}

/// A finished game minute by minute, from the client's timeline of it. There are no names in it.
fn track(v: &Value, id: i64, me: usize) -> Option<Track> {
    let who = |v: &Value| v.as_u64().filter(|p| (1..=10).contains(p)).map(|p| p as usize - 1);
    let at = |v: &Value| [v["x"].as_f64().unwrap_or(0.0) as f32, v["y"].as_f64().unwrap_or(0.0) as f32];
    let mut t = Track { id, me, ..Default::default() };
    for f in v["frames"].as_array()? {
        // Somebody who isn't said stays where they were.
        let mut ten = t.minutes.last().copied().unwrap_or_default();
        for p in f["participantFrames"].as_object().into_iter().flat_map(|o| o.values()) {
            let Some(i) = who(&p["participantId"]) else { continue };
            let n = |k: &str| p[k].as_f64().unwrap_or(0.0) as f32;
            ten[i] = Spot { at: if p["position"].is_object() { at(&p["position"]) } else { ten[i].at }, minions: n("minionsKilled"), monsters: n("jungleMinionsKilled") };
        }
        t.minutes.push(ten);
        for e in f["events"].as_array().into_iter().flatten() {
            let deed = || Deed { minute: e["timestamp"].as_f64().unwrap_or(0.0) as f32 / 60000.0, at: at(&e["position"]), by: who(&e["killerId"]).into_iter().chain(e["assistingParticipantIds"].as_array().into_iter().flatten().filter_map(who)).collect(), victim: who(&e["victimId"]) };
            match e["type"].as_str().unwrap_or("") {
                "CHAMPION_KILL" => t.kills.push(deed()),
                "ELITE_MONSTER_KILL" if e["monsterType"] == "DRAGON" => t.dragons.push(deed()),
                "BUILDING_KILL" if e["buildingType"] == "TOWER_BUILDING" && e["laneType"] == "BOT_LANE" && t.bot_open.is_none() => t.bot_open = Some(deed().minute),
                _ => {}
            }
        }
    }
    (t.minutes.len() > 5).then_some(t)
}

/// How many of their last games the habits are read from, and how many are asked for at once: the client may be running a game.
const LOOKED_AT: usize = 12;
const AT_ONCE: usize = 3;

/// Do `work` for every one of `all`, a few at a time, in the same order.
fn few_at_a_time<A: Sync, B: Send>(all: &[A], work: impl Fn(&A) -> B + Sync) -> Vec<B> {
    let (next, done) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..AT_ONCE { s.spawn(|| while let Some((i, a)) = { let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst); all.get(i).map(|a| (i, a)) } { let b = work(a); done.lock().unwrap_or_else(|p| p.into_inner()).push((i, b)); }); });
    let mut done = done.into_inner().unwrap_or_else(|p| p.into_inner());
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Their last games on the Rift minute by minute, newest first. Those `known` already aren't asked for again.
pub fn tracks(lcu: &Lcu, games: &[crate::advice::profile::RawGame], known: &[Track]) -> Vec<Track> {
    let wanted: Vec<(i64, usize)> = games.iter().filter(|g| g.id > 0 && crate::advice::profile::on_rift(g)).take(LOOKED_AT).map(|g| (g.id, g.me)).collect();
    few_at_a_time(&wanted, |&(id, me)| known.iter().find(|t| t.id == id).cloned().or_else(|| track(&lcu.get(&format!("/lol-match-history/v1/game-timelines/{id}")).ok()?, id, me))).into_iter().flatten().collect()
}

/// Everyone's vision score in those games, which the timelines don't have. Of the ten players only that number is read.
pub fn add_vision(lcu: &Lcu, all: &mut [Track]) {
    let seen = few_at_a_time(all, |t| if t.vision.is_some() { t.vision } else {
        let v = lcu.get(&format!("/lol-match-history/v1/games/{}", t.id)).ok()?;
        let minutes = v["gameDuration"].as_f64().filter(|d| *d > 0.0)? as f32 / 60.0;
        let mut ten = [0.0; 10];
        for p in v["participants"].as_array()? { if let Some(i) = p["participantId"].as_u64().filter(|p| (1..=10).contains(p)) { ten[i as usize - 1] = p["stats"]["visionScore"].as_f64()? as f32 / minutes } }
        Some(ten)
    });
    for (t, v) in all.iter_mut().zip(seen) { t.vision = v }
}

/// Look a player up by `Name#Tag` through the running client. `None` when there's no such player.
/// The name is used for this one call and never kept or logged.
pub fn lookup(lcu: &Lcu, riot_id: &str) -> Option<String> {
    let (name, tag) = riot_id.split_once('#')?;
    if name.trim().is_empty() || tag.trim().is_empty() { return None }
    let v = lcu.get(&format!("/lol-summoner/v1/alias/lookup?name={}&tag={}", urlenc(name.trim()), urlenc(tag.trim()))).ok()?;
    v["puuid"].as_str().map(String::from)
}

/// The few characters a query part needs escaped. Encoded by bytes, so a non-ASCII name keeps its UTF-8.
fn urlenc(s: &str) -> String {
    s.bytes().flat_map(|b| match b { b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => vec![b as char], _ => format!("%{b:02X}").chars().collect() }).collect()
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

    #[test]
    fn enemies_are_read_with_names_only_where_the_client_shows_them() {
        let flow = json!({"gameData": {
            "teamOne": [{"championId": 103, "puuid": "me", "summonerName": "Me", "summonerTag": "EUW", "selectedPosition": "MIDDLE"}],
            "teamTwo": [
                {"championId": 238, "puuid": "z", "summonerName": "Shadow", "summonerTag": "EUW", "selectedPosition": "MIDDLE"},
                {"championId": 157, "puuid": "h", "summonerName": "", "selectedPosition": "TOP"},
                {"championId": 1, "puuid": "", "selectedPosition": "JUNGLE"},
            ],
        }});
        let base = crate::lcu::tests::serve(move |what, _| match what.strip_prefix("GET ").unwrap() {
            "/lol-gameflow/v1/session" => (200, "", flow.to_string()),
            _ => (500, "", "{}".into()),
        });
        let all = enemies(&Lcu::test(base), "me");
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].name, "Shadow#EUW");
        assert!(all[0].visible());
        assert_eq!(all[1].name, "", "streamer mode hides the name");
        assert!(!all[1].visible());
        assert!(all[2].bot, "no PUUID means a bot");
        assert!(!all[2].visible());
        assert_eq!(all[0].lane, "mid");
    }

    #[test]
    fn a_profile_is_read_by_puuid_and_never_saved() {
        let base = crate::lcu::tests::serve(|what, _| match what.strip_prefix("GET ").unwrap() {
            u if u.contains("summoners-by-puuid-cached/z") => (200, "", json!({"gameName": "Shadow", "tagLine": "EUW", "profileIconId": 4568, "summonerLevel": 186}).to_string()),
            u if u.contains("ranked-stats/z") => (200, "", json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "EMERALD", "division": "IV", "leaguePoints": 42, "wins": 180, "losses": 131}, "RANKED_FLEX_SR": {"tier": "GOLD", "division": "I", "leaguePoints": 10, "wins": 20, "losses": 10}}, "highestPreviousSeasonEndTier": "DIAMOND", "highestPreviousSeasonEndDivision": "II"}).to_string()),
            u if u.contains("match-history") => (200, "", json!({"games": {"games": []}}).to_string()),
            _ => (500, "", "{}".into()),
        });
        let p = profile(&Lcu::test(base), "z").unwrap();
        assert_eq!(p.name, "Shadow#EUW");
        assert_eq!(p.level, 186);
        assert_eq!(p.solo.name, "Emerald IV");
        assert_eq!(p.solo.points, 42);
        assert_eq!(p.solo.record_words(), "58% of 311");
        assert_eq!(p.flex.name, "Gold I");
        assert_eq!(p.peak, "Diamond II", "a full tier above Emerald, in title case");
        assert!(profile(&Lcu::test(crate::lcu::tests::serve(|_, _| (500, "", "{}".into()))), "z").is_none(), "a silent client says nothing");
        assert!(profile(&Lcu::test(crate::lcu::tests::serve(|_, _| (200, "", "{}".into()))), "").is_none(), "no PUUID, no lookup");
    }

    #[test]
    fn a_hidden_player_has_no_profile() {
        let base = crate::lcu::tests::serve(|what, _| match what.strip_prefix("GET ").unwrap() {
            u if u.contains("summoners-by-puuid-cached") => (200, "", json!({"gameName": "", "tagLine": ""}).to_string()),
            _ => (500, "", "{}".into()),
        });
        assert!(profile(&Lcu::test(base), "z").is_none(), "an empty name is hidden");
    }

    #[test]
    fn name_tag_lookup_finds_a_puuid_or_not() {
        let base = crate::lcu::tests::serve(|what, _| {
            if what.contains("alias/lookup") && what.contains("Shadow") && what.contains("EUW") {
                (200, "", json!({"puuid": "z"}).to_string())
            } else { (404, "", "{}".into()) }
        });
        let lcu = Lcu::test(base);
        assert_eq!(lookup(&lcu, "Shadow#EUW").as_deref(), Some("z"));
        assert_eq!(lookup(&lcu, "Nobody#EUW"), None, "404 means no such player");
        assert_eq!(lookup(&lcu, "nohash"), None, "without # it isn't a player lookup");
        assert_eq!(lookup(&lcu, "#EUW"), None, "no name");
        assert_eq!(lookup(&lcu, "Shadow#"), None, "no tag");
    }

    #[test]
    fn raw_games_filter_customs_bots_and_remakes() {
        let g = |queue: i64, mode: &str, seconds: i64| json!({
            "gameId": 77, "queueId": queue, "gameMode": mode, "gameDuration": seconds, "gameCreation": 1800000000000u64,
            "participants": [{"participantId": 7, "championId": 103, "spell1Id": 4, "spell2Id": 14, "timeline": {"lane": "MIDDLE"}, "stats": {
                "win": true, "kills": 5, "deaths": 3, "assists": 7, "totalMinionsKilled": 200, "neutralMinionsKilled": 10,
                "visionWardsBoughtInGame": 2, "firstBloodKill": true, "largestMultiKill": 4, "totalDamageDealtToChampions": 20000, "goldEarned": 12000,
                "visionScore": 30, "item0": 1, "item1": 2, "item2": 3, "item3": 4, "item4": 5, "item5": 6, "item6": 3340,
                "perk0": 8112, "perkSubStyle": 8200
            }}]
        });
        let all = raw_games(&json!({"games": {"games": [
            g(420, "CLASSIC", 1800), g(0, "CUSTOM_GAME", 1800), g(830, "COOP_VS_AI", 1800), g(420, "CLASSIC", 200), g(480, "SWIFTPLAY", 900),
        ]}}));
        assert_eq!(all.len(), 5, "all are parsed; filtering happens in advice::profile");
        assert_eq!(all[0].champion, 103);
        assert_eq!(all[0].score, [5, 3, 7]);
        assert_eq!(all[0].items, [1, 2, 3, 4, 5, 6]);
        assert_eq!(all[0].spells, [4, 14]);
        assert_eq!(all[0].keystone, 8112);
        assert_eq!((all[0].id, all[0].me), (77, 6), "their place among the ten, from 0");
        assert_eq!(all[0].control_wards, 2);
        let counted: Vec<_> = all.iter().filter(|g| crate::advice::profile::counts(g)).collect();
        assert_eq!(counted.len(), 2, "custom, bot and remake are out; Solo and Swiftplay stay");
    }

    #[test]
    fn a_timeline_is_read_as_the_client_writes_it() {
        let frame = |m: i64, events: Value| json!({"timestamp": m * 60029, "events": events, "participantFrames": {"1": {"participantId": 1, "minionsKilled": 7 * m, "jungleMinionsKilled": 1, "position": {"x": 7006, "y": 7270}, "totalGold": 2354}, "7": {"participantId": 7, "minionsKilled": 0, "jungleMinionsKilled": 4 * m}}});
        let event = |kind: &str, more: Value| { let mut e = json!({"type": kind, "killerId": 1, "victimId": 0, "assistingParticipantIds": [], "buildingType": "", "laneType": "", "monsterType": "", "position": {"x": 9836, "y": 4412}, "timestamp": 131686}); e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); e };
        let mut frames: Vec<Value> = (0..8).map(|m| frame(m, json!([]))).collect();
        frames[3]["events"] = json!([event("CHAMPION_KILL", json!({"victimId": 7, "assistingParticipantIds": [4, 5]})), event("ELITE_MONSTER_KILL", json!({"monsterType": "DRAGON", "killerId": 0})), event("ELITE_MONSTER_KILL", json!({"monsterType": "RIFTHERALD"})),
            event("BUILDING_KILL", json!({"buildingType": "TOWER_BUILDING", "laneType": "MID_LANE", "timestamp": 60000})), event("BUILDING_KILL", json!({"buildingType": "TOWER_BUILDING", "laneType": "BOT_LANE", "timestamp": 180000}))]);
        let base = crate::lcu::tests::serve(move |what, _| match what.strip_prefix("GET ").unwrap() {
            "/lol-match-history/v1/game-timelines/5" => (200, "", json!({"frames": frames}).to_string()),
            "/lol-match-history/v1/games/5" => (200, "", json!({"gameDuration": 1800, "participants": [{"participantId": 7, "stats": {"visionScore": 45}}]}).to_string()),
            _ => (404, "", "{}".into()),
        });
        let (lcu, game) = (Lcu::test(base), |id: i64, mode: &str| crate::advice::profile::RawGame { id, me: 6, queue: 420, game_mode: mode.into(), seconds: 1800.0, ..Default::default() });
        let mut all = tracks(&lcu, &[game(4, "CLASSIC"), game(5, "CLASSIC"), game(5, "ARAM")], &[]);
        assert_eq!(all.len(), 1, "one the client hasn't got is left out, and ARAM is never asked for");
        let t = &all[0];
        assert_eq!((t.me, t.minutes.len(), t.minutes[3][0]), (6, 8, Spot { at: [7006.0, 7270.0], minions: 21.0, monsters: 1.0 }));
        assert_eq!((&t.kills[0].by[..], t.kills[0].victim), (&[0, 3, 4][..], Some(6)));
        assert_eq!((t.dragons.len(), t.dragons[0].by.len(), t.bot_open), (1, 0, Some(3.0)));
        add_vision(&lcu, &mut all);
        assert_eq!(all[0].vision.unwrap()[6], 1.5);
        let silent = Lcu::test(crate::lcu::tests::serve(|_, _| (500, "", "{}".into())));
        assert_eq!(tracks(&silent, &[game(5, "CLASSIC")], &all), all, "a known game isn't asked for again");
    }

    /// The sliders of the players in your last games, from the open client: `./x.cmd live`. Says no names, only lanes and numbers.
    #[test]
    #[ignore = "needs the League client"]
    fn live_habits_of_real_players() {
        use crate::advice::habits::{Habits, habits, say};
        // The lockfile can outlive the client.
        let Some((lcu, you)) = Lcu::find(&crate::lcu::install_dir()).and_then(|l| { let you = l.get("/lol-summoner/v1/current-summoner").ok()?; Some((l, you)) }) else { return println!("habits: League isn't open") };
        let me = you["puuid"].as_str().unwrap().to_string();
        let mine = profile(&lcu, &me).expect("your own profile");
        let mut who = vec![me];
        for g in mine.games.iter().filter(|g| crate::advice::profile::on_rift(g)).take(3) {
            let v = lcu.get(&format!("/lol-match-history/v1/games/{}", g.id)).unwrap_or_default();
            for p in v["participantIdentities"].as_array().into_iter().flatten().filter_map(|p| p["player"]["puuid"].as_str()) { if !who.iter().any(|w| w == p) { who.push(p.into()) } }
        }
        println!("habits: {} players, {} games of yours", who.len(), mine.games.len());
        let mut seen: std::collections::BTreeMap<(&str, usize), Vec<i32>> = Default::default();
        for (i, id) in who.iter().take(16).enumerate() {
            let at = std::time::Instant::now();
            let Some(p) = profile(&lcu, id) else { println!("{i}: no profile"); continue };
            let first = at.elapsed().as_millis();
            let mut all = tracks(&lcu, &p.games, &[]);
            let mut h = habits(&all, "");
            if matches!(h, Habits::Known("support", _)) { add_vision(&lcu, &mut all); h = habits(&all, "") }
            let lanes: Vec<_> = all.iter().map(|t| t.lanes()[t.me]).collect();
            let odd = all.iter().filter(|t| { let l = t.lanes(); [0, 5].iter().any(|s| ["top", "jungle", "mid", "adc", "support"].iter().any(|w| l[*s..*s + 5].iter().filter(|x| *x == w).count() != 1)) }).count();
            print!("{i}: {first} ms, all {} ms, {} listed, {} read, {odd} with odd lanes, {lanes:?} ", at.elapsed().as_millis(), p.games.len(), all.len());
            match &h {
                Habits::Known(l, four) => { println!("=> {l} {:?} \"{}\"", four.map(|h| h.far), say(four)); for (k, h) in four.iter().enumerate() { seen.entry((l, k)).or_default().push(h.far) } }
                other => println!("=> {other:?}"),
            }
        }
        println!("habits by lane and slider: {seen:?}");
    }

    #[test]
    fn scouting_tells_a_snapshot_as_each_enemy_is_known() {
        let base = crate::lcu::tests::serve(|what, _| match what.strip_prefix("GET ").unwrap() {
            u if u.ends_with("/ranked-stats/z") => (200, "", json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "EMERALD", "division": "IV", "wins": 180, "losses": 131}}}).to_string()),
            u if u.contains("match-history") => (200, "", json!({"games": {"games": []}}).to_string()),
            _ => (500, "", "{}".into()),
        });
        let mut all = vec![
            EnemyScout { champion: 238, puuid: "z".into(), name: "Shadow#EUW".into(), lane: "mid".into(), ..Default::default() },
            EnemyScout { champion: 266, puuid: "a".into(), name: "Top#EUW".into(), lane: "top".into(), ..Default::default() },
            EnemyScout { champion: 1, puuid: String::new(), name: String::new(), lane: "jungle".into(), bot: true, ..Default::default() },
        ];
        let told = std::sync::Mutex::new(0usize);
        scout(&Lcu::test(base), &|c| if c == 238 { "Zed".into() } else { "Aatrox".into() }, &mut all, &|snap| {
            assert_eq!(snap.len(), 3, "tell gets the whole roster, not a lock on it");
            *told.lock().unwrap() += 1;
        });
        assert_eq!(*told.lock().unwrap(), 2, "tell is called once for each enemy with an account, and completes");
        assert_eq!(all[0].rank, "Emerald IV");
        assert_eq!(all[0].form, "Won 58% of 311");
        assert_eq!(all[1].rank, "Unranked", "a silent client says so");
        assert!(all[2].rank.is_empty() && all[2].form.is_empty(), "a bot is never asked about");
    }

    #[test]
    fn a_utf8_riot_id_is_encoded_by_its_bytes() {
        assert_eq!(urlenc("Café"), "Caf%C3%A9");
        assert_eq!(urlenc("Shadow"), "Shadow");
        let base = crate::lcu::tests::serve(|what, _| {
            if what.contains("alias/lookup") && what.contains("name=Caf%C3%A9") && what.contains("tag=EUW") { (200, "", json!({"puuid": "z"}).to_string()) }
            else { (404, "", "{}".into()) }
        });
        assert_eq!(lookup(&Lcu::test(base), "Café#EUW").as_deref(), Some("z"));
    }
}
