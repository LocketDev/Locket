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

/// An epic monster of Summoner's Rift (F16). Blue, red and the rest of the jungle are League's own minimap's:
/// Riot's API doesn't say when a camp dies, and these it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Beast { Dragon, Elder, Grubs, Herald, Baron }

impl Beast {
    pub fn name(self) -> &'static str { match self { Beast::Dragon => "Dragon", Beast::Elder => "Elder", Beast::Grubs => "Grubs", Beast::Herald => "Herald", Beast::Baron => "Baron" } }
}

/// When a camp holds its monster, in seconds from the start of the game: `first` is its first one, `again` the next
/// one after a kill, and `gone` the moment the camp is empty for the rest of the game.
struct Times { first: f64, again: Option<f64>, gone: Option<f64> }

/// Patch 16.24, from the LoL Wiki's dragon pit, baron pit, Voidgrub camp and Elder Dragon pages: drakes at 5:00 and
/// every 5:00 after, the Elder instead once a team has taken its fourth drake and every 6:00 after, the Voidgrubs at
/// 8:00 and gone at 14:45, the Herald at 15:00 and gone at 19:45, the Baron at 20:00 and every 6:00 after. Voidgrubs
/// don't spawn twice any more. Every time the marks use is in this table; none is worked out anywhere else.
const CAMPS: [(Beast, Times); 5] = [
    (Beast::Dragon, Times { first: 300.0, again: Some(300.0), gone: None }),
    (Beast::Elder, Times { first: f64::INFINITY, again: Some(360.0), gone: None }),
    (Beast::Grubs, Times { first: 480.0, again: None, gone: Some(885.0) }),
    (Beast::Herald, Times { first: 900.0, again: None, gone: Some(1185.0) }),
    (Beast::Baron, Times { first: 1200.0, again: Some(360.0), gone: None }),
];

fn times(beast: Beast) -> &'static Times { &CAMPS.iter().find(|c| c.0 == beast).expect("every camp in the table").1 }

/// A camp, and the second on the game clock when its monster is next there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due { pub beast: Beast, pub at: f64 }

/// When each camp next holds its monster, from the game's own events: so hexlite opened in the middle of a game finds
/// the camps taken before it began. `ours` says which side a killer is on. Soonest first; those that are up come before all.
pub fn beasts(events: &[Value], time: f64, ours: &dyn Fn(&str) -> Option<bool>) -> Vec<Due> {
    let (mut taken, mut mine, mut theirs, mut soul) = (vec![], 0, 0, None::<f64>);
    let (mut grubs, mut herald, mut baron) = (0, false, None);
    for e in events {
        let Some(when) = e["EventTime"].as_f64() else { continue };
        let who = e["KillerName"].as_str().unwrap_or("");
        match e["EventName"].as_str().unwrap_or("") {
            "DragonKill" => {
                taken.push((when, e["DragonType"] == "Elder"));
                // A team's fourth drake is its soul, and the pit holds the Elder from then on.
                match ours(who) { Some(true) => mine += 1, Some(false) => theirs += 1, None => {} }
                if (mine == 4 || theirs == 4) && soul.is_none() { soul = Some(when) }
            }
            // Riot reports each of the three Voidgrubs on its own, under this name.
            "HordeKill" => grubs += 1,
            "HeraldKill" => herald = true,
            "BaronKill" => baron = Some(when),
            _ => {}
        }
    }
    let (mut beast, mut at) = (Beast::Dragon, times(Beast::Dragon).first);
    for &(when, elder) in &taken {
        let next = if elder || soul.is_some_and(|s| s <= when) { Beast::Elder } else { Beast::Dragon };
        (beast, at) = (next, when + times(next).again.unwrap_or(0.0));
    }
    let killed = |b: Beast| match b { Beast::Grubs => grubs >= 3, Beast::Herald => herald, _ => false };
    let due = |b: Beast| {
        let t = times(b);
        let at = match b { Beast::Baron => baron.map_or(t.first, |k| k + t.again.unwrap_or(0.0)), Beast::Dragon | Beast::Elder => at, _ => t.first };
        (!killed(b) && !t.gone.is_some_and(|g| time > g)).then_some(Due { beast: b, at })
    };
    let mut all: Vec<Due> = [beast, Beast::Grubs, Beast::Herald, Beast::Baron].into_iter().filter_map(due).collect();
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    all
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
    /// You're on the red side, which stands on the right of the scoreboard.
    pub right: bool,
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
    /// When each epic monster is next there, soonest first. Empty where the table's times don't hold.
    pub beasts: Vec<Due>,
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
    let time = v["gameData"]["gameTime"].as_f64()?;
    let events = v["events"]["Events"].as_array().map_or(&[][..], |e| e);
    // Swiftplay is on the same map with other times, so the map alone doesn't tell.
    let rift = v["gameData"]["mapNumber"] == 11 && v["gameData"]["gameMode"] == "CLASSIC";
    let side = |name: &str| all.iter().find(|p| same(p, name)).map(|p| p["team"] == mine["team"]);
    Some(Now {
        time,
        champion: id(mine),
        lane: lane(mine),
        gold: me["currentGold"].as_f64().unwrap_or(0.0) as i64,
        level: me["level"].as_u64().unwrap_or(1) as usize,
        right: mine["team"] == "CHAOS",
        ranks: ["Q", "W", "E", "R"].map(|k| me["abilities"][k]["abilityLevel"].as_u64().unwrap_or(0) as usize),
        cs: mine["scores"]["creepScore"].as_i64().unwrap_or(0),
        items: items(mine),
        taken,
        bags: all.iter().map(|p| Bag { ours: p["team"] == mine["team"], lane: lane(p), items: items(p) }).collect(),
        foes: all.iter().filter(theirs).map(|p| (id(p), lane(p))).filter(|f| f.0 > 0).collect(),
        early: events.iter()
            .filter(|e| e["EventName"] == "ChampionKill" && e["EventTime"].as_f64().is_some_and(|t| t < AFTER_LANE) && same(mine, e["VictimName"].as_str().unwrap_or("")))
            .filter_map(|e| Some(id(all.iter().filter(theirs).find(|p| same(p, e["KillerName"].as_str().unwrap_or("")))?))).filter(|c| *c > 0).collect(),
        beasts: if rift { beasts(events, time, &side) } else { vec![] },
    })
}

/// What's decided about a lane before it starts: one thing to do, and when you're strong.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lane {
    /// "Hold your E" and "Until their W is used".
    pub tip: Option<(String, String)>,
    /// The same for the other one in a bot lane.
    pub partner: Option<(String, String)>,
    pub light: Option<power::Light>,
}

impl Lane {
    pub fn of(plan: &Plan) -> Lane {
        if plan.lane.is_empty() { return Lane::default() }
        let tip = |enemy: i64| crate::duels::answers(plan.champion, enemy).into_iter().next().map(|a| (a.head, a.say));
        let light = power::power(plan.champion).zip(power::power(plan.enemy)).map(|(me, them)| power::light(&power::curve(me, Some(them), plan.edge)));
        Lane { tip: tip(plan.enemy), partner: tip(plan.partner), light }
    }
}

/// The curve against your opponent, your level on it, and the next level where it turns: "Careful until level 12".
#[derive(Clone, Debug, PartialEq)]
pub struct Fight { pub y: power::Curve, pub whose: power::Curve, pub level: usize, pub say: String }

impl Fight {
    /// `None` once nothing turns any more.
    pub fn of(l: &power::Light, level: usize) -> Option<Fight> {
        let turn = *l.turns.iter().find(|t| **t as usize > level)?;
        let side = |level: f32| Some(power::at(&l.whose, level)).filter(|w| w.abs() > 0.5);
        // Now, or else from the turn on. Else it starts in a moment and ends at the turn.
        let (who, word) = side(level as f32).map(|w| (w, "until")).or_else(|| side(turn as f32 + 0.5).map(|w| (w, "from"))).or_else(|| side(turn as f32 - 1.0).map(|w| (w, "until")))?;
        Some(Fight { y: l.y, whose: l.whose, level, say: format!("{} {word} level {turn}", if who > 0.0 { "Strong" } else { "Careful" }) })
    }
}

/// Level this ability now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point { pub best: usize }

/// The next item to buy, in the place it will go to. `missing` is 0 once there's gold for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Next { pub place: usize, pub item: i64, pub missing: i64, pub price: i64 }

/// Gold in items, us minus them: each lane from the top, and everyone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leads { pub lanes: Option<[i64; 5]>, pub all: i64, /** You're on the right. */ pub right: bool }

/// Your minions against your usual by this time, in your row of the scoreboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cs { pub row: usize, pub right: bool, pub ahead: i64 }
/// Nearer to your usual than this there's nothing to say.
const FEW: i64 = 5;

/// A camp and how many seconds until its monster is there: whole minutes until the last one, and `None` once it's up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soon { pub beast: Beast, pub left: Option<u64> }

/// Everything to show while playing. Nothing is drawn again while it stays equal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub fight: Option<Fight>,
    pub point: Option<Point>,
    pub next: Option<Next>,
    pub cs: Option<Cs>,
    pub leads: Option<Leads>,
    /// The two epic monsters that are next, soonest first. Only for a jungler: they plan their way round the map by them.
    pub beasts: Vec<Soon>,
}

pub fn look(plan: &Plan, lane: &Lane, now: &Now, tab: bool, ahead: Option<i64>, statics: &Statics) -> Look {
    let leads = tab.then(|| leads(now, statics)).flatten();
    // Where League doesn't say everyone's lane, nobody knows whose row is whose.
    let row = LANES.iter().position(|l| *l == now.lane).filter(|_| leads.is_some_and(|l| l.lanes.is_some()));
    let jungle = if now.lane.is_empty() { &plan.lane } else { &now.lane } == "jungle";
    Look {
        fight: lane.light.as_ref().filter(|_| now.time < AFTER_LANE).and_then(|l| Fight::of(l, now.level)),
        point: point(plan, now),
        next: next(plan, now, statics),
        cs: row.zip(ahead.filter(|n| n.abs() >= FEW)).map(|(row, ahead)| Cs { row, right: now.right, ahead }),
        leads,
        beasts: now.beasts.iter().take(if jungle { 2 } else { 0 }).map(|d| Soon { beast: d.beast, left: (d.at > now.time).then(|| (d.at - now.time).ceil() as u64).map(|s| if s > 60 { s.div_ceil(60) * 60 } else { s }) }).collect(),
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
    Some(Point { best })
}

fn next(plan: &Plan, now: &Now, statics: &Statics) -> Option<Next> {
    let shop = Shop(statics);
    let place = now.taken.iter().position(|t| !t)?;
    let item = plan.items.iter().copied().find(|&i| statics.gold(i).is_some() && !shop.has(&now.items, i))?;
    Some(Next { place, item, missing: (shop.left(item, &now.items) - now.gold).max(0), price: statics.gold(item).unwrap_or(0) })
}

const LANES: [&str; 5] = ["top", "jungle", "mid", "adc", "support"];

fn leads(now: &Now, statics: &Statics) -> Option<Leads> {
    let bags = &now.bags;
    let worth = |b: &Bag| b.items.iter().filter_map(|&i| statics.gold(i)).sum::<i64>() * if b.ours { 1 } else { -1 };
    if !bags.iter().any(|b| b.ours) || bags.iter().all(|b| b.ours) { return None }
    let of = |lane: &str| { let two: Vec<&Bag> = bags.iter().filter(|b| b.lane == lane).collect(); matches!(two[..], [a, b] if a.ours != b.ours).then(|| two.iter().map(|b| worth(b)).sum()) };
    let lanes: Option<Vec<i64>> = LANES.iter().map(|l| of(l)).collect();
    Some(Leads { lanes: lanes.and_then(|l| l.try_into().ok()), all: bags.iter().map(worth).sum(), right: now.right })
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
        let n = |place, item, missing| Some(Next { place, item, missing, price: s.gold(item).unwrap() });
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
        assert_eq!(at(9.0, 0, &[]).open(), [true, true, true, false]);
        // Karma starts with her R, and Jayce never levels his.
        assert_eq!((of(43, 3, [1, 1, 1, 1]), of(43, 6, [3, 1, 1, 1])), (None, Some('R')));
        assert_eq!(of(126, 6, [3, 1, 1, 1]), Some('E'));
        assert_eq!(of(UDYR, 1, [0, 0, 0, 0]), Some('Q'));
        // Their basic abilities go to six, from level 11.
        let open = |champion, level, ranks| Some(Now { champion, level, ranks, ..at(300.0, 0, &[]) }.open());
        assert_eq!(open(JAYCE, 11, [5, 1, 4, 1]), Some([true, true, true, false]));
        assert_eq!(open(JAYCE, 18, [6, 5, 6, 1]), Some([false, true, false, false]));
        assert_eq!(open(UDYR, 11, [5, 1, 1, 3]), Some([true; 4]));
        assert_eq!(open(UDYR, 18, [6, 1, 5, 5]), Some([false, true, true, true]));
        assert_eq!(open(AATROX, 12, [5, 1, 4, 1]), Some([false, true, true, true]));
    }

    #[test]
    fn careful_is_said_until_it_is_over() {
        let (s, p) = (shop(), plan());
        let lane = Lane::of(&Plan { champion: 103, lane: "mid".into(), enemy: 238, edge: 0.0093, ..plan() });
        let say = |time, level| look(&p, &lane, &Now { level, ..at(time, 0, &[]) }, false, None, &s).fight.map(|f| f.say);
        assert_eq!([say(100.0, 1), say(400.0, 11), say(400.0, 12), say(900.0, 5)], [Some("Careful from level 6".into()), Some("Careful until level 12".into()), None, None]);
        // Whatever the pair, there's something to say up to its last turn, and nothing after.
        let all = crate::duels::everyone();
        for &a in &all { for &b in &all {
            let Some(l) = Lane::of(&Plan { champion: a, enemy: b, ..plan() }).light else { continue };
            for level in 1..=18 { assert_eq!(Fight::of(&l, level).is_some(), l.turns.iter().any(|t| *t as usize > level), "{a} into {b} at {level}: {:?}", l.turns) }
        } }
        assert_eq!(Lane::of(&Plan { lane: String::new(), ..p.clone() }), Lane::default(), "ARAM has no lane");
        assert_eq!(Lane::of(&Plan { enemy: 0, ..p.clone() }), Lane::default());
        assert!(Lane::of(&p).tip.is_some() && Lane::of(&p).partner.is_none());
        let bot = Lane::of(&Plan { champion: 222, lane: "adc".into(), enemy: 0, partner: 89, ..p.clone() });
        assert!(bot.tip.is_none() && bot.partner.is_some() && bot.light.is_none(), "the support can be known first: {bot:?}");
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
        assert_eq!(look(&plan(), &Lane::default(), &now, true, None, &s).leads, Some(Leads { lanes: Some([-3400, 300, 300, 300, 300]), all: -2200, right: false }));
        // Your minions are looked up there too, in your own row and on your own side.
        let cs = |lane: &str, right, tab, ahead| look(&plan(), &Lane::default(), &Now { lane: lane.into(), right, ..now.clone() }, tab, ahead, &s).cs;
        assert_eq!([cs("mid", true, true, Some(-9)), cs("mid", false, true, Some(4)), cs("mid", false, false, Some(9)), cs("", false, true, Some(9))], [Some(Cs { row: 2, right: true, ahead: -9 }), None, None, None]);
        all[1].lane = "jungle".into();
        let of = |bags: &[Bag]| leads(&Now { bags: bags.to_vec(), ..now.clone() }, &s);
        assert_eq!(of(&all), Some(Leads { lanes: None, all: -2200, right: false }), "without everyone's lane only the teams compare");
        assert_eq!(of(&all[..1]), None, "Practice Tool");
    }

    #[test]
    fn boots_say_whom_they_weaken() {
        let (s, p) = (shop(), plan());
        let who = against(3047, &p, &s);
        assert!(who.contains(&DARIUS) && !who.contains(&SORAKA));
        assert_eq!((against(3123, &p, &s), against(3004, &p, &s)), (vec![SORAKA], vec![]));
    }

    #[test]
    fn each_epic_monster_comes_back_when_its_own_times_say() {
        let kill = |name: &str, t: f64, who: &str, kind: &str| json!({"EventName": name, "EventTime": t, "KillerName": who, "DragonType": kind});
        // You are "me"; everyone else is the enemy team.
        let ours = |who: &str| Some(who == "me");
        let due = |events: &[Value], t: f64| beasts(events, t, &ours).into_iter().map(|d| (d.beast, d.at)).collect::<Vec<_>>();
        assert_eq!(due(&[], 0.0), [(Beast::Dragon, 300.0), (Beast::Grubs, 480.0), (Beast::Herald, 900.0), (Beast::Baron, 1200.0)], "the times in the table, before anything dies");
        let drake = kill("DragonKill", 400.0, "them", "Fire");
        assert_eq!(due(&[drake.clone()], 650.0), [(Beast::Grubs, 480.0), (Beast::Dragon, 700.0), (Beast::Herald, 900.0), (Beast::Baron, 1200.0)], "five minutes after it died");
        // Three for them and three for us is nobody's soul.
        let six: Vec<Value> = (0..6).map(|i| kill("DragonKill", 400.0 + 300.0 * i as f64, if i % 2 == 0 { "me" } else { "them" }, "Air")).collect();
        assert_eq!(due(&six, 2200.0), [(Beast::Baron, 1200.0), (Beast::Dragon, 2200.0)], "still a drake in the pit");
        // Four for one team is the soul: the pit holds the Elder from then on, and six minutes each time after.
        let soul: Vec<Value> = (0..4).map(|i| kill("DragonKill", 400.0 + 300.0 * i as f64, "me", "Fire")).collect();
        assert_eq!(due(&soul, 1400.0), [(Beast::Baron, 1200.0), (Beast::Elder, 1660.0)], "the soul was taken at 1300");
        let mut after = soul.clone();
        after.push(kill("DragonKill", 2000.0, "them", "Elder"));
        assert_eq!(due(&after, 2100.0)[1], (Beast::Elder, 2360.0), "the Elder's own six minutes");
        // The camps that are gone for the game.
        let grubs = |n: usize| (0..n).map(|i| kill("HordeKill", 700.0 + i as f64, "them", "")).collect::<Vec<_>>();
        assert_eq!(due(&grubs(2), 800.0).iter().map(|d| d.0).collect::<Vec<_>>(), [Beast::Dragon, Beast::Grubs, Beast::Herald, Beast::Baron], "one is still there");
        assert_eq!(due(&grubs(3), 800.0).iter().map(|d| d.0).collect::<Vec<_>>(), [Beast::Dragon, Beast::Herald, Beast::Baron]);
        assert_eq!(due(&[kill("HeraldKill", 950.0, "them", "")], 1000.0).iter().map(|d| d.0).collect::<Vec<_>>(), [Beast::Dragon, Beast::Baron]);
        assert_eq!(due(&[kill("BaronKill", 1300.0, "me", "")], 1400.0).last(), Some(&(Beast::Baron, 1660.0)));
        assert_eq!(due(&[], 890.0).iter().map(|d| d.0).collect::<Vec<_>>(), [Beast::Dragon, Beast::Herald, Beast::Baron], "the grubs leave at 14:45");
        assert_eq!(due(&[], 1200.0).iter().map(|d| d.0).collect::<Vec<_>>(), [Beast::Dragon, Beast::Baron], "the herald leaves at 19:45");
        // Hexlite started in the middle of a game: what it didn't see still counts.
        let mut long = grubs(3);
        long.extend(soul.clone());
        assert_eq!(due(&long, 2500.0), [(Beast::Baron, 1200.0), (Beast::Elder, 1660.0)]);
    }

    #[test]
    fn the_next_two_monsters_count_down_in_minutes_then_seconds() {
        let s = shop();
        let now = Now { beasts: vec![Due { beast: Beast::Dragon, at: 900.0 }, Due { beast: Beast::Baron, at: 1200.0 }, Due { beast: Beast::Herald, at: 1300.0 }], lane: "jungle".into(), ..at(700.0, 0, &[]) };
        assert_eq!(look(&plan(), &Lane::default(), &Now { lane: "top".into(), ..now.clone() }, false, None, &s).beasts, [], "a laner has League's own");
        assert_eq!(look(&plan(), &Lane::default(), &now, false, None, &s).beasts, [Soon { beast: Beast::Dragon, left: Some(240) }, Soon { beast: Beast::Baron, left: Some(540) }], "only two");
        let left = |time: f64| look(&plan(), &Lane::default(), &Now { time, ..now.clone() }, false, None, &s).beasts[0].left;
        assert_eq!([720.0, 779.0, 780.0, 839.0, 840.0, 899.5, 900.0].map(left), [Some(180), Some(180), Some(120), Some(120), Some(60), Some(1), None], "the same for a whole minute, so it isn't drawn again");
        let up = Now { time: 1000.0, ..now.clone() };
        assert_eq!(look(&plan(), &Lane::default(), &up, false, None, &s).beasts, [Soon { beast: Beast::Dragon, left: None }, Soon { beast: Beast::Baron, left: Some(240) }], "there is no zero left");
        assert_eq!(look(&plan(), &Lane::default(), &at(300.0, 0, &[]), false, None, &s).beasts, vec![], "ARAM times nothing");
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
                {"EventName": "ChampionKill", "EventTime": 900.0, "KillerName": "b", "VictimName": "me"},
                {"EventName": "HordeKill", "EventTime": 500.0, "KillerName": "a"}, {"EventName": "HordeKill", "EventTime": 502.0, "KillerName": "a"}, {"EventName": "HordeKill", "EventTime": 504.0, "KillerName": "a"},
                {"EventName": "DragonKill", "EventTime": 700.0, "KillerName": "a", "DragonType": "Fire"}]},
            "gameData": {"gameTime": 901.5, "gameMode": "CLASSIC", "mapNumber": 11}})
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
        // The dragon died at 700 to the enemy: back at 1000. The grubs are taken, the herald is up, the baron isn't.
        assert_eq!(n.beasts.iter().map(|d| (d.beast, d.at)).collect::<Vec<_>>(), [(Beast::Herald, 900.0), (Beast::Dragon, 1000.0), (Beast::Baron, 1200.0)]);
        let mut swift = game();
        swift["gameData"]["gameMode"] = json!("SWIFTPLAY");
        assert_eq!(read(&swift, &|k| s.champion_key(k)).unwrap().beasts, vec![], "the same map, other times");
        let aram = json!({"activePlayer": {"riotId": "me#EUW"}, "allPlayers": [{"riotId": "me#EUW", "rawChampionName": "game_character_displayname_Aatrox", "team": "ORDER", "items": []}],
            "events": {"Events": []}, "gameData": {"gameTime": 300.0, "gameMode": "ARAM", "mapNumber": 12}});
        assert_eq!(read(&aram, &|k| s.champion_key(k)).unwrap().beasts, vec![], "no objective timers in ARAM");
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
