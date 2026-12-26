//! What hexlite says over the game (F16). A `Plan` is fixed when the game starts. The rest comes from
//! Riot's Live Client Data on this PC: the clock, your gold and levels, and the scoreboard. No window here.

use crate::counter::{self, Damage, Reason};
use crate::{draft, power};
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
    /// In a bot lane, the other one you face. 0 when unknown.
    pub partner: i64,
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
    pub fn save(&self, home: &Path) { Plan::save_all(std::slice::from_ref(self), home) }

    /// Swiftplay has two champions ready and deals one of them out. The likelier one goes first.
    pub fn save_all(all: &[Plan], home: &Path) {
        let Some((first, rest)) = all.split_first() else { return };
        let mut v = first.value();
        if !rest.is_empty() { v["or"] = rest.iter().map(Plan::value).collect() }
        let _ = crate::cache::write(&home.join(FILE), &v.to_string());
    }

    fn value(&self) -> Value {
        json!({"champion": self.champion, "lane": self.lane, "enemy": self.enemy, "partner": self.partner, "edge": self.edge, "foes": self.foes, "items": self.items, "skills": self.skills.iter().collect::<String>(), "max": self.max.iter().collect::<String>()})
    }

    fn read(v: &Value) -> Option<Plan> {
        let ids = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        let keys = |k: &str| v[k].as_str().unwrap_or("").chars().collect();
        Some(Plan { champion: v["champion"].as_i64()?, lane: v["lane"].as_str()?.into(), enemy: v["enemy"].as_i64()?, partner: v["partner"].as_i64().unwrap_or(0), edge: v["edge"].as_f64().unwrap_or(0.0), foes: ids("foes"), items: ids("items"), skills: keys("skills"), max: keys("max") })
    }

    fn file(home: &Path) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(home.join(FILE)).ok()?).ok() }
    pub fn load(home: &Path) -> Option<Plan> { Plan::read(&Plan::file(home)?) }

    /// Of two plans, the one for what's really being played. With one plan there's nothing to choose.
    pub fn playing(home: &Path, now: &Now) -> Option<Plan> {
        let v = Plan::file(home)?;
        let or = v["or"].as_array().filter(|o| !o.is_empty())?;
        let mut all: Vec<Plan> = [&v].into_iter().chain(or).filter_map(Plan::read).filter(|p| p.champion == now.champion).collect();
        all.sort_by_key(|p| p.lane != now.lane);
        let mut p = all.into_iter().next()?;
        if !now.lane.is_empty() { p.lane = now.lane.clone() }
        Some(p)
    }

    /// The scoreboard knows the lanes for certain; champ select only let us guess.
    pub fn seen(&mut self, now: &Now) {
        if now.champion != self.champion || now.foes.len() < self.foes.len() { return }
        self.foes = now.foes.iter().map(|f| f.0).collect();
        let at = |lane: &str| now.foes.iter().find(|f| !lane.is_empty() && f.1 == lane).map(|f| f.0);
        if let Some(f) = at(&self.lane) { if f != self.enemy { (self.enemy, self.edge) = (f, 0.0) } }
        if let Some(l) = draft::lane(&self.lane).and_then(draft::partner_lane) { self.partner = at(draft::LANES[l]).unwrap_or(self.partner) }
        if self.partner == self.enemy { self.partner = 0 }
    }
}

/// First item, boots, what the enemy team calls for, and the rest of the core.
pub fn path(core: &[i64], boots: &[i64], good: &[i64], late: &[Vec<i64>]) -> Vec<i64> {
    let mut all = vec![];
    let order = core.iter().take(1).chain(boots.iter().take(1)).chain(good.iter().take(1)).chain(core.iter().skip(1)).chain(late.iter().filter_map(|l| l.first()));
    for i in order { if !all.contains(i) { all.push(*i) } }
    all
}

/// What someone carries, on the scoreboard for everyone to see.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bag { pub ours: bool, pub lane: String, pub items: Vec<i64> }

/// One look at the running game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub time: f64,
    pub champion: i64,
    /// The one League gave you, empty when it doesn't say.
    pub lane: String,
    pub gold: i64,
    pub level: usize,
    /// How far Q, W, E and R are levelled.
    pub ranks: [usize; 4],
    pub cs: i64,
    pub items: Vec<i64>,
    /// Which of the six places for items are taken.
    pub taken: [bool; 6],
    pub bags: Vec<Bag>,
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
    let items = |p: &Value| -> Vec<i64> { p["items"].as_array().into_iter().flatten().flat_map(|i| std::iter::repeat_n(i["itemID"].as_i64().unwrap_or(0), i["count"].as_u64().unwrap_or(1).min(9) as usize)).filter(|i| *i > 0).collect() };
    let mut taken = [false; 6];
    for i in mine["items"].as_array().into_iter().flatten() { if let Some(t) = i["slot"].as_u64().and_then(|n| taken.get_mut(n as usize)) { *t = true } }
    Some(Now {
        time: v["gameData"]["gameTime"].as_f64()?,
        champion: id(mine),
        lane: lane(mine),
        gold: me["currentGold"].as_f64().unwrap_or(0.0) as i64,
        level: me["level"].as_u64().unwrap_or(1) as usize,
        ranks: ["Q", "W", "E", "R"].map(|k| me["abilities"][k]["abilityLevel"].as_u64().unwrap_or(0) as usize),
        cs: mine["scores"]["creepScore"].as_i64().unwrap_or(0),
        items: items(mine),
        taken,
        bags: all.iter().map(|p| Bag { ours: p["team"] == mine["team"], lane: lane(p), items: items(p) }).collect(),
        foes: all.iter().filter(theirs).map(|p| (id(p), lane(p))).filter(|f| f.0 > 0).collect(),
        early: v["events"]["Events"].as_array().into_iter().flatten()
            .filter(|e| e["EventName"] == "ChampionKill" && e["EventTime"].as_f64().is_some_and(|t| t < AFTER_LANE) && same(mine, e["VictimName"].as_str().unwrap_or("")))
            .filter_map(|e| Some(id(all.iter().filter(theirs).find(|p| same(p, e["KillerName"].as_str().unwrap_or("")))?))).filter(|c| *c > 0).collect(),
    })
}

/// What's decided about a lane before it starts: one thing to do, and until when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lane {
    /// "Hold your E" and "Until their W is used".
    pub tip: Option<(String, String)>,
    /// The same for the other one in a bot lane.
    pub partner: Option<(String, String)>,
    /// "Play safe until level 12", and the level it's over at.
    pub care: Option<(String, usize)>,
}

impl Lane {
    pub fn of(plan: &Plan) -> Lane {
        if plan.lane.is_empty() { return Lane::default() }
        let tip = |enemy: i64| crate::duels::answers(plan.champion, enemy).into_iter().next().map(|a| (a.head, a.say));
        let care = power::power(plan.champion).zip(power::power(plan.enemy)).and_then(|(me, them)| {
            let curve = power::curve(me, Some(them), plan.edge);
            Some((power::advice_in(&curve, &plan.lane), power::light(&curve).turns.into_iter().max()? as usize))
        });
        Lane { tip: tip(plan.enemy), partner: tip(plan.partner), care }
    }
}

/// Level an ability now: which one, and which of the four can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point { pub best: usize, pub open: [bool; 4] }

/// The next item to buy, in the place it will go to. `missing` is 0 once there's gold for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Next { pub place: usize, pub item: i64, pub missing: i64 }

/// Gold in items, us minus them: each lane from the top, and everyone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leads { pub lanes: Option<[i64; 5]>, pub all: i64 }

/// Everything to show while playing. Nothing is drawn again while it stays equal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub care: Option<String>,
    pub point: Option<Point>,
    pub next: Option<Next>,
    /// How many digits League's own number has, and how far ahead of your usual you are.
    pub cs: Option<(usize, i64)>,
    pub leads: Option<Leads>,
}

pub fn look(plan: &Plan, lane: &Lane, now: &Now, tab: bool, ahead: Option<i64>, statics: &Statics) -> Look {
    Look {
        care: lane.care.as_ref().filter(|c| now.time < AFTER_LANE && now.level < c.1).map(|c| c.0.clone()),
        point: point(plan, now),
        next: next(plan, now, statics),
        cs: ahead.filter(|n| *n != 0).map(|n| (now.cs.max(1).ilog10() as usize + 1, n)),
        leads: tab.then(|| leads(&now.bags, statics)).flatten(),
    }
}

/// Their R changes their form, and its first level is a gift: Elise, Karma, Nidalee and Jayce.
const FORMS: [i64; 4] = [60, 43, 76, JAYCE];
const JAYCE: i64 = 126;
const UDYR: i64 = 77;

impl Now {
    /// A point is waiting to be spent. The two levels a top laner can go past 18 give none.
    pub fn unspent(&self) -> bool { self.level.min(18) >self.ranks.iter().sum::<usize>() - self.gift() }
    fn gift(&self) -> usize { (FORMS.contains(&self.champion) && self.ranks[3] > 0) as usize }
    fn open(&self) -> [bool; 4] {
        // Without a real ultimate their other abilities have a sixth rank.
        let most = if matches!(self.champion, JAYCE | UDYR) { 6 } else { 5 };
        std::array::from_fn(|i| {
            let have = self.ranks[i];
            if i < 3 || self.champion == UDYR { return have < most && 2 * have < self.level }
            match self.champion { JAYCE => false, _ => [6, 11, 16].get(have - self.gift()).is_some_and(|l| self.level >= *l) }
        })
    }
}

fn point(plan: &Plan, now: &Now) -> Option<Point> {
    if !now.unspent() { return None }
    let open = now.open();
    let key = |c: char| "QWER".find(c);
    let mut count = [0; 4];
    let planned = plan.skills.iter().filter_map(|&c| key(c)).find(|&k| { count[k] += 1; open[k] && count[k] > now.ranks[k] - if k == 3 { now.gift() } else { 0 } });
    let best = planned.or_else(|| open[3].then_some(3)).or_else(|| plan.max.iter().filter_map(|&c| key(c)).find(|&k| open[k]))?;
    Some(Point { best, open })
}

fn next(plan: &Plan, now: &Now, statics: &Statics) -> Option<Next> {
    let shop = Shop(statics);
    let place = now.taken.iter().position(|t| !t)?;
    let item = plan.items.iter().copied().find(|&i| statics.gold(i).is_some() && !shop.has(&now.items, i))?;
    Some(Next { place, item, missing: (shop.left(item, &now.items) - now.gold).max(0) })
}

fn leads(bags: &[Bag], statics: &Statics) -> Option<Leads> {
    let worth = |b: &Bag| b.items.iter().filter_map(|&i| statics.gold(i)).sum::<i64>() * if b.ours { 1 } else { -1 };
    if !bags.iter().any(|b| b.ours) || bags.iter().all(|b| b.ours) { return None }
    let of = |lane: &str| { let two: Vec<&Bag> = bags.iter().filter(|b| b.lane == lane).collect(); matches!(two[..], [a, b] if a.ours != b.ours).then(|| two.iter().map(|b| worth(b)).sum()) };
    let lanes: Option<Vec<i64>> = ["top", "jungle", "mid", "adc", "support"].iter().map(|l| of(l)).collect();
    Some(Leads { lanes: lanes.and_then(|l| l.try_into().ok()), all: bags.iter().map(worth).sum() })
}

/// How your minions compare with your usual by this time. League tells other programs only every tenth
/// one, so the difference is taken when the number moves and kept until it can't be true any more.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace { last: Option<i64>, exact: bool, held: Option<i64> }

impl Pace {
    /// `usual` is minions a minute over whole games.
    pub fn ahead(&mut self, now: &Now, usual: f64) -> Option<i64> {
        // The first minute has no minions, which the average of a whole game hides.
        let expected = usual * 1.04 * (now.time - 60.0).max(0.0) / 60.0;
        let off = |cs: i64| (cs as f64 - expected).round() as i64;
        self.exact |= now.cs % 10 != 0;
        if self.last.is_some_and(|l| l != now.cs) { self.held = Some(off(now.cs)) }
        self.last = Some(now.cs);
        if now.time < 180.0 { return None }
        if self.exact { Some(off(now.cs)) } else { self.held.map(|h| h.min(off(now.cs + 9))) }
    }
}

/// Boots and parts cost less than this, finished items more.
const BIG: i64 = 2000;

/// The first big item and the second it was there. Only when it was seen coming: hexlite may have started late.
#[derive(Clone, Copy, Debug, Default)]
pub struct First { before: bool, at: Option<(i64, i64)> }

impl First {
    pub fn seen(&mut self, now: &Now, statics: &Statics) -> Option<(i64, i64)> {
        let big = now.items.iter().copied().find(|&i| !statics.parts(i).is_empty() && statics.gold(i).is_some_and(|g| g >= BIG));
        match big {
            None => self.before = true,
            Some(i) if self.before && self.at.is_none() => self.at = Some((i, now.time as i64)),
            _ => {}
        }
        self.at
    }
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
}

/// Up to three enemies this item helps against.
pub fn against(item: i64, plan: &Plan, statics: &Statics) -> Vec<i64> {
    let tags = statics.item_tags.get().and_then(|t| t.get(&item)).map_or(&[][..], |t| t);
    let who = |like: &dyn Fn(i64) -> bool| plan.foes.iter().copied().filter(|&c| like(c)).take(3).collect();
    let hits = |kind| who(&|c| counter::damage(c).is_some_and(|d| d == kind || d == Damage::Mixed));
    match counter::reason(item, tags, counter::damage(plan.enemy), &counter::team(&plan.foes)) {
        Some(Reason::Armour) => hits(Damage::Physical),
        Some(Reason::MagicResist) => hits(Damage::Magic),
        Some(Reason::AntiHeal) => who(&counter::heals),
        None => vec![],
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

    fn plan() -> Plan { Plan { champion: AATROX, edge: 0.0, lane: "top".into(), enemy: DARIUS, partner: 0, foes: vec![DARIUS, VI, SORAKA], items: vec![3071, 3047, 3123, 3004], skills: "QEWQQRQEQE".chars().collect(), max: vec!['Q', 'E', 'W'] } }
    fn at(time: f64, gold: i64, items: &[i64]) -> Now { Now { time, gold, items: items.to_vec(), level: 3, champion: AATROX, ranks: [1, 1, 1, 0], ..Default::default() } }

    #[test]
    fn the_next_item_waits_in_the_first_free_place() {
        let (s, p) = (shop(), plan());
        let of = |gold, items: &[i64], taken: &str| next(&p, &Now { taken: std::array::from_fn(|i| taken.as_bytes()[i] == b'x'), ..at(300.0, gold, items) }, &s);
        let n = |place, item, missing| Some(Next { place, item, missing });
        assert_eq!(of(400, &[], "......"), n(0, 3071, 2600));
        assert_eq!(of(800, &[1036], "x....."), n(1, 3071, 1850), "the sword already bought counts once");
        assert_eq!(of(9000, &[3044, 3133], "xx...."), n(2, 3071, 0), "enough gold");
        assert_eq!(of(0, &[3071], "x.x..."), n(1, 3047, 1200));
        assert_eq!(of(0, &[3071, 3174, 3123], "xxx..."), n(3, 3004, 2900), "upgraded boots are still boots");
        assert_eq!(of(0, &[3071, 3174, 3123, 3042], "xxxx.."), None, "Manamune became Muramana");
        assert_eq!(of(0, &[3071], "xxxxxx"), None, "nowhere to show it");
    }

    #[test]
    fn the_first_big_item_counts_once_and_only_when_seen_coming() {
        let s = shop();
        let run = |all: &[(f64, &[i64])]| { let mut f = First::default(); all.iter().map(|&(t, items)| f.seen(&at(t, 0, items), &s)).collect::<Vec<_>>() };
        assert_eq!(run(&[(300.0, &[3044, 3047]), (611.8, &[3071, 3047]), (900.0, &[3071, 3004])]), [None, Some((3071, 611)), Some((3071, 611))]);
        assert_eq!(run(&[(900.0, &[3071]), (960.0, &[3071, 3004])]), [None, None], "hexlite came in late");
    }

    #[test]
    fn the_point_goes_where_the_build_says() {
        let p = plan(); // QEWQQRQEQE, then Q, E, W
        let of = |champion, level, ranks| point(&p, &Now { champion, level, ranks, ..at(300.0, 0, &[]) }).map(|x| "QWER".chars().nth(x.best).unwrap());
        assert_eq!(of(AATROX, 3, [1, 1, 1, 0]), None, "nothing to spend");
        assert_eq!(of(AATROX, 1, [0, 0, 0, 0]), Some('Q'));
        assert_eq!(of(AATROX, 2, [1, 0, 0, 0]), Some('E'));
        assert_eq!(of(AATROX, 6, [3, 1, 1, 0]), Some('R'));
        assert_eq!(of(AATROX, 4, [1, 2, 0, 0]), Some('E'), "after a point of their own it goes back to the plan");
        assert_eq!(of(AATROX, 4, [2, 1, 0, 0]), Some('E'), "Q can't go to three yet");
        assert_eq!(of(AATROX, 12, [5, 1, 4, 1]), Some('R'), "past the plan: the ultimate first");
        assert_eq!(of(AATROX, 13, [5, 1, 4, 2]), Some('E'));
        assert_eq!(of(AATROX, 20, [5, 5, 5, 3]), None, "a top laner's last two levels");
        assert_eq!(point(&p, &Now { level: 1, ranks: [0; 4], ..at(9.0, 0, &[]) }).unwrap().open, [true, true, true, false]);
        // Karma starts with her R, and Jayce never levels his.
        assert_eq!((of(43, 3, [1, 1, 1, 1]), of(43, 6, [3, 1, 1, 1])), (None, Some('R')));
        assert_eq!(of(126, 6, [3, 1, 1, 1]), Some('E'));
        assert_eq!(of(UDYR, 1, [0, 0, 0, 0]), Some('Q'));
        // Their basic abilities go to six, from level 11.
        let open = |champion, level, ranks| point(&p, &Now { champion, level, ranks, ..at(300.0, 0, &[]) }).map(|x| x.open);
        assert_eq!(open(JAYCE, 11, [5, 1, 4, 1]), Some([true, true, true, false]));
        assert_eq!(open(JAYCE, 18, [6, 5, 6, 1]), Some([false, true, false, false]));
        assert_eq!(open(UDYR, 11, [5, 1, 1, 3]), Some([true; 4]));
        assert_eq!(open(UDYR, 18, [6, 1, 5, 5]), Some([false, true, true, true]));
        assert_eq!(open(AATROX, 12, [5, 1, 4, 1]), Some([false, true, true, true]));
    }

    #[test]
    fn careful_is_said_until_it_is_over() {
        let (s, p) = (shop(), plan());
        let lane = Lane { care: Some(("Play safe until level 6".into(), 6)), ..Lane::default() };
        let care = |time, level| look(&p, &lane, &Now { level, ..at(time, 0, &[]) }, false, None, &s).care.is_some();
        assert_eq!([care(100.0, 1), care(400.0, 5), care(400.0, 6), care(900.0, 5)], [true, true, false, false]);
        assert_eq!(Lane::of(&Plan { lane: String::new(), ..p.clone() }), Lane::default(), "ARAM has no lane");
        assert_eq!(Lane::of(&Plan { enemy: 0, ..p.clone() }), Lane::default());
        assert!(Lane::of(&p).tip.is_some() && Lane::of(&p).partner.is_none());
        let bot = Lane::of(&Plan { champion: 222, lane: "adc".into(), enemy: 0, partner: 89, ..p.clone() });
        assert!(bot.tip.is_none() && bot.partner.is_some() && bot.care.is_none(), "the support can be known first: {bot:?}");
        let words = |lane: &str| Lane::of(&Plan { champion: 45, lane: lane.into(), enemy: 64, ..p.clone() }).care.unwrap().0;
        assert!(words("mid").starts_with("Play safe until") && words("jungle").starts_with("Avoid them until"), "a jungler has no lane to play safe in");
    }

    #[test]
    fn of_two_swiftplay_champions_the_one_in_the_game_counts() {
        let d = crate::cache::tests::home("plans");
        let two = [plan(), Plan { champion: SORAKA, lane: "support".into(), enemy: 0, ..plan() }, Plan { champion: SORAKA, lane: "mid".into(), enemy: 0, ..plan() }];
        Plan::save_all(&two, &d);
        let got = |champion, lane: &str| Plan::playing(&d, &Now { champion, lane: lane.into(), ..at(5.0, 0, &[]) }).map(|p| p.lane);
        assert_eq!([got(SORAKA, "mid"), got(SORAKA, ""), got(AATROX, "jungle"), got(VI, "top")], [Some("mid".into()), Some("support".into()), Some("jungle".into()), None]);
        plan().save(&d);
        assert_eq!(got(AATROX, "mid"), None, "after champ select there's one plan, and the lane chosen there stays");
        let mut p = Plan { champion: 222, lane: "adc".into(), enemy: 0, foes: vec![], ..plan() };
        p.seen(&Now { champion: 222, foes: vec![(51, "adc".into()), (89, "support".into())], ..at(5.0, 0, &[]) });
        assert_eq!((p.enemy, p.partner), (51, 89));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn minions_are_compared_with_your_usual() {
        // 7.21 a minute after the first: 36 by six minutes.
        let run = |all: &[(f64, i64)]| { let mut p = Pace::default(); all.iter().map(|&(time, cs)| p.ahead(&Now { cs, ..at(time, 0, &[]) }, 6.93)).collect::<Vec<_>>() };
        assert_eq!(run(&[(100.0, 0), (170.0, 10)]), [None, None], "too early to say");
        assert_eq!(run(&[(300.0, 30), (360.0, 30), (361.0, 40), (380.0, 40), (460.0, 40)]), [None, None, Some(4), Some(4), Some(1)], "held between tens, until the next ten is late");
        assert_eq!(run(&[(300.0, 31), (360.0, 31)]), [Some(2), Some(-5)], "every minion counted");
        let s = shop();
        assert_eq!(look(&plan(), &Lane::default(), &Now { cs: 120, ..at(900.0, 0, &[]) }, false, Some(-4), &s).cs, Some((3, -4)));
        assert_eq!(look(&plan(), &Lane::default(), &at(900.0, 0, &[]), false, Some(0), &s).cs, None, "as usual is nothing to say");
    }

    #[test]
    fn tab_shows_who_has_more_in_items() {
        let s = shop();
        let bag = |ours, lane: &str, items: &[i64]| Bag { ours, lane: lane.into(), items: items.to_vec() };
        let mut all = vec![];
        for l in ["top", "jungle", "mid", "adc", "support"] { all.push(bag(true, l, &[1001])); all.push(bag(false, l, &[])) }
        all[1].items = vec![3071, 1036, 1036];
        let now = Now { bags: all.clone(), ..at(500.0, 0, &[]) };
        assert_eq!(look(&plan(), &Lane::default(), &now, false, None, &s).leads, None);
        assert_eq!(look(&plan(), &Lane::default(), &now, true, None, &s).leads, Some(Leads { lanes: Some([-3400, 300, 300, 300, 300]), all: -2200 }));
        all[1].lane = "jungle".into();
        assert_eq!(leads(&all, &s), Some(Leads { lanes: None, all: -2200 }), "without everyone's lane only the teams compare");
        assert_eq!(leads(&all[..1], &s), None, "Practice Tool");
    }

    #[test]
    fn boots_say_whom_they_weaken() {
        let (s, p) = (shop(), plan());
        let who = against(3047, &p, &s);
        assert!(who.contains(&DARIUS) && !who.contains(&SORAKA));
        assert_eq!((against(3123, &p, &s), against(3004, &p, &s)), (vec![SORAKA], vec![]));
    }

    fn game() -> Value {
        let player = |name: &str, champion: &str, team: &str, lane: &str| json!({"riotId": format!("{name}#EUW"), "riotIdGameName": name, "summonerName": format!("{name}#EUW"), "rawChampionName": format!("game_character_displayname_{champion}"), "team": team, "position": lane, "isDead": false, "items": []});
        let mut me = player("me", "Aatrox", "ORDER", "TOP");
        me["items"] = json!([{"itemID": 1036, "count": 1}, {"itemID": 2003, "count": 2}]);
        me["scores"] = json!({"creepScore": 60});
        me["items"][1]["slot"] = json!(4);
        me["items"][0]["slot"] = json!(0);
        json!({"activePlayer": {"riotId": "me#EUW", "summonerName": "me#EUW", "currentGold": 812.7, "level": 6, "abilities": {"Passive": {}, "Q": {"abilityLevel": 3}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 1}, "R": {"abilityLevel": 0}}},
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
        assert_eq!((n.gold, n.level, n.cs, n.champion, n.items.as_slice()), (812, 6, 60, AATROX, &[1036, 2003, 2003][..]));
        assert_eq!((n.ranks, n.taken, n.unspent()), ([3, 1, 1, 0], [true, false, false, false, true, false], true));
        assert_eq!(n.bags.iter().map(|b| (b.ours, b.lane.as_str())).collect::<Vec<_>>(), [(true, "top"), (true, "support"), (false, "jungle"), (false, "top")]);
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
