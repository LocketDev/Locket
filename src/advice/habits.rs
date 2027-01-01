//! How somebody usually plays their lane: four habits, each between two ends. Pure rules: no network, no window.
//! League says nowhere what's usual, so everyone is held against whoever stood in the same lane in the same games.

/// Somebody at one full minute: where, and how many minions and jungle monsters they had.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot { pub at: [f32; 2], pub minions: f32, pub monsters: f32 }

/// Who did it and who helped, as places 0 to 9: blue's five, then red's. A minion or a tower is nobody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deed { pub minute: f32, pub at: [f32; 2], pub by: Vec<usize>, pub victim: Option<usize> }

/// One finished game minute by minute. `me` is the player this is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track { pub id: i64, pub me: usize, pub minutes: Vec<[Spot; 10]>, pub kills: Vec<Deed>, pub dragons: Vec<Deed>, /** When the first tower at the bottom fell. */ pub bot_open: Option<f32>, /** Vision score a minute, where it was asked for. */ pub vision: Option<[f32; 10]> }

/// One slider: its two ends, and from -100 to 100 how far they are from what's usual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habit { pub ends: [&'static str; 2], pub far: i32, pub says: [&'static str; 2], pub counts: &'static str }

/// What's known of them: nothing yet, nothing while League is closed, too few games in any one lane, or the four habits and the lane they're for.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Habits { #[default] Reading, Closed, Few, Known(&'static str, [Habit; 4]) }

/// This far off the middle counts as leaning to that side.
pub const LEANS: i32 = 15;
/// Games in one lane before anything is said.
const ENOUGH: usize = 3;
/// Summoner's Rift is a square this large.
const MAP: f32 = 14870.0;
/// Until when it's the laning phase.
const LANING: f32 = 14.0;
const LANES: [&str; 5] = ["top", "jungle", "mid", "adc", "support"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zone { Home, Top, Mid, Bot, Jungle }

/// As blue sees it: mirrored over the river for red, so top stays top and your own base is at 0, 0.
fn seen(who: usize, [x, y]: [f32; 2]) -> [f32; 2] { if who < 5 { [x, y] } else { [MAP - y, MAP - x] } }
/// 0 in your own base, 1 in theirs.
fn forward([x, y]: [f32; 2]) -> f32 { (x + y) / (2.0 * MAP) }
fn zone([x, y]: [f32; 2]) -> Zone {
    if x < 4200.0 && y < 4200.0 || x > MAP - 4200.0 && y > MAP - 4200.0 { Zone::Home }
    else if (x - y).abs() < 1500.0 { Zone::Mid }
    else if x < 2200.0 || y > MAP - 2200.0 || y - x > 9500.0 { Zone::Top }
    else if y < 2200.0 || x > MAP - 2200.0 || x - y > 9500.0 { Zone::Bot }
    else { Zone::Jungle }
}
fn apart(a: [f32; 2], b: [f32; 2]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() }
fn mates(who: usize) -> impl Iterator<Item = usize> { let team = who / 5 * 5; (team..team + 5).filter(move |p| *p != who) }

impl Track {
    /// Where somebody was between two full minutes, about.
    fn spot(&self, who: usize, minute: f32) -> Option<[f32; 2]> {
        let (a, b) = (self.minutes.get(minute as usize)?[who].at, self.minutes.get(minute as usize + 1).unwrap_or(self.minutes.last()?)[who].at);
        // Dead or back home in between: the nearer minute is truer than a point on the way.
        if apart(a, b) > 6000.0 { return Some(if minute.fract() < 0.5 { a } else { b }) }
        Some([0, 1].map(|i| a[i] + (b[i] - a[i]) * minute.fract()))
    }
    fn walk(&self, who: usize, from: f32, to: f32) -> impl Iterator<Item = [f32; 2]> + '_ { self.minutes.iter().enumerate().filter(move |(m, _)| *m as f32 >= from && *m as f32 <= to).map(move |(_, all)| seen(who, all[who].at)) }

    /// Everyone's lane. League's own word for it is wrong more often than not, so it's read from where they stood.
    pub fn lanes(&self) -> [&'static str; 10] {
        let mut lanes = [""; 10];
        let Some(ten) = self.minutes.get(10.min(self.minutes.len().saturating_sub(1))) else { return lanes };
        for team in [0, 5] {
            let all = team..team + 5;
            let Some(jungler) = all.clone().max_by(|a, b| ten[*a].monsters.total_cmp(&ten[*b].monsters)) else { continue };
            lanes[jungler] = "jungle";
            let four: Vec<usize> = all.filter(|p| *p != jungler).collect();
            let n = |p: usize, z: Zone| self.walk(p, 2.0, 8.0).filter(|at| zone(*at) == z).count();
            // One goes top, one mid and two bottom, whoever fits best together: a support who roams mid isn't a second mid laner.
            let split = (0..4).flat_map(|t| (0..4).map(move |m| (t, m))).filter(|(t, m)| t != m)
                .max_by_key(|&(t, m)| (0..4).map(|i| n(four[i], if i == t { Zone::Top } else if i == m { Zone::Mid } else { Zone::Bot })).sum::<usize>());
            let Some((t, m)) = split else { continue };
            (lanes[four[t]], lanes[four[m]]) = ("top", "mid");
            // Of the two at the bottom, the one with the minions carries.
            let mut bot: Vec<usize> = (0..4).filter(|i| *i != t && *i != m).map(|i| four[i]).collect();
            bot.sort_by(|a, b| ten[*b].minions.total_cmp(&ten[*a].minions));
            (lanes[bot[0]], lanes[bot[1]]) = ("adc", "support");
        }
        lanes
    }

    /// Kills somebody was in until then: their own, those they helped with and, with `deaths`, those of them.
    fn fights(&self, who: usize, until: f32, deaths: bool) -> impl Iterator<Item = &Deed> { self.kills.iter().filter(move |k| k.minute <= until && (k.by.contains(&who) || deaths && k.victim == Some(who))) }
    fn share(&self, who: usize, from: f32, to: f32, of: impl Fn([f32; 2]) -> bool, among: impl Fn([f32; 2]) -> bool) -> Option<f32> {
        let all: Vec<_> = self.walk(who, from, to).filter(|at| among(*at)).collect();
        (all.len() >= 3).then(|| all.iter().filter(|at| of(**at)).count() as f32 / all.len() as f32)
    }
}

const OUT: fn([f32; 2]) -> bool = |at| zone(at) != Zone::Home;

fn fights(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> { Some(t.fights(who, LANING, true).count() as f32) }
fn early(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> { Some(t.fights(who, 8.0, true).count() as f32) }
fn pushes(t: &Track, who: usize, lanes: &[&str; 10]) -> Option<f32> {
    let own = match lanes[who] { "top" => Zone::Top, "mid" => Zone::Mid, _ => Zone::Bot };
    let all: Vec<f32> = t.walk(who, 3.0, LANING).filter(|at| zone(*at) == own).map(forward).collect();
    (all.len() >= 3).then(|| all.iter().sum::<f32>() / all.len() as f32)
}
/// Away from their lane and the river beside it.
fn roams(t: &Track, who: usize, lanes: &[&str; 10]) -> Option<f32> {
    let mid = lanes[who] == "mid";
    t.share(who, 3.0, LANING, |[x, y]| if mid { (x - y).abs() > 3000.0 } else { x - y < 4500.0 }, OUT)
}
fn splits(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> {
    let all: Vec<bool> = t.minutes.iter().skip(LANING as usize + 1).filter(|m| zone(seen(who, m[who].at)) != Zone::Home)
        .map(|m| matches!(zone(seen(who, m[who].at)), Zone::Top | Zone::Bot) && mates(who).all(|p| apart(m[p].at, m[who].at) > 3000.0)).collect();
    (all.len() >= 3).then(|| all.iter().filter(|a| **a).count() as f32 / all.len() as f32)
}
fn ganked(t: &Track, who: usize, lanes: &[&str; 10]) -> Option<f32> {
    let jungler = mates((who + 5) % 10).chain([(who + 5) % 10]).find(|p| lanes[*p] == "jungle")?;
    Some(t.kills.iter().filter(|k| k.minute <= LANING && k.victim == Some(who) && k.by.contains(&jungler)).count() as f32)
}
fn in_lane(k: &Deed, who: usize) -> Zone { zone(seen(who, k.at)) }
fn ganks(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> { Some(t.fights(who, LANING, false).filter(|k| matches!(in_lane(k, who), Zone::Top | Zone::Mid | Zone::Bot)).count() as f32) }
/// Which side of the map they help, from -1 at the bottom to 1 at the top.
fn side(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> {
    let all: Vec<f32> = t.fights(who, LANING, false).filter_map(|k| match in_lane(k, who) { Zone::Top => Some(1.0), Zone::Bot => Some(-1.0), Zone::Mid => Some(0.0), _ => None }).collect();
    (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32)
}
fn invades(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> { t.share(who, 2.0, LANING, |at| zone(at) == Zone::Jungle && at[0] + at[1] > MAP + 1800.0, OUT) }
/// They had a hand in it, or stood close by.
fn dragons(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> {
    let there = |d: &&Deed| d.by.contains(&who) || t.spot(who, d.minute).is_some_and(|at| apart(at, d.at) < 3500.0);
    (!t.dragons.is_empty()).then(|| t.dragons.iter().filter(there).count() as f32 / t.dragons.len() as f32)
}
/// Deaths with nobody of their team near, for every half hour.
fn caught(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> {
    let alone = t.kills.iter().filter(|k| k.victim == Some(who) && mates(who).all(|p| t.spot(p, k.minute).is_none_or(|at| apart(at, k.at) > 2500.0))).count();
    (t.minutes.len() >= 10).then(|| alone as f32 * 30.0 / t.minutes.len() as f32)
}
fn to_mid(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> {
    let from = t.bot_open?;
    t.share(who, from, from + 8.0, |at| zone(at) == Zone::Mid, |at| matches!(zone(at), Zone::Mid | Zone::Bot))
}
fn wards(t: &Track, who: usize, _: &[&str; 10]) -> Option<f32> { t.vision.map(|v| v[who]) }

/// How much of it there is in one game, for one of the ten.
type Measure = fn(&Track, usize, &[&str; 10]) -> Option<f32>;
/// What's counted; the least it differs between players, so that two games alike don't make a small thing large; and its words.
type Kind = (Measure, f32, [&'static str; 2], [&'static str; 2], &'static str);

const FIGHTS: Kind = (fights, 1.5, ["Farms", "Fights"], ["farms a lot", "fights early"], "Kills, helps and deaths before 14 minutes");
const PUSHES: Kind = (pushes, 0.03, ["Stays back", "Pushes up"], ["stays back", "pushes up"], "Where they stand in lane");
const DRAGON: Kind = (dragons, 0.2, ["Skips dragon", "Fights for it"], ["skips dragon", "fights for dragon"], "There when a dragon dies");

fn kinds(lane: &str) -> [Kind; 4] {
    match lane {
        "top" => [FIGHTS, PUSHES, (splits, 0.12, ["Joins fights", "Splits alone"], ["joins fights", "splits alone"], "Alone in side lanes after 14 minutes"), (ganked, 0.7, ["Hard to gank", "Easy to gank"], ["hard to gank", "easy to gank"], "Deaths to the jungler before 14 minutes")],
        "jungle" => [(ganks, 1.2, ["Farms", "Ganks"], ["farms a lot", "ganks early"], "Kills in lanes before 14 minutes"), (side, 0.4, ["Ganks bot", "Ganks top"], ["mostly bot", "mostly top"], "Where those kills are"), (invades, 0.08, ["Own jungle", "Invades"], ["keeps to their jungle", "invades"], "Time in the enemy jungle"), DRAGON],
        "adc" => [FIGHTS, PUSHES, (caught, 1.2, ["Hard to catch", "Easy to catch"], ["hard to catch", "easy to catch"], "Deaths away from their team"), (to_mid, 0.25, ["Stays bot", "Moves mid"], ["stays bot", "moves mid"], "After the first bot tower falls")],
        "support" => [(roams, 0.12, ["Stays bot", "Roams"], ["stays bot", "roams a lot"], "Time away before 14 minutes"), (early, 1.0, ["Quiet early", "Fights early"], ["quiet early", "fights early"], "Kills, helps and deaths before 8 minutes"), (wards, 0.3, ["Few wards", "Many wards"], ["few wards", "many wards"], "Vision score each minute"), DRAGON],
        _ => [FIGHTS, PUSHES, (roams, 0.1, ["Stays in lane", "Roams"], ["stays in lane", "leaves lane"], "Time away before 14 minutes"), DRAGON],
    }
}

fn mean(all: impl ExactSizeIterator<Item = f32>) -> f32 { let n = all.len().max(1) as f32; all.sum::<f32>() / n }

/// How far they are from whoever they met, game by game. Few games say less, so they stay nearer the middle.
fn far(pairs: &[(f32, f32)], least: f32) -> i32 {
    if pairs.len() < ENOUGH { return 0 }
    let middle = mean(pairs.iter().flat_map(|p| [p.0, p.1]).collect::<Vec<_>>().into_iter());
    let spread = mean(pairs.iter().flat_map(|p| [p.0, p.1]).map(|v| (v - middle).powi(2)).collect::<Vec<_>>().into_iter()).sqrt().max(least);
    let n = pairs.len() as f32;
    let off = mean(pairs.iter().map(|p| p.0 - p.1)) / spread * n / (n + 3.0);
    (off * 75.0).round().clamp(-100.0, 100.0) as i32
}

/// Their habits in `lane`, or in the one they play most when they're rarely there.
pub fn habits(all: &[Track], lane: &str) -> Habits {
    let lanes: Vec<_> = all.iter().map(Track::lanes).collect();
    let played = |l: &str| all.iter().zip(&lanes).filter(|(t, lanes)| lanes[t.me] == l).count();
    let most = || LANES.into_iter().max_by_key(|l| played(l));
    let Some(lane) = LANES.into_iter().find(|l| *l == lane && played(l) >= ENOUGH).or_else(most).filter(|l| played(l) >= ENOUGH) else { return Habits::Few };
    Habits::Known(lane, kinds(lane).map(|(measure, least, ends, says, counts)| {
        let pairs: Vec<(f32, f32)> = all.iter().zip(&lanes).filter(|(t, lanes)| lanes[t.me] == lane).filter_map(|(t, lanes)| {
            let foe = (0..10).find(|p| p / 5 != t.me / 5 && lanes[*p] == lane)?;
            Some((measure(t, t.me, lanes)?, measure(t, foe, lanes)?))
        }).collect();
        Habit { ends, far: far(&pairs, least), says, counts }
    }))
}

/// Made-up ones, to show the page with.
#[cfg(feature = "dev")]
pub fn sample(lane: &'static str, far: [i32; 4]) -> Habits {
    let mut all = kinds(lane).map(|(_, _, ends, says, counts)| Habit { ends, far: 0, says, counts });
    for (h, far) in all.iter_mut().zip(far) { h.far = far }
    Habits::Known(lane, all)
}

/// The two things that stand out most, as the headline. Nothing does for somebody in the middle of everything.
pub fn say(all: &[Habit]) -> String {
    let mut lean: Vec<&Habit> = all.iter().filter(|h| h.far.abs() >= LEANS).collect();
    lean.sort_by_key(|h| -h.far.abs());
    let words = lean.iter().take(2).map(|h| h.says[usize::from(h.far > 0)]).collect::<Vec<_>>().join(", ");
    let mut c = words.chars();
    c.next().map_or("Plays it by the book".into(), |first| first.to_uppercase().chain(c).collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const TOP: [f32; 2] = [1500.0, 9000.0];
    const MID: [f32; 2] = [7000.0, 7000.0];
    const BOT: [f32; 2] = [9000.0, 1500.0];
    const CAMP: [f32; 2] = [4500.0, 7800.0];

    /// Thirty minutes in which everyone stands where they belong: blue's lanes at 0 to 4, red's at 5 to 9.
    fn quiet(me: usize) -> Track {
        let minute = |m: usize| std::array::from_fn(|p| {
            let (at, minions, monsters) = [(TOP, 7.0, 0.0), (CAMP, 0.0, 6.0), (MID, 7.0, 0.0), (BOT, 7.0, 0.0), (BOT, 1.0, 0.0)][p % 5];
            Spot { at: seen(p, at), minions: minions * m as f32, monsters: monsters * m as f32 }
        });
        Track { me, minutes: (0..30).map(minute).collect(), ..Default::default() }
    }
    fn of(t: &Track, lane: &str, n: usize, which: usize) -> i32 { match habits(&vec![t.clone(); n], lane) { Habits::Known(l, h) => { assert_eq!(l, lane); h[which].far } other => panic!("{other:?}") } }

    #[test]
    fn lanes_are_read_from_where_they_stood_on_either_side() {
        assert_eq!(quiet(0).lanes(), ["top", "jungle", "mid", "adc", "support", "top", "jungle", "mid", "adc", "support"]);
        assert_eq!(Track::default().lanes(), [""; 10]);
        let mut roams = quiet(4);
        for m in 2..8 { roams.minutes[m][4].at = MID; }
        assert_eq!(roams.lanes(), quiet(4).lanes(), "a support who's mostly mid is still the support");
    }

    #[test]
    fn the_mirror_keeps_top_at_the_top() {
        for p in [TOP, MID, BOT, CAMP] { assert_eq!(zone(seen(0, p)), zone(seen(7, seen(7, p)))); }
        assert_eq!(zone(seen(5, [9000.0, 13500.0])), Zone::Top, "red's top laner stands at the upper edge");
        assert!(forward(seen(5, [13500.0, 13500.0])) < 0.2, "and red's base is home");
    }

    #[test]
    fn someone_like_everybody_else_is_in_the_middle() {
        for (me, lane) in [(0, "top"), (1, "jungle"), (2, "mid"), (8, "adc"), (9, "support")] {
            let Habits::Known(l, all) = habits(&vec![quiet(me); 5], lane) else { panic!() };
            assert_eq!(l, lane);
            assert!(all.iter().all(|h| h.far == 0), "{lane}: {all:?}");
            assert_eq!(say(&all), "Plays it by the book");
        }
    }

    #[test]
    fn a_roamer_is_told_from_either_side_and_more_games_say_more() {
        for me in [2, 7] {
            let mut t = quiet(me);
            for m in 6..13 { t.minutes[m][me].at = seen(me, BOT); }
            assert_eq!(t.lanes()[me], "mid");
            let (few, many) = (of(&t, "mid", 3, 2), of(&t, "mid", 10, 2));
            assert!(few > LEANS && many > few, "{me}: {few} {many}");
        }
    }

    #[test]
    fn kills_deaths_and_dragons_count_for_who_was_there() {
        let mut t = quiet(7);
        t.kills = (4..9).map(|m| Deed { minute: m as f32, at: MID, by: vec![7], victim: Some(0) }).collect();
        t.dragons = vec![Deed { minute: 8.0, at: [9866.0, 4414.0], by: vec![2, 3], victim: None }];
        assert!(of(&t, "mid", 6, 0) > LEANS, "fights");
        assert!(of(&t, "mid", 6, 3) < -LEANS, "the other mid laner took the dragon");
        let mut caught = quiet(3);
        caught.kills = vec![Deed { minute: 20.0, at: [12000.0, 9000.0], by: vec![6], victim: Some(3) }; 3];
        assert!(of(&caught, "adc", 5, 2) > LEANS);
    }

    #[test]
    fn a_jungler_who_ganks_bot_from_red_side_ganks_bot() {
        let mut t = quiet(6);
        t.kills = (4..8).map(|m| Deed { minute: m as f32, at: [13400.0, 5000.0], by: vec![6], victim: Some(3) }).chain([Deed { minute: 5.0, at: TOP, by: vec![1], victim: Some(5) }]).collect();
        assert!(of(&t, "jungle", 5, 0) > LEANS && of(&t, "jungle", 5, 1) < -LEANS);
    }

    #[test]
    fn a_top_laner_who_splits_and_dies_to_the_jungler() {
        let mut t = quiet(0);
        for m in 15..30 { for p in 5..10 { t.minutes[m][p].at = MID; } }
        t.kills = vec![Deed { minute: 6.0, at: TOP, by: vec![6], victim: Some(0) }; 3];
        assert!(of(&t, "top", 5, 2) > LEANS && of(&t, "top", 5, 3) > LEANS);
    }

    #[test]
    fn rarely_in_this_lane_shows_the_one_they_play() {
        let mut all = vec![quiet(0); 4];
        all.push(quiet(2));
        assert!(matches!(habits(&all, "mid"), Habits::Known("top", _)));
        assert_eq!(habits(&all[3..], "mid"), Habits::Few);
        assert_eq!(habits(&[], "mid"), Habits::Few);
    }

    #[test]
    fn the_headline_is_the_two_strongest() {
        let h = |far| { let (_, _, ends, says, counts) = kinds("jungle")[3]; Habit { ends, far, says, counts } };
        let ganks = { let (_, _, ends, says, counts) = kinds("jungle")[0]; Habit { ends, far: 66, says, counts } };
        assert_eq!(say(&[h(-49), ganks]), "Ganks early, skips dragon");
        assert_eq!(say(&[h(-14), ganks]), "Ganks early");
    }

    #[test]
    fn every_phrase_is_short_enough() {
        for l in LANES { for (_, _, ends, says, counts) in kinds(l) { for w in ends.iter().chain(&says).chain([&counts]) { assert!(w.split(' ').count() <= 7, "{w}"); } } }
    }
}
