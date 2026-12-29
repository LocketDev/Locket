//! Your own results, kept on this PC only (F10). Never any player's name.

use crate::{cache, draft};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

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

/// Which of your games to list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter { /** 0 is any. */ pub champion: i64, /** Who stood across from you; 0 is any. */ pub enemy: i64, /** Empty is any. */ pub lane: String, /** Empty is any. */ pub patch: String }

impl Filter {
    pub fn fits(&self, g: &Game) -> bool {
        (self.champion == 0 || g.champion == self.champion) && (self.enemy == 0 || g.enemy == self.enemy) && (self.lane.is_empty() || g.lane == self.lane) && (self.patch.is_empty() || g.patch == self.patch)
    }
}

/// Today's session summary: W/L, average CS/min, and KDA ratio.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Session { pub wins: u32, pub losses: u32, pub cs: Option<f64>, pub kda: Option<f64> }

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
        // Games kept by an older Locket don't have these.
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

/// The last read of the history file, so a draft full of events doesn't re-read and re-parse it each time.
static LAST: Mutex<Option<(PathBuf, Option<SystemTime>, u64, Vec<Game>)>> = Mutex::new(None);

pub fn load(home: &Path) -> Vec<Game> {
    let path = file(home, HISTORY);
    let meta = std::fs::metadata(&path).ok();
    let (at, len) = meta.as_ref().map_or((None, 0), |m| (m.modified().ok(), m.len()));
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((f, t, n, games)) = &*last && *f == path && *t == at && *n == len { return games.clone() }
    let read = std::fs::read_to_string(&path);
    let ok = read.is_ok();
    let games: Vec<Game> = serde_json::from_str::<Value>(&read.unwrap_or_default()).ok().and_then(|v| v.as_array().map(|l| l.iter().filter_map(parse).collect())).unwrap_or_default();
    // One that can't be read just now is tried again next time; a file created between the stat and the read is not cached under the wrong stamp.
    if ok == meta.is_some() { *last = Some((path, at, len, games.clone())); }
    games
}

/// Keep an unreadable file beside the new one, never throw it away.
fn set_aside(home: &Path, path: &Path) -> bool {
    let bad = file(home, BAD);
    let _ = std::fs::remove_file(&bad);
    std::fs::rename(path, bad).is_ok()
}

pub fn add(home: &Path, game: Game) -> bool { merge(home, vec![game]) }

/// Keep these games too. Whether anything new was in them.
pub fn merge(home: &Path, games: Vec<Game>) -> bool {
    // A game that just ended and the client's list can come at the same time.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let path = file(home, HISTORY);
    let mut all: Vec<Game> = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => vec![],
        Err(_) => return false,
        Ok(text) => match serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_array().cloned()) {
            Some(list) => list.iter().filter_map(parse).collect(),
            None => { if !set_aside(home, &path) { return false } vec![] }
        },
    };
    let mut new = false;
    for game in games {
        match all.iter_mut().find(|g| g.id == game.id) {
            None => all.push(game),
            // The client's list was faster than the end of the game, and doesn't know what the marks saw.
            Some(g) if g.early.is_none() && g.first.is_none() && (game.early.is_some() || game.first.is_some()) => *g = game,
            Some(g) if g.enemy == 0 && game.enemy > 0 => (g.lane, g.enemy, g.partner) = (game.lane, game.enemy, game.partner),
            Some(_) => continue,
        }
        new = true;
    }
    if !new { return false }
    let list: Vec<Value> = all.iter().map(value).collect();
    let done = cache::write(&path, &json!(list).to_string()).is_ok();
    // The file changed under the last read.
    if done { *LAST.lock().unwrap_or_else(|p| p.into_inner()) = None; }
    done
}

/// When the player deleted their results: games from before that don't come back from the client's list.
const SINCE: &str = "since.json";

/// The moment before which games don't come back: 0 with no file, and one that's there but unreadable fails closed.
fn since(path: &Path) -> u64 {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => 0,
        Err(_) => u64::MAX,
        Ok(t) => t.trim().parse().unwrap_or(u64::MAX),
    }
}

/// The games in the client's own list that aren't kept yet, or not with an enemy, and the team the player was on.
/// The list has only the player in it. Remakes, bots, custom games and other modes don't count.
pub fn unknown(home: &Path, list: &Value) -> Vec<(Game, i64)> {
    let since = since(&file(home, SINCE));
    let have = load(home);
    list["games"]["games"].as_array().into_iter().flatten().filter_map(listed).filter(|(g, _)| g.at > since && !have.iter().any(|h| h.id == g.id && h.enemy > 0)).collect()
}

fn listed(g: &Value) -> Option<(Game, i64)> {
    if !matches!(g["gameMode"].as_str()?, "CLASSIC" | "SWIFTPLAY") || g["gameType"] == "CUSTOM_GAME" || matches!(g["queueId"].as_i64(), Some(0 | 830..=850 | 870..=890)) { return None }
    let (p, seconds) = (&g["participants"][0], g["gameDuration"].as_f64().filter(|s| *s >= 300.0)?);
    let s = &p["stats"];
    if s["gameEndedInEarlySurrender"] == true { return None }
    let n = |k: &str| s[k].as_i64();
    let score = (|| Some([n("kills")?, n("deaths")?, n("assists")?]))();
    let cs = n("totalMinionsKilled").map(|m| ((m + n("neutralMinionsKilled").unwrap_or(0)) as f64 / seconds * 600.0).round() / 10.0);
    let game = Game {
        id: g["gameId"].as_i64().filter(|i| *i > 0)?, at: g["gameCreation"].as_u64()? / 1000 + seconds as u64,
        champion: p["championId"].as_i64().filter(|c| *c > 0)?, won: s["win"].as_bool()?, keystone: n("perk0").filter(|k| !crate::counter::is_shard(*k)).unwrap_or(0),
        patch: g["gameVersion"].as_str().unwrap_or("").split('.').take(2).collect::<Vec<_>>().join("."), score, cs,
        items: (0..6).filter_map(|i| n(&format!("item{i}"))).filter(|i| *i > 0).collect(), minutes: Some((seconds / 60.0) as i64), ..Game::default()
    };
    Some((game, p["teamId"].as_i64().unwrap_or(0)))
}

/// Who stood across from the player, from the whole game's champions. Nobody else's name is read. `lane` is empty when unknown:
/// the client's own word for lanes is often wrong, in Swiftplay always. But it lists both teams from top to support, which
/// shows as the only Smite is second in each. Else everyone sits where they fit best, with the jungler known by Smite.
pub fn place(game: &mut Game, team: i64, lane: &str, whole: &Value, lanes: &draft::Lanes) {
    let side = |ours: bool| -> Vec<(i64, bool)> {
        whole["participants"].as_array().into_iter().flatten().filter(|p| (p["teamId"].as_i64() == Some(team)) == ours)
            .filter_map(|p| Some((p["championId"].as_i64().filter(|c| *c > 0)?, p["spell1Id"] == 11 || p["spell2Id"] == 11))).collect()
    };
    let in_order = [true, false].map(side).iter().all(|t| t.iter().map(|p| p.1).eq([false, true, false, false, false]));
    let sit = |ours: bool| {
        let all = side(ours);
        if in_order { return std::array::from_fn(|n| all[n].0) }
        let smite: Vec<i64> = all.iter().filter(|p| p.1).map(|p| p.0).collect();
        let mut team: Vec<i64> = all.iter().map(|p| p.0).collect();
        if ours && !team.contains(&game.champion) { team = vec![game.champion] }
        draft::seats(&team, if smite.len() == 1 && team.contains(&smite[0]) { Some((smite[0], 2)) } else { None }, lanes)
    };
    let own = sit(true).iter().position(|c| *c == game.champion).map_or("", draft::lane_at);
    let lane = draft::lane(lane).map_or(own, |l| draft::LANES[l]);
    let Some(l) = draft::lane(lane) else { return };
    let theirs = sit(false);
    (game.lane, game.enemy) = (lane.into(), theirs[draft::place(l)]);
    game.partner = draft::partner_lane(l).map_or(0, |p| theirs[draft::place(p)]);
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

/// Wins and losses of these games.
pub fn won(games: &[&Game]) -> Record {
    let mut r = Record::default();
    for g in games { if g.won { r.wins += 1 } else { r.losses += 1 } }
    r
}

/// The most played first, then the newest, then by id. A chosen one that no game fits any more stays, so it can be let go of.
fn choices(games: &[Game], by: &Filter, of: impl Fn(&Game) -> i64, chosen: i64) -> Vec<i64> {
    let mut all: HashMap<i64, (u32, u64)> = HashMap::new();
    for g in games.iter().filter(|g| by.fits(g)) {
        let c = of(g);
        if c == 0 { continue }
        let e = all.entry(c).or_insert((0, 0));
        e.0 += 1;
        e.1 = e.1.max(g.at);
    }
    let mut out = sorted(&all);
    if chosen != 0 && !all.contains_key(&chosen) { out.insert(0, chosen) }
    out
}

fn sorted(all: &HashMap<i64, (u32, u64)>) -> Vec<i64> {
    let mut v: Vec<(i64, (u32, u64))> = all.iter().map(|(&c, &n)| (c, n)).collect();
    v.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)).then(a.0.cmp(&b.0)));
    v.into_iter().map(|c| c.0).collect()
}

/// The champions to choose from, counted over the games that fit the other filters.
pub fn champions(games: &[Game], f: &Filter) -> Vec<i64> { choices(games, &Filter { champion: 0, ..f.clone() }, |g| g.champion, f.champion) }

/// The enemies to choose from, counted over the games that fit the other filters. Unknown enemies aren't listed.
pub fn enemies(games: &[Game], f: &Filter) -> Vec<i64> { choices(games, &Filter { enemy: 0, ..f.clone() }, |g| g.enemy, f.enemy) }

fn patch_number(p: &str) -> Vec<u32> { p.split('.').map(|n| n.parse().unwrap_or(0)).collect() }

/// The patches to choose from, newest first as numbers. Empty ones aren't listed.
pub fn patches(games: &[Game], f: &Filter) -> Vec<String> {
    let by = Filter { patch: String::new(), ..f.clone() };
    let mut all: Vec<String> = vec![];
    for g in games.iter().filter(|g| by.fits(g)) {
        if !g.patch.is_empty() && !all.contains(&g.patch) { all.push(g.patch.clone()) }
    }
    all.sort_by(|a, b| patch_number(b).cmp(&patch_number(a)).then_with(|| a.cmp(b)));
    if !f.patch.is_empty() && !all.contains(&f.patch) { all.insert(0, f.patch.clone()) }
    all
}

/// Wins and losses with each champion.
pub fn records(games: &[Game]) -> HashMap<i64, Record> {
    let mut all: HashMap<i64, Record> = HashMap::new();
    for g in games { let r = all.entry(g.champion).or_default(); if g.won { r.wins += 1 } else { r.losses += 1 } }
    all
}

/// Today's games: wins and losses, average CS a minute, and the KDA over them all.
pub fn session(games: &[Game], now: u64) -> Session {
    let day = cache::day(now);
    let mut s = Session::default();
    let (mut cs, mut n, mut score, mut scored) = (0.0, 0u32, [0i64; 3], false);
    for g in games.iter().filter(|g| cache::day(g.at) == day) {
        if g.won { s.wins += 1 } else { s.losses += 1 }
        if let Some(c) = g.cs { cs += c; n += 1; }
        if let Some(sc) = g.score { for i in 0..3 { score[i] += sc[i]; } scored = true; }
    }
    if n > 0 { s.cs = Some((cs / n as f64 * 10.0).round() / 10.0); }
    if scored { s.kda = Some(((score[0] + score[2]) as f64 / score[1].max(1) as f64 * 10.0).round() / 10.0); }
    s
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
    // One pass over the games, summed per champion; each mean below is a total minus this champion's own part,
    // divided once at the end. The sums are whole numbers held in f64, exact in any order, so the results are bit-for-bit the old scan's.
    #[derive(Clone, Copy, Default)]
    struct Sum { laner_games: usize, laner_deaths: f64, faced_usual: f64, gank_games: usize, gank_deaths: f64, ganked_calm: f64 }
    let mut sums: HashMap<i64, Sum> = HashMap::new();
    let mut counts: HashMap<i64, f64> = HashMap::new();
    let (mut enemy_games, mut usual_total, mut seen, mut calm_total) = (0usize, 0.0, 0usize, 0.0);
    for g in games.iter().filter(|g| g.lane == lane) {
        let Some(early) = g.early.as_ref() else { continue };
        seen += 1;
        counts.clear();
        for &k in early.iter() { *counts.entry(k).or_default() += 1.0; }
        // Early deaths to champions not faced in this game.
        let calm = early.iter().filter(|k| !g.faced(**k)).count() as f64;
        calm_total += calm;
        if g.enemy > 0 {
            enemy_games += 1;
            let by_enemy = counts.get(&g.enemy).copied().unwrap_or(0.0);
            let by_partner = if g.partner > 0 { counts.get(&g.partner).copied().unwrap_or(0.0) } else { 0.0 };
            // Of two in the lane, the worse one is what you're used to.
            let usual = by_enemy.max(by_partner);
            usual_total += usual;
            let s = sums.entry(g.enemy).or_default();
            s.laner_games += 1; s.laner_deaths += by_enemy; s.faced_usual += usual;
            if g.partner > 0 && g.partner != g.enemy {
                let s = sums.entry(g.partner).or_default();
                s.laner_games += 1; s.laner_deaths += by_partner; s.faced_usual += usual;
            }
        }
        // Whether they were in the other games isn't saved, so only games with a gank can count.
        for (&c, &n) in counts.iter() {
            if c > 0 && !g.faced(c) {
                let s = sums.entry(c).or_default();
                s.gank_games += 1; s.gank_deaths += n; s.ganked_calm += calm;
            }
        }
    }
    // Only a champion with a game to their name can pass the filter below, and ascending, as the old scan listed them.
    let mut champions: Vec<i64> = sums.keys().copied().collect();
    champions.sort_unstable();
    let mean = |sum: f64, n: usize| if n == 0 { 0.0 } else { sum / n as f64 };
    let mut out: Vec<Killer> = champions.iter().flat_map(|&c| {
        let s = sums.get(&c).copied().unwrap_or_default();
        [Killer { champion: c, laner: true, games: s.laner_games, deaths: mean(s.laner_deaths, s.laner_games), usual: mean(usual_total - s.faced_usual, enemy_games - s.laner_games) },
         Killer { champion: c, laner: false, games: s.gank_games, deaths: mean(s.gank_deaths, s.gank_games), usual: mean(calm_total - s.ganked_calm, seen - s.gank_games) }]
    }).filter(|k| k.games >= 2 && k.deaths >= k.usual + 1.0).collect();
    out.sort_by(|a, b| (b.deaths - b.usual).total_cmp(&(a.deaths - a.usual)).then(a.champion.cmp(&b.champion)));
    out
}

/// "Delete my history": every saved personal file, missing ones are fine.
pub fn forget(home: &Path) -> std::io::Result<()> {
    // The files changed under the last read.
    *LAST.lock().unwrap_or_else(|p| p.into_inner()) = None;
    crate::styles::forget_read();
    let mut first = None;
    for name in [HISTORY, BAD, "picks.json", "plan.json", crate::styles::FILE, crate::pool::OWN, crate::me::FILE] {
        if let Err(e) = std::fs::remove_file(file(home, name)) {
            if e.kind() != ErrorKind::NotFound && first.is_none() { first = Some(e) }
        }
    }
    if let Err(e) = cache::write(&file(home, SINCE), &cache::now().to_string()) { first = first.or(Some(e)) }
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

    /// The previous implementation, kept as the reference that the one-pass `killers` is checked against.
    fn killers_reference(games: &[Game], lane: &str) -> Vec<Killer> {
        let seen: Vec<(&Game, &Vec<i64>)> = games.iter().filter(|g| g.lane == lane).filter_map(|g| Some((g, g.early.as_ref()?))).collect();
        let by = |early: &[i64], c: i64| early.iter().filter(|k| **k == c).count() as f64;
        let mean = |v: Vec<f64>| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
        let mut names: Vec<i64> = seen.iter().flat_map(|(g, e)| e.iter().copied().chain([g.enemy, g.partner])).filter(|c| *c > 0).collect();
        names.sort_unstable();
        names.dedup();
        let mut out: Vec<Killer> = names.iter().flat_map(|&c| {
            let (lost, other): (Vec<_>, Vec<_>) = seen.iter().filter(|(g, _)| g.enemy > 0).partition(|(g, _)| g.faced(c));
            let lane = Killer { champion: c, laner: true, games: lost.len(), deaths: mean(lost.iter().map(|(_, e)| by(e, c)).collect()), usual: mean(other.iter().map(|(g, e)| by(e, g.enemy).max(if g.partner > 0 { by(e, g.partner) } else { 0.0 })).collect()) };
            let ganked: Vec<_> = seen.iter().filter(|(g, e)| !g.faced(c) && e.contains(&c)).collect();
            let calm = seen.iter().filter(|(g, e)| g.faced(c) || !e.contains(&c)).map(|(g, e)| e.iter().filter(|k| !g.faced(**k)).count() as f64).collect();
            [lane, Killer { champion: c, laner: false, games: ganked.len(), deaths: mean(ganked.iter().map(|(_, e)| by(e, c)).collect()), usual: mean(calm) }]
        }).filter(|k| k.games >= 2 && k.deaths >= k.usual + 1.0).collect();
        out.sort_by(|a, b| (b.deaths - b.usual).total_cmp(&(a.deaths - a.usual)).then(a.champion.cmp(&b.champion)));
        out
    }

    /// A tiny seeded generator (splitmix64), so the random histories are the same on every run.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        }
        fn below(&mut self, n: u64) -> u64 { self.next() % n }
        fn chance(&mut self, p: u64, of: u64) -> bool { self.below(of) < p }
    }

    #[test]
    fn killers_matches_the_reference_on_seeded_random_histories() {
        const LANES: [&str; 6] = ["top", "jungle", "mid", "adc", "support", ""];
        let mut rng = Rng(0x5EED);
        for trial in 0..300 {
            let champions = match rng.below(3) { 0 => 6, 1 => 170, _ => 2 + rng.below(169) };
            let focus = if rng.chance(1, 3) { Some(LANES[rng.below(5) as usize]) } else { None };
            let mut games: Vec<Game> = vec![];
            for id in 1..=rng.below(401) as i64 {
                let lane = focus.unwrap_or(LANES[rng.below(5) as usize]);
                let enemy = if rng.chance(1, 5) { 0 } else { 1 + rng.below(champions) as i64 };
                let partner = if rng.chance(1, 2) { 0 } else { 1 + rng.below(champions) as i64 };
                let early = match rng.below(10) {
                    0 => None,
                    1 => Some(vec![]),
                    _ => {
                        let mut v: Vec<i64> = (0..rng.below(4)).map(|_| 1 + rng.below(champions) as i64).collect();
                        if !v.is_empty() && rng.chance(1, 3) { v.push(v[rng.below(v.len() as u64) as usize]); }
                        if rng.chance(1, 20) { v.push(0); }
                        Some(v)
                    }
                };
                games.push(Game { id, champion: 1 + rng.below(champions) as i64, lane: lane.into(), enemy, partner, early, won: rng.chance(1, 2), ..Game::default() });
            }
            for lane in LANES {
                assert_eq!(killers(&games, lane), killers_reference(&games, lane), "trial {trial} lane {lane:?}");
            }
        }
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
    fn games_from_an_older_locket_still_load() {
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
    fn a_matchup_needs_both_champion_and_enemy_and_an_unknown_enemy_never_matches() {
        let games = [
            game(1, 266, 157, "top", true),
            game(2, 266, 157, "top", false),
            game(3, 266, 103, "top", true),
            game(4, 103, 157, "mid", true),
            game(5, 266, 0, "top", false),
            Game { partner: 157, ..game(6, 266, 103, "top", true) },
            Game { patch: "16.23".into(), ..game(7, 266, 157, "top", true) },
        ];
        let f = Filter { champion: 266, enemy: 157, ..Filter::default() };
        let fit: Vec<&Game> = games.iter().filter(|g| f.fits(g)).collect();
        assert_eq!(fit.iter().map(|g| g.id).collect::<Vec<_>>(), [1, 2, 7], "the partner isn't the enemy");
        assert_eq!(won(&fit), Record { wins: 2, losses: 1 });
        assert_eq!(won(&[]), Record::default());
        assert!(!Filter { enemy: 157, ..Filter::default() }.fits(&games[4]), "an unknown enemy fits no enemy");
        assert!(!Filter { lane: "top".into(), ..Filter::default() }.fits(&games[3]));
        assert!(Filter { lane: "top".into(), patch: "16.24".into(), ..Filter::default() }.fits(&games[0]));
    }

    #[test]
    fn other_filters_narrow_the_choices_but_not_their_own() {
        let games = [
            game(1, 103, 238, "mid", true),
            game(2, 103, 238, "top", false),
            game(3, 103, 157, "mid", true),
            game(4, 1, 238, "mid", true),
            game(5, 1, 157, "mid", true),
            game(6, 103, 0, "mid", true),
        ];
        let lane = Filter { lane: "mid".into(), ..Filter::default() };
        assert_eq!(champions(&games, &lane), [103, 1]);
        assert_eq!(enemies(&games, &lane), [157, 238], "one game each, newest first, and the unknown left out");
        let both = Filter { champion: 103, enemy: 238, ..Filter::default() };
        assert_eq!(champions(&games, &both), [103, 1], "its own champion isn't narrowed");
        assert_eq!(enemies(&games, &both), [238, 157], "its own enemy isn't narrowed either");
        let ahri = Filter { champion: 103, ..Filter::default() };
        assert_eq!(enemies(&games, &ahri), [238, 157], "enemy 0 is never listed");
    }

    #[test]
    fn choices_go_by_most_games_then_newest_then_id() {
        let games = [
            game(1, 1, 10, "mid", true),
            game(2, 1, 10, "mid", true),
            game(3, 2, 10, "mid", true),
            game(4, 2, 10, "mid", true),
            game(5, 3, 10, "mid", true),
            game(6, 4, 10, "mid", true),
        ];
        assert_eq!(champions(&games, &Filter::default()), [2, 1, 4, 3]);
        let tie = [
            Game { at: 100, champion: 9, ..game(1, 10, 10, "mid", true) },
            Game { at: 100, champion: 8, ..game(2, 10, 10, "mid", true) },
        ];
        assert_eq!(champions(&tie, &Filter::default()), [8, 9], "the same games and time: lower id first");
    }

    #[test]
    fn patches_are_newest_first_as_numbers_and_chosen_ones_stay_listed() {
        let g = |id, patch: &str| Game { patch: patch.into(), ..game(id, 103, 238, "mid", true) };
        let games = [g(1, "16.9"), g(2, "16.24"), g(3, "16.23"), g(4, ""), g(5, "16.9")];
        assert_eq!(patches(&games, &Filter::default()), ["16.24", "16.23", "16.9"], "numbers, not words, and no empty one");
        assert_eq!(patches(&games, &Filter { patch: "16.9".into(), ..Filter::default() }), ["16.24", "16.23", "16.9"], "a patch doesn't narrow the patches");
        let mut all = games.to_vec();
        all.push(Game { lane: "top".into(), ..g(6, "15.1") });
        assert_eq!(patches(&all, &Filter { lane: "mid".into(), ..Filter::default() }), ["16.24", "16.23", "16.9"]);
        assert_eq!(patches(&all, &Filter { lane: "mid".into(), patch: "15.1".into(), ..Filter::default() }), ["15.1", "16.24", "16.23", "16.9"], "a chosen patch with nothing left comes first");
    }

    #[test]
    fn a_chosen_champion_or_enemy_with_nothing_left_is_listed_first() {
        let games = [game(1, 103, 238, "mid", true), game(2, 103, 238, "top", true)];
        assert_eq!(champions(&games, &Filter { champion: 1, enemy: 238, lane: "mid".into(), ..Filter::default() }), [1, 103]);
        assert_eq!(enemies(&games, &Filter { champion: 103, enemy: 1, lane: "mid".into(), ..Filter::default() }), [1, 238]);
        let unknown = [game(3, 103, 0, "mid", true), game(4, 103, 157, "mid", true)];
        assert!(!enemies(&unknown, &Filter::default()).contains(&0));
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

    /// Ahri mid into Zed, as the client lists it, with only the player in it.
    fn in_list(id: i64) -> Value {
        json!({"gameId": id, "gameCreation": 1_800_000_000_000u64, "gameDuration": 1800, "gameMode": "CLASSIC", "gameType": "MATCHED_GAME", "queueId": 420, "gameVersion": "16.24.700.1",
            "participants": [{"championId": 103, "teamId": 200, "stats": {"win": true, "kills": 8, "deaths": 3, "assists": 7, "totalMinionsKilled": 210, "neutralMinionsKilled": 12, "item0": 3118, "item1": 0, "item2": 3020, "item6": 3340, "perk0": 8112}}]})
    }

    #[test]
    fn games_from_before_locket_come_from_the_clients_own_list() {
        let d = cache::tests::home("history-list");
        let with = |id, k: &str, v: Value| { let mut g = in_list(id); g[k] = v; g };
        let mut remake = in_list(6);
        remake["participants"][0]["stats"]["gameEndedInEarlySurrender"] = json!(true);
        let list = json!({"games": {"games": [in_list(1), with(2, "gameMode", json!("ARAM")), with(3, "gameType", json!("CUSTOM_GAME")), with(4, "queueId", json!(870)), with(5, "gameDuration", json!(200)), remake, {"gameMode": "CLASSIC"}]}});
        let all = unknown(&d, &list);
        assert_eq!(all.iter().map(|g| (g.0.id, g.1)).collect::<Vec<_>>(), [(1, 200)]);
        let mut shard = in_list(7);
        shard["participants"][0]["stats"]["perk0"] = json!(5008);
        assert_eq!(listed(&shard).unwrap().0.keystone, 0, "none is better than a wrong one");
        let mut g = all[0].0.clone();
        // Sylas could be mid as well, but he has Smite.
        let one = |c: i64, team: i64, spell: i64| json!({"championId": c, "teamId": team, "spell1Id": 4, "spell2Id": spell});
        let whole = json!({"participants": [one(266, 100, 12), one(517, 100, 11), one(238, 100, 14), one(222, 100, 7), one(412, 100, 3), one(14, 200, 12), one(64, 200, 11), one(103, 200, 14), one(51, 200, 7), one(16, 200, 3)],
            "participantIdentities": [{"player": {"gameName": "Someone"}}]});
        place(&mut g, 200, "", &whole, &draft::tests::real());
        assert_eq!(g, Game { id: 1, at: 1_800_001_800, champion: 103, lane: "mid".into(), enemy: 238, partner: 0, won: true, keystone: 8112, patch: "16.24".into(), early: None, score: Some([8, 3, 7]), cs: Some(7.4), items: vec![3118, 3020], minutes: Some(30), first: None });
        // Listed in another order, they sit where they fit best.
        let mut mixed = whole.clone();
        mixed["participants"].as_array_mut().unwrap().reverse();
        let mut again = all[0].0.clone();
        place(&mut again, 200, "", &mixed, &draft::tests::real());
        assert_eq!(again, g);
        // A real Swiftplay game: Mel mid with a Smolder and a Diana, whom the champions alone put elsewhere.
        let swift = json!({"participants": [one(777, 100, 14), one(106, 100, 11), one(800, 100, 14), one(901, 100, 21), one(131, 100, 12), one(131, 200, 14), one(11, 200, 11), one(91, 200, 14), one(51, 200, 7), one(39, 200, 21)]});
        let mut mel = Game { champion: 800, ..Game::default() };
        place(&mut mel, 100, "", &swift, &draft::Lanes([(800, [(0, 0), (0, 0), (0, 0), (0, 0), (900, 450)])].into()));
        assert_eq!((mel.lane.as_str(), mel.enemy, mel.partner), ("mid", 91, 0));
        let mut bot = Game { champion: 16, ..g.clone() };
        place(&mut bot, 200, "", &whole, &draft::tests::real());
        assert_eq!((bot.lane.as_str(), bot.enemy, bot.partner), ("support", 412, 222));
        // Where League put you counts more, and without the whole game only your own lane is known.
        let mut top = g.clone();
        place(&mut top, 200, "top", &whole, &draft::tests::real());
        assert_eq!((top.lane.as_str(), top.enemy), ("top", 266));
        let mut alone = all[0].0.clone();
        place(&mut alone, 200, "", &Value::Null, &draft::tests::real());
        assert_eq!((alone.lane.as_str(), alone.enemy), ("mid", 0));
        assert!(merge(&d, vec![alone]) && unknown(&d, &list).len() == 1, "asked for again until the enemy is there");
        assert!(merge(&d, vec![g.clone()]) && unknown(&d, &list).is_empty());
        assert_eq!(load(&d), [g.clone()]);
        // The end of the game knows more than the list, whichever comes first.
        let seen = Game { first: Some((3118, 560)), ..g.clone() };
        assert!(add(&d, seen.clone()) && !merge(&d, vec![g]));
        assert_eq!(load(&d), [seen]);
        // Deleted is deleted.
        forget(&d).unwrap();
        std::fs::write(file(&d, SINCE), "1800001800").unwrap();
        assert!(unknown(&d, &list).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_corrupt_since_file_resurrects_no_deleted_game() {
        let d = cache::tests::home("history-since");
        let list = json!({"games": {"games": [in_list(1)]}});
        assert_eq!(unknown(&d, &list).len(), 1, "no file yet: the whole list counts");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(file(&d, SINCE), "not a number").unwrap();
        assert!(unknown(&d, &list).is_empty(), "a corrupt file fails closed, so nothing old comes back");
        std::fs::write(file(&d, SINCE), "1800001800").unwrap();
        assert!(unknown(&d, &list).is_empty(), "a game from before the deletion stays deleted");
        std::fs::write(file(&d, SINCE), "1").unwrap();
        assert_eq!(unknown(&d, &list).len(), 1, "a game from after it comes back");
        let _ = std::fs::remove_dir_all(d);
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

    #[test]
    fn session_summarises_only_todays_games() {
        let now = 1_800_000_000u64;
        // The day starts at another moment in another part of the world.
        let day = (now - 86_400..=now).find(|&t| cache::day(t) == cache::day(now)).unwrap();
        let at = |secs: u64| day + secs;
        assert_eq!(session(&[], now), Session::default(), "no games, no session");
        let games = vec![
            Game { at: at(3600), won: true, cs: Some(7.5), score: Some([8, 3, 7]), ..Game::default() },
            Game { at: at(7200), won: false, cs: Some(6.5), score: Some([2, 5, 4]), ..Game::default() },
            Game { at: day - 1, won: true, cs: Some(9.0), score: Some([10, 0, 10]), ..Game::default() },
            Game { at: day + 86_400, won: true, cs: Some(9.0), score: Some([10, 0, 10]), ..Game::default() },
        ];
        let s = session(&games, now);
        assert_eq!((s.wins, s.losses), (1, 1), "yesterday's and tomorrow's games don't count");
        assert_eq!(s.cs, Some(7.0), "average of 7.5 and 6.5");
        assert_eq!(s.kda, Some(2.6), "(8+2+7+4) / (3+5) = 2.625, rounded to 2.6");
        // A perfect game: 0 deaths counts as 1.
        let perfect = [Game { at: at(3600), won: true, score: Some([10, 0, 10]), ..Game::default() }];
        assert_eq!(session(&perfect, now).kda, Some(20.0));
        // Games without cs or score are skipped in those averages.
        let sparse = vec![
            Game { at: at(3600), won: true, ..Game::default() },
            Game { at: at(7200), won: false, cs: Some(8.0), ..Game::default() },
            Game { at: at(10_800), won: true, score: Some([5, 2, 3]), ..Game::default() },
        ];
        let s = session(&sparse, now);
        assert_eq!((s.wins, s.losses), (2, 1));
        assert_eq!(s.cs, Some(8.0), "only the one game with cs");
        assert_eq!(s.kda, Some(4.0), "only the one game with a score: (5+3)/2");
        let bare = [Game { at: at(3600), won: true, ..Game::default() }];
        assert_eq!((session(&bare, now).cs, session(&bare, now).kda), (None, None), "nothing to average");
    }
}
