//! Somebody searched by `Name#Tag` while League is closed: who they are, as OP.GG last saw them.
//! Only a name the player typed is ever asked for, never somebody in a game. Nothing is written to disk.

use crate::advice::profile::{Plays, RankSummary, RawGame, tier_above};
use crate::lcu::{self, Rank, ids};
use crate::opgg::{Fail, OpGg};
use crate::players::Profile;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// The servers there are, as players call them.
pub const SERVERS: [&str; 15] = ["EUW", "EUNE", "NA", "KR", "BR", "LAN", "LAS", "OCE", "TR", "RU", "JP", "ME", "SG", "TW", "VN"];

/// The server a code of Riot's, or the end of a Riot ID, stands for: `LA1`, `KR1`, `euw`.
fn server(code: &str) -> Option<&'static str> {
    let code = code.trim().trim_matches('"').to_uppercase();
    let name = match code.as_str() { "LA1" => "LAN", "LA2" => "LAS", "OC1" => "OCE", "EUN1" => "EUNE", "PH2" | "TH2" | "PH" | "TH" | "SEA" => "SG", c => c.trim_end_matches(|d: char| d.is_ascii_digit()) };
    SERVERS.into_iter().find(|s| *s == name)
}

/// The server League was last set to, from its own settings: they're there while it's closed too.
pub fn home(league: &Path) -> &'static str {
    std::fs::read_to_string(league.join("Config/LeagueClientSettings.yaml")).ok()
        .and_then(|t| t.lines().find_map(|l| server(l.trim().strip_prefix("region:")?))).unwrap_or(SERVERS[0])
}

/// What's known of them. `lane` is the one they play most.
pub struct Found { pub profile: Profile, pub plays: Vec<Plays>, pub lane: String }

impl Found {
    /// An account is there on every server it was ever seen on, without anything on it.
    fn empty(&self) -> bool { self.plays.is_empty() && self.profile.games.is_empty() && self.profile.solo.name == "Unranked" }
}

/// How long one server may take.
const LIMIT: Duration = Duration::from_secs(8);

/// Look on `only`, or else where their tag points and then at `home`. Also says which server the answer is from.
pub fn find(opgg: &OpGg, riot_id: &str, home: &'static str, only: Option<&'static str>) -> Result<(Option<Found>, &'static str), Fail> {
    let Some((name, tag)) = riot_id.split_once('#').map(|(n, t)| (n.trim(), t.trim())).filter(|(n, t)| !n.is_empty() && !t.is_empty()) else { return Ok((None, home)) };
    let first = only.or(server(tag)).unwrap_or(home);
    let mut best = ask(opgg, name, tag, first)?;
    if only.is_none() && first != home && best.as_ref().is_none_or(Found::empty) && let Some(f) = ask(opgg, name, tag, home)? && (best.is_none() || !f.empty()) { return Ok((Some(f), home)) }
    Ok((best.take(), first))
}

fn ask(opgg: &OpGg, name: &str, tag: &str, server: &str) -> Result<Option<Found>, Fail> {
    Ok(opgg.player(name, tag, server, Instant::now() + LIMIT)?.map(|(who, games)| read(&who["data"]["summoner"], &games, format!("{name}#{tag}"))))
}

fn read(who: &Value, games: &Value, typed: String) -> Found {
    let n = |v: &Value| v.as_u64().unwrap_or(0) as u32;
    let rank = |r: &Value| Rank::read(&json!({"tier": r["tier"], "division": r["division"].as_u64().and_then(|d| ["I", "II", "III", "IV"].get((d as usize).checked_sub(1)?).copied()), "leaguePoints": r["lp"]}));
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let queue = |all: &Value, name: &str| list(all).into_iter().find(|q| q["game_type"] == name).unwrap_or_default();
    let now = |name: &str| {
        let q = queue(&who["league_stats"], name);
        let r = rank(&q["tier_info"]);
        RankSummary { name: r.as_ref().map_or("Unranked".into(), Rank::name), points: r.map_or(0, |r| r.points), wins: n(&q["win"]), losses: n(&q["lose"]) }
    };
    let solo = now("SOLORANKED");
    let peak = list(&who["previous_season_tiers"]).iter().find_map(|s| rank(&queue(&s["rank_entries"], "SOLORANKED")["high_rank_info"])).map(|r| r.name()).filter(|p| tier_above(p, &solo.name)).unwrap_or_default();
    // Their season on each champion, where there is one: it says more than twenty games.
    let plays = list(&who["most_champions"]["champion_stats"]).iter().filter_map(|c| {
        let (kills, helps, deaths) = (c["kill"].as_f64()?, c["assist"].as_f64()?, c["death"].as_f64()?);
        Some(Plays { champion: c["id"].as_i64()?, games: n(&c["play"]), wins: n(&c["win"]), kda: (kills + helps) / deaths.max(1.0) })
    }).filter(|p| p.games > 0).take(4).collect();
    let games = list(&games["data"]["game_history"]);
    let mut lanes: Vec<(&str, usize)> = vec![];
    for g in &games { let l = lcu::position(&g["participants"][0]["position"]); if !l.is_empty() { match lanes.iter_mut().find(|x| x.0 == l) { Some(x) => x.1 += 1, None => lanes.push((l, 1)) } } }
    // Of two they play as much, the one they played last.
    let lane = lanes.iter().rev().max_by_key(|l| l.1).map_or("", |l| l.0).to_string();
    let icon = who["profile_image_url"].as_str().and_then(|u| u.rsplit_once("profileIcon")?.1.split('.').next()?.parse().ok()).unwrap_or(0);
    // As they write it themselves.
    let name = match (who["game_name"].as_str(), who["tagline"].as_str()) { (Some(n), Some(t)) if !n.is_empty() => format!("{n}#{t}"), _ => typed };
    Found { profile: Profile { puuid: String::new(), name, icon, level: who["level"].as_i64().unwrap_or(0), solo, flex: now("FLEXRANKED"), peak, games: games.iter().filter_map(game).collect() }, plays, lane }
}

fn game(g: &Value) -> Option<RawGame> {
    let p = &g["participants"][0];
    let s = &p["stats"];
    let n = |k: &str| s[k].as_i64().unwrap_or(0);
    let (queue, mode) = match g["game_type"].as_str().unwrap_or("") {
        "SOLORANKED" => (420, "CLASSIC"), "FLEXRANKED" => (440, "CLASSIC"), "ARAM" => (450, "ARAM"), "ARENA" => (1700, "CHERRY"),
        "SWIFTPLAY" | "QUICKPLAY" => (480, "SWIFTPLAY"), "BOT" | "CUSTOM" | "TUTORIAL" => (0, ""), "NORMAL" => (400, "CLASSIC"), _ => (1, "OTHER"),
    };
    let (mut items, mut spells) = ([0; 6], [0; 2]);
    for (to, from) in items.iter_mut().zip(ids(&p["items"])) { *to = from }
    for (to, from) in spells.iter_mut().zip(ids(&p["spells"])) { *to = from }
    Some(RawGame {
        id: 0, me: 0, champion: p["champion_id"].as_i64()?, won: s["result"] == "WIN", seconds: g["game_length_second"].as_f64()?, queue, game_mode: mode.into(),
        score: [n("kill"), n("death"), n("assist")], cs: (n("minion_kill") + n("neutral_minion_kill")) as f64, control_wards: n("vision_wards_bought_in_game"),
        damage: n("total_damage_dealt_to_champions"), gold: n("gold_earned"), vision: 0.0, items, spells, keystone: p["rune"]["primary_rune_id"].as_i64().unwrap_or(0),
        age: g["created_at"].as_str().and_then(seconds).map_or(0, |at| crate::cache::now().saturating_sub(at)),
    })
}

/// `2026-12-28T19:29:14+09:00` as seconds since 1970.
fn seconds(t: &str) -> Option<u64> {
    let n = |from: usize, to: usize| t.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // Days since 1970, the year starting in March so that a leap day comes last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    let off = match t.as_bytes().get(19) { Some(b'+') => 1, Some(b'-') => -1, _ => 0 };
    let ahead = if off == 0 { 0 } else { off * (n(20, 22)? * 3600 + n(23, 25)? * 60) };
    u64::try_from(days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)? - ahead).ok()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const WHO: &str = "class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: game_name,tagline,profile_image_url,level,previous_season_tiers,league_stats,most_champions\nclass PreviousSeasonTier: rank_entries\nclass RankEntrie: game_type,high_rank_info\nclass HighRankInfo: tier,division\nclass RankEntrie1: game_type\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\nclass MostChampions: champion_stats\nclass ChampionStat: id,play,win,lose,kill,death,assist\n\nLolGetSummonerProfile(Data(Summoner(\"Shadowstep\",\"EUW\",\"https:\\/\\/x\\/profileIcon4568.jpg\",186,[PreviousSeasonTier([RankEntrie1(\"SOLORANKED\")]),PreviousSeasonTier([RankEntrie(\"SOLORANKED\",HighRankInfo(\"DIAMOND\",2)),RankEntrie1(\"FLEXRANKED\")])],[LeagueStat(\"SOLORANKED\",TierInfo(\"EMERALD\",4,42),180,131),LeagueStat(\"FLEXRANKED\",TierInfo(null,null,null),null,null)],MostChampions([ChampionStat(238,63,38,25,304,200,296),ChampionStat(157,20,9,11,100,0,20)]))))";
    const GAMES: &str = "class LolListSummonerMatches: data\nclass Data: game_history\nclass GameHistory: created_at,game_type,game_length_second,participants\nclass Participant: champion_id,position,items,rune,spells,stats\nclass Rune: primary_rune_id\nclass Stats: total_damage_dealt_to_champions,vision_wards_bought_in_game,kill,death,assist,minion_kill,neutral_minion_kill,gold_earned,result\n\nLolListSummonerMatches(Data([GameHistory(\"2026-12-28T19:29:14+09:00\",\"SOLORANKED\",1800,[Participant(238,\"MID\",[3137,3116],Rune(8112),[4,14],Stats(24000,2,9,2,4,220,11,13000,\"WIN\"))]),GameHistory(\"2026-12-27T19:29:14+09:00\",\"ARENA\",1200,[Participant(142,null,[],Rune(null),[],Stats(1,0,0,0,0,0,0,0,\"LOSE\"))])]))";
    const NOTHING: &str = "class A: data\nclass D: summoner\nclass S: game_name,tagline,level,league_stats\n\nA(D(S(\"Shadowstep\",\"EUW\",30,[])))";

    /// OP.GG with one player on one server, an empty account of theirs on another, and nobody elsewhere. Also what it was asked.
    pub fn opgg(there: &'static str, empty: &'static str) -> (OpGg, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let seen = asked.clone();
        let url = lcu::tests::serve_all(move |_, body| {
            let v: Value = serde_json::from_str(body).unwrap();
            let (tool, region) = (v["params"]["name"].as_str().unwrap(), v["params"]["arguments"]["region"].as_str().unwrap().to_string());
            let about = tool == "lol_get_summoner_profile";
            if about { seen.lock().unwrap().push(region.clone()) }
            let said = |t: &str| json!({"result": {"content": [{"type": "text", "text": t}]}}).to_string();
            (200, "", match (about, region.as_str()) {
                (true, r) if r == there => said(WHO), (false, r) if r == there => said(GAMES), (true, r) if r == empty => said(NOTHING),
                _ => json!({"error": {"code": -32600, "message": "Summoner not found"}}).to_string(),
            })
        });
        (OpGg { agent: crate::statics::web(), url, limit: Duration::from_secs(5), shared: String::new(), resting: Default::default() }, asked)
    }

    #[test]
    fn a_player_is_read_as_opgg_writes_them() {
        let (f, at) = find(&opgg("EUW", "").0, " shadowstep # euw ", "EUNE", None).unwrap();
        let (f, p) = { let f = f.unwrap(); let p = f.profile.clone(); (f, p) };
        assert_eq!((at, p.name.as_str(), p.icon, p.level, p.peak.as_str()), ("EUW", "Shadowstep#EUW", 4568, 186, "Diamond II"));
        assert_eq!((p.solo.name.as_str(), p.solo.points, p.solo.record_words().as_str(), p.flex.name.as_str()), ("Emerald IV", 42, "58% of 311", "Unranked"));
        assert_eq!((f.plays[0].champion, f.plays[0].games, f.plays[0].wins, f.plays[0].kda, f.plays[1].kda), (238, 63, 38, 3.0, 120.0));
        let g = &p.games[0];
        assert_eq!((f.lane.as_str(), p.games.len(), g.won, g.score, g.cs, g.items, g.spells, g.keystone, g.control_wards), ("mid", 2, true, [9, 2, 4], 231.0, [3137, 3116, 0, 0, 0, 0], [4, 14], 8112, 2));
        assert_eq!(crate::advice::profile::last_games(&p.games, 5)[1].queue_label, "Arena");
    }

    #[test]
    fn the_tag_says_where_to_look_first_and_your_own_server_comes_next() {
        let (o, asked) = opgg("EUNE", "EUW");
        let on = |id: &str, only| find(&o, id, "EUNE", only).map(|(f, at)| (f.map(|f| f.empty()), at)).unwrap();
        assert_eq!(on("Shadowstep#EUW", None), (Some(false), "EUNE"), "an account with nothing on it isn't the one they play on");
        assert_eq!(std::mem::take(&mut *asked.lock().unwrap()), ["EUW", "EUNE"]);
        assert_eq!(on("Shadowstep#zed", None), (Some(false), "EUNE"));
        assert_eq!(std::mem::take(&mut *asked.lock().unwrap()), ["EUNE"]);
        assert_eq!(on("Shadowstep#EUW", Some("EUW")), (Some(true), "EUW"), "only where the player said");
        assert_eq!(on("Shadowstep#EUW", Some("KR")), (None, "KR"));
        asked.lock().unwrap().clear();
        assert_eq!((on("Shadowstep#", None), on("#EUW", None)), ((None, "EUNE"), (None, "EUNE")));
        assert!(asked.lock().unwrap().is_empty(), "half a name is never sent");
        let down = OpGg { url: lcu::tests::serve(|_, _| (503, "", String::new())), ..o };
        assert!(find(&down, "Shadowstep#EUW", "EUNE", None).is_err(), "down isn't the same as nobody there");
    }

    #[test]
    fn your_server_is_read_from_leagues_settings() {
        let d = crate::cache::tests::home("away");
        assert_eq!(home(&d), "EUW");
        std::fs::create_dir_all(d.join("Config")).unwrap();
        std::fs::write(d.join("Config/LeagueClientSettings.yaml"), "install:\n    globals:\n        locale: \"en_GB\"\n        region: \"EUNE\"\n").unwrap();
        assert_eq!(home(&d), "EUNE");
        assert_eq!(["LA1", "oc1", "KR1", "NA1", "TH2", "zed", ""].map(server), [Some("LAN"), Some("OCE"), Some("KR"), Some("NA"), Some("SG"), None, None]);
    }

    /// Asks the real OP.GG for the account in LOCKET_TEST_PLAYER, `Name#KR1`: `./x.cmd live`. No name is kept here.
    #[test]
    #[ignore = "uses the network"]
    fn live_player_is_read() {
        let Ok(who) = std::env::var("LOCKET_TEST_PLAYER") else { println!("away: skipped, no LOCKET_TEST_PLAYER"); return };
        let o = OpGg { agent: crate::statics::web(), url: "https://mcp-api.op.gg/mcp".into(), limit: Duration::from_secs(8), shared: String::new(), resting: Default::default() };
        let at = Instant::now();
        let (f, server) = find(&o, &who, "EUNE", None).unwrap();
        let f = f.expect("they're there");
        println!("away: {server} in {} ms, {}, {} LP, {}, peak {:?}, level {}, icon {}, lane {:?}, {:?}, {} games, newest {:?}", at.elapsed().as_millis(), f.profile.solo.name, f.profile.solo.points, f.profile.solo.record_words(), f.profile.peak, f.profile.level, f.profile.icon, f.lane, f.plays, f.profile.games.len(), f.profile.games.first());
        assert!(!f.plays.is_empty() && f.profile.level > 0 && f.profile.icon > 0);
        assert!(find(&o, "Zzqx nobody here#QQQQ", "EUNE", None).unwrap().0.is_none());
    }

    #[test]
    fn a_time_with_its_zone_is_read() {
        assert_eq!(seconds("1970-01-01T09:00:00+09:00"), Some(0));
        assert_eq!(seconds("2024-03-01T00:00:00Z"), Some(1_709_251_200), "the day after a leap day");
        assert_eq!(seconds("2026-12-28T19:29:14+09:00"), Some(1_798_453_754));
        assert_eq!((seconds(""), seconds("yesterday, about noon")), (None, None));
    }
}
