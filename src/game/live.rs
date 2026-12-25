//! What the in-game panel says (F16). A `Plan` is fixed when the game starts. The rest is this
//! player's own clock, gold, items and level, from Riot's Live Client Data on this PC. No window here.

use crate::cards::{self, Cue};
use crate::counter::{self, Damage, Reason};
use crate::power::{self, Curve};
use crate::statics::Statics;
use serde_json::{Value, json};
use std::path::Path;

/// Lanes break up around here; from then on it's about the whole enemy team.
const AFTER_LANE: f64 = 14.0 * 60.0;
const FILE: &str = "plan.json";

/// Decided in champ select, and left in a file for the process that runs during the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub champion: i64,
    /// Empty outside the Rift's five lanes.
    pub lane: String,
    pub enemy: i64,
    /// How much more of these lanes you win than half.
    pub edge: f64,
    pub foes: Vec<i64>,
    /// What to buy, in order, without the starting items.
    pub items: Vec<i64>,
    /// The ability to level at each level.
    pub skills: Vec<char>,
    /// Basic abilities, the one to max first first.
    pub max: Vec<char>,
}

impl Plan {
    pub fn save(&self, home: &Path) {
        let v = json!({"champion": self.champion, "lane": self.lane, "enemy": self.enemy, "edge": self.edge, "foes": self.foes, "items": self.items, "skills": self.skills.iter().collect::<String>(), "max": self.max.iter().collect::<String>()});
        let _ = crate::cache::write(&home.join(FILE), &v.to_string());
    }

    pub fn load(home: &Path) -> Option<Plan> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(home.join(FILE)).ok()?).ok()?;
        let ids = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        let keys = |k: &str| v[k].as_str().unwrap_or("").chars().collect();
        Some(Plan { champion: v["champion"].as_i64()?, lane: v["lane"].as_str()?.into(), enemy: v["enemy"].as_i64()?, edge: v["edge"].as_f64().unwrap_or(0.0), foes: ids("foes"), items: ids("items"), skills: keys("skills"), max: keys("max") })
    }

    /// The scoreboard knows the lanes for certain; champ select only let us guess.
    pub fn seen(&mut self, now: &Now) {
        if now.champion != self.champion || now.foes.len() < self.foes.len() { return }
        self.foes = now.foes.iter().map(|f| f.0).collect();
        if let Some(f) = now.foes.iter().find(|f| !self.lane.is_empty() && f.1 == self.lane) { if f.0 != self.enemy { (self.enemy, self.edge) = (f.0, 0.0) } }
    }
}

/// First item, boots, what the enemy team calls for, and the rest of the core.
pub fn path(core: &[i64], boots: &[i64], good: &[i64], late: &[Vec<i64>]) -> Vec<i64> {
    let mut all = vec![];
    let order = core.iter().take(1).chain(boots.iter().take(1)).chain(good.iter().take(1)).chain(core.iter().skip(1)).chain(late.iter().filter_map(|l| l.first()));
    for i in order { if !all.contains(i) { all.push(*i) } }
    all
}

/// One look at the running game, from the player's own scoreboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub time: f64,
    pub champion: i64,
    pub gold: i64,
    pub level: usize,
    pub dead: bool,
    pub items: Vec<i64>,
    /// Enemies with their lane, empty when League doesn't say.
    pub foes: Vec<(i64, String)>,
    /// Who killed this player before the lanes broke up.
    pub early: Vec<i64>,
}

/// Names are only compared here to tell who is who, and never kept.
pub fn read(v: &Value, champion: &dyn Fn(&str) -> Option<i64>) -> Option<Now> {
    let me = &v["activePlayer"];
    let all = v["allPlayers"].as_array()?;
    let names = |p: &Value| ["riotId", "summonerName", "riotIdGameName"].map(|k| p[k].as_str().unwrap_or("").to_string());
    let same = |p: &Value, name: &str| !name.is_empty() && names(p).iter().any(|n| n == name);
    let mine = all.iter().find(|p| names(me).iter().any(|n| same(p, n)))?;
    let id = |p: &Value| p["rawChampionName"].as_str().and_then(|n| champion(n.rsplit('_').next()?)).unwrap_or(0);
    let lane = |p: &Value| match p["position"].as_str() { Some("TOP") => "top", Some("JUNGLE") => "jungle", Some("MIDDLE") => "mid", Some("BOTTOM") => "adc", Some("UTILITY") => "support", _ => "" }.to_string();
    let theirs = |p: &&Value| p["team"] != mine["team"];
    Some(Now {
        time: v["gameData"]["gameTime"].as_f64()?,
        champion: id(mine),
        gold: me["currentGold"].as_f64().unwrap_or(0.0) as i64,
        level: me["level"].as_u64().unwrap_or(1) as usize,
        dead: mine["isDead"].as_bool().unwrap_or(false),
        items: mine["items"].as_array().into_iter().flatten().flat_map(|i| std::iter::repeat_n(i["itemID"].as_i64().unwrap_or(0), i["count"].as_u64().unwrap_or(1).min(9) as usize)).filter(|i| *i > 0).collect(),
        foes: all.iter().filter(theirs).map(|p| (id(p), lane(p))).filter(|f| f.0 > 0).collect(),
        early: v["events"]["Events"].as_array().into_iter().flatten()
            .filter(|e| e["EventName"] == "ChampionKill" && e["EventTime"].as_f64().is_some_and(|t| t < AFTER_LANE) && same(mine, e["VictimName"].as_str().unwrap_or("")))
            .filter_map(|e| Some(id(all.iter().filter(theirs).find(|p| same(p, e["KillerName"].as_str().unwrap_or("")))?))).filter(|c| *c > 0).collect(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Show {
    /// In the middle of the loading screen: the lane scenes, moving.
    Loading,
    /// While playing: cues and the next buy. Nothing moves.
    Small,
    /// Holding Tab, or dead: everything.
    Full,
}

/// The next item to buy.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// First part and the first items, each with its price.
    Prices(Vec<(i64, i64)>),
    /// The item fills up as gold comes in. `part` is the dearest part that can be bought now.
    Saving { item: i64, cost: i64, gold: i64, part: Option<(i64, i64)> },
}

/// A later item, what it's good for and against whom.
#[derive(Clone, Debug, PartialEq)]
pub struct Later { pub item: i64, pub cost: i64, pub why: &'static str, pub against: Vec<i64> }

/// Who's stronger when, you or the lane opponent, over the levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strong { pub curve: Curve, /** About the level by now, from the game's clock alone. */ pub now: Option<f32> }

impl Strong {
    fn of(plan: &Plan, time: Option<f64>) -> Option<Strong> {
        if plan.lane.is_empty() { return None }
        let (me, them) = (power::power(plan.champion)?, power::power(plan.enemy)?);
        Some(Strong { curve: power::curve(me, Some(them), plan.edge), now: time.map(power::level_by) })
    }
}

/// Everything one drawing of the panel needs. Nothing is drawn again while it stays equal.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub show: Show,
    /// The champion the cues are about.
    pub enemy: i64,
    pub cues: &'static [Cue],
    pub strong: Option<Strong>,
    /// After the lane: the enemies, each with the one ability to respect.
    pub foes: Vec<(i64, Option<char>)>,
    pub next: Option<Next>,
    pub later: Vec<Later>,
    /// "Max first" or "Next levels", with the keys.
    pub skills: Option<(&'static str, Vec<char>)>,
}

/// Items League turns into another one by itself.
const GROWN: [(i64, i64); 3] = [(3004, 3042), (3003, 3040), (3119, 3121)];

struct Shop<'a>(&'a Statics);

impl Shop<'_> {
    /// Whether this item, or something it was made into, is among the player's.
    fn has(&self, own: &[i64], item: i64) -> bool {
        own.iter().any(|&o| o == item || GROWN.contains(&(item, o)) || self.made_of(o, item, 0))
    }
    fn made_of(&self, whole: i64, part: i64, deep: u8) -> bool { deep < 5 && self.0.parts(whole).iter().any(|&p| p == part || self.made_of(p, part, deep + 1)) }
    /// What's left to pay, using up the parts in `own`.
    fn cost(&self, item: i64, own: &mut Vec<i64>) -> i64 {
        if let Some(n) = own.iter().position(|o| *o == item) { own.remove(n); return 0 }
        let parts = self.0.parts(item);
        let price = |i: i64| self.0.gold(i).unwrap_or(0);
        price(item) - parts.iter().map(|&p| price(p)).sum::<i64>() + parts.iter().map(|&p| self.cost(p, own)).sum::<i64>()
    }
    fn left(&self, item: i64, own: &[i64]) -> i64 { self.cost(item, &mut own.to_vec()) }
    /// The dearest missing part there's gold for.
    fn part(&self, item: i64, own: &[i64], gold: i64) -> Option<(i64, i64)> {
        let mut own_left = own.to_vec();
        let missing: Vec<i64> = self.0.parts(item).iter().copied().filter(|p| match own_left.iter().position(|o| o == p) { Some(n) => { own_left.remove(n); false } None => true }).collect();
        missing.into_iter().map(|p| (p, self.left(p, own))).filter(|p| p.1 > 0 && p.1 <= gold).max_by_key(|p| p.1)
    }
}

/// Draw this now; `None` is nothing to show. `now` is empty until the game has loaded.
/// `own` allows what follows the player's gold and items, which Riot hasn't answered about yet.
pub fn frame(plan: &Plan, now: Option<&Now>, tab: bool, own: bool, statics: &Statics) -> Option<Frame> {
    let cues = if plan.lane.is_empty() { &[] } else { cards::card(plan.enemy) };
    let mut f = Frame { show: Show::Loading, enemy: plan.enemy, cues, strong: Strong::of(plan, now.map(|n| n.time)), foes: vec![], next: None, later: vec![], skills: None };
    let Some(now) = now else { return (!cues.is_empty()).then_some(f) };
    f.show = if tab || own && now.dead { Show::Full } else { Show::Small };
    if f.show == Show::Small && now.time >= AFTER_LANE { f.foes = plan.foes.iter().map(|&c| (c, cards::respect(c))).collect(); if !f.foes.is_empty() { f.cues = &[] } }
    let shop = Shop(statics);
    // Without prices there's nothing useful to say about items.
    let buy: Vec<i64> = plan.items.iter().copied().filter(|&i| statics.gold(i).is_some() && !(own && shop.has(&now.items, i))).collect();
    let skip = if own { 1 } else { 2 };
    f.next = buy.first().map(|&item| if own {
        let cost = shop.left(item, &now.items);
        Next::Saving { item, cost, gold: now.gold.min(cost), part: (now.gold < cost).then(|| shop.part(item, &now.items, now.gold)).flatten() }
    } else {
        let part = statics.parts(item).iter().copied().max_by_key(|&p| statics.gold(p));
        Next::Prices(part.into_iter().chain(buy.iter().copied().take(2)).map(|i| (i, statics.gold(i).unwrap_or(0))).collect())
    });
    if f.show == Show::Full {
        f.later = buy.iter().skip(skip).take(3).map(|&item| { let (why, against) = reason(item, plan, statics); Later { item, cost: if own { shop.left(item, &now.items) } else { statics.gold(item).unwrap_or(0) }, why, against } }).collect();
        let next: Vec<char> = plan.skills.iter().copied().skip(now.level).take(5).collect();
        f.skills = if own { (!next.is_empty()).then_some(("Next levels", next)) } else { (!plan.max.is_empty()).then(|| ("Max first", plan.max.clone())) };
    }
    (!f.cues.is_empty() || !f.foes.is_empty() || f.next.is_some()).then_some(f)
}

/// Why this item, in words a new player knows, and up to three enemies it helps against.
pub fn reason(item: i64, plan: &Plan, statics: &Statics) -> (&'static str, Vec<i64>) {
    let tags = statics.item_tags.get().and_then(|t| t.get(&item)).map_or(&[][..], |t| t);
    let hits = |kind| plan.foes.iter().copied().filter(|&c| counter::damage(c).is_some_and(|d| d == kind || d == Damage::Mixed)).take(3).collect::<Vec<_>>();
    match counter::reason(item, tags, counter::damage(plan.enemy), &counter::team(&plan.foes)) {
        Some(Reason::Armour) => ("Weakens", hits(Damage::Physical)),
        Some(Reason::MagicResist) => ("Weakens", hits(Damage::Magic)),
        Some(Reason::AntiHeal) => ("Less healing", plan.foes.iter().copied().filter(|&c| counter::heals(c)).take(3).collect()),
        None => ("", vec![]),
    }
}

/// Riot's in-game API. It signs its own certificate, so this agent only ever talks to this PC.
pub struct Client { agent: ureq::Agent, url: String }

impl Client {
    pub fn new() -> Client { Client::at(std::env::var("HEXLITE_GAME_URL").unwrap_or_else(|_| "https://127.0.0.1:2999".into())) }

    fn at(url: String) -> Client {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).disable_verification(true).build();
        let agent = ureq::Agent::config_builder().tls_config(tls).proxy(None).timeout_global(Some(std::time::Duration::from_secs(2))).build().new_agent();
        Client { agent, url }
    }

    /// `None` while the game is still loading, or over.
    pub fn now(&self, statics: &Statics) -> Option<Now> {
        let text = self.agent.get(format!("{}/liveclientdata/allgamedata", self.url)).call().ok()?.body_mut().with_config().limit(4 << 20).read_to_string().ok()?;
        read(&serde_json::from_str(&text).ok()?, &|key| statics.champion_key(key)).filter(|n| n.time > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const DARIUS: i64 = 122;
    const VI: i64 = 254;
    const AATROX: i64 = 266;
    const SORAKA: i64 = 16;

    /// Cleaver 3000 = Phage 1100 + Hammer 1050 + 850; boots 1200 = Boots 300 + Cloth Armor 300 + 600.
    fn shop() -> Statics {
        let s = Statics { champions: [(DARIUS, "Darius"), (VI, "Vi"), (AATROX, "Aatrox"), (SORAKA, "Soraka")].map(|(id, n)| (id, (n.to_string(), format!("{n}.png")))).into(), ..Default::default() };
        let items: [(i64, i64, &[i64], &str); 9] = [(3071, 3000, &[3044, 3133], ""), (3044, 1100, &[1036, 1028], ""), (3133, 1050, &[1036, 1036], ""), (1036, 350, &[], ""), (1028, 400, &[], ""),
            (3047, 1200, &[1001, 1029], "Armor"), (1001, 300, &[], ""), (1029, 300, &[], "Armor"), (3174, 1200, &[3047], "Armor")];
        s.item_gold.set(items.iter().map(|i| (i.0, i.1)).chain([(3123, 800), (3004, 2900), (3042, 2900)]).collect()).unwrap();
        s.item_parts.set(items.iter().map(|i| (i.0, i.2.to_vec())).collect()).unwrap();
        s.item_tags.set(items.iter().map(|i| (i.0, vec![i.3.to_string()])).collect::<HashMap<_, _>>()).unwrap();
        s
    }

    fn plan() -> Plan { Plan { champion: AATROX, edge: 0.0, lane: "top".into(), enemy: DARIUS, foes: vec![DARIUS, VI, SORAKA], items: vec![3071, 3047, 3123, 3004], skills: "QEWQQRQEQE".chars().collect(), max: vec!['Q', 'E', 'W'] } }
    fn at(time: f64, gold: i64, items: &[i64]) -> Now { Now { time, gold, items: items.to_vec(), level: 3, champion: AATROX, ..Default::default() } }

    #[test]
    fn it_grows_only_when_you_can_look() {
        let (s, p) = (shop(), plan());
        let show = |now: Option<&Now>, tab, own| frame(&p, now, tab, own, &s).unwrap().show;
        assert_eq!(show(None, false, false), Show::Loading);
        assert_eq!(show(Some(&at(300.0, 0, &[])), false, false), Show::Small);
        assert_eq!(show(Some(&at(300.0, 0, &[])), true, false), Show::Full);
        let dead = Now { dead: true, ..at(300.0, 0, &[]) };
        assert_eq!((show(Some(&dead), false, false), show(Some(&dead), false, true)), (Show::Small, Show::Full), "dying opens it only in the version that follows you");
    }

    #[test]
    fn fixed_facts_never_change_with_your_gold_or_items() {
        let (s, p) = (shop(), plan());
        for tab in [false, true] {
            let a = frame(&p, Some(&at(100.0, 0, &[])), tab, false, &s).unwrap();
            let b = frame(&p, Some(&Now { level: 9, dead: true, ..at(100.0, 5000, &[3071, 3047]) }), tab, false, &s).unwrap();
            assert_eq!(a, b);
        }
        let f = frame(&p, Some(&at(100.0, 0, &[])), true, false, &s).unwrap();
        assert_eq!(f.next, Some(Next::Prices(vec![(3044, 1100), (3071, 3000), (3047, 1200)])));
        assert_eq!(f.later.iter().map(|l| (l.item, l.cost, l.why, l.against.clone())).collect::<Vec<_>>(), [(3123, 800, "Less healing", vec![SORAKA]), (3004, 2900, "", vec![])]);
        assert_eq!(f.skills, Some(("Max first", vec!['Q', 'E', 'W'])));
    }

    #[test]
    fn the_next_item_fills_up_and_bought_ones_disappear() {
        let (s, p) = (shop(), plan());
        let next = |gold, items: &[i64]| frame(&p, Some(&at(300.0, gold, items)), false, true, &s).unwrap().next.unwrap();
        assert_eq!(next(400, &[]), Next::Saving { item: 3071, cost: 3000, gold: 400, part: None });
        assert_eq!(next(1075, &[]), Next::Saving { item: 3071, cost: 3000, gold: 1075, part: Some((3133, 1050)) });
        assert_eq!(next(800, &[1036]), Next::Saving { item: 3071, cost: 2650, gold: 800, part: Some((3044, 750)) }, "the sword already bought counts once");
        assert_eq!(next(9000, &[3044, 3133]), Next::Saving { item: 3071, cost: 850, gold: 850, part: None });
        assert_eq!(next(0, &[3071]), Next::Saving { item: 3047, cost: 1200, gold: 0, part: None });
        assert_eq!(next(0, &[3071, 3174, 3123]), Next::Saving { item: 3004, cost: 2900, gold: 0, part: None }, "upgraded boots are still boots");
        assert_eq!(frame(&p, Some(&at(300.0, 0, &[3071, 3174, 3123, 3042])), false, true, &s).unwrap().next, None, "Manamune became Muramana");
        let f = frame(&p, Some(&at(300.0, 0, &[3071])), true, true, &s).unwrap();
        assert_eq!(f.skills, Some(("Next levels", vec!['Q', 'Q', 'R', 'Q', 'E'])));
    }

    #[test]
    fn it_says_who_is_stronger_now_by_the_clock_alone() {
        let (s, p) = (shop(), plan());
        let strong = |time| frame(&p, Some(&at(time, 0, &[])), false, false, &s).unwrap().strong.unwrap();
        assert_eq!([100.0, 900.0, 1600.0].map(|t| strong(t).now), [Some(1.0), Some(11.0), Some(16.5)]);
        assert_eq!(strong(100.0).curve, strong(1600.0).curve);
        assert_eq!(frame(&p, None, false, false, &s).unwrap().strong.unwrap().now, None, "nothing has started on the loading screen");
        assert!(frame(&Plan { lane: String::new(), ..p }, Some(&at(100.0, 0, &[])), false, false, &s).unwrap().strong.is_none(), "ARAM has no lane to compare");
    }

    #[test]
    fn boots_say_whom_they_weaken() {
        let (s, mut p) = (shop(), plan());
        p.items = vec![3071, 3004, 3047];
        let f = frame(&p, Some(&at(300.0, 0, &[])), true, false, &s).unwrap();
        assert_eq!((f.later[0].why, f.later[0].against.contains(&DARIUS), f.later[0].against.contains(&SORAKA)), ("Weakens", true, false));
    }

    #[test]
    fn after_the_lane_it_shows_the_whole_team() {
        let (s, p) = (shop(), plan());
        let f = frame(&p, Some(&at(900.0, 0, &[])), false, false, &s).unwrap();
        assert!(f.cues.is_empty() && f.foes[0] == (DARIUS, Some('E')));
        assert!(!frame(&p, Some(&at(900.0, 0, &[])), true, false, &s).unwrap().cues.is_empty(), "Tab still explains the laner");
        // ARAM: no lane and no known enemies, but still items.
        let aram = Plan { lane: String::new(), enemy: 0, foes: vec![], ..p };
        assert!(frame(&aram, None, false, false, &s).is_none());
        assert!(frame(&aram, Some(&at(900.0, 0, &[])), false, false, &s).unwrap().next.is_some());
        assert!(frame(&Plan::default(), Some(&at(9.0, 0, &[])), true, true, &s).is_none(), "nothing known, nothing shown");
    }

    fn game() -> Value {
        let player = |name: &str, champion: &str, team: &str, lane: &str| json!({"riotId": format!("{name}#EUW"), "riotIdGameName": name, "summonerName": format!("{name}#EUW"), "rawChampionName": format!("game_character_displayname_{champion}"), "team": team, "position": lane, "isDead": false, "items": []});
        let mut me = player("me", "Aatrox", "ORDER", "TOP");
        me["items"] = json!([{"itemID": 1036, "count": 1}, {"itemID": 2003, "count": 2}]);
        me["isDead"] = json!(true);
        json!({"activePlayer": {"riotId": "me#EUW", "summonerName": "me#EUW", "currentGold": 812.7, "level": 6},
            "allPlayers": [me, player("friend", "Soraka", "ORDER", "UTILITY"), player("a", "Vi", "CHAOS", "JUNGLE"), player("b", "Darius", "CHAOS", "TOP")],
            "events": {"Events": [{"EventName": "GameStart", "EventTime": 0.0},
                {"EventName": "ChampionKill", "EventTime": 200.0, "KillerName": "b", "VictimName": "me"}, {"EventName": "ChampionKill", "EventTime": 300.0, "KillerName": "a", "VictimName": "me"},
                {"EventName": "ChampionKill", "EventTime": 320.0, "KillerName": "Turret_T2_L_03_A", "VictimName": "me"}, {"EventName": "ChampionKill", "EventTime": 330.0, "KillerName": "a", "VictimName": "friend"},
                {"EventName": "ChampionKill", "EventTime": 900.0, "KillerName": "b", "VictimName": "me"}]},
            "gameData": {"gameTime": 901.5}})
    }

    #[test]
    fn the_running_game_is_read_without_names() {
        let s = shop();
        let n = read(&game(), &|k| s.champion_key(k)).unwrap();
        assert_eq!((n.gold, n.level, n.dead, n.champion, n.items.as_slice()), (812, 6, true, AATROX, &[1036, 2003, 2003][..]));
        assert_eq!(n.foes, [(VI, "jungle".to_string()), (DARIUS, "top".to_string())]);
        assert_eq!(n.early, [DARIUS, VI], "not the turret, not the friend, not after 14 minutes");
        assert!(read(&json!({"activePlayer": {"error": "Spectator mode doesn't currently support this feature"}, "allPlayers": []}), &|_| None).is_none());
        // Champ select took Vi for the top laner; the scoreboard knows better.
        let mut p = Plan { enemy: VI, foes: vec![VI], ..plan() };
        p.seen(&n);
        assert_eq!((p.enemy, p.foes.as_slice()), (DARIUS, &[VI, DARIUS][..]));
    }

    #[test]
    fn plans_survive_saving_and_items_come_in_buying_order() {
        let d = crate::cache::tests::home("plan");
        assert!(Plan::load(&d).is_none());
        plan().save(&d);
        assert_eq!(Plan::load(&d), Some(plan()));
        assert_eq!(path(&[1, 2, 3], &[9, 8], &[7, 6], &[vec![4, 5], vec![2], vec![]]), [1, 9, 7, 2, 3, 4]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_game_that_is_still_loading_is_not_a_game_yet() {
        let s = shop();
        assert!(Client::at("http://127.0.0.1:1".into()).now(&s).is_none());
        let mut g = game();
        g["gameData"]["gameTime"] = json!(0.0);
        for (v, there) in [(g, false), (game(), true)] {
            let text = v.to_string();
            let url = crate::lcu::tests::serve(move |_, _| (200, "", text.clone()));
            assert_eq!(Client::at(url).now(&s).is_some(), there);
        }
    }
}
