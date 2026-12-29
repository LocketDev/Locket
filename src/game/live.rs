//! What Locket says over the game (F16). A `Plan` is fixed when the game starts. The rest comes from
//! Riot's Live Client Data on this PC: the clock, your levels, and the scoreboard. No window here.

use crate::counter::{self, Damage, Reason};
use crate::draft::{self, Lanes};
use crate::power;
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
    /// The ability to level at each level.
    pub skills: Vec<char>,
    /// Basic abilities, the one to max first first.
    pub max: Vec<char>,
    /// Main build items in buy order, for recall gold tracking.
    pub items: Vec<i64>,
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
        json!({"champion": self.champion, "lane": self.lane, "enemy": self.enemy, "partner": self.partner, "edge": self.edge, "foes": self.foes, "skills": self.skills.iter().collect::<String>(), "max": self.max.iter().collect::<String>(), "items": self.items})
    }

    fn read(v: &Value) -> Option<Plan> {
        let keys = |k: &str| v[k].as_str().unwrap_or("").chars().collect();
        Some(Plan { champion: v["champion"].as_i64()?, lane: v["lane"].as_str()?.into(), enemy: v["enemy"].as_i64()?, partner: v["partner"].as_i64().unwrap_or(0), edge: v["edge"].as_f64().unwrap_or(0.0), foes: crate::lcu::ids(&v["foes"]), skills: keys("skills"), max: keys("max"), items: crate::lcu::ids(&v["items"]) })
    }

    /// The first plan in one file's text.
    pub(crate) fn first(text: &str) -> Option<Plan> { Plan::read(&serde_json::from_str(text).ok()?) }

    /// Of the plans in one file's text, the one for what's really being played. With one plan there's nothing to choose.
    pub(crate) fn choose(text: &str, now: &Now) -> Option<Plan> {
        let v: Value = serde_json::from_str(text).ok()?;
        let or = v["or"].as_array().filter(|o| !o.is_empty())?;
        let mut all: Vec<Plan> = [&v].into_iter().chain(or).filter_map(Plan::read).filter(|p| p.champion == now.champion).collect();
        all.sort_by_key(|p| p.lane != now.lane);
        let mut p = all.into_iter().next()?;
        if !now.lane.is_empty() { p.lane = now.lane.clone() }
        Some(p)
    }

    pub fn load(home: &Path) -> Option<Plan> { std::fs::read_to_string(home.join(FILE)).ok().and_then(|t| Plan::first(&t)) }

    /// The scoreboard shows everyone; champ select may have shown nobody.
    pub fn seen(&mut self, now: &Now, lanes: &Lanes) { if now.champion == self.champion && now.foes.len() >= self.foes.len() { self.facing(&now.foes, lanes) } }

    /// These are the enemies. Where League gives them a lane that's certain. Where it gives none, as in a custom game, a lone
    /// one is your opponent wherever they stand, and of more it's who usually plays there. What you chose yourself stays then.
    pub fn facing(&mut self, foes: &[(i64, String)], lanes: &Lanes) {
        self.foes = foes.iter().map(|f| f.0).collect();
        let Some(here) = draft::lane(&self.lane) else { return };
        let (all, blind) = (self.foes.clone(), foes.iter().all(|f| f.1.is_empty()));
        let at = |lane: usize, now: i64| foes.iter().find(|f| f.1 == draft::LANES[lane]).map(|f| f.0).or(Some(now).filter(|c| all.contains(c))).or_else(|| draft::laner(&all, lane, lanes).filter(|_| blind));
        let enemy = match all[..] { [one] => one, _ => at(here, self.enemy).unwrap_or(self.enemy) };
        if enemy != self.enemy { (self.enemy, self.edge) = (enemy, 0.0) }
        if let Some(l) = draft::partner_lane(here) { self.partner = at(l, self.partner).unwrap_or(self.partner) }
        if self.partner == self.enemy { self.partner = 0 }
    }
}

/// An epic monster of Summoner's Rift (F16). Blue, red and the rest of the jungle are League's own minimap's:
/// Riot's API doesn't say when a camp dies, and these it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Beast { Dragon, Elder, Grubs, Herald, Baron }

/// When a camp holds its monster, in seconds from the start of the game: `first` is its first one, `again` the next
/// one after a kill, and `gone` the moment the camp is empty for the rest of the game.
struct Times { first: f64, again: Option<f64>, gone: Option<f64> }

/// Patch 16.24, from the LoL Wiki's dragon pit, baron pit, Voidgrub camp and Elder Dragon pages: drakes at 5:00 and
/// every 5:00 after, the Elder instead once a team has taken its fourth drake and every 6:00 after, the Voidgrubs at
/// 8:00 and gone at 14:45, the Herald at 15:00 and gone at 19:45, the Baron at 20:00 and every 6:00 after. Voidgrubs
/// don't spawn twice any more. Every time the marks use is in this table; none is worked out anywhere else.
/// After a patch: compare them with those pages, then put that patch here. `tools/e2e/patch-check.js` asks for it.
const CHECKED: &str = "16.24";

/// Whether the times still hold. A new season is when Riot moves them, and a wrong time is worse than none, so they wait until
/// somebody has looked. Within a season they stay: they seldom change there, and a new Locket isn't out with every patch.
pub fn timed(version: &str) -> bool { version.split('.').next() == CHECKED.split('.').next() }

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

/// An inhibitor and when it comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inhib { pub ours: bool, pub at: f64 }

/// A Baron or Elder buff and when it runs out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buff { pub beast: Beast, pub ours: bool, pub until: f64 }

/// When each camp next holds its monster, from the game's own events: so Locket opened in the middle of a game finds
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
    /// As Riot calls it: `CLASSIC`, `PRACTICETOOL`.
    pub mode: String,
    pub champion: i64,
    /// The one League gave you, empty when it doesn't say.
    pub lane: String,
    pub level: usize,
    /// You're on the red side, which stands on the right of the scoreboard.
    pub right: bool,
    pub cs: i64,
    pub gold: i64,
    /// Non-trinket item slots currently occupied (0..=6).
    pub slots: usize,
    pub dead: bool,
    pub items: Vec<i64>,
    pub bags: Vec<Bag>,
    /// Enemies with their lane, empty when League doesn't say.
    pub foes: Vec<(i64, String)>,
    /// Who killed this player before the lanes broke up.
    pub early: Vec<i64>,
    /// When each epic monster is next there, soonest first. Empty where the table's times don't hold.
    pub beasts: Vec<Due>,
    /// Inhibitors that are down, soonest to respawn first.
    pub inhibs: Vec<Inhib>,
    /// Baron and Elder buffs still running, soonest to expire first.
    pub buffs: Vec<Buff>,
}

fn gold(me: &Value) -> Option<i64> { me["currentGold"].as_f64().map(|g| g.floor() as i64) }

/// Names are only compared here to tell who is who, and never kept.
pub fn read(v: &Value, champion: &dyn Fn(&str) -> Option<i64>) -> Option<Now> {
    let me = &v["activePlayer"];
    let all = v["allPlayers"].as_array()?;
    fn names(p: &Value) -> [&str; 3] { ["riotId", "summonerName", "riotIdGameName"].map(|k| p[k].as_str().unwrap_or("")) }
    let same = |p: &Value, name: &str| !name.is_empty() && names(p).iter().any(|n| *n == name);
    let my_names = names(me);
    let mine = all.iter().find(|p| my_names.iter().any(|n| same(p, n)))?;
    let id = |p: &Value| p["rawChampionName"].as_str().and_then(|n| champion(n.rsplit('_').next()?)).unwrap_or(0);
    let lane = |p: &Value| match p["position"].as_str() { Some("TOP") => "top", Some("JUNGLE") => "jungle", Some("MIDDLE") => "mid", Some("BOTTOM") => "adc", Some("UTILITY") => "support", _ => "" }.to_string();
    let theirs = |p: &&Value| p["team"] != mine["team"];
    let items = |p: &Value| -> Vec<i64> { p["items"].as_array().into_iter().flatten().flat_map(|i| std::iter::repeat_n(i["itemID"].as_i64().unwrap_or(0), i["count"].as_u64().unwrap_or(1).min(9) as usize)).filter(|i| *i > 0).collect() };
    let time = v["gameData"]["gameTime"].as_f64()?;
    let events = v["events"]["Events"].as_array().map_or(&[][..], |e| e);
    // Swiftplay is on the same map with other times, so the map alone doesn't tell.
    let rift = v["gameData"]["mapNumber"] == 11 && matches!(v["gameData"]["gameMode"].as_str(), Some("CLASSIC" | "PRACTICETOOL"));
    let side = |name: &str| all.iter().find(|p| same(p, name)).map(|p| p["team"] == mine["team"]);
    let right = mine["team"] == "CHAOS";
    // An inhibitor is back five minutes after it fell, the Baron's buff lasts 3:00 and the Elder's 2:30: LoL Wiki, 2026.
    // Riot's sample calls one `Barracks_T2_R1`; turrets are `Turret_TChaos_L1_P2_…` by now, so both ways of naming a team count.
    let mut inhib_at: Vec<(&str, bool, f64)> = vec![];
    let mut buffs: Vec<Buff> = vec![];
    for e in events.iter().filter(|_| rift) {
        let Some(when) = e["EventTime"].as_f64() else { continue };
        match e["EventName"].as_str().unwrap_or("") {
            "InhibKilled" => {
                let Some(barracks) = e["InhibKilled"].as_str() else { continue };
                let team = |names: [&str; 2]| names.iter().any(|n| barracks.contains(n));
                let ours = if team(["_T1_", "_TOrder"]) { !right } else if team(["_T2_", "_TChaos"]) { right } else { continue };
                inhib_at.retain(|i| i.0 != barracks);
                inhib_at.push((barracks, ours, when + 300.0));
            }
            "InhibRespawned" => inhib_at.retain(|i| e["InhibRespawned"] != i.0),
            "BaronKill" => {
                let Some(ours) = side(e["KillerName"].as_str().unwrap_or("")) else { continue };
                buffs.push(Buff { beast: Beast::Baron, ours, until: when + 180.0 });
            }
            "DragonKill" if e["DragonType"] == "Elder" => {
                let Some(ours) = side(e["KillerName"].as_str().unwrap_or("")) else { continue };
                buffs.push(Buff { beast: Beast::Elder, ours, until: when + 150.0 });
            }
            _ => {}
        }
    }
    let mut inhibs: Vec<Inhib> = inhib_at.into_iter().filter(|(_, _, at)| *at > time).map(|(_, ours, at)| Inhib { ours, at }).collect();
    inhibs.sort_by(|a, b| a.at.total_cmp(&b.at));
    buffs.retain(|b| b.until > time);
    buffs.sort_by(|a, b| a.until.total_cmp(&b.until));
    Some(Now {
        time,
        mode: v["gameData"]["gameMode"].as_str().unwrap_or("").into(),
        champion: id(mine),
        lane: lane(mine),
        level: me["level"].as_u64().unwrap_or(1) as usize,
        right,
        cs: mine["scores"]["creepScore"].as_i64().unwrap_or(0),
        gold: gold(me).unwrap_or(0),
        slots: mine["items"].as_array().into_iter().flatten().filter(|i| i["itemID"].as_i64().is_some_and(|id| id > 0) && i["slot"].as_i64().is_none_or(|s| (0..6).contains(&s))).count().min(6),
        dead: mine["isDead"] == true,
        items: items(mine),
        bags: all.iter().map(|p| Bag { ours: p["team"] == mine["team"], lane: lane(p), items: items(p) }).collect(),
        foes: all.iter().filter(theirs).map(|p| (id(p), lane(p))).filter(|f| f.0 > 0).collect(),
        early: events.iter()
            .filter(|e| e["EventName"] == "ChampionKill" && e["EventTime"].as_f64().is_some_and(|t| t < AFTER_LANE) && same(mine, e["VictimName"].as_str().unwrap_or("")))
            .filter_map(|e| Some(id(all.iter().filter(theirs).find(|p| same(p, e["KillerName"].as_str().unwrap_or("")))?))).filter(|c| *c > 0).collect(),
        beasts: if rift { beasts(events, time, &side) } else { vec![] },
        inhibs,
        buffs,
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
pub struct Fight { pub light: power::Light, pub level: usize, pub say: String }

impl Fight {
    /// `None` once nothing turns any more. A lane that never turns says so for as long as it lasts: without a word it looks broken.
    pub fn of(l: &power::Light, level: usize) -> Option<Fight> {
        let word = |who: f32| if who > 0.0 { "Strong" } else { "Careful" };
        let say = if l.turns.is_empty() {
            let who: f32 = l.whose.iter().sum();
            format!("{} all lane", if who.abs() < 1.0 { "Even" } else { word(who) })
        } else {
            let turn = *l.turns.iter().find(|t| **t as usize > level)?;
            let side = |level: f32| Some(power::at(&l.whose, level)).filter(|w| w.abs() > 0.5);
            // Now, or else from the turn on. Else it starts in a moment and ends at the turn.
            let (who, when) = side(level as f32).map(|w| (w, "until")).or_else(|| side(turn as f32 + 0.5).map(|w| (w, "from"))).or_else(|| side(turn as f32 - 1.0).map(|w| (w, "until")))?;
            format!("{} {when} level {turn}", word(who))
        };
        // As small as it is here it takes all its height, however small the lead.
        let far = l.y.iter().fold(0.0_f32, |m, y| m.max((y - 0.5).abs()));
        let y = if far > 0.0 { l.y.map(|y| 0.5 + (y - 0.5) * 0.5 / far) } else { l.y };
        Some(Fight { light: power::Light { y, ..l.clone() }, level, say })
    }
}

/// Gold in items, us minus them: each lane from the top, and everyone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leads { pub lanes: Option<[i64; 5]>, pub all: i64, /** You're on the right. */ pub right: bool }

/// Your minions against your usual by this time, in your row of the scoreboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cs { pub row: usize, pub right: bool, pub ahead: i64 }
/// Nearer to your usual than this there's nothing to say.
const FEW: i64 = 5;

/// A pit. With `buff` it's who has its monster's buff and how many seconds that lasts. Else how many until the monster is
/// there: whole minutes until the last one, and `None` once it's up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soon { pub beast: Beast, pub left: Option<u64>, /** Ours or theirs. */ pub buff: Option<bool> }

/// An inhibitor that's down, and how many seconds until it's back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Down { pub ours: bool, pub left: u64 }

/// Next item or component to back for, and how much more gold it needs (0 = ready now).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buy { pub item: i64, pub need: i64 }

/// Which enemy rows on the scoreboard heal enough to buy anti-heal against, and the part to buy.
#[derive(Clone, Debug, PartialEq)]
pub struct AntiHeal { pub item: i64, pub rows: Vec<usize>, /** Enemies are on the right. */ pub right: bool }

/// Everything to show while playing. Nothing is drawn again while it stays equal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub fight: Option<Fight>,
    pub cs: Option<Cs>,
    pub leads: Option<Leads>,
    /// The inhibitor that's back first.
    pub inhib: Option<Down>,
    /// The Baron's pit, with the grubs and the herald before him, and then the dragon's.
    pub beasts: Vec<Soon>,
    /// Seconds until the next cannon wave leaves its base.
    pub cannon: Option<u64>,
    pub buy: Option<Buy>,
    /// A control ward or trinket swap to get while you're about to shop.
    pub ward: Option<i64>,
    /// Enemy healers marked on the Tab scoreboard until you buy anti-heal.
    pub anti_heal: Option<AntiHeal>,
    /// The scoreboard is open: every mark can be dragged.
    pub free: bool,
}

/// Seconds until the next cannon wave on the Rift, from the LoL Wiki's minion page for patch 26.1 and later: the first at 1:30 and every
/// 1:30 until 13:30, then every 0:50 from 14:25. After 24:25 there's nothing to wait for: every wave has one.
pub fn cannon_wave(time: f64) -> Option<u64> {
    let next = |first: f64, every: f64| first + ((time - first) / every).ceil().max(0.0) * every;
    let spawn = if time <= 810.0 { next(90.0, 90.0) } else { next(865.0, 50.0) };
    (spawn <= 1465.0).then(|| (spawn - time).ceil() as u64)
}

/// Items that heal in a fight, whoever carries them. Not those that shield, heal after it or only add to other healing.
const HEAL_ITEMS: [i64; 6] = [3072, 3074, 3153, 6610, 4633, 3107];

/// Whether the enemy team heals enough to want an anti-heal item.
pub fn need_anti_heal(now: &Now) -> bool {
    if now.items.iter().any(|&i| counter::is_anti_heal(i)) { return false }
    let healers = now.foes.iter().filter(|(c, _)| counter::heals(*c)).count();
    let heal_items = now.bags.iter().filter(|b| !b.ours).flat_map(|b| &b.items).filter(|i| HEAL_ITEMS.contains(i)).count();
    healers >= 2 || (healers >= 1 && heal_items >= 1) || heal_items >= 3
}

const EXECUTIONER: i64 = 3123;
const ORB: i64 = 3916;
const BRAMBLE: i64 = 3076;
const CONTROL_WARD: i64 = 2055;
const YELLOW: i64 = 3340;
const SWEEPER: i64 = 3364;
const FARSIGHT: i64 = 3363;
/// Everything `ward` and `anti_heal` can name, so that its pictures are there before the game starts.
pub const EXTRAS: [i64; 6] = [EXECUTIONER, ORB, BRAMBLE, CONTROL_WARD, SWEEPER, FARSIGHT];

/// A control ward from 5:00, or another trinket late in the game, sooner for who clears wards.
fn ward(now: &Now, rift: bool) -> Option<i64> {
    if !rift { return None }
    let clears = matches!(now.lane.as_str(), "support" | "jungle");
    let trinket = (now.items.contains(&YELLOW) && now.time >= if clears { 900.0 } else { 1200.0 }).then_some(if clears { SWEEPER } else { FARSIGHT });
    // A support's control wards have a place of their own.
    let control = (now.time >= 300.0 && (now.slots < 6 || now.lane == "support") && !now.items.contains(&CONTROL_WARD)).then_some(CONTROL_WARD);
    trinket.or(control)
}

/// Which enemy rows on the scoreboard heal, and the anti-heal part that suits you.
fn anti_heal(plan: &Plan, now: &Now, st: &Statics) -> Option<AntiHeal> {
    if !need_anti_heal(now) { return None }
    let rows: Vec<usize> = LANES.iter().enumerate().filter_map(|(row, &lane)| {
        let champ = now.foes.iter().find(|(_, l)| l == lane).is_some_and(|(c, _)| counter::heals(*c));
        let item = now.bags.iter().find(|b| !b.ours && b.lane == lane).is_some_and(|b| b.items.iter().any(|i| HEAL_ITEMS.contains(i)));
        (champ || item).then_some(row)
    }).collect();
    if rows.is_empty() { return None }
    let item = match counter::damage(plan.champion) {
        _ if st.tanks.contains(&plan.champion) => BRAMBLE,
        Some(Damage::Magic) => ORB,
        _ => EXECUTIONER,
    };
    Some(AntiHeal { item, rows, right: !now.right })
}

pub fn look(plan: &Plan, lane: &Lane, now: &Now, tab: bool, ahead: Option<i64>, statics: &Statics) -> Look {
    let leads = tab.then(|| leads(now, statics)).flatten();
    // Where League doesn't say everyone's lane, nobody knows whose row is whose.
    let row = LANES.iter().position(|l| *l == now.lane).filter(|_| leads.is_some_and(|l| l.lanes.is_some()));
    let rift = now.mode == "CLASSIC" || now.mode == "PRACTICETOOL";
    let left = |at: f64| (at - now.time).ceil() as u64;
    let pit = |all: &[Beast]| {
        let buff = now.buffs.iter().find(|b| all.contains(&b.beast)).map(|b| Soon { beast: b.beast, left: Some(left(b.until)), buff: Some(b.ours) });
        buff.or_else(|| now.beasts.iter().find(|d| all.contains(&d.beast)).map(|d| Soon { beast: d.beast, left: (d.at > now.time).then(|| left(d.at)).map(|s| if s > 60 { s.div_ceil(60) * 60 } else { s }), buff: None }))
    };
    let buy = buy(plan, now, statics);
    // With the gold there, or while dead, the shop is next. Else a ward reminder only distracts.
    let shop = now.dead || buy.is_some_and(|b| b.need <= 0);
    Look {
        fight: lane.light.as_ref().filter(|_| now.time < AFTER_LANE).and_then(|l| Fight::of(l, now.level)),
        cs: row.zip(ahead.filter(|n| n.abs() >= FEW)).map(|(row, ahead)| Cs { row, right: now.right, ahead }),
        leads,
        inhib: now.inhibs.first().map(|i| Down { ours: i.ours, left: left(i.at) }),
        beasts: if timed(&statics.version) { [pit(&[Beast::Grubs, Beast::Herald, Beast::Baron]), pit(&[Beast::Dragon, Beast::Elder])].into_iter().flatten().collect() } else { vec![] },
        // Lanes are no jungler's to catch.
        cannon: (rift && now.lane != "jungle").then(|| cannon_wave(now.time)).flatten(),
        buy,
        ward: shop.then(|| ward(now, rift)).flatten(),
        anti_heal: tab.then(|| anti_heal(plan, now, statics)).flatten(),
        free: tab,
    }
}

fn remaining(item: i64, bag: &mut Vec<i64>, st: &Statics) -> i64 {
    let total = st.gold(item).unwrap_or(0);
    if total <= 0 { return 0 }
    if let Some(i) = bag.iter().position(|&x| x == item) { bag.remove(i); return 0 }
    let parts = st.parts(item);
    if parts.is_empty() { return total }
    let mut saved = 0;
    for &p in parts {
        let full = st.gold(p).unwrap_or(0);
        let left = remaining(p, bag, st);
        saved += full - left;
    }
    (total - saved).max(0)
}

fn uses_bag(item: i64, bag: &[i64], st: &Statics) -> bool {
    st.parts(item).iter().any(|&p| bag.contains(&p) || uses_bag(p, bag, st))
}

/// Items League turns into another one by itself.
const GROWN: [(i64, i64); 3] = [(3004, 3042), (3003, 3040), (3119, 3121)];

/// This item, or something it became, is among the player's.
fn has(own: &[i64], item: i64, st: &Statics) -> bool { own.iter().any(|&o| o == item || GROWN.contains(&(item, o)) || uses_bag(o, &[item], st)) }

fn buy(plan: &Plan, now: &Now, st: &Statics) -> Option<Buy> {
    // With every slot taken, only what's made from something you have fits. Unless there's something to sell for it that goes into nothing, like a starter item.
    let sells = || now.items.iter().any(|&i| st.gold(i).is_some_and(|g| g > 0) && st.parts(i).is_empty() && !plan.items.iter().any(|&t| t == i || uses_bag(t, &[i], st)));
    let room = now.slots < 6 || sells();
    let target = *plan.items.iter().find(|&&id| !has(&now.items, id, st) && st.gold(id).is_some_and(|g| g > 0) && (room || uses_bag(id, &now.items, st)))?;
    let rem_full = remaining(target, &mut now.items.clone(), st);
    if now.gold >= rem_full { return Some(Buy { item: target, need: 0 }) }
    let mut parts = st.parts(target).to_vec();
    parts.sort_by_key(|&p| std::cmp::Reverse(st.gold(p).unwrap_or(0)));
    for p in parts {
        if now.items.contains(&p) { continue }
        // With all 6 slots full, skip standalone components that can't combine with an owned item.
        if now.slots >= 6 && !uses_bag(p, &now.items, st) { continue }
        let rem = remaining(p, &mut now.items.clone(), st);
        if rem > 0 { return Some(Buy { item: p, need: (rem - now.gold).max(0) }) }
    }
    Some(Buy { item: target, need: (rem_full - now.gold).max(0) })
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

/// The first big item and the second it was there. Only when it was seen coming: Locket may have started late.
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
    pub fn new() -> Client { Client::at(std::env::var("LOCKET_GAME_URL").unwrap_or_else(|_| "https://127.0.0.1:2999".into())) }

    pub fn at(url: String) -> Client {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).disable_verification(true).build();
        let agent = ureq::Agent::config_builder().tls_config(tls).proxy(None).timeout_global(Some(std::time::Duration::from_secs(2))).build().new_agent();
        Client { agent, url }
    }

    fn get(&self, what: &str) -> Option<Value> {
        let text = self.agent.get(format!("{}/liveclientdata/{what}", self.url)).call().ok()?.body_mut().with_config().limit(4 << 20).read_to_string().ok()?;
        serde_json::from_str(&text).ok()
    }

    /// `None` while the game is still loading, or over.
    pub fn now(&self, statics: &Statics) -> Option<Now> { read(&self.get("allgamedata")?, &|key| statics.champion_key(key)).filter(|n| n.time > 0.0) }

    /// What moves between two of those, in a far smaller answer: your gold and your level.
    pub fn purse(&self) -> Option<(i64, usize)> { let v = self.get("activeplayer")?; Some((gold(&v)?, v["level"].as_u64()? as usize)) }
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
        let s = Statics { version: format!("{CHECKED}.1"), champions: [(DARIUS, "Darius"), (VI, "Vi"), (AATROX, "Aatrox"), (SORAKA, "Soraka")].map(|(id, n)| (id, (n.to_string(), format!("{n}.png")))).into(), ..Default::default() };
        let items: [(i64, i64, &[i64], &str); 9] = [(3071, 3000, &[3044, 3133], ""), (3044, 1100, &[1036, 1028], ""), (3133, 1050, &[1036, 1036], ""), (1036, 350, &[], ""), (1028, 400, &[], ""),
            (3047, 1200, &[1001, 1029], "Armor"), (1001, 300, &[], ""), (1029, 300, &[], "Armor"), (3174, 1200, &[3047], "Armor")];
        s.item_gold.set(items.iter().map(|i| (i.0, i.1)).chain([(3123, 800), (3004, 2900), (3042, 2900)]).collect()).unwrap();
        s.item_parts.set(items.iter().map(|i| (i.0, i.2.to_vec())).collect()).unwrap();
        s.item_tags.set(items.iter().map(|i| (i.0, vec![i.3.to_string()])).collect::<HashMap<_, _>>()).unwrap();
        s
    }

    fn plan() -> Plan { Plan { champion: AATROX, edge: 0.0, lane: "top".into(), enemy: DARIUS, partner: 0, foes: vec![DARIUS, VI, SORAKA], skills: "QEWQQRQEQE".chars().collect(), max: vec!['Q', 'E', 'W'], items: vec![] } }
    fn at(time: f64, items: &[i64]) -> Now { Now { time, items: items.to_vec(), level: 3, champion: AATROX, ..Default::default() } }

    #[test]
    fn one_text_gives_the_first_plan_and_the_one_being_played() {
        let d = crate::cache::tests::home("plan-text");
        let p = Plan { champion: 266, lane: "top".into(), ..plan() };
        p.save(&d);
        let text = std::fs::read_to_string(d.join("plan.json")).unwrap();
        assert_eq!(Plan::first(&text), Some(p.clone()));
        assert_eq!(Plan::choose(&text, &at(5.0, &[])), None, "one plan, nothing to choose");
        Plan::save_all(&[p, Plan { champion: 103, lane: "mid".into(), ..plan() }], &d);
        let text = std::fs::read_to_string(d.join("plan.json")).unwrap();
        assert_eq!(Plan::choose(&text, &Now { champion: 103, lane: "mid".into(), ..at(5.0, &[]) }).map(|p| p.champion), Some(103));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_first_big_item_counts_once_and_only_when_seen_coming() {
        let s = shop();
        let run = |all: &[(f64, &[i64])]| { let mut f = First::default(); all.iter().map(|&(t, items)| f.seen(&at(t, items), &s)).collect::<Vec<_>>() };
        assert_eq!(run(&[(300.0, &[3044, 3047]), (611.8, &[3071, 3047]), (900.0, &[3071, 3004])]), [None, Some((3071, 611)), Some((3071, 611))]);
        assert_eq!(run(&[(900.0, &[3071]), (960.0, &[3071, 3004])]), [None, None], "Locket came in late");
    }

    #[test]
    fn an_item_that_became_another_is_not_bought_twice() {
        let (s, p) = (shop(), Plan { items: vec![3071, 3047, 3004], ..plan() });
        let next = |items: &[i64]| buy(&p, &Now { gold: 9000, ..at(900.0, items) }, &s).map(|b| b.item);
        assert_eq!(next(&[3071]), Some(3047));
        assert_eq!(next(&[3071, 3174]), Some(3004), "upgraded boots are still boots");
        assert_eq!(next(&[3071, 3174, 3042]), None, "Manamune became Muramana");
    }

    #[test]
    fn careful_is_said_until_it_is_over() {
        let (s, p) = (shop(), plan());
        let lane = Lane::of(&Plan { champion: 103, lane: "mid".into(), enemy: 238, edge: 0.0093, ..plan() });
        let say = |time, level| look(&p, &lane, &Now { level, ..at(time, &[]) }, false, None, &s).fight.map(|f| f.say);
        assert_eq!([say(100.0, 1), say(400.0, 11), say(400.0, 12), say(900.0, 5)], [Some("Careful from level 6".into()), Some("Careful until level 12".into()), None, None]);
        // Mel into Ziggs is the same on both sides, so nothing ever turns.
        let flat = |edge| Lane::of(&Plan { champion: 800, lane: "mid".into(), enemy: 115, edge, ..plan() });
        let say = |lane: &Lane, time| look(&p, lane, &Now { level: 1, ..at(time, &[]) }, false, None, &s).fight.map(|f| f.say);
        assert_eq!([say(&flat(0.0), 60.0), say(&flat(0.0), 900.0)], [Some("Even all lane".into()), None]);
        let one = |parts: f32| power::light(&[parts; 35]);
        assert_eq!([1.0, -1.0].map(|v| Fight::of(&one(v), 3).unwrap().say), ["Strong all lane", "Careful all lane"]);
        // Whatever the pair, there's something to say up to its last turn, and nothing after. Without any it's said all along.
        let all = crate::duels::everyone();
        for &a in &all { for &b in &all {
            let Some(l) = Lane::of(&Plan { champion: a, enemy: b, ..plan() }).light else { continue };
            for level in 1..=18 { assert_eq!(Fight::of(&l, level).is_some(), l.turns.is_empty() || l.turns.iter().any(|t| *t as usize > level), "{a} into {b} at {level}: {:?}", l.turns) }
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
        let got = |champion, lane: &str| Plan::choose(&std::fs::read_to_string(d.join(FILE)).unwrap(), &Now { champion, lane: lane.into(), ..at(5.0, &[]) }).map(|p| p.lane);
        assert_eq!([got(SORAKA, "mid"), got(SORAKA, ""), got(AATROX, "jungle"), got(VI, "top")], [Some("mid".into()), Some("support".into()), Some("jungle".into()), None]);
        plan().save(&d);
        assert_eq!(got(AATROX, "mid"), None, "after champ select there's one plan, and the lane chosen there stays");
        let mut p = Plan { champion: 222, lane: "adc".into(), enemy: 0, foes: vec![], ..plan() };
        p.seen(&Now { champion: 222, foes: vec![(51, "adc".into()), (89, "support".into())], ..at(5.0, &[]) }, &Lanes::default());
        assert_eq!((p.enemy, p.partner), (51, 89));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn whoever_is_there_is_your_opponent_also_where_league_names_no_lanes() {
        let lanes = crate::draft::tests::real();
        let facing = |lane: &str, enemy, foes: &[(i64, &str)]| {
            let mut p = Plan { lane: lane.into(), enemy, foes: vec![], edge: 0.01, ..plan() };
            p.facing(&foes.iter().map(|f| (f.0, f.1.to_string())).collect::<Vec<_>>(), &lanes);
            (p.enemy, p.partner, p.edge)
        };
        assert_eq!(facing("adc", 0, &[(80, "mid")]).0, 80, "one bot in the Practice Tool, who went mid");
        let five = [(238, ""), (64, ""), (266, ""), (412, ""), (222, "")];
        assert_eq!((facing("mid", 0, &five).0, facing("adc", 0, &five)), (238, (222, 412, 0.0)), "a custom game, by where they're usually played");
        assert_eq!(facing("mid", 266, &five), (266, 0, 0.01), "you said so yourself");
        assert_eq!(facing("mid", 999, &five).0, 238, "but that one isn't even here");
        assert_eq!(facing("mid", 0, &[(238, "top"), (64, "jungle")]).0, 0, "League says that nobody is mid");
        assert_eq!(facing("", 0, &five).0, 0, "ARAM has no lane");
    }

    #[test]
    fn minions_are_compared_with_your_usual() {
        // 7.21 a minute after the first: 36 by six minutes.
        let run = |all: &[(f64, i64)]| { let mut p = Pace::default(); all.iter().map(|&(time, cs)| p.ahead(&Now { cs, ..at(time, &[]) }, 6.93)).collect::<Vec<_>>() };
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
        let now = Now { bags: all.clone(), ..at(500.0, &[]) };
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
        // Locket started in the middle of a game: what it didn't see still counts.
        let mut long = grubs(3);
        long.extend(soul.clone());
        assert_eq!(due(&long, 2500.0), [(Beast::Baron, 1200.0), (Beast::Elder, 1660.0)]);
    }

    #[test]
    fn each_pit_counts_down_in_minutes_then_seconds() {
        let s = shop();
        let soon = |beast, left| Soon { beast, left, buff: None };
        let now = Now { beasts: vec![Due { beast: Beast::Dragon, at: 900.0 }, Due { beast: Beast::Herald, at: 1200.0 }, Due { beast: Beast::Baron, at: 1300.0 }], lane: "jungle".into(), ..at(700.0, &[]) };
        assert_eq!(look(&plan(), &Lane::default(), &Now { lane: "top".into(), ..now.clone() }, false, None, &s).beasts, [soon(Beast::Herald, Some(540)), soon(Beast::Dragon, Some(240))], "every role sees the timers");
        assert_eq!(look(&plan(), &Lane::default(), &now, false, None, &s).beasts, [soon(Beast::Herald, Some(540)), soon(Beast::Dragon, Some(240))], "one for each pit, in the same place all game");
        let left = |time: f64| look(&plan(), &Lane::default(), &Now { time, ..now.clone() }, false, None, &s).beasts[1].left;
        assert_eq!([720.0, 779.0, 780.0, 839.0, 840.0, 899.5, 900.0].map(left), [Some(180), Some(180), Some(120), Some(120), Some(60), Some(1), None], "the same for a whole minute, so it isn't drawn again");
        let up = Now { time: 1000.0, ..now.clone() };
        assert_eq!(look(&plan(), &Lane::default(), &up, false, None, &s).beasts, [soon(Beast::Herald, Some(240)), soon(Beast::Dragon, None)], "there is no zero left");
        assert_eq!(look(&plan(), &Lane::default(), &at(300.0, &[]), false, None, &s).beasts, vec![], "ARAM times nothing");
        let season = CHECKED.split('.').next().unwrap();
        assert!(timed(&s.version) && timed(&format!("{season}.99.1")) && !timed(&format!("{season}0.1.1")) && !timed(""));
        let next = Statics { version: format!("{season}0.1.1"), ..shop() };
        assert_eq!(look(&plan(), &Lane::default(), &now, false, None, &next).beasts, vec![], "a new season's times aren't known yet");
    }

    fn game() -> Value {
        let player = |name: &str, champion: &str, team: &str, lane: &str| json!({"riotId": format!("{name}#EUW"), "riotIdGameName": name, "summonerName": format!("{name}#EUW"), "rawChampionName": format!("game_character_displayname_{champion}"), "team": team, "position": lane, "isDead": false, "items": []});
        let mut me = player("me", "Aatrox", "ORDER", "TOP");
        me["items"] = json!([{"itemID": 1036, "count": 1}, {"itemID": 2003, "count": 2}]);
        me["scores"] = json!({"creepScore": 60});
        json!({"activePlayer": {"riotId": "me#EUW", "summonerName": "me#EUW", "level": 6, "abilities": {"Passive": {}, "Q": {"abilityLevel": 3}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 1}, "R": {"abilityLevel": 0}}},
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
        assert_eq!((n.level, n.cs, n.champion, n.items.as_slice()), (6, 60, AATROX, &[1036, 2003, 2003][..]));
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
        p.seen(&n, &Lanes::default());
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
    fn buy_tracks_remaining_gold_and_handles_full_slots() {
        let s = Statics::default();
        let _ = s.item_gold.set(HashMap::from([(6692, 2900), (3133, 1050), (1037, 875), (1036, 350)]));
        let _ = s.item_parts.set(HashMap::from([(6692, vec![1037, 3133]), (3133, vec![1036, 1036])]));
        let p = Plan { items: vec![6692], ..plan() };
        // Owns Long Sword (350g), 400g in pocket: needs 1050 - 350 - 400 = 300g for Caulfield's Warhammer (3133).
        let now = Now { gold: 400, slots: 3, items: vec![1036], ..at(300.0, &[]) };
        assert_eq!(buy(&p, &now, &s), Some(Buy { item: 3133, need: 300 }));
        // All 6 slots full, owns Pickaxe (1037) only: skips standalone Caulfield's (3133) and targets Eclipse (6692) directly.
        let full = Now { gold: 500, slots: 6, items: vec![1037, 1055, 2003, 1001, 1036, 1028], ..at(400.0, &[]) };
        // Owns 1037 (875) + 1036 (350) -> 3133 uses 1036 from bag, so 3133 is valid!
        assert_eq!(buy(&p, &full, &s), Some(Buy { item: 3133, need: 200 }));
        // Without 1036 in bag, 3133 doesn't combine anything owned -> targets full item 6692 (2900 - 875 - 500 = 1525g).
        let full_no_sword = Now { gold: 500, slots: 6, items: vec![1037, 1055, 2003, 1001, 1028, 1029], ..at(400.0, &[]) };
        assert_eq!(buy(&p, &full_no_sword, &s), Some(Buy { item: 6692, need: 1525 }));
        // Enough gold for full item -> Ready (need: 0).
        let rich = Now { gold: 2100, slots: 6, items: vec![1037], ..at(500.0, &[]) };
        assert_eq!(buy(&p, &rich, &s), Some(Buy { item: 6692, need: 0 }));
    }

    #[test]
    fn a_full_inventory_is_never_told_to_buy_what_does_not_fit() {
        let s = Statics::default();
        let _ = s.item_gold.set(HashMap::from([(3071, 3000), (3044, 1100), (6692, 2900), (1037, 875), (1055, 450), (3031, 3400), (3036, 3000), (3072, 3400), (3153, 3200)]));
        let _ = s.item_parts.set(HashMap::from([(3071, vec![3044]), (6692, vec![1037]), (3044, vec![1036]), (3031, vec![1038]), (3036, vec![1038]), (3072, vec![1038]), (3153, vec![1038])]));
        let p = Plan { items: vec![3071, 6692], ..plan() };
        let next = |sixth: i64, slots| buy(&p, &Now { gold: 9000, slots, ..at(1800.0, &[3031, 3036, 3072, 3153, 3047, sixth]) }, &s);
        assert_eq!(next(3047, 6), None, "nothing goes in");
        assert_eq!(next(3047, 5), Some(Buy { item: 3071, need: 0 }), "there's a slot");
        assert_eq!(next(1037, 6), Some(Buy { item: 6692, need: 0 }), "the next one you have a part of");
        assert_eq!(next(1055, 6), Some(Buy { item: 3071, need: 0 }), "Doran's Blade is sold for it");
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

    #[test]
    fn inhibitors_respawn_five_minutes_after_they_die() {
        let s = shop();
        let inhib = |barracks: &str, t: f64| json!({"EventName": "InhibKilled", "EventTime": t, "InhibKilled": barracks});
        let mut g = game();
        g["events"]["Events"] = json!([
            inhib("Barracks_T1_L1", 600.0),  // our top inhib (we are ORDER/blue)
            inhib("Barracks_T2_C1", 700.0),  // enemy mid inhib
            inhib("Barracks_T1_L1", 800.0),  // our top inhib again: later kill wins
        ]);
        g["gameData"]["gameTime"] = json!(900.0);
        let n = read(&g, &|k| s.champion_key(k)).unwrap();
        assert_eq!(n.inhibs, vec![
            Inhib { ours: false, at: 1000.0 },
            Inhib { ours: true, at: 1100.0 },
        ], "soonest first, the later kill on the same inhib replaces the earlier");
        // After the respawn time it's gone.
        g["gameData"]["gameTime"] = json!(1100.0);
        let n = read(&g, &|k| s.champion_key(k)).unwrap();
        assert_eq!(n.inhibs, vec![], "both are back up");
        // Named as turrets are by now, and one that League says is back.
        g["events"]["Events"] = json!([inhib("Barracks_TOrder_L1_P1_123", 900.0), inhib("Barracks_TChaos_L2_P1_456", 1000.0), {"EventName": "InhibRespawned", "EventTime": 1050.0, "InhibRespawned": "Barracks_TOrder_L1_P1_123"}]);
        assert_eq!(read(&g, &|k| s.champion_key(k)).unwrap().inhibs, [Inhib { ours: false, at: 1300.0 }]);
        // On the red side the same barracks names mean the opposite.
        let mut red = game();
        red["allPlayers"][0]["team"] = json!("CHAOS");
        red["events"]["Events"] = json!([inhib("Barracks_T1_L1", 600.0)]);
        red["gameData"]["gameTime"] = json!(700.0);
        let n = read(&red, &|k| s.champion_key(k)).unwrap();
        assert_eq!(n.inhibs, vec![Inhib { ours: false, at: 900.0 }], "T1 is the enemy's when we're red");
    }

    #[test]
    fn baron_and_elder_buffs_count_down() {
        let s = shop();
        let kill = |name: &str, t: f64, who: &str, kind: &str| json!({"EventName": name, "EventTime": t, "KillerName": who, "DragonType": kind});
        let mut g = game();
        g["events"]["Events"] = json!([
            kill("BaronKill", 1300.0, "me", ""),
            kill("DragonKill", 1500.0, "a", "Elder"),
            kill("DragonKill", 1600.0, "me", "Fire"),
        ]);
        g["gameData"]["gameTime"] = json!(1400.0);
        let n = read(&g, &|k| s.champion_key(k)).unwrap();
        assert_eq!(n.buffs, vec![
            Buff { beast: Beast::Baron, ours: true, until: 1480.0 },
            Buff { beast: Beast::Elder, ours: false, until: 1650.0 },
        ], "the fire drake is no buff, the Elder is the enemy's");
        // Both expired.
        g["gameData"]["gameTime"] = json!(1700.0);
        let n = read(&g, &|k| s.champion_key(k)).unwrap();
        assert_eq!(n.buffs, vec![]);
        // A killer nobody knows gives no buff.
        let mut unknown = game();
        unknown["events"]["Events"] = json!([kill("BaronKill", 1300.0, "stranger", "")]);
        unknown["gameData"]["gameTime"] = json!(1400.0);
        assert_eq!(read(&unknown, &|k| s.champion_key(k)).unwrap().buffs, vec![]);
    }

    #[test]
    fn cannon_waves_come_every_third_then_every_second_wave() {
        let at = |time: f64| cannon_wave(time).map(|left| time as u64 + left);
        // Waves come from 0:30, every 30 seconds until 14:00 and every 25 after.
        assert_eq!([0.0, 90.0, 91.0, 492.0, 721.0, 810.0].map(at), [90, 90, 180, 540, 810, 810].map(Some), "1:30, then every third wave");
        assert_eq!([811.0, 865.0, 866.0, 1465.0].map(at), [865, 865, 915, 1465].map(Some), "14:25, 15:15, then every second wave");
        assert_eq!(at(1466.0), None, "from 25:00 every wave has one");
    }

    #[test]
    fn anti_heal_is_needed_when_the_enemy_heals_a_lot() {
        // Two healers, or one healer and a healing item, or three healing items.
        let healer = |c: i64| (c, String::new());
        let bag = |ours: bool, items: &[i64]| Bag { ours, lane: String::new(), items: items.to_vec() };
        assert!(!need_anti_heal(&Now { foes: vec![healer(SORAKA)], ..at(600.0, &[]) }), "one healer alone");
        assert!(need_anti_heal(&Now { foes: vec![healer(SORAKA), healer(AATROX)], ..at(600.0, &[]) }), "two healers");
        assert!(need_anti_heal(&Now { foes: vec![healer(SORAKA)], bags: vec![bag(false, &[3072])], ..at(600.0, &[]) }), "one healer and Bloodthirster");
        assert!(!need_anti_heal(&Now { bags: vec![bag(false, &[3072])], ..at(600.0, &[]) }), "one healing item alone");
        assert!(need_anti_heal(&Now { bags: vec![bag(false, &[3072, 3074, 3153])], ..at(600.0, &[]) }), "three healing items");
        assert!(!need_anti_heal(&Now { bags: vec![bag(true, &[3072, 3074, 3153])], ..at(600.0, &[]) }), "our own items don't count");
        // Spirit Visage, Moonstone Renewer, Warmog's Armor and Immortal Shieldbow don't heal in a fight by themselves.
        assert!(!need_anti_heal(&Now { foes: vec![healer(SORAKA)], bags: vec![bag(false, &[3065, 6617, 3083, 6673])], ..at(600.0, &[]) }), "no healing items");
        // Already owning anti-heal means no reminder.
        assert!(!need_anti_heal(&Now { foes: vec![healer(SORAKA), healer(AATROX)], items: vec![3123], ..at(600.0, &[]) }));
    }

    #[test]
    fn ward_hints_come_when_they_matter() {
        let get = |time: f64, items: &[i64], slots: usize, lane: &str| ward(&Now { slots, lane: lane.into(), ..at(time, items) }, true);
        assert_eq!(get(299.0, &[], 0, "top"), None, "too early for a control ward");
        assert_eq!(get(300.0, &[], 0, "top"), Some(CONTROL_WARD));
        assert_eq!(get(300.0, &[CONTROL_WARD], 1, "top"), None, "already has one");
        assert_eq!((get(300.0, &[], 6, "top"), get(300.0, &[], 6, "support")), (None, Some(CONTROL_WARD)), "no room, but a support has a place for them");
        // The yellow trinket goes at 15:00 for who clears wards, and at 20:00 for the others.
        assert_eq!([get(900.0, &[YELLOW], 1, "support"), get(900.0, &[YELLOW], 1, "jungle"), get(900.0, &[YELLOW], 1, "top")], [Some(SWEEPER), Some(SWEEPER), Some(CONTROL_WARD)]);
        assert_eq!(get(1200.0, &[YELLOW, CONTROL_WARD], 2, "adc"), Some(FARSIGHT));
    }

    #[test]
    fn timers_have_their_places_and_the_rest_waits_for_the_shop() {
        let s = shop();
        let now = Now {
            time: 600.0,
            mode: "CLASSIC".into(),
            lane: "top".into(),
            inhibs: vec![Inhib { ours: false, at: 700.0 }, Inhib { ours: true, at: 800.0 }],
            beasts: vec![Due { beast: Beast::Dragon, at: 900.0 }, Due { beast: Beast::Baron, at: 960.0 }],
            buffs: vec![Buff { beast: Beast::Baron, ours: true, until: 750.0 }],
            foes: vec![(SORAKA, "support".into()), (AATROX, "top".into())],
            ..at(600.0, &[])
        };
        let p = Plan { items: vec![3071], ..plan() };
        let of = |now: &Now, tab: bool| look(&p, &Lane::default(), now, tab, None, &s);
        let l = of(&now, false);
        assert_eq!((l.inhib, l.cannon), (Some(Down { ours: false, left: 100 }), Some(30)), "the one that's back first, and the cannon wave at 10:30");
        assert_eq!(l.beasts, [Soon { beast: Beast::Baron, left: Some(150), buff: Some(true) }, Soon { beast: Beast::Dragon, left: Some(300), buff: None }], "a buff stands where its monster does");
        assert_eq!(of(&Now { lane: "jungle".into(), ..now.clone() }, false).cannon, None, "a jungler has no wave to catch");
        // Only what's next while playing. With the gold there, or while dead, the ward reminder too.
        assert_eq!((l.ward, l.anti_heal), (None, None));
        assert_eq!(of(&Now { gold: 9000, ..now.clone() }, false).ward, Some(CONTROL_WARD));
        assert_eq!(of(&Now { dead: true, ..now.clone() }, false).ward, Some(CONTROL_WARD));
        // Anti-heal marks the healing enemies on the Tab scoreboard.
        assert_eq!(of(&now, true).anti_heal, Some(AntiHeal { item: EXECUTIONER, rows: vec![0, 4], right: true }));
        // Outside the Rift's modes there are no cannon waves and no wards.
        let l = of(&Now { mode: "ARAM".into(), dead: true, ..now.clone() }, true);
        assert_eq!((l.cannon, l.ward, l.anti_heal.is_some()), (None, None, true));
    }
}
