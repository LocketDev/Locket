//! The League client's local API: finding it, calling it, and listening to it.
//! Listening blocks on a socket, so waiting costs no CPU.

use crate::otel::span;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use tungstenite::{Message, WebSocket, client::IntoClientRequest};

/// Marks the rune pages and item sets this app made, and so may replace.
pub const TAG: &str = "Locket";

/// Bytes of item sets League takes at once, with a little to spare: it refuses more than 65,536.
const MOST_SETS: usize = 64_000;

const SETTINGS: &str = "/lol-game-settings/v1/game-settings";
const TIMERS: &str = "MinimapEnableAllTimers";

/// Whether this app made it. Early versions wrote the name in lowercase.
fn made_here(name: &Value) -> bool { name.as_str().and_then(|n| n.get(..TAG.len())).is_some_and(|n| n.eq_ignore_ascii_case(TAG)) }

/// What Blitz calls its rune pages and item sets.
pub const BLITZ: &str = "Blitz: ";

fn left_by_blitz(name: &Value) -> bool { name.as_str().is_some_and(|n| n.starts_with(BLITZ)) }

#[derive(Clone)]
pub struct Lcu { agent: ureq::Agent, base: String, port: u16, auth: String }

/// Where League is installed: `LOCKET_LEAGUE_DIR`, else Riot's own record of it.
pub fn install_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("LOCKET_LEAGUE_DIR") { return d.into() }
    let data = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| "C:/ProgramData".into());
    recorded(&data.join("Riot Games/Metadata/league_of_legends.live/league_of_legends.live.product_settings.yaml"))
}

/// Riot's record of where League is, read again only when the record has changed: League can be installed or moved while Locket runs.
fn recorded(yaml: &Path) -> PathBuf {
    static LAST: Mutex<Option<(PathBuf, Option<SystemTime>, PathBuf)>> = Mutex::new(None);
    let at = std::fs::metadata(yaml).and_then(|m| m.modified()).ok();
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((y, t, d)) = &*last && y.as_path() == yaml && *t == at { return d.clone() }
    let read = std::fs::read_to_string(yaml);
    let ok = read.is_ok();
    let dir: PathBuf = read.ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("product_install_full_path:").map(|p| p.trim().trim_matches('"').into())))
        .unwrap_or_else(|| "C:/Riot Games/League of Legends".into());
    // One that can't be read just now is tried again next time; a file created between the stat and the read is not cached under the wrong stamp.
    if ok == at.is_some() { *last = Some((yaml.to_path_buf(), at, dir.clone())); }
    dir
}

/// Another one each time League starts, and none while it's closed.
pub fn lockfile(dir: &std::path::Path) -> Option<String> { std::fs::read_to_string(dir.join("lockfile")).ok() }

/// `LeagueClient:pid:port:password:https`
fn parse_lockfile(t: &str) -> Option<(u16, String)> {
    let mut p = t.trim().split(':').skip(2);
    let (port, pass) = (p.next()?.parse().ok()?, p.next()?);
    (!pass.is_empty()).then(|| (port, format!("Basic {}", base64(format!("riot:{pass}").as_bytes()))))
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

impl Lcu {
    /// The running client, if there is one. The lockfile exists only while it runs.
    pub fn find(dir: &std::path::Path) -> Option<Lcu> {
        let (port, auth) = parse_lockfile(&lockfile(dir)?)?;
        // The client signs its own certificate. This agent only ever talks to 127.0.0.1.
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).disable_verification(true).build();
        // Keep the connection through champ select's pauses, as the web agent does: the default 15 s drops it,
        // and every burst after a pause would pay a fresh TLS handshake before its first answer.
        let agent = ureq::Agent::config_builder().tls_config(tls).proxy(None).http_status_as_error(false)
            .max_idle_age(Duration::from_secs(180)).max_idle_connections_per_host(8)
            .timeout_global(Some(Duration::from_secs(8))).build().new_agent();
        Some(Lcu { agent, base: format!("https://127.0.0.1:{port}"), port, auth })
    }

    fn send(&self, method: &'static str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let mut sp = span("lcu.send");
        if sp.on() { sp.set("http.request.method", method); sp.set("http.route", route(path)) }
        let req = ureq::http::Request::builder().method(method).uri(format!("{}{path}", self.base))
            .header("authorization", &self.auth).header("content-type", "application/json")
            .body(body.map(Value::to_string).unwrap_or_default()).map_err(|e| e.to_string())?;
        let mut res = self.agent.run(req).map_err(|e| { sp.fail("no answer"); format!("League client: {e}") })?;
        sp.set("http.response.status_code", res.status().as_u16() as i64);
        let text = res.body_mut().read_to_string().unwrap_or_default();
        sp.set("bytes", text.len());
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if res.status().is_success() { return Ok(v) }
        sp.fail("refused");
        Err(format!("League client: {}", v["message"].as_str().filter(|m| !m.is_empty()).unwrap_or(res.status().as_str())))
    }

    pub fn get(&self, path: &str) -> Result<Value, String> { self.send("GET", path, None) }

    fn select(&self, page: i64) -> Result<Value, String> { self.send("PUT", "/lol-perks/v1/currentpage", Some(&json!(page))) }

    /// The rune pages as they are now.
    pub fn pages(&self) -> Result<Vec<RunePage>, String> {
        Ok(self.get("/lol-perks/v1/pages")?.as_array().into_iter().flatten().filter_map(|p| Some(RunePage {
            id: p["id"].as_i64()?, name: p["name"].as_str()?.into(), primary: p["primaryStyleId"].as_i64().unwrap_or(0), sub: p["subStyleId"].as_i64().unwrap_or(0),
            perks: ids(&p["selectedPerkIds"]), current: p["current"] == true, valid: p["isValid"] != false, ours: made_here(&p["name"]) && p["isDeletable"] != false,
        })).collect())
    }

    /// Select a page that's there already, the player's own too.
    pub fn use_page(&self, id: i64) -> Result<(), String> { self.select(id)?; self.took(id) }

    /// League can refuse with "Page is not deletable" what it lists as deletable, until the page is given another name
    /// (RiotGames/developer-relations#1013). This one is still known as ours, should it stay all the same.
    fn delete_page(&self, id: i64) -> Result<(), String> {
        let at = format!("/lol-perks/v1/pages/{id}");
        let gone = || self.send("DELETE", &at, None).map(|_| ());
        gone().or_else(|_| { self.send("PUT", &at, Some(&json!({"name": TAG, "isDeletable": true})))?; gone() })
    }

    /// Whether League really has this page selected and can play with it: saying "imported" when it hasn't costs a game.
    /// Only what League says outright counts, so a client that leaves these out changes nothing.
    fn took(&self, id: i64) -> Result<(), String> {
        let _sp = span("lcu.took");
        for n in 0..3 {
            let Ok(pages) = self.get("/lol-perks/v1/pages") else { return Ok(()) };
            let Some(p) = pages.as_array().into_iter().flatten().find(|p| p["id"].as_i64() == Some(id)) else { return Err("League didn't keep the page".into()) };
            if p["isValid"] == false { return Err("League says these runes don't go together".into()) }
            if p["current"] != false { return Ok(()) }
            if n > 0 { std::thread::sleep(Duration::from_millis(200)) }
            self.select(id)?;
        }
        Err("League didn't select the page".into())
    }

    /// Make this the Locket rune page and select it; gives the runes now on it. With `ours`, the runes
    /// Locket last put on this page, a page the player has changed since is only selected: `None`.
    /// The old page goes last, so a failure never leaves the player without one, and only pages this app or Blitz made are touched.
    /// Those named in `spare` are for `set_spares`, and one of them stays selected if the player chose it in League.
    pub fn set_runes(&self, name: &str, primary: i64, sub: i64, perks: &[i64], ours: Option<&[i64]>, spare: &[String]) -> Result<Option<Vec<i64>>, String> {
        let _sp = span("lcu.set_runes");
        let pages = self.get("/lol-perks/v1/pages")?;
        let mine: Vec<(i64, &Value)> = pages.as_array().into_iter().flatten()
            .filter(|p| (made_here(&p["name"]) || left_by_blitz(&p["name"])) && p["isDeletable"] != false)
            .filter_map(|p| Some((p["id"].as_i64()?, p))).collect();
        let is_spare = |p: &Value| spare.iter().any(|s| p["name"] == s.as_str());
        let tidy = |keep: i64| for (id, p) in &mine { if *id != keep && !is_spare(p) { let _ = self.delete_page(*id); } };
        if let Some((id, p)) = mine.iter().find(|(_, p)| p["name"] == name) {
            let has = ids(&p["selectedPerkIds"]);
            let (done, changed) = (same(&has, perks), ours.is_some_and(|o| !same(&has, o)));
            let theirs = ours.is_some() && mine.iter().any(|(_, p)| p["current"] == true && is_spare(p));
            if done || changed { if !theirs { self.select(*id)?; if done { self.took(*id)? } } tidy(*id); return Ok(done.then_some(has)) }
        }
        let room = self.get("/lol-perks/v1/inventory").map_or(true, |i| i["canAddCustomPage"] != false);
        if !room && mine.is_empty() { return Err("all your rune pages are in use. Delete one and Locket will use that slot from then on".into()) }
        let page = json!({"name": name, "primaryStyleId": primary, "subStyleId": sub, "selectedPerkIds": perks, "current": true});
        let made = if room { self.send("POST", "/lol-perks/v1/pages", Some(&page)) } else { Err(String::new()) };
        let (made, id) = match (made, mine.first()) {
            (Ok(v), _) => { let id = v["id"].as_i64(); (v, id) }
            // No room after all: write over the page we have.
            (Err(_), Some(&(id, _))) => { let v = self.send("PUT", &format!("/lol-perks/v1/pages/{id}"), Some(&page))?; self.select(id)?; (v, Some(id)) }
            (Err(e), None) => return Err(e),
        };
        // Checked before the old one goes.
        if let Some(id) = id { self.took(id)?; tidy(id) }
        let has = ids(&made["selectedPerkIds"]);
        Ok(Some(if has.is_empty() { perks.to_vec() } else { has }))
    }

    /// The champion's other builds, as pages beside `main` for as many as there's room. What was selected stays selected, and a
    /// page the player changed since stays as it is. Gives what's on the pages this app wrote.
    pub fn set_spares(&self, main: &str, want: &[Spare]) -> Result<Vec<(String, Vec<i64>)>, String> {
        let _sp = span("lcu.set_spares");
        let pages = self.get("/lol-perks/v1/pages")?;
        let all: Vec<&Value> = pages.as_array().into_iter().flatten().collect();
        let Some(first) = all.iter().find(|p| p["name"] == main).and_then(|p| p["id"].as_i64()) else { return Ok(vec![]) };
        let mut selected = all.iter().find(|p| p["current"] == true).and_then(|p| p["id"].as_i64()).unwrap_or(first);
        let (mut have, mut made) = (vec![], false);
        let mut gone = |id: i64| { if selected == id { selected = first } self.delete_page(id).is_ok() };
        for p in all.iter().filter(|p| made_here(&p["name"]) && p["isDeletable"] != false && p["name"] != main) {
            let (Some(id), has) = (p["id"].as_i64(), ids(&p["selectedPerkIds"])) else { continue };
            match want.iter().find(|w| p["name"] == w.name.as_str()) {
                Some(w) if same(&has, &w.perks) => have.push((w.name.clone(), has)),
                Some(w) if w.ours.as_ref().is_some_and(|o| !same(o, &has)) => have.push((w.name.clone(), w.ours.clone().unwrap_or_default())),
                _ => made |= gone(id),
            }
        }
        for w in want {
            if have.iter().any(|h| h.0 == w.name) { continue }
            if self.get("/lol-perks/v1/inventory")?["canAddCustomPage"] == false { break }
            let v = self.send("POST", "/lol-perks/v1/pages", Some(&json!({"name": w.name, "primaryStyleId": w.primary, "subStyleId": w.sub, "selectedPerkIds": w.perks, "current": false})))?;
            let has = ids(&v["selectedPerkIds"]);
            have.push((w.name.clone(), if has.is_empty() { w.perks.clone() } else { has }));
            made = true;
        }
        // Unless the player went to another page meanwhile: only from one that wasn't there before, or from nowhere, it goes back.
        let known: Vec<i64> = all.iter().filter_map(|p| p["id"].as_i64()).collect();
        if made && !self.pages()?.iter().any(|p| p.current && known.contains(&p.id)) { self.select(selected)?; }
        Ok(have)
    }

    /// Put runes and spells into the Swiftplay champions they're for, and read back what's there now.
    /// Nobody may change these any more once the queue has started.
    pub fn fill_slots(&self, want: &[Fill]) -> Result<Vec<Slot>, String> {
        let _sp = span("lcu.fill_slots");
        const AT: &str = "/lol-lobby/v1/lobby/members/localMember/player-slots";
        if self.get("/lol-gameflow/v1/gameflow-phase")? != "Lobby" { return Err("you're already in the queue".into()) }
        let before = self.get(AT)?;
        let mut all = before.clone();
        for s in all.as_array_mut().ok_or("League client: couldn't read your Swiftplay champions")? {
            let now = Slot::read(s);
            let Some(f) = want.iter().find(|f| f.champion == now.champion && f.lane == now.lane) else { continue };
            if let Some((tree, second, perks)) = f.runes.as_ref().filter(|r| !same(&r.2, &now.perks)) {
                let page = json!({"perkIds": perks, "perkStyle": tree, "perkSubStyle": second});
                s["perks"] = if s["perks"].is_object() { page } else { page.to_string().into() };
            }
            if let [a, b] = f.spells[..] { let (d, f) = keep_flash((a, b), now.spells); (s["spell1"], s["spell2"]) = (d.into(), f.into()) }
        }
        if all != before { self.send("PUT", AT, Some(&all))?; }
        let now: Vec<Slot> = self.get(AT)?.as_array().into_iter().flatten().map(Slot::read).collect();
        let took = |f: &Fill| f.runes.as_ref().is_none_or(|r| now.iter().any(|s| s.champion == f.champion && s.lane == f.lane && same(&s.perks, &r.2)));
        if want.iter().all(took) { Ok(now) } else { Err("League didn't take the runes".into()) }
    }

    /// Put `sets` in the in-game shop, next to the player's own. League takes 64 KB in all: for a player with many of
    /// their own, the last of ours stay out, and the first is the build you play.
    pub fn set_items(&self, mut sets: Vec<Value>) -> Result<(), String> {
        let _sp = span("lcu.set_items");
        let me = self.get("/lol-summoner/v1/current-summoner")?["summonerId"].as_i64().ok_or("League client: not signed in")?;
        let path = format!("/lol-item-sets/v1/item-sets/{me}/sets");
        let theirs = with_sets(self.get(&path)?, vec![]).ok_or("League client: couldn't read your item sets, so left them alone")?;
        let size = |v: &Value| v.to_string().len() + 1;
        let room = MOST_SETS.saturating_sub(size(&theirs));
        while sets.len() > 1 && sets.iter().map(size).sum::<usize>() > room { sets.pop(); }
        self.send("PUT", &path, with_sets(theirs, sets).as_ref()).map(|_| ())
    }

    /// Take our rune pages and item sets out of League again, for the uninstaller.
    pub fn forget(&self) -> Result<(), String> {
        for p in self.get("/lol-perks/v1/pages")?.as_array().into_iter().flatten().filter(|p| made_here(&p["name"]) && p["isDeletable"] != false) {
            if let Some(id) = p["id"].as_i64() { self.delete_page(id)?; }
        }
        self.set_items(vec![])
    }

    pub fn set_spells(&self, spells: &[i64], current: (i64, i64)) -> Result<(), String> {
        let &[a, b] = spells else { return Ok(()) };
        let _sp = span("lcu.set_spells");
        let (d, f) = keep_flash((a, b), current);
        self.send("PATCH", "/lol-champ-select/v1/session/my-selection", Some(&json!({"spell1Id": d, "spell2Id": f}))).map(|_| ())
    }

    /// Put a champion into the player's own entry in champ select, only ever after they pressed for it. `done` bans or locks in, without it they're only shown.
    pub fn act(&self, entry: &Value, champion: i64, done: bool) -> Result<(), String> {
        let id = entry["id"].as_i64().ok_or("League client: no turn")?;
        let mut a = entry.clone();
        (a["championId"], a["completed"], a["isInProgress"]) = (champion.into(), done.into(), false.into());
        self.send("PATCH", &format!("/lol-champ-select/v1/session/actions/{id}"), Some(&a)).map(|_| ())
    }

    /// Whether a match was found that the player hasn't accepted or declined yet.
    pub fn unanswered(&self) -> bool { self.get("/lol-matchmaking/v1/ready-check").is_ok_and(|r| r["state"] == "InProgress" && r["playerResponse"] == "None") }
    pub fn accept(&self) -> Result<(), String> { self.send("POST", "/lol-matchmaking/v1/ready-check/accept", None).map(|_| ()) }

    /// Whether the player's own settings show League's camp timers on the minimap. `None` when that was never set, or isn't said.
    pub fn camp_timers(&self) -> Option<bool> { self.get(SETTINGS).ok()?["HUD"][TIMERS].as_bool() }

    /// Turn them on, the same as in League's settings, and look whether it worked.
    pub fn show_camp_timers(&self) -> bool {
        self.send("PATCH", SETTINGS, Some(&json!({"HUD": {TIMERS: true}}))).is_ok() && self.camp_timers() == Some(true)
    }

    /// Champions the client says the player can pick. `None` when the list is missing or empty,
    /// so a changed endpoint never leaves the player with nothing.
    pub fn pickable(&self) -> Option<Vec<i64>> {
        let list = ids(&self.get("/lol-champ-select/v1/pickable-champion-ids").ok()?);
        (!list.is_empty()).then_some(list)
    }

    /// The player's solo queue rank, `None` when unranked. An error when the client doesn't say, as in its first moments.
    pub fn rank(&self) -> Result<Option<Rank>, String> {
        let all = self.get("/lol-ranked/v1/current-ranked-stats")?;
        if all["queueMap"].is_object() { Ok(Rank::read(&all["queueMap"]["RANKED_SOLO_5x5"])) } else { Err("League client: no ranks yet".into()) }
    }

    /// The end-of-game stats block, when the client gives one as an object.
    pub fn results(&self) -> Option<Value> {
        self.get("/lol-end-of-game/v1/eog-stats-block").ok().filter(|v| v.is_object())
    }

    /// Subscribe to the lobby, champ select, rune page and game phase changes, and nothing else.
    pub fn listen(&self) -> Result<Events, String> {
        let _sp = span("lcu.listen");
        let e = |e: &dyn std::fmt::Display| format!("League client: {e}");
        let mut req = format!("wss://127.0.0.1:{}/", self.port).into_client_request().map_err(|x| e(&x))?;
        req.headers_mut().insert("authorization", self.auth.parse().map_err(|x| e(&x))?);
        let tcp = TcpStream::connect(("127.0.0.1", self.port)).map_err(|x| e(&x))?;
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));
        let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true)
            .build().map_err(|x| e(&x))?.connect("127.0.0.1", tcp).map_err(|x| e(&x))?;
        let (mut ws, _) = tungstenite::client(req, tls).map_err(|x| e(&x))?;
        let _ = ws.get_ref().get_ref().set_read_timeout(None);
        for topic in ["OnJsonApiEvent_lol-champ-select_v1_session", "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase", "OnJsonApiEvent_lol-lobby_v2_lobby", "OnJsonApiEvent_lol-perks_v1_pages", "OnJsonApiEvent_lol-perks_v1_currentpage"] {
            ws.send(Message::text(json!([5, topic]).to_string())).map_err(|x| e(&x))?;
        }
        Ok(Events(ws))
    }
}

/// Another build's rune page. `ours` is what this app last put on it.
pub struct Spare { pub name: String, pub primary: i64, pub sub: i64, pub perks: Vec<i64>, pub ours: Option<Vec<i64>> }

/// A rune page in League. `ours`: this app made it, and may replace it.
#[derive(Clone, Debug, PartialEq)]
pub struct RunePage { pub id: i64, pub name: String, pub primary: i64, pub sub: i64, pub perks: Vec<i64>, pub current: bool, pub valid: bool, pub ours: bool }

pub struct Events(WebSocket<native_tls::TlsStream<TcpStream>>);

impl Events {
    /// The next change as (uri, data); `None` once the client is gone.
    pub fn next(&mut self) -> Option<(String, Value)> {
        loop {
            let m = self.0.read().ok()?;
            if m.is_close() { return None }
            let Message::Text(t) = m else { continue };
            let Ok(mut v) = serde_json::from_str::<Value>(&t) else { continue };
            let Some(uri) = v[2]["uri"].as_str().map(String::from) else { continue };
            let data = if v[2]["eventType"] == "Delete" { Value::Null } else { v[2]["data"].take() };
            return Some((uri, data));
        }
    }
}

pub fn ids(v: &Value) -> Vec<i64> { v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect() }

/// What a span calls a path: one of these, with `*` for whatever is about somebody or something, so that never gets in.
const ROUTES: [&str; 29] = [
    "/lol-champ-select/v1/pickable-champion-ids", "/lol-champ-select/v1/session", "/lol-champ-select/v1/session/actions/*", "/lol-champ-select/v1/session/my-selection",
    "/lol-champion-mastery/v1/local-player/champion-mastery", "/lol-end-of-game/v1/eog-stats-block", "/lol-game-data/assets/v1/champions/*", SETTINGS,
    "/lol-gameflow/v1/gameflow-phase", "/lol-gameflow/v1/session", "/lol-inventory/v2/inventory/CHAMPION_SKIN", "/lol-item-sets/v1/item-sets/*/sets",
    "/lol-lobby/v1/lobby/members/localMember/player-slots", "/lol-lobby/v2/lobby", "/lol-match-history/v1/game-timelines/*", "/lol-match-history/v1/games/*",
    "/lol-match-history/v1/products/lol/current-summoner/matches", "/lol-match-history/v1/products/lol/*/matches", "/lol-matchmaking/v1/ready-check", "/lol-matchmaking/v1/ready-check/accept",
    "/lol-perks/v1/currentpage", "/lol-perks/v1/inventory", "/lol-perks/v1/pages", "/lol-perks/v1/pages/*",
    "/lol-ranked/v1/current-ranked-stats", "/lol-ranked/v1/ranked-stats/*", "/lol-summoner/v1/alias/lookup", "/lol-summoner/v1/current-summoner",
    "/lol-summoner/v1/summoners-by-puuid-cached/*",
];

fn route(path: &str) -> &'static str {
    let path = path.split('?').next().unwrap_or("");
    let fits = |r: &str| r.split('/').count() == path.split('/').count() && r.split('/').zip(path.split('/')).all(|(r, p)| r == "*" || r == p);
    ROUTES.into_iter().find(|r| fits(r)).unwrap_or("other")
}

/// The same runes; the client may list them in another order.
pub fn same(a: &[i64], b: &[i64]) -> bool {
    let sorted = |v: &[i64]| { let mut v = v.to_vec(); v.sort_unstable(); v };
    sorted(a) == sorted(b)
}

/// What League calls a set nobody has named, in each of its languages (`item_sets_new_empty_set_prefix` in its texts). More of them can have a number after it.
const UNNAMED: [&str; 23] = ["New Item Set", "طاقم عناصر جديد", "Nová sada předmětů", "Neues Gegenstandsset", "Νέο Σετ Αντικειμένων", "Nuevo conjunto de objetos", "Nouveau set d'objets", "Új tárgykészlet",
    "Item Set Baru", "Nuovo set di oggetti", "新しいアイテムセット", "새로운 아이템 세트", "Nowy zestaw przedmiotów", "Novo Arsenal", "Set nou de obiecte", "Новый набор предметов", "ไอเทมเซ็ตใหม่", "Yeni Eşya Seti",
    "Bộ Trang Bị mới", "新的配装方案", "新的道具组合", "新的道具組合", "Nouveau set d’objets"];

/// A set the player once started and never put anything in: it can show for every champion, and the shop can open on it.
fn blank(set: &Value) -> bool {
    let number = |rest: &str| rest.chars().all(|c| c.is_ascii_digit() || " ()#".contains(c));
    set["title"].as_str().is_some_and(|t| UNNAMED.iter().any(|n| t.strip_prefix(n).is_some_and(number))) && set["blocks"].as_array().is_some_and(|b| b.iter().all(|b| b["items"].as_array().is_none_or(|i| i.is_empty())))
}

/// `all` with `new` in place of this app's earlier ones, and without blank ones. `None` when `all` isn't an item set
/// list: writing it back would lose the player's own sets.
fn with_sets(mut all: Value, new: Vec<Value>) -> Option<Value> {
    let sets = all.get_mut("itemSets")?.as_array_mut()?;
    sets.retain(|s| !made_here(&s["title"]) && !blank(s));
    sets.extend(new);
    Some(all)
}

/// Spells for the (D, F) keys, with Flash on the key the player has it on now (F when neither).
fn keep_flash((a, b): (i64, i64), current: (i64, i64)) -> (i64, i64) {
    const FLASH: i64 = 4;
    if a != FLASH && b != FLASH { return if current == (b, a) { (b, a) } else { (a, b) } }
    let other = if a == FLASH { b } else { a };
    if current.0 == FLASH { (FLASH, other) } else { (other, FLASH) }
}

/// League's rank name as OP.GG writes it; unranked and anything unknown give `None`.
fn rank_name(tier: &str) -> Option<&'static str> {
    Some(match tier {
        "IRON" => "iron", "BRONZE" => "bronze", "SILVER" => "silver", "GOLD" => "gold",
        "PLATINUM" => "platinum", "EMERALD" => "emerald", "DIAMOND" => "diamond",
        "MASTER" => "master", "GRANDMASTER" => "grandmaster", "CHALLENGER" => "challenger",
        _ => return None,
    })
}

/// A solo queue rank. `tier` is OP.GG's name for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rank { pub tier: &'static str, /** `II`, empty where there's only one. */ pub division: String, pub points: i64 }

impl Rank {
    pub fn read(v: &Value) -> Option<Rank> {
        let tier = rank_name(v["tier"].as_str()?)?;
        let division = v["division"].as_str().filter(|d| matches!(*d, "I" | "II" | "III" | "IV") && !matches!(tier, "master" | "grandmaster" | "challenger")).unwrap_or("");
        Some(Rank { tier, division: division.into(), points: v["leaguePoints"].as_i64().unwrap_or(0) })
    }
    /// `Gold II`
    pub fn name(&self) -> String { let (first, rest) = self.tier.split_at(1); format!("{}{rest} {}", first.to_uppercase(), self.division).trim_end().into() }
}

/// League's name for a lane as ours; empty when it's none of the five.
pub fn position(v: &Value) -> &'static str {
    match v.as_str().unwrap_or("").to_lowercase().as_str() {
        "top" => "top", "jungle" => "jungle", "middle" | "mid" => "mid", "bottom" | "adc" => "adc", "utility" | "support" => "support", _ => "",
    }
}

/// One of the two champions you bring to Swiftplay, with the runes and spells it has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot { pub champion: i64, pub lane: String, pub perks: Vec<i64>, pub spells: (i64, i64), pub skin: i64 }

/// What should go into one: tree, second tree and the nine runes, and the spells. What's empty stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fill { pub champion: i64, pub lane: String, pub runes: Option<(i64, i64, Vec<i64>)>, pub spells: Vec<i64> }

impl Slot {
    fn read(v: &Value) -> Slot {
        let id = |k: &str| v[k].as_i64().unwrap_or(0);
        // The runes come as text inside the text.
        let page = v["perks"].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or_else(|| v["perks"].clone());
        Slot { champion: id("championId"), lane: position(&v["positionPreference"]).into(), perks: ids(&page["perkIds"]), spells: (id("spell1"), id("spell2")), skin: id("skinId") }
    }

    /// The champions chosen in a lobby. Other queues can keep some from an earlier Swiftplay lobby, and those mean nothing.
    pub fn all(lobby: &Value) -> Vec<Slot> {
        let game = &lobby["gameConfig"];
        if game["gameMode"] != "SWIFTPLAY" && !matches!(game["queueId"].as_i64(), Some(480 | 490)) { return vec![] }
        lobby["localMember"]["playerSlots"].as_array().into_iter().flatten().map(Slot::read).filter(|s| s.champion > 0).collect()
    }
}

/// What champ select says about the local player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick { pub champion: i64, pub locked: bool, pub position: String, pub spells: (i64, i64), /** The champion times 1000, plus which of its skins; 0 when League doesn't say. */ pub skin: i64 }

impl Pick {
    pub fn from_session(s: &Value) -> Option<Pick> {
        let cell = s["localPlayerCellId"].as_i64()?;
        let me = s["myTeam"].as_array()?.iter().find(|p| p["cellId"].as_i64() == Some(cell))?;
        let id = |k: &str| me[k].as_i64().unwrap_or(0);
        let picks: Vec<&Value> = s["actions"].as_array().into_iter().flatten().flat_map(|r| r.as_array().into_iter().flatten())
            .filter(|a| a["actorCellId"].as_i64() == Some(cell) && a["type"] == "pick").collect();
        let hovered = picks.iter().rev().find_map(|a| a["championId"].as_i64().filter(|&c| c > 0));
        let champion = Some(id("championId")).filter(|&c| c > 0).or(hovered).unwrap_or_else(|| id("championPickIntent"));
        Some(Pick {
            champion,
            // Modes that deal champions out (ARAM) have no pick of your own to complete.
            locked: id("championId") > 0 && (picks.is_empty() || picks.iter().any(|a| a["completed"] == true)),
            position: position(&me["assignedPosition"]).into(),
            spells: (id("spell1Id"), id("spell2Id")),
            // While you go through champions it can still be the last one's.
            skin: Some(id("selectedSkinId")).filter(|s| s / 1000 == champion).unwrap_or(0),
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_span_never_names_who_a_path_is_about() {
        for (path, is) in [
            ("/lol-perks/v1/pages", "/lol-perks/v1/pages"), ("/lol-perks/v1/pages/1234", "/lol-perks/v1/pages/*"), ("/lol-item-sets/v1/item-sets/987654321/sets", "/lol-item-sets/v1/item-sets/*/sets"),
            ("/lol-ranked/v1/ranked-stats/2f1c9a64-5d0b-4b6e-9d1c-0a1b2c3d4e5f", "/lol-ranked/v1/ranked-stats/*"), ("/lol-summoner/v1/alias/lookup?name=Some%20One&tag=EUW", "/lol-summoner/v1/alias/lookup"),
            ("/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=19", "/lol-match-history/v1/products/lol/current-summoner/matches"),
            ("/lol-match-history/v1/products/lol/someone/matches?begIndex=0", "/lol-match-history/v1/products/lol/*/matches"), ("/lol-summoner/v1/by-name/Someone", "other"),
        ] { assert_eq!(route(path), is) }
    }

    #[test]
    fn riots_record_of_where_league_is_is_read_again_only_when_it_changes() {
        let d = crate::cache::tests::home("install");
        std::fs::create_dir_all(&d).unwrap();
        let yaml = d.join("league_of_legends.live.product_settings.yaml");
        std::fs::write(&yaml, "product_install_full_path: \"C:/Riot Games/League of Legends\"\n").unwrap();
        assert_eq!(recorded(&yaml), PathBuf::from("C:/Riot Games/League of Legends"));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&yaml, "product_install_full_path: \"D:/Games/League\"\n").unwrap();
        assert_eq!(recorded(&yaml), PathBuf::from("D:/Games/League"), "a moved League is found again");
        let _ = std::fs::remove_dir_all(d);
    }

    /// A web server on this PC. `answer` gets `METHOD /path` and the body, and gives status, extra header and body; status 0 hangs up.
    pub fn serve(answer: impl Fn(&str, &str) -> (u16, &'static str, String) + Send + 'static) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for s in l.incoming() { reply(s.unwrap(), &answer) });
        url
    }

    /// The same, but a slow answer holds up no other, as with a real one.
    pub fn serve_all(answer: impl Fn(&str, &str) -> (u16, &'static str, String) + Send + Sync + 'static) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let answer = Arc::new(answer);
        std::thread::spawn(move || for s in l.incoming() { let answer = answer.clone(); std::thread::spawn(move || reply(s.unwrap(), &*answer)); });
        url
    }

    fn reply(mut s: std::net::TcpStream, answer: &dyn Fn(&str, &str) -> (u16, &'static str, String)) {
        let (mut got, mut buf) = (vec![], [0; 4096]);
        let (what, body) = loop {
            let text = String::from_utf8_lossy(&got).into_owned();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let low = head.to_lowercase();
                let len = low.split("content-length: ").nth(1).and_then(|l| l.lines().next()?.parse().ok()).unwrap_or(0);
                if if low.contains("chunked") { body.ends_with("0\r\n\r\n") } else { body.len() >= len } {
                    break (head.split(' ').take(2).collect::<Vec<_>>().join(" "), body.to_string());
                }
            }
            match s.read(&mut buf) { Ok(n) if n > 0 => got.extend(&buf[..n]), _ => break Default::default() }
        };
        if what.is_empty() { return }
        let (code, header, body) = answer(&what, &body);
        if code == 0 { return }
        let _ = write!(s, "HTTP/1.1 {code} X\r\n{header}content-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len());
    }

    impl Lcu {
        pub fn test(base: String) -> Lcu { Lcu { agent: ureq::Agent::config_builder().http_status_as_error(false).build().new_agent(), base, port: 0, auth: "x".into() } }
    }

    /// A League client with rune pages, item sets and spells.
    pub struct Client { pub pages: Vec<Value>, pub slots: usize, pub no_runes: bool, pub no_items: bool, pub no_spells: bool, pub sets: Value, pub spells: Value, pub mastery: Value, pub pickable: Value, pub ranked: Value, pub eog: Value, /** The two Swiftplay champions. */ pub two: Value, pub phase: &'static str, pub flow: Value, pub settings: Value, /** What its game data says about a champion. */ pub skins: Value, /** The skins the player owns. */ pub inventory: Value, /** The player's last games, and one of them whole. */ pub games: Value, pub whole: Value, /** Champ select, and whether it refuses what you do there. */ pub session: Value, pub refuses: bool, /** The match that was found. */ pub ready: Value, pub log: Vec<String> }

    impl Client {
        pub fn start(pages: Vec<Value>, slots: usize) -> (Lcu, Arc<Mutex<Client>>) {
            let c = Arc::new(Mutex::new(Client { pages, slots, no_runes: false, no_items: false, no_spells: false, sets: json!({"itemSets": [{"title": "My set"}]}), spells: Value::Null, mastery: Value::Null, pickable: Value::Null, ranked: Value::Null, eog: Value::Null, two: Value::Null, phase: "Lobby", flow: Value::Null, settings: Value::Null, skins: Value::Null, inventory: Value::Null, games: Value::Null, whole: Value::Null, session: Value::Null, refuses: false, ready: Value::Null, log: vec![] }));
            let me = c.clone();
            let base = serve(move |what, body| { let (code, v) = me.lock().unwrap().answer(what, serde_json::from_str(body).unwrap_or_default()); (code, "", v.to_string()) });
            (Lcu::test(base), c)
        }

        fn answer(&mut self, what: &str, mut body: Value) -> (u16, Value) {
            if !what.starts_with("GET") { self.log.push(what.into()) }
            let id = what.rsplit('/').next().and_then(|i| i.parse::<i64>().ok());
            let at = self.pages.iter().position(|p| p["id"].as_i64() == id.or(body.as_i64()));
            match (what.split("/lol-").next().unwrap().trim(), what.split_once("/lol-").unwrap().1) {
                ("GET", "perks/v1/pages") => (200, self.pages.clone().into()),
                ("GET", "perks/v1/inventory") => (200, json!({"canAddCustomPage": self.pages.len() < self.slots})),
                ("POST" | "PUT", p) if p.starts_with("perks/v1/pages") && self.no_runes => (500, json!({"message": "Perks service down"})),
                ("POST", "perks/v1/pages") => {
                    if self.pages.len() >= self.slots { return (400, json!({"message": "Max pages reached"})) }
                    body["id"] = json!(100 + self.log.len());
                    if body["current"] == true { for p in &mut self.pages { p["current"] = json!(false) } }
                    self.pages.push(body.clone());
                    (200, body)
                }
                ("PUT", "perks/v1/currentpage") => { if at.is_some() { for (n, p) in self.pages.iter_mut().enumerate() { p["current"] = json!(Some(n) == at) } } (if at.is_some() { 201 } else { 404 }, Value::Null) }
                ("PUT", p) if p.starts_with("perks/v1/pages/") => { let i = at.unwrap(); body["id"] = json!(id); self.pages[i] = body.clone(); (200, body) }
                ("DELETE", _) => { self.pages.remove(at.unwrap()); (204, Value::Null) }
                ("GET", "champion-mastery/v1/local-player/champion-mastery") => (200, self.mastery.clone()),
                ("GET", "summoner/v1/current-summoner") => (200, json!({"summonerId": 42, "puuid": "me", "gameName": "Me", "profileIconId": 4568, "summonerLevel": 214})),
                ("GET", p) if p.starts_with("game-data/assets/v1/champions/") => (200, self.skins.clone()),
                ("GET", "inventory/v2/inventory/CHAMPION_SKIN") => (200, self.inventory.clone()),
                ("GET", p) if p.starts_with("match-history/v1/products/lol/current-summoner/") => (200, self.games.clone()),
                ("GET", p) if p.starts_with("match-history/v1/games/") => (200, self.whole.clone()),
                ("GET", "gameflow/v1/gameflow-phase") => (200, self.phase.into()),
                ("GET", "gameflow/v1/session") => (200, self.flow.clone()),
                ("GET", "lobby/v1/lobby/members/localMember/player-slots") => (200, self.two.clone()),
                ("PUT", "lobby/v1/lobby/members/localMember/player-slots") => { self.two = body; (201, Value::Null) }
                ("GET", "item-sets/v1/item-sets/42/sets") => (200, self.sets.clone()),
                ("PUT", "item-sets/v1/item-sets/42/sets") if self.no_items => (500, json!({"message": "Item sets down"})),
                ("PUT", "item-sets/v1/item-sets/42/sets") => { self.sets = body; (201, Value::Null) }
                ("GET", "champ-select/v1/pickable-champion-ids") => (200, self.pickable.clone()),
                ("GET", "ranked/v1/current-ranked-stats") => (200, self.ranked.clone()),
                ("GET", "end-of-game/v1/eog-stats-block") => (200, self.eog.clone()),
                ("GET", "game-settings/v1/game-settings") => (200, self.settings.clone()),
                ("PATCH", "game-settings/v1/game-settings") => { if !self.settings["HUD"].is_null() { self.settings["HUD"][TIMERS] = body["HUD"][TIMERS].clone() } (200, Value::Null) }
                ("GET", "matchmaking/v1/ready-check") => (if self.ready.is_null() { 404 } else { 200 }, self.ready.clone()),
                ("POST", "matchmaking/v1/ready-check/accept") => { self.ready["playerResponse"] = "Accepted".into(); (204, Value::Null) }
                ("GET", "champ-select/v1/session") => (if self.session.is_null() { 404 } else { 200 }, self.session.clone()),
                ("PATCH", p) if p.starts_with("champ-select/v1/session/actions/") => {
                    if self.refuses { return (500, json!({"message": "Not your turn"})) }
                    for a in self.session["actions"].as_array_mut().unwrap().iter_mut().flat_map(|r| r.as_array_mut().unwrap()).filter(|a| a["id"].as_i64() == id) { *a = body.clone() }
                    if body["type"] == "pick" { for p in self.session["myTeam"].as_array_mut().unwrap().iter_mut().filter(|p| p["cellId"] == body["actorCellId"]) { p["championId"] = body["championId"].clone() } }
                    (204, Value::Null)
                }
                ("PATCH", _) if self.no_spells => (500, json!({"message": "Spells service down"})),
                ("PATCH", _) => { self.spells = body; (204, Value::Null) }
                _ => (404, Value::Null),
            }
        }

        pub fn names(&self) -> Vec<&str> { self.pages.iter().map(|p| p["name"].as_str().unwrap()).collect() }
    }

    pub fn page(id: i64, name: &str, perks: &[i64]) -> Value { json!({"id": id, "name": name, "selectedPerkIds": perks}) }

    #[test]
    fn the_old_rune_page_goes_only_once_the_new_one_is_there() {
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7]), page(2, "locket Ashe adc", &[8])], 3);
        c.lock().unwrap().no_runes = true;
        assert_eq!(lcu.set_runes("locket Jinx adc", 1, 2, &[3, 4], None, &[]), Err("League client: Perks service down".into()));
        assert_eq!(c.lock().unwrap().names(), ["Mine", "locket Ashe adc"]);
        c.lock().unwrap().no_runes = false;
        c.lock().unwrap().log.clear();
        assert_eq!(lcu.set_runes("locket Jinx adc", 1, 2, &[3, 4], None, &[]), Ok(Some(vec![3, 4])));
        let c = c.lock().unwrap();
        assert_eq!(c.names(), ["Mine", "locket Jinx adc"]);
        assert_eq!(c.log, ["POST /lol-perks/v1/pages", "DELETE /lol-perks/v1/pages/2"]);
    }

    #[test]
    fn with_every_slot_used_our_page_is_written_over_and_the_players_never() {
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7]), page(2, "locket Ashe adc", &[8])], 2);
        assert!(lcu.set_runes("locket Jinx adc", 1, 2, &[3, 4], None, &[]).is_ok());
        assert_eq!(c.lock().unwrap().names(), ["Mine", "locket Jinx adc"]);
        assert!(!c.lock().unwrap().log.iter().any(|l| l.starts_with("DELETE")));
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 1);
        assert!(lcu.set_runes("locket Jinx adc", 1, 2, &[3, 4], None, &[]).unwrap_err().starts_with("all your rune pages"));
        let c = c.lock().unwrap();
        assert_eq!((c.names(), c.log.len()), (vec!["Mine"], 0));
    }

    /// Ekko's page from Blitz still there while you lock in Lissandra.
    #[test]
    fn a_page_blitz_left_goes_once_ours_is_in_and_makes_room_when_all_are_used() {
        let pages = || vec![page(1, "Blitz pages I like", &[7]), page(2, "Blitz: Ekko Mid", &[8])];
        let (lcu, c) = Client::start(pages(), 3);
        c.lock().unwrap().no_runes = true;
        assert!(lcu.set_runes("Locket: Lissandra Mid", 1, 2, &[3, 4], None, &[]).is_err());
        assert_eq!(c.lock().unwrap().names(), ["Blitz pages I like", "Blitz: Ekko Mid"], "nothing goes before ours is there");
        for slots in [3, 2] {
            let (lcu, c) = Client::start(pages(), slots);
            assert!(lcu.set_runes("Locket: Lissandra Mid", 1, 2, &[3, 4], None, &[]).is_ok());
            assert_eq!(c.lock().unwrap().names(), ["Blitz pages I like", "Locket: Lissandra Mid"], "{slots}");
        }
    }

    #[test]
    fn the_other_builds_stand_beside_the_one_you_play_where_theres_room() {
        let spare = |name: &str, perks: &[i64], ours: Option<&[i64]>| Spare { name: name.into(), primary: 1, sub: 2, perks: perks.into(), ours: ours.map(<[i64]>::to_vec) };
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7]), page(2, "Locket: Mel Mid", &[8]), page(3, "Locket: Mel Comet", &[9])], 4);
        let names = |c: &Arc<Mutex<Client>>| c.lock().unwrap().names().iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let want = [spare("Locket: Ekko Comet", &[5], None), spare("Locket: Ekko Conqueror", &[6], None)];
        lcu.set_runes("Locket: Ekko Mid", 1, 2, &[4], None, &["Locket: Ekko Comet".into()]).unwrap();
        assert_eq!(names(&c), ["Mine", "Locket: Ekko Mid"], "nothing of the last champion stays");
        assert_eq!(lcu.set_spares("Locket: Ekko Mid", &want).unwrap().len(), 2);
        assert_eq!(names(&c), ["Mine", "Locket: Ekko Mid", "Locket: Ekko Comet", "Locket: Ekko Conqueror"]);
        assert_eq!(lcu.pages().unwrap().iter().find(|p| p.current).unwrap().name, "Locket: Ekko Mid", "adding them doesn't change what's selected");
        c.lock().unwrap().log.clear();
        lcu.set_spares("Locket: Ekko Mid", &want).unwrap();
        assert!(c.lock().unwrap().log.is_empty(), "all there already");
        // One changed by the player stays, and one that's out of date is written again.
        lcu.set_spares("Locket: Ekko Mid", &[spare("Locket: Ekko Comet", &[50], Some(&[1])), spare("Locket: Ekko Conqueror", &[60], Some(&[6]))]).unwrap();
        assert_eq!(c.lock().unwrap().pages[2..].iter().map(|p| p["selectedPerkIds"][0].as_i64().unwrap()).collect::<Vec<_>>(), [5, 60]);
        // No room: your own pages and the main one stay as they are.
        c.lock().unwrap().slots = 2;
        lcu.set_spares("Locket: Ekko Mid", &[]).unwrap();
        lcu.set_spares("Locket: Ekko Mid", &want).unwrap();
        assert_eq!(names(&c), ["Mine", "Locket: Ekko Mid"]);
        // The one you chose in League stays chosen when the import runs again.
        { let mut c = c.lock().unwrap(); c.slots = 4; c.pages.push(json!({"id": 9, "name": "Locket: Ekko Comet", "selectedPerkIds": [5], "current": true})); c.log.clear(); }
        lcu.set_runes("Locket: Ekko Mid", 1, 2, &[4], Some(&[4]), &["Locket: Ekko Comet".into()]).unwrap();
        assert!(c.lock().unwrap().log.is_empty());
    }

    /// A client that answers "fine" to a new page, and then says this about it. Gives what was written to it.
    fn says(about: impl Fn(usize) -> Value + Send + 'static) -> (Lcu, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(vec![]));
        let seen = log.clone();
        let base = serve(move |what, _| {
            let mut log = seen.lock().unwrap();
            if !what.starts_with("GET") { log.push(what.to_string()) }
            let v = match what {
                "GET /lol-perks/v1/pages" if log.is_empty() => json!([]),
                "GET /lol-perks/v1/pages" => about(log.iter().filter(|l| l.ends_with("/currentpage")).count()),
                "POST /lol-perks/v1/pages" => json!({"id": 5, "selectedPerkIds": [3]}),
                _ => json!({}),
            };
            (200, "", v.to_string())
        });
        (Lcu::test(base), log)
    }

    #[test]
    fn runes_are_only_in_when_league_has_them_selected() {
        let page = |current: bool, valid: bool| json!([{"id": 5, "name": "Locket: Jinx Bot", "current": current, "isValid": valid}]);
        let set = |lcu: &Lcu| lcu.set_runes("Locket: Jinx Bot", 1, 2, &[3], None, &[]);
        let (lcu, log) = says(move |asked| page(asked > 0, true));
        assert_eq!((set(&lcu), log.lock().unwrap().len()), (Ok(Some(vec![3])), 2), "selected once more, and then it is");
        assert_eq!(set(&says(move |_| page(false, true)).0), Err("League didn't select the page".into()));
        assert_eq!(set(&says(move |_| page(true, false)).0), Err("League says these runes don't go together".into()), "a rune that a patch took out");
        assert_eq!(set(&says(|_| json!([])).0), Err("League didn't keep the page".into()));
    }

    #[test]
    fn a_page_league_wont_delete_goes_after_it_gets_another_name() {
        let named = Mutex::new(false);
        let lcu = Lcu::test(serve(move |what, _| {
            let mut named = named.lock().unwrap();
            if what.starts_with("PUT") { *named = true }
            if what.starts_with("DELETE") && !*named { return (403, "", json!({"message": "Page is not deletable."}).to_string()) }
            (200, "", "{}".into())
        }));
        assert_eq!(lcu.delete_page(7), Ok(()));
    }

    #[test]
    fn item_sets_stay_under_what_league_takes() {
        let (lcu, c) = Client::start(vec![], 3);
        let long = |title: &str, n: usize| json!({"title": title, "blocks": "x".repeat(n)});
        c.lock().unwrap().sets = json!({"itemSets": [long("Mine", 50_000), long("Locket: Old Mid", 9000)]});
        lcu.set_items(vec![long("Locket: A", 6000), long("Locket: B", 6000), long("Locket: C", 6000)]).unwrap();
        let c = c.lock().unwrap();
        assert_eq!(c.sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Mine", "Locket: A", "Locket: B"]);
        assert!(c.sets.to_string().len() < 65_536);
    }

    #[test]
    fn uninstalling_takes_only_our_own_out_of_league() {
        let (lcu, c) = Client::start(vec![page(1, "Mine", &[7]), page(2, "locket Ashe adc", &[8]), page(3, "Locket: Ahri Mid", &[9])], 5);
        c.lock().unwrap().sets = json!({"itemSets": [{"title": "My set"}, {"title": "Locket: Ahri Mid"}]});
        assert_eq!(lcu.forget(), Ok(()));
        let c = c.lock().unwrap();
        assert_eq!((c.names(), &c.sets), (vec!["Mine"], &json!({"itemSets": [{"title": "My set"}]})));
    }

    #[test]
    fn lockfile_gives_port_and_auth() {
        assert_eq!(parse_lockfile("LeagueClient:1234:56789:abc:https"), Some((56789, "Basic cmlvdDphYmM=".into())));
        assert_eq!(parse_lockfile(""), None);
    }

    #[test]
    fn flash_stays_on_its_key() {
        assert_eq!(keep_flash((4, 14), (14, 4)), (14, 4));
        assert_eq!(keep_flash((14, 4), (4, 7)), (4, 14));
        assert_eq!(keep_flash((4, 12), (0, 0)), (12, 4));
    }

    #[test]
    fn the_players_own_item_sets_survive() {
        let all = json!({"accountId": 1, "itemSets": [{"title": "My build"}, {"title": "locket Ashe"}, {"title": "Locket: Ahri Mid"}, {"title": "Hex"}, {}]});
        let out = with_sets(all, vec![json!({"title": "locket Jinx"}), json!({"title": "locket Ahri"})]).unwrap();
        assert_eq!(out, json!({"accountId": 1, "itemSets": [{"title": "My build"}, {"title": "Hex"}, {}, {"title": "locket Jinx"}, {"title": "locket Ahri"}]}));
        assert!(with_sets(Value::Null, vec![]).is_none());
        // Of those still called "New Item Set", only the ones without a single item go.
        let new = |blocks: Value| json!({"title": "New Item Set", "blocks": blocks});
        let (used, named) = (new(json!([{"type": "Start", "items": [{"id": "1056", "count": 1}]}])), json!({"title": "Later", "blocks": []}));
        let out = with_sets(json!({"itemSets": [new(json!([])), used, new(json!([{"type": "Start", "items": []}])), named, {"title": "New Item Set"}]}), vec![]).unwrap();
        assert_eq!(out, json!({"itemSets": [used, named, {"title": "New Item Set"}]}));
        // Whatever language League is in.
        let gone = |title: &str| blank(&json!({"title": title, "blocks": []}));
        assert!(["Neues Gegenstandsset", "새로운 아이템 세트", "New Item Set 2", "Новый набор предметов (3)"].into_iter().all(gone));
        assert!(!["New Item Set for Ahri", "Ahri", ""].into_iter().any(gone));
    }

    pub fn slot(champion: i64, lane: &str, perks: &[i64], spells: (i64, i64)) -> Value {
        json!({"championId": champion, "skinId": champion * 1000, "positionPreference": lane, "perks": json!({"perkIds": perks, "perkStyle": 8100, "perkSubStyle": 8300}).to_string(), "spell1": spells.0, "spell2": spells.1})
    }

    #[test]
    fn swiftplay_champions_are_read_from_the_lobby_and_filled_apart() {
        let two = json!([slot(103, "MIDDLE", &[1, 2], (4, 14)), slot(412, "UTILITY", &[3], (3, 4)), slot(0, "TOP", &[], (0, 0))]);
        let lobby = |queue: i64, mode: &str| json!({"gameConfig": {"queueId": queue, "gameMode": mode}, "localMember": {"playerSlots": two}});
        let all = Slot::all(&lobby(480, "SWIFTPLAY"));
        assert_eq!(all, [Slot { champion: 103, lane: "mid".into(), perks: vec![1, 2], spells: (4, 14), skin: 103_000 }, Slot { champion: 412, lane: "support".into(), perks: vec![3], spells: (3, 4), skin: 412_000 }]);
        assert!(Slot::all(&lobby(420, "CLASSIC")).is_empty() && Slot::all(&Value::Null).is_empty(), "a ranked lobby can still hold old ones");

        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().two = two.clone();
        let want = [Fill { champion: 103, lane: "mid".into(), runes: Some((8200, 8000, vec![7, 8])), spells: vec![12, 4] }, Fill { champion: 412, lane: "adc".into(), runes: None, spells: vec![7, 4] }];
        let now = lcu.fill_slots(&want).unwrap();
        assert_eq!((now[0].perks.as_slice(), now[0].spells), (&[7, 8][..], (4, 12)), "Flash stays on its key");
        let there = c.lock().unwrap().two.clone();
        assert_eq!((&there[1], &there[0]["skinId"]), (&two[1], &json!(103_000)), "the same champion in another lane isn't meant");
        lcu.fill_slots(&want[..1]).unwrap();
        assert_eq!(c.lock().unwrap().log.len(), 1, "nothing new, nothing written");
        c.lock().unwrap().phase = "Matchmaking";
        assert!(lcu.fill_slots(&want).is_err());
    }

    #[test]
    fn a_pick_locks_only_when_completed() {
        let s = |done: bool| json!({"localPlayerCellId": 2, "myTeam": [{"cellId": 2, "championId": 266, "assignedPosition": "utility", "spell1Id": 4, "spell2Id": 14}],
            "actions": [[{"actorCellId": 2, "type": "ban", "completed": true, "championId": 1}], [{"actorCellId": 2, "type": "pick", "completed": done, "championId": 266}]]});
        let p = Pick::from_session(&s(false)).unwrap();
        assert_eq!((p.champion, p.locked, p.position.as_str()), (266, false, "support"));
        assert!(Pick::from_session(&s(true)).unwrap().locked);
        for (chosen, skin) in [(266_002, 266_002), (103_027, 0), (0, 0)] {
            let mut s = s(true);
            s["myTeam"][0]["selectedSkinId"] = json!(chosen);
            assert_eq!(Pick::from_session(&s).unwrap().skin, skin, "never another champion's");
        }
    }

    #[test]
    fn aram_counts_as_locked() {
        let s = json!({"localPlayerCellId": 0, "myTeam": [{"cellId": 0, "championId": 22}], "actions": []});
        assert!(Pick::from_session(&s).unwrap().locked);
    }

    #[test]
    fn pickable_champions_must_be_a_non_empty_list() {
        let (lcu, c) = Client::start(vec![], 3);
        assert_eq!(lcu.pickable(), None);
        c.lock().unwrap().pickable = json!([266, 103, 64]);
        assert_eq!(lcu.pickable(), Some(vec![266, 103, 64]));
        c.lock().unwrap().pickable = json!([]);
        assert_eq!(lcu.pickable(), None);
        c.lock().unwrap().pickable = json!({"ids": [1]});
        assert_eq!(lcu.pickable(), None);
    }

    #[test]
    fn rank_tier_maps_to_opgg_names_and_ignores_unranked() {
        for (raw, name) in [("IRON", "iron"), ("BRONZE", "bronze"), ("SILVER", "silver"), ("GOLD", "gold"),
            ("PLATINUM", "platinum"), ("EMERALD", "emerald"), ("DIAMOND", "diamond"), ("MASTER", "master"),
            ("GRANDMASTER", "grandmaster"), ("CHALLENGER", "challenger")] {
            assert_eq!(rank_name(raw), Some(name));
        }
        for raw in ["", "NONE", "gold", "UNRANKED"] { assert_eq!(rank_name(raw), None) }
        let (lcu, c) = Client::start(vec![], 3);
        c.lock().unwrap().ranked = Value::Null;
        assert!(lcu.rank().is_err(), "nothing said isn't unranked");
        c.lock().unwrap().ranked = json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "GOLD", "division": "II", "leaguePoints": 64}}});
        assert_eq!(lcu.rank().unwrap().map(|r| (r.name(), r.points)), Some(("Gold II".into(), 64)));
        assert_eq!(Rank::read(&json!({"tier": "MASTER", "division": "I", "leaguePoints": 210})).unwrap().name(), "Master");
        c.lock().unwrap().ranked = json!({"queueMap": {"RANKED_SOLO_5x5": {"tier": "NONE"}}});
        assert_eq!(lcu.rank(), Ok(None));
        c.lock().unwrap().ranked = json!({"queueMap": {}});
        assert_eq!(lcu.rank(), Ok(None));
    }

    #[test]
    fn camp_timers_are_turned_on_only_where_league_says_they_are_off() {
        let (lcu, c) = Client::start(vec![], 3);
        assert_eq!((lcu.camp_timers(), lcu.show_camp_timers()), (None, false), "nothing said, and nothing pretended");
        c.lock().unwrap().settings = json!({"HUD": {"MinimapScale": 1.5, "MinimapEnableAllTimers": false}});
        assert_eq!((lcu.camp_timers(), lcu.show_camp_timers(), lcu.camp_timers()), (Some(false), true, Some(true)));
        assert_eq!(c.lock().unwrap().settings["HUD"]["MinimapScale"], 1.5);
    }

    #[test]
    fn results_need_an_object() {
        let (lcu, c) = Client::start(vec![], 3);
        assert_eq!(lcu.results(), None);
        c.lock().unwrap().eog = json!({"result": "Win"});
        assert_eq!(lcu.results().unwrap()["result"], "Win");
        c.lock().unwrap().eog = json!([1, 2]);
        assert_eq!(lcu.results(), None);
    }

    #[test]
    fn new_endpoints_give_nothing_when_the_client_refuses() {
        let lcu = Lcu::test(serve(|_, _| (500, "", "{}".into())));
        assert_eq!((lcu.pickable(), lcu.results()), (None, None));
        assert!(lcu.rank().is_err());
    }
}
