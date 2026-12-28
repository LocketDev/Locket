//! What the tests of the engine share.

use super::*;
use super::builds::*;
use super::ready::*;
use crate::cache::tests::{home, save_old};
use crate::opgg::tests::AATROX;
use crate::lcu::tests::{Client, page, serve};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

mod accept;
mod act;
mod advise;
mod browse;
mod builds;
mod demo;
mod flow;
mod import;
mod ready;
mod swiftplay;
mod sync;

/// An OP.GG on this PC: `answer` gets the number of the request, from 0, and gives status, extra header and text.
fn fake(answer: impl Fn(usize) -> (u16, &'static str, String) + Send + 'static) -> (String, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let url = serve(move |_, _| {
        let (code, header, text) = answer(seen.fetch_add(1, SeqCst));
        (code, header, json!({"result": {"content": [{"text": text}]}}).to_string())
    });
    (url, count)
}

/// In champ select, with Aatrox and nine others known.
fn engine(home: &std::path::Path, url: &str) -> Arc<Engine> { with(home, url, true) }

fn with(home: &std::path::Path, url: &str, matchups: bool) -> Arc<Engine> {
    with_limit(home, url, matchups, Duration::from_millis(1500))
}

fn with_limit(home: &std::path::Path, url: &str, matchups: bool, limit: Duration) -> Arc<Engine> {
    let off = Settings { runes: false, items: false, spells: false, popup: false, show: false, ..Settings::default() };
    let web = statics::web();
    let mut e = Engine::new(off,OpGg { agent: web.clone(), url: url.into(), limit, shared: String::new(), resting: Default::default() }, web, home.into(), matchups, Box::new(|_| {}));
    // Not the game this PC may be running.
    (e.game, e.there) = (live::Client::at(DEAD.into()), || false);
    let champions = (266..276).map(|c| (c, (format!("Champ {c}"), String::new()))).collect();
    e.lock().view = View { phase: Phase::Select, mode: "ranked".into(), statics: Some(Arc::new(Statics { version: "16.24.1".into(), champions, ..Default::default() })), ..Default::default() };
    Arc::new(e)
}

/// For tests that only wait for a timeout, not for a retry to fit.
fn quick(home: &std::path::Path, url: &str) -> Arc<Engine> { with_limit(home, url, true, Duration::from_millis(150)) }

fn pick(champion: i64) -> Pick { Pick { champion, position: "top".into(), ..Default::default() } }

fn settled(e: &Engine) -> View {
    for _ in 0..400 {
        { let i = e.lock(); if !i.working && !i.studying && !i.curious && !i.view.loading { return i.view.clone() } }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("still loading")
}

const DEAD: &str = "http://127.0.0.1:1";
fn other() -> String { AATROX.replace("6692,6610,6333", "3071,6610,6333") }

/// An OP.GG for champ select against Zed (238) and Ahri (103), counting what it's asked.
fn opponents() -> (String, Arc<Mutex<Vec<&'static str>>>) {
    let log = Arc::new(Mutex::new(vec![]));
    let seen = log.clone();
    let url = serve(move |_, body| {
        let (what, text) = if body.contains("lane_meta") {
            let list = |c: &str| format!("[Top({c})]");
            ("lanes", format!("class L: data\nclass Data: positions\nclass Positions: top,mid,jungle,adc,support\nclass Top: champion,play,win\n\nL(Data(Positions({},{},[],[],[])))",
                list("\"Champ 266\",1000,500"), "[Top(\"Zed\",9000,4410),Top(\"Ahri\",9000,4590)]"))
        } else if body.contains("matchup_guide") {
            ("guide", json!({"data": {"counters": [{"champion_id": 238, "play": 1000, "win": 600}, {"champion_id": 103, "play": 50, "win": 40}],
                "opponent_champion_tip": if body.contains("ZED") { json!("Save your dash") } else { Value::Null }}}).to_string())
        } else { ("build", AATROX.into()) };
        seen.lock().unwrap().push(what);
        (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
    });
    (url, log)
}

fn against(home: &std::path::Path, url: &str) -> Arc<Engine> {
    let e = engine(home, url);
    let st = Statics { version: "16.24.1".into(), champions: [(266, "Champ 266"), (238, "Zed"), (103, "Ahri")].map(|(c, n)| (c, (n.to_string(), String::new()))).into(), ..Default::default() };
    e.lock().view.statics = Some(Arc::new(st));
    e
}

fn mid() -> Pick { Pick { position: "mid".into(), ..pick(266) } }

/// Lee Sin and Darius: with them there, Zed can only be mid.
const OTHERS: [i64; 2] = [64, 122];
fn with_others(enemies: &[i64]) -> Vec<i64> { [enemies, &OTHERS].concat() }

/// Real OP.GG answers for Ahri and Yasuo in mid, with real lanes, and an empty one for anything else.
fn real(log: Arc<Mutex<Vec<String>>>) -> String {
    let guides: Value = serde_json::from_str(include_str!("../../tests/guides.json")).unwrap();
    serve(move |_, body| {
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        let a = &v["params"]["arguments"];
        let name = |k: &str| a[k].as_str().unwrap_or("").to_lowercase();
        let pair = format!("{}-{}", name("my_champion"), name("opponent_champion"));
        log.lock().unwrap().push(if pair == "-" { v["params"]["name"].to_string() } else { pair.clone() });
        // Another enemy gets the same table without items of its own.
        let text = if pair == "-" { AATROX.to_string() } else { guides.get(&pair).or(guides.get("yasuo-ahri").filter(|_| pair.starts_with("yasuo"))).map_or("{}".into(), Value::to_string) };
        (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
    })
}

const AHRI: i64 = 103;
const YASUO: i64 = 157;
const ZED: i64 = 238;
const SYNDRA: i64 = 134;
const GALIO: i64 = 3;
const KATARINA: i64 = 55;

/// Ahri and Yasuo are this player's mids, and today's lanes are saved.
fn mids(home: &std::path::Path, url: &str) -> Arc<Engine> {
    let v: Value = serde_json::from_str(include_str!("../../tests/drafts.json")).unwrap();
    save_old(home, "lanes", "16.24.1", &v["lanes"].to_string(), 60);
    for c in [AHRI, YASUO] { save_old(home, &key(c, "ranked", "mid"), "16.24.1", AATROX, 60) }
    let e = engine(home, url);
    let champions = [(AHRI, "Ahri"), (YASUO, "Yasuo"), (ZED, "Zed"), (SYNDRA, "Syndra"), (GALIO, "Galio")].map(|(c, n)| (c, (n.to_string(), String::new()))).into();
    let st = Statics { version: "16.24.1".into(), champions, ..Default::default() };
    let _ = st.item_tags.set([(3157, vec!["Armor".to_string()]), (3047, vec!["Armor".into(), "Boots".into()])].into());
    { let mut i = e.lock(); i.view.statics = Some(Arc::new(st)); i.pool = vec![(YASUO, "mid".into()), (AHRI, "mid".into()), (266, "top".into())] }
    e
}

fn at_mid(champion: i64) -> Pick { Pick { position: "mid".into(), ..pick(champion) } }
fn advice(e: &Engine) -> Arc<Advice> { settled(e).advice }

const TITLE: &str = "Hexlite: Champ 266 Top";
const AATROX_RUNES: [i64; 9] = [8010, 9111, 9105, 8299, 8453, 8473, 5008, 5008, 5001];

fn until(what: &str, ok: impl Fn() -> bool) {
    for _ in 0..200 { if ok() { return } std::thread::sleep(Duration::from_millis(10)) }
    panic!("never happened: {what}");
}
