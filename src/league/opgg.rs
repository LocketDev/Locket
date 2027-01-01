//! Builds from OP.GG's public MCP endpoint. It answers in a compact constructor notation
//! (`Runes(8010,8000,[..],..)` after a `class Runes: id,..` header), so one build is about 1 KB.

use crate::lcu::ids;
use crate::matchup::Guide;
use crate::otel::span;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const URL: &str = "https://mcp-api.op.gg/mcp";
/// The rank group OP.GG answers with when none is asked for.
pub const TIER: &str = "emerald_plus";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    pub position: String,
    pub primary_style: i64,
    pub sub_style: i64,
    pub primary: Vec<i64>,
    pub secondary: Vec<i64>,
    pub shards: Vec<i64>,
    pub rune_games: i64,
    pub rune_wins: i64,
    pub spells: Vec<i64>,
    pub starter: Vec<i64>,
    pub boots: Vec<i64>,
    pub core: Vec<i64>,
    /// Popular fourth, fifth and sixth items, best first.
    pub late: [Vec<i64>; 3],
    pub skills: Vec<String>,
    /// Games of this champion with any build, and the share won. Only asked for in ARAM.
    pub overall: Option<(i64, f64)>,
    /// Whose games these are, when that isn't the rank asked for or needs saying.
    pub rank: String,
}

impl Build {
    /// A build from OP.GG's text, saved earlier.
    pub fn read(text: &str) -> Option<Build> { from_value(&parse(text).ok()?) }

    /// Whether its runes can be a page in League.
    pub fn sound(&self) -> bool { crate::counter::sound(self.primary_style, self.sub_style, &self.primary, &self.secondary) }

    /// Buy `to` where `from` was.
    pub fn swap(&mut self, from: i64, to: i64) {
        if from == to { return }
        if let Some(i) = self.core.iter().position(|x| *x == from) {
            match self.core.iter().position(|x| *x == to) { Some(j) => self.core.swap(i, j), None => self.core[i] = to }
        } else if self.boots.contains(&from) {
            self.boots.retain(|x| *x != to);
            self.boots.insert(0, to);
        } else if let Some(l) = self.late.iter_mut().find(|l| l.contains(&from)) {
            l.retain(|x| *x != to);
            if let Some(at) = l.iter().position(|x| *x == from) { l.insert(at, to) }
        }
    }

    /// `Q > E > W`: the order basic abilities reach rank five.
    pub fn max_order(&self) -> String {
        let mut count: HashMap<&str, usize> = HashMap::new();
        let mut done: Vec<&str> = vec![];
        for s in self.skills.iter().map(String::as_str).filter(|s| matches!(*s, "Q" | "W" | "E")) {
            let n = count.entry(s).or_default();
            *n += 1;
            if *n == 5 { done.push(s) }
        }
        // The order ends before the last ability is maxed.
        let mut rest: Vec<&str> = ["Q", "W", "E"].into_iter().filter(|s| !done.contains(s)).collect();
        rest.sort_by_key(|s| std::cmp::Reverse(count.get(s).copied().unwrap_or(0)));
        done.extend(rest);
        done.join(" > ")
    }
}

/// `Kai'Sa` → `KAISA`, `Nunu & Willump` → `NUNU_WILLUMP`, `Dr. Mundo` → `DR_MUNDO`.
pub fn champion_key(name: &str) -> String {
    let name = name.replace(['\'', '.', '’'], "");
    name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty())
        .collect::<Vec<_>>().join("_").to_uppercase()
}

/// Why a question to OP.GG failed. `Later` may work soon, after the seconds it asked for, if any.
#[derive(Debug)]
pub enum Fail { Later(String, Option<u64>), Never(String) }

impl Fail { pub fn said(self) -> String { match self { Fail::Later(e, _) | Fail::Never(e) => e } } }

/// `limit` is the longest one build may take, however many questions it needs.
pub struct OpGg {
    pub agent: ureq::Agent,
    pub url: String,
    pub limit: Duration,
    /// Our own cache of OP.GG's answers (`api/`), asked first. Empty: always ask OP.GG.
    pub shared: String,
    /// The cache didn't answer: leave it alone until then.
    pub resting: Mutex<Option<Instant>>,
}

const SHARED: &str = "https://gspil.dev/locket";
/// The cache gets this long, so OP.GG itself can still answer within `limit`.
const SHARED_LIMIT: Duration = Duration::from_millis(2000);
/// A matchup nobody asked for lately takes OP.GG 2.5 s, also when it's asked by the cache, which waits 4 s for it. Asking again from here would only start over.
const GUIDE_LIMIT: Duration = Duration::from_millis(4300);
const REST: Duration = Duration::from_secs(300);

impl OpGg {
    pub fn new(agent: ureq::Agent) -> OpGg {
        // A test server for OP.GG means no real cache either.
        let url = std::env::var("LOCKET_OPGG_URL").ok();
        let shared = std::env::var("LOCKET_SHARED_URL").unwrap_or_else(|_| if url.is_some() { String::new() } else { SHARED.into() });
        OpGg { agent, url: url.unwrap_or_else(|| URL.into()), limit: Duration::from_secs(5), shared, resting: Mutex::new(None) }
    }

    /// OP.GG's text from our cache. Anything but a clean answer means asking OP.GG.
    fn saved(&self, path: &str, most: Duration, until: Instant) -> Option<String> {
        let resting = || self.resting.lock().unwrap_or_else(|p| p.into_inner());
        if self.shared.is_empty() || resting().is_some_and(|t| Instant::now() < t) { return None }
        let mut sp = span("opgg.our_cache");
        let left = until.saturating_duration_since(Instant::now()).min(most).max(Duration::from_millis(1));
        let answer = self.agent.get(format!("{}/v1/{path}", self.shared)).config().timeout_global(Some(left)).timeout_connect(Some(left.min(SHARED_LIMIT))).http_status_as_error(false).build()
            .header("user-agent", concat!("locket/", env!("CARGO_PKG_VERSION"))).call();
        match answer {
            Ok(mut r) if r.status() == 200 => r.body_mut().read_to_string().ok(),
            // It knows nothing about this one, or couldn't reach OP.GG, but it works.
            Ok(r) if matches!(r.status().as_u16(), 404 | 503) => { sp.set("missing", true); None }
            // Slow for a matchup is OP.GG's doing. What the cache has is still there at once.
            Err(ureq::Error::Timeout(t)) if most == GUIDE_LIMIT && t != ureq::Timeout::Connect => { sp.fail("slow"); None }
            _ => { sp.fail("no answer"); *resting() = Some(Instant::now() + REST); None }
        }
    }

    /// Open the connection, so that the first pick doesn't wait for it: 0.2 instead of 0.5 s.
    pub fn warm(&self) {
        let _sp = span("opgg.warm");
        if self.saved("lanes", SHARED_LIMIT, Instant::now() + self.limit).is_some() { return }
        let _ = self.agent.post(&self.url).config().timeout_global(Some(self.limit)).http_status_as_error(false).build()
            .header("accept", "application/json, text/event-stream")
            .send_json(json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).map(|mut r| r.body_mut().read_to_string());
    }

    fn call(&self, tool: &'static str, args: Value, until: Instant) -> Result<String, Fail> {
        let mut sp = span("opgg.call");
        sp.set("tool", tool);
        let got = self.ask(tool, args, until);
        match &got { Ok(t) => sp.set("bytes", t.len()), Err(Fail::Later(..)) => sp.fail("no answer"), Err(Fail::Never(_)) => sp.fail("refused") }
        got
    }

    fn ask(&self, tool: &str, mut args: Value, until: Instant) -> Result<String, Fail> {
        let later = |e: String| Fail::Later(e, None);
        let left = until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        args["client_app"] = concat!("locket/", env!("CARGO_PKG_VERSION")).into();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}});
        let mut res = self.agent.post(&self.url).config().timeout_global(Some(left)).timeout_connect(Some(left.min(Duration::from_millis(2500)))).http_status_as_error(false).build()
            .header("accept", "application/json, text/event-stream")
            .send_json(&body).map_err(|_| later("Couldn't reach OP.GG".into()))?;
        let code = res.status().as_u16();
        if matches!(code, 408 | 429 | 500..) {
            let wait = res.headers().get("retry-after").and_then(|h| h.to_str().ok()?.parse().ok());
            return Err(Fail::Later("OP.GG is busy".into(), wait));
        }
        let v: Value = res.body_mut().read_json().map_err(|_| later("OP.GG sent something unexpected".into()))?;
        if let Some(e) = v["error"]["message"].as_str() { return Err(Fail::Never(format!("OP.GG: {e}"))) }
        let text = v["result"]["content"][0]["text"].as_str().ok_or_else(|| later("OP.GG sent no build".into()))?;
        if v["result"]["isError"] == true { return Err(Fail::Never(format!("OP.GG: {text}"))) }
        Ok(text.into())
    }

    fn analysis(&self, champion: &str, mode: &str, position: &str, tier: &str, fields: &[&str], until: Instant) -> Result<String, Fail> {
        let mut args = json!({"game_mode": mode, "champion": champion_key(champion), "position": position, "desired_output_fields": fields});
        // ARAM has no ranks: naming one leaves a twentieth of the games.
        if mode == "ranked" { args["tier"] = tier.into() }
        self.call("lol_get_champion_analysis", args, until)
    }

    /// Games and wins of every champion in every lane, for `draft::Lanes`.
    pub fn lanes(&self, until: Instant) -> Result<Value, Fail> {
        let fields = crate::draft::LANES.map(|l| format!("data.positions.{l}[].{{champion,play,win}}"));
        if let Some(v) = self.saved("lanes", SHARED_LIMIT, until).and_then(|t| parse(&t).ok()) { return Ok(v) }
        parse(&self.call("lol_list_lane_meta_champions", json!({"position": "all", "desired_output_fields": fields}), until)?).map_err(Fail::Never)
    }

    /// How a champion does against everyone in a lane, with advice for one of them, and OP.GG's own text.
    pub fn guide(&self, champion: &str, enemy: &str, lane: &str, until: Instant) -> Result<(Guide, String), Fail> {
        let path = format!("guide/{lane}/{}/{}", champion_key(champion), champion_key(enemy));
        if let Some(t) = self.saved(&path, GUIDE_LIMIT, until) && let Some(g) = Guide::read(&t) { return Ok((g, t)) }
        let t = self.call("lol_get_lane_matchup_guide", json!({"my_champion": champion_key(champion), "opponent_champion": champion_key(enemy), "position": lane}), until)?;
        let g = Guide::read(&t).ok_or_else(|| Fail::Never(format!("OP.GG has no {lane} matchups for {champion}")))?;
        Ok((g, t))
    }

    /// A champion's commonest partners in the lane `mine`, the champion itself playing `lane`:
    /// (partner, games, wins), the wins being the pair's. Not in our shared cache: asked straight from OP.GG.
    pub fn pairs(&self, champion: &str, lane: &str, mine: &str, until: Instant) -> Result<Vec<(i64, i64, i64)>, Fail> {
        let t = self.call("lol_get_champion_synergies", json!({"champion": champion_key(champion), "my_position": lane, "synergy_position": mine, "desired_output_fields": ["data.synergies[].{synergy_champion_id,play,win}"]}), until)?;
        synergy_rows(&t).ok_or_else(|| Fail::Never(format!("OP.GG has no {mine} partners for {champion}")))
    }

    /// Somebody's profile and last games on one server, and `None` when nobody there is called that. Never through our cache: whom a player looks up is their own business.
    pub fn player(&self, name: &str, tag: &str, server: &str, until: Instant) -> Result<Option<(Value, Value)>, Fail> {
        let ask = |tool: &'static str, more: Value| {
            let mut args = json!({"game_name": name, "tag_line": tag, "region": server});
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            self.call(tool, args, until)
        };
        let (who, games) = std::thread::scope(|s| {
            let games = s.spawn(|| ask("lol_list_summoner_matches", json!({"limit": 20, "desired_output_fields": [
                "data.game_history[].{created_at,game_length_second,game_type}", "data.game_history[].participants[].{champion_id,position,items[],spells[]}", "data.game_history[].participants[].rune.primary_rune_id",
                "data.game_history[].participants[].stats.{kill,death,assist,minion_kill,neutral_minion_kill,gold_earned,total_damage_dealt_to_champions,vision_wards_bought_in_game,result}"]})));
            let who = ask("lol_get_summoner_profile", json!({"desired_output_fields": [
                "data.summoner.{game_name,tagline,level,profile_image_url}", "data.summoner.league_stats[].{game_type,win,lose}", "data.summoner.league_stats[].tier_info.{division,lp,tier}",
                "data.summoner.most_champions.champion_stats[].{id,play,win,lose,kill,death,assist}",
                "data.summoner.previous_season_tiers[].rank_entries[].game_type", "data.summoner.previous_season_tiers[].rank_entries[].high_rank_info.{tier,division}"]}));
            (who, games.join())
        });
        let who = match who { Ok(t) => parse(&t).map_err(Fail::Never)?, Err(Fail::Never(e)) if e.contains("not found") => return Ok(None), Err(e) => return Err(e) };
        // Without their games there's still their rank and champions.
        Ok(Some((who, games.ok().and_then(Result::ok).and_then(|t| parse(&t).ok()).unwrap_or_default())))
    }

    /// The lane a champion is played in most, for queues that don't assign one.
    pub fn main_position(&self, champion: &str, until: Instant) -> Result<String, Fail> {
        if let Some(lane) = self.saved(&format!("lane/{}", champion_key(champion)), SHARED_LIMIT, until).and_then(|t| main_lane(&parse(&t).ok()?)) { return Ok(lane) }
        let t = self.analysis(champion, "ranked", "mid", TIER, &["data.summary.positions[].name", "data.summary.positions[].stats.{role_rate}"], until)?;
        let v = parse(&t).map_err(Fail::Never)?;
        main_lane(&v).ok_or_else(|| Fail::Never(format!("OP.GG has no lane for {champion}")))
    }

    /// The build, and OP.GG's own text for `Build::read` to read again later.
    pub fn build(&self, champion: &str, mode: &str, position: &str, tier: &str, until: Instant) -> Result<(Build, String), Fail> {
        // The cache holds the default rank group only.
        if matches!(mode, "ranked" | "aram") && (mode == "aram" || tier == TIER)
            && let Some(t) = self.saved(&format!("build/{mode}/{position}/{}", champion_key(champion)), SHARED_LIMIT, until) && let Some(b) = Build::read(&t).filter(Build::sound) { return Ok((b, t)) }
        let mut fields = vec![
            "champion", "position",
            "data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}",
            "data.summoner_spells.{ids[],play}",
            "data.starter_items.{ids[],play}", "data.boots.{ids[],play}", "data.core_items.{ids[],play}",
            "data.fourth_items[].{ids[],play}", "data.fifth_items[].{ids[],play}", "data.sixth_items[].{ids[],play}",
            "data.skills.{order[],play}",
        ];
        if mode == "aram" { fields.push("data.summary.average_stats.{play,win_rate}") }
        let t = self.analysis(champion, mode, position, tier, &fields, until)?;
        let v = parse(&t).map_err(Fail::Never)?;
        let b = from_value(&v).ok_or_else(|| Fail::Never(format!("OP.GG has no {position} build for {champion}")))?;
        Ok((b, t))
    }
}

fn main_lane(v: &Value) -> Option<String> {
    let list = v["data"]["summary"]["positions"].as_array()?;
    list.iter().max_by(|a, b| rate(a).total_cmp(&rate(b)))?["name"].as_str().map(str::to_lowercase)
}

/// The pair rows of a synergies answer: (partner, games, wins), the wins the pair's.
fn synergy_rows(text: &str) -> Option<Vec<(i64, i64, i64)>> {
    let v = parse(text).ok()?;
    let rows: Vec<_> = v["data"]["synergies"].as_array()?.iter().filter_map(|r| Some((r["synergy_champion_id"].as_i64()?, r["play"].as_i64()?, r["win"].as_i64()?))).collect();
    (!rows.is_empty()).then_some(rows)
}

fn rate(p: &Value) -> f64 { p["stats"]["role_rate"].as_f64().unwrap_or(0.0) }

fn from_value(v: &Value) -> Option<Build> {
    let d = &v["data"];
    let r = &d["runes"];
    let late = |k: &str| {
        let mut out = vec![];
        for id in d[k].as_array().into_iter().flatten().flat_map(|o| ids(&o["ids"])) { if !out.contains(&id) { out.push(id) } }
        out
    };
    let b = Build {
        position: v["position"].as_str().unwrap_or("").to_lowercase(),
        primary_style: r["primary_page_id"].as_i64()?,
        sub_style: r["secondary_page_id"].as_i64()?,
        primary: ids(&r["primary_rune_ids"]),
        secondary: ids(&r["secondary_rune_ids"]),
        shards: ids(&r["stat_mod_ids"]),
        rune_games: r["play"].as_i64().unwrap_or(0),
        rune_wins: r["win"].as_i64().unwrap_or(0),
        spells: ids(&d["summoner_spells"]["ids"]),
        starter: ids(&d["starter_items"]["ids"]),
        boots: ids(&d["boots"]["ids"]),
        core: ids(&d["core_items"]["ids"]),
        late: [late("fourth_items"), late("fifth_items"), late("sixth_items")],
        skills: d["skills"]["order"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(Into::into)).collect(),
        overall: { let a = &d["summary"]["average_stats"]; a["play"].as_i64().zip(a["win_rate"].as_f64()) },
        rank: String::new(),
    };
    (b.primary.len() == 4 && b.secondary.len() == 2 && b.shards.len() == 3).then_some(b)
}

/// The constructor notation as JSON: each call becomes an object with its class's field names.
pub fn parse(text: &str) -> Result<Value, String> {
    let _sp = span("opgg.parse");
    let mut classes: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut expr = "";
    let mut rest = text;
    while !rest.is_empty() {
        let (line, next) = rest.split_once('\n').unwrap_or((rest, ""));
        if let Some((name, fields)) = line.strip_prefix("class ").and_then(|l| l.split_once(':')) {
            classes.insert(name.trim(), fields.split(',').map(str::trim).collect());
        } else if !line.trim().is_empty() {
            expr = rest;
            break;
        }
        rest = next;
    }
    let mut p = Parser { s: expr.trim(), classes: &classes };
    p.value(0).ok_or_else(|| "OP.GG changed its answer format".into())
}

struct Parser<'a> { s: &'a str, classes: &'a HashMap<&'a str, Vec<&'a str>> }

impl<'a> Parser<'a> {
    fn eat(&mut self, c: char) -> bool {
        self.s = self.s.trim_start();
        match self.s.strip_prefix(c) { Some(r) => { self.s = r; true } None => false }
    }

    fn list(&mut self, end: char, depth: u32) -> Option<Vec<Value>> {
        let mut out = vec![];
        while !self.eat(end) {
            if !out.is_empty() && !self.eat(',') { return None }
            out.push(self.value(depth + 1)?);
        }
        Some(out)
    }

    fn value(&mut self, depth: u32) -> Option<Value> {
        if depth > 32 { return None }
        self.s = self.s.trim_start();
        if self.s.starts_with('"') {
            let mut it = serde_json::Deserializer::from_str(self.s).into_iter::<String>();
            let v = it.next()?.ok()?;
            self.s = &self.s[it.byte_offset()..];
            return Some(v.into());
        }
        if self.eat('[') { return Some(self.list(']', depth)?.into()) }
        let end = self.s.find(['(', ')', '[', ']', ',']).unwrap_or(self.s.len());
        let word = self.s[..end].trim();
        self.s = &self.s[end..];
        if self.eat('(') {
            let args = self.list(')', depth)?;
            let names = self.classes.get(word)?;
            return Some(names.iter().map(|n| n.to_string()).zip(args).collect::<Map<_, _>>().into());
        }
        match word {
            "" => None,
            "None" | "null" => Some(Value::Null),
            "True" | "true" => Some(true.into()),
            "False" | "false" => Some(false.into()),
            n => serde_json::from_str(n).ok(),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const AATROX: &str = "class LolGetChampionAnalysis: champion,position,data\nclass Data: core_items,boots,starter_items,fourth_items,summoner_spells,runes,skills\nclass CoreItems: ids,play,win,pick_rate\nclass FourthItem: ids,play,win\nclass Runes: id,primary_page_id,primary_rune_ids,secondary_page_id,secondary_rune_ids,stat_mod_ids,play,win,pick_rate\nclass Skills: order,play,win\n\nLolGetChampionAnalysis(\"AATROX\",\"TOP\",Data(CoreItems([6692,6610,6333],67,41,0.08),CoreItems([3047],42910,21536,0.65),CoreItems([1055,2003],955,452,0.5),[FourthItem([6333],4839,2825),FourthItem([3053],3447,1987)],FourthItem([4,14],1675,834),Runes(8010,8000,[8010,9111,9105,8299],8400,[8453,8473],[5008,5008,5001],32980,16124,0.41),Skills([\"Q\",\"E\",\"W\",\"Q\",\"Q\",\"R\",\"Q\",\"E\",\"Q\",\"E\",\"R\",\"E\",\"E\",\"W\",\"W\"],1847,1005)))";

    #[test]
    fn a_real_answer_becomes_a_build() {
        let b = from_value(&parse(AATROX).unwrap()).unwrap();
        assert_eq!((b.position.as_str(), b.primary_style, b.sub_style), ("top", 8000, 8400));
        assert_eq!(b.primary, [8010, 9111, 9105, 8299]);
        assert_eq!(b.core, [6692, 6610, 6333]);
        assert_eq!(b.late[0], [6333, 3053]);
        assert_eq!(b.spells, [4, 14]);
        assert_eq!(b.max_order(), "Q > E > W");
    }

    #[test]
    fn aram_answers_say_how_often_the_champion_wins() {
        let t = AATROX.replace("class Data: ", "class Summary: average_stats\nclass AverageStats: play,win_rate\nclass Data: summary,").replace("Data(CoreItems", "Data(Summary(AverageStats(66384,0.5)),CoreItems");
        assert_eq!(Build::read(&t).unwrap().overall, Some((66384, 0.5)));
        assert_eq!(Build::read(AATROX).unwrap().overall, None);
    }

    #[test]
    fn broken_answers_are_errors_not_panics() {
        for n in 0..AATROX.len() { let _ = parse(&AATROX[..n]); }
        assert!(parse("").is_err());
        assert!(parse(&"[".repeat(100_000)).is_err());
    }

    #[test]
    fn the_cache_is_asked_first_and_opgg_when_it_cannot_help() {
        use std::sync::{Arc, atomic::{AtomicU16, AtomicUsize, Ordering::SeqCst}};
        let (code, cached, asked) = (Arc::new(AtomicU16::new(200)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let shared = { let (code, cached) = (code.clone(), cached.clone()); crate::lcu::tests::serve(move |what, _| {
            cached.fetch_add(1, SeqCst);
            assert_eq!(what, "GET /v1/build/ranked/top/AATROX");
            (code.load(SeqCst), "", if code.load(SeqCst) == 200 { AATROX.into() } else { String::new() })
        }) };
        let url = { let asked = asked.clone(); crate::lcu::tests::serve(move |_, _| { asked.fetch_add(1, SeqCst); (200, "", json!({"result": {"content": [{"text": AATROX}]}}).to_string()) }) };
        let o = OpGg { agent: crate::statics::web(), url, limit: Duration::from_secs(5), shared, resting: Default::default() };
        let ask = |tier: &str| { assert_eq!(o.build("Aatrox", "ranked", "top", tier, Instant::now() + o.limit).unwrap().0.rune_games, 32980); (cached.load(SeqCst), asked.load(SeqCst)) };
        assert_eq!(ask(TIER), (1, 0));
        assert_eq!(ask("silver"), (1, 1), "it only has the default ranks");
        code.store(404, SeqCst);
        assert_eq!(ask(TIER), (2, 2));
        code.store(503, SeqCst);
        assert_eq!(ask(TIER), (3, 3));
        code.store(500, SeqCst);
        assert_eq!(ask(TIER), (4, 4), "it couldn't reach OP.GG, but it has the others");
        assert_eq!(ask(TIER), (4, 5), "left alone for a while after trouble");
    }

    #[test]
    fn a_rare_matchup_is_waited_for_and_the_cache_stays_in_use() {
        use std::sync::{Arc, atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst}};
        const GUIDE: &str = r#"{"data": {"counters": [{"champion_id": 238, "play": 1000, "win": 600}]}}"#;
        let (slow, asked) = (Arc::new(AtomicU64::new(2300)), Arc::new(AtomicUsize::new(0)));
        let shared = { let slow = slow.clone(); crate::lcu::tests::serve_all(move |what, _| {
            if what.contains("guide") { std::thread::sleep(Duration::from_millis(slow.load(SeqCst))); return (200, "", GUIDE.into()) }
            (200, "", AATROX.into())
        }) };
        let url = { let asked = asked.clone(); crate::lcu::tests::serve(move |_, _| { asked.fetch_add(1, SeqCst); (500, "", String::new()) }) };
        let o = OpGg { agent: crate::statics::web(), url, limit: Duration::from_secs(5), shared, resting: Default::default() };
        let guide = |ms| o.guide("Aatrox", "Zed", "top", Instant::now() + Duration::from_millis(ms));
        assert!(guide(5000).is_ok() && asked.load(SeqCst) == 0);
        assert!(guide(300).is_err(), "too slow even so");
        assert!(o.build("Aatrox", "ranked", "top", TIER, Instant::now() + o.limit).is_ok(), "and builds still come from the cache");
    }

    #[test]
    fn a_synergies_answer_becomes_pair_rows() {
        // A short real answer, as OP.GG sends it with only the needed fields asked for.
        let t = "class LolGetChampionSynergies: data\nclass Data: synergies\nclass Synergie: synergy_champion_id,play,win\n\nLolGetChampionSynergies(Data([Synergie(4,11339,5978),Synergie(112,11076,5517),Synergie(517,10177,4811)]))";
        assert_eq!(synergy_rows(t), Some(vec![(4, 11339, 5978), (112, 11076, 5517), (517, 10177, 4811)]));
        assert_eq!(synergy_rows("{}"), None);
        assert_eq!(synergy_rows("Ahri("), None);
        assert_eq!(synergy_rows("class A: b\n\nA()"), None, "no rows");
    }

    #[test]
    fn champion_names_match_opgg() {
        for (n, k) in [("Kai'Sa", "KAISA"), ("Nunu & Willump", "NUNU_WILLUMP"), ("Dr. Mundo", "DR_MUNDO"), ("Wukong", "WUKONG"), ("Aurelion Sol", "AURELION_SOL")] {
            assert_eq!(champion_key(n), k);
        }
    }

    /// A recorded OP.GG answer from tests/opgg/: (text, is_error, error message).
    fn fixture(name: &str) -> (Option<String>, bool, Option<String>) {
        let raw = match name {
            "aatrox-top-ranked" => include_str!("../../tests/opgg/aatrox-top-ranked.json"),
            "ahri-aram" => include_str!("../../tests/opgg/ahri-aram.json"),
            "kaisa-mid-ranked" => include_str!("../../tests/opgg/kaisa-mid-ranked.json"),
            "error-unknown-champion" => include_str!("../../tests/opgg/error-unknown-champion.json"),
            "edge-truncated" => include_str!("../../tests/opgg/edge-truncated.json"),
            _ => panic!("no fixture {name}"),
        };
        let v: Value = serde_json::from_str(raw).unwrap();
        (v["text"].as_str().map(Into::into), v["is_error"].as_bool().unwrap_or(false), v["error"].as_str().map(Into::into))
    }

    /// The shape every build must have, whatever the patch: 4 primary runes, 2 secondary, 3 shards,
    /// and items, spells and skills to show. Specific ids change every patch; the shape must not.
    fn shape(b: &Build) {
        assert_eq!(b.primary.len(), 4, "primary tree has 4 runes");
        assert_eq!(b.secondary.len(), 2, "secondary tree has 2 runes");
        assert_eq!(b.shards.len(), 3, "3 stat shards");
        assert!(b.primary_style > 0 && b.sub_style > 0, "both rune trees named");
        assert!(!b.core.is_empty(), "core items");
        assert!(!b.boots.is_empty(), "boots");
        assert!(!b.starter.is_empty(), "starter items");
        assert_eq!(b.spells.len(), 2, "two summoner spells");
        assert!(!b.skills.is_empty(), "skill order");
        assert!(b.rune_games > 0, "rune games counted");
    }

    #[test]
    fn recorded_ranked_build_still_parses() {
        let (text, is_error, _) = fixture("aatrox-top-ranked");
        assert!(!is_error);
        let b = Build::read(&text.unwrap()).unwrap();
        assert_eq!(b.position, "top");
        shape(&b);
        assert_eq!(b.overall, None, "ranked has no overall stats");
        assert!(!b.max_order().is_empty(), "skill max order derivable");
    }

    #[test]
    fn recorded_aram_build_has_overall_stats() {
        let (text, _, _) = fixture("ahri-aram");
        let b = Build::read(&text.unwrap()).unwrap();
        shape(&b);
        let (games, rate) = b.overall.expect("ARAM has overall stats");
        assert!(games > 0, "overall games counted");
        assert!((0.0..=1.0).contains(&rate), "win rate is a fraction");
    }

    #[test]
    fn recorded_kaisa_build_parses() {
        // Kai'Sa needs champion_key: apostrophes and spaces become KAISA.
        let (text, _, _) = fixture("kaisa-mid-ranked");
        let b = Build::read(&text.unwrap()).unwrap();
        assert_eq!(b.position, "mid");
        shape(&b);
    }

    #[test]
    fn a_truncated_answer_is_an_error_not_a_panic() {
        let (text, _, _) = fixture("edge-truncated");
        let text = text.unwrap();
        assert!(parse(&text).is_err());
        assert!(Build::read(&text).is_none());
    }
}
