//! When a champion is strong: early, mid and late, what makes it jump, and the plan that follows (F17).
//! Written by hand in `power.txt`, so it's a guideline and never shown as a statistic.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spike { Level(u8), /** The first, second or third finished item. */ Item(u8) }

#[derive(Clone, Debug, PartialEq)]
pub struct Power { /** Early, mid and late, 1 to 5. */ pub parts: [u8; 3], pub spikes: Vec<Spike>, pub plan: &'static str }

fn line(text: &'static str) -> Option<(i64, Power)> {
    let mut f = text.split('|').map(str::trim);
    let id = f.next()?.split(' ').next()?.parse().ok()?;
    let parts: Vec<u8> = f.next()?.split(' ').filter_map(|n| n.parse().ok()).filter(|n| (1..=5).contains(n)).collect();
    let spikes = f.next()?.split(',').map(|s| { let (kind, n) = s.trim().split_at_checked(1)?; let n = n.parse().ok()?; Some(match kind { "L" => Spike::Level(n), "I" => Spike::Item(n), _ => return None }) }).collect::<Option<_>>()?;
    Some((id, Power { parts: parts.try_into().ok()?, spikes, plan: f.next()? }))
}

fn all() -> &'static HashMap<i64, Power> {
    static ALL: OnceLock<HashMap<i64, Power>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("power.txt").lines().filter(|l| !l.starts_with('#')).filter_map(line).collect())
}

pub fn power(champion: i64) -> Option<&'static Power> { all().get(&champion) }

/// Who is stronger at each half level, from level 1 to 18: above 0 it's you.
pub type Curve = [f32; 35];
pub fn level(i: usize) -> f32 { 1.0 + i as f32 / 2.0 }

impl Spike {
    /// About the level it comes at. Items go by a usual lane without many kills.
    pub fn at(self) -> f32 { match self { Spike::Level(n) => n as f32, Spike::Item(n) => [9.0, 12.5, 15.5][(n as usize).clamp(1, 3) - 1] } }
}

/// How strong a champion is at a level: early, mid and late flow into each other, and a jump is worth most when it's new.
fn strength(p: &Power, level: f32) -> f32 {
    let ease = |a: f32, b: f32| { let t = ((level - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let [early, mid, late] = p.parts.map(f32::from);
    let base = early + (mid - early) * ease(3.0, 10.0) + (late - mid) * ease(10.0, 17.0);
    base + p.spikes.iter().map(|s| { let x = level - s.at(); if x < 0.0 { 0.7 * (1.0 + x).max(0.0) } else { 0.7 * (-x / 3.0).exp() } }).sum::<f32>()
}

/// The average of all champions at each half level.
fn middling() -> &'static Curve {
    static MEAN: OnceLock<Curve> = OnceLock::new();
    MEAN.get_or_init(|| { let all = all(); std::array::from_fn(|i| all.values().map(|p| strength(p, level(i))).sum::<f32>() / all.len().max(1) as f32) })
}

/// You against `them`, or against the average champion. `edge` is how much more of these lanes you really win, 0.02 being
/// a good one; that counts most early, as it's the lane it was measured in.
pub fn curve(me: &Power, them: Option<&Power>, edge: f64) -> Curve {
    let raw: Curve = std::array::from_fn(|i| {
        let l = level(i);
        strength(me, l) - them.map_or_else(|| middling()[i], |t| strength(t, l)) + (edge as f32 * 45.0).clamp(-1.6, 1.6) * (1.0 - (l - 1.0) / 26.0)
    });
    std::array::from_fn(|i| (raw[i.saturating_sub(1)] + 2.0 * raw[i] + raw[(i + 1).min(34)]) / 4.0)
}

/// Stretches of the game with one side clearly stronger: whether it's you, and from which level to which.
fn sides(c: &Curve) -> Vec<(bool, usize, usize)> {
    let mut all: Vec<(bool, usize, usize)> = vec![];
    for (i, v) in c.iter().enumerate().filter(|(_, v)| v.abs() > 0.3) {
        match all.last_mut() { Some(l) if l.0 == (*v > 0.0) => l.2 = i, _ => all.push((*v > 0.0, i, i)) }
    }
    all.retain(|s| s.2 - s.1 >= 3); // Shorter than that, nobody can act on it.
    all.dedup_by(|b, a| a.0 == b.0 && { a.2 = b.2; true });
    all
}

/// The one thing to do about it.
pub fn advice(c: &Curve) -> String { words(&sides(c)).0 }

/// The same in words for this lane. A jungler has no lane to play safe in: they choose when to meet the other one.
pub fn advice_in(c: &Curve, lane: &str) -> String {
    let say = advice(c);
    if lane != "jungle" { return say }
    [("Play safe until", "Avoid them until"), ("Careful from", "Avoid them"), ("Win before", "Fight them before")].iter().find_map(|(was, now)| Some(format!("{now}{}", say.strip_prefix(was)?))).unwrap_or(say)
}

/// That, and the levels in it.
fn words(sides: &[(bool, usize, usize)]) -> (String, Vec<i32>) {
    let at = |i: usize| level(i).round() as i32;
    let one = |say: &str, i: usize| (format!("{say} level {}", at(i)), vec![at(i)]);
    let two = |say: &str, a: usize, b: usize| (format!("{say} level {} to {}", at(a), at(b)), vec![at(a), at(b)]);
    match sides[..] {
        [] => ("Even all game".into(), vec![]),
        [(true, a, b)] if a <= 6 && b >= 28 => ("You're stronger all game".into(), vec![]),
        [(false, a, b)] if a <= 6 && b >= 28 => ("They're stronger all game".into(), vec![]),
        [(true, a, b)] | [(false, _, _), (true, a, b), (false, _, _), ..] if a > 4 && b < 30 => two("Your time:", a, b),
        [(true, a, _)] if a > 4 => one("You take over at", a),
        [(true, _, b)] => one("Win before", b + 1),
        [(false, a, b)] | [(true, _, _), (false, a, b), (true, _, _), ..] if a > 4 && b < 30 => two("Careful from", a, b),
        [(false, a, _)] if a > 4 => one("Win before", a),
        [(false, _, b)] => one("Play safe until", b + 1),
        [(true, _, _), (false, a, _), ..] => one("Win before", a),
        [(false, _, _), (true, a, _), ..] => one("Play safe until", a),
        _ => unreachable!("two sides next to each other always differ"),
    }
}

/// The curve as it's drawn. It's made from the same stretches as the sentence, so the two can't disagree, and has no
/// wiggles: nobody plays half a level differently.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// From 0 at the top to 1 at the bottom. In the middle nobody is ahead.
    pub y: Curve,
    /// Whose it is: 1 yours, -1 theirs, 0 even.
    pub whose: Curve,
    /// The levels in the sentence.
    pub turns: Vec<i32>,
}

pub fn light(c: &Curve) -> Light {
    let sides = sides(c);
    let of = |i: usize| sides.iter().find(|s| (s.1..=s.2).contains(&i)).map(|s| if s.0 { 1.0 } else { -1.0 });
    let flat: Curve = std::array::from_fn(|i| of(i).map_or(0.0, |side| side * (side * c[i]).max(0.5)));
    let mix = |v: &Curve, i: usize, wide: f32| {
        let (sum, all) = (-5..=5_i32).fold((0.0, 0.0), |(s, n), d| { let k = (-(d * d) as f32 / wide).exp(); (s + v[(i as i32 + d).clamp(0, 34) as usize] * k, n + k) });
        sum / all
    };
    let soft: Curve = std::array::from_fn(|i| mix(&flat, i, 9.0));
    // A small lead has to look small.
    let most = soft.iter().fold(1.3_f32, |m, v| m.max(v.abs()));
    let whose: Curve = std::array::from_fn(|i| of(i).unwrap_or(0.0));
    Light { y: soft.map(|v| 0.5 - 0.5 * v.signum() * (v.abs() / most).powf(0.8)), whose: std::array::from_fn(|i| mix(&whose, i, 1.2)), turns: words(&sides).1 }
}

/// About the minute a level comes in this lane, or none without a lane. It's an estimate: how many whole waves a level takes alone
/// or shared by two (League's wiki, patch 26.1), when that wave leaves the base, and a moment to walk and die.
pub fn minute(level: i32, lane: &str) -> Option<i32> {
    const ALONE: [i32; 17] = [2, 3, 4, 6, 9, 11, 14, 18, 21, 25, 30, 34, 39, 45, 49, 54, 60];
    const SHARED: [i32; 17] = [2, 4, 6, 9, 13, 16, 21, 26, 31, 37, 43, 49, 55, 62, 69, 76, 84];
    let i = usize::try_from(level - 2).ok()?;
    let (alone, shared) = (*ALONE.get(i)?, SHARED[i]);
    let n = match lane {
        "mid" => alone,
        // Their quest gives experience, about when the lane ends.
        "top" => alone - if level >= 12 { 3 } else { 0 },
        // Once the lane ends, about 14 minutes in, they take waves alone.
        "adc" => shared.min(alone + 9),
        "support" => shared,
        // Camps aren't waves, but a full clear and level 6 come about halfway between the two.
        "jungle" => (alone + shared) / 2,
        _ => return None,
    };
    // One every 30 seconds from 0:30, and every 25 from 14:00.
    Some((n * 30 - (n - 28).max(0) * 5 + 45 + 30) / 60)
}

/// A curve's value at any level.
pub fn at(c: &Curve, level: f32) -> f32 {
    let i = ((level - 1.0) * 2.0).clamp(0.0, 34.0);
    let (a, b) = (i as usize, (i as usize + 1).min(34));
    c[a] + (c[b] - c[a]) * i.fract()
}

/// The same without corners, for a curve drawn large. It never leaves what's between the two points around it.
pub fn smooth(c: &Curve, level: f32) -> f32 {
    let i = ((level - 1.0) * 2.0).clamp(0.0, 34.0);
    let (n, t) = (i as usize, i.fract());
    let [a, b, d, e] = [n.saturating_sub(1), n, (n + 1).min(34), (n + 2).min(34)].map(|k| c[k]);
    let v = b + 0.5 * t * (d - a + t * (2.0 * a - 5.0 * b + 4.0 * d - e + t * (3.0 * (b - d) + e - a)));
    v.clamp(b.min(d), b.max(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is written by hand, so a typing mistake must fail here and not hide a champion.
    #[test]
    fn every_champion_with_a_card_has_its_strong_part() {
        let mut seen = std::collections::HashSet::new();
        for (n, text) in include_str!("power.txt").lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            let (id, p) = line(text).unwrap_or_else(|| panic!("line {}: {text}", n + 1));
            assert!(seen.insert(id), "line {}: twice: {text}", n + 1);
            assert!(!p.plan.is_empty() && p.plan.chars().count() <= 34, "line {}: the plan is too long: {text}", n + 1);
            assert!(!p.spikes.is_empty() && p.spikes.len() <= 3, "line {}: {text}", n + 1);
            assert!(p.spikes.iter().all(|s| match s { Spike::Level(n) => (2..=16).contains(n), Spike::Item(n) => (1..=3).contains(n) }), "line {}: {text}", n + 1);
        }
        let cards: std::collections::HashSet<i64> = include_str!("cards.txt").lines().filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).filter_map(|l| l.split(' ').next()?.parse().ok()).collect();
        assert_eq!(seen, cards);
    }

    #[test]
    fn the_curve_says_when_to_fight() {
        let p = |parts, spikes: &[Spike]| Power { parts, spikes: spikes.to_vec(), plan: "" };
        let say = |a, b| advice(&curve(&p(a, &[]), Some(&p(b, &[])), 0.0));
        let all = [([3, 3, 3], [3, 3, 3], "Even all game"), ([5, 4, 4], [3, 3, 3], "You're stronger all game"), ([2, 2, 2], [4, 4, 4], "They're stronger all game"), ([2, 4, 5], [4, 3, 3], "Play safe until level 8"), ([5, 3, 2], [3, 3, 4], "Win before level 12"), ([3, 3, 5], [3, 3, 3], "You take over at level 12"), ([3, 5, 3], [3, 3, 3], "Your time: level 5 to 15"), ([4, 2, 4], [3, 3, 3], "Careful from level 8 to 13")];
        assert_eq!(all.map(|(a, b, _)| say(a, b)), all.map(|c| c.2.to_string()));
        let jungle = |a, b| advice_in(&curve(&p(a, &[]), Some(&p(b, &[])), 0.0), "jungle");
        assert_eq!([jungle([2, 4, 5], [4, 3, 3]), jungle([5, 3, 2], [3, 3, 4]), jungle([4, 2, 4], [3, 3, 3]), jungle([3, 3, 5], [3, 3, 3])], ["Avoid them until level 8", "Fight them before level 12", "Avoid them level 8 to 13", "You take over at level 12"]);
        // The lane's real results count, most of all early; so does a jump, for a while.
        let even = p([3, 3, 3], &[]);
        let c = curve(&even, Some(&even), -0.025);
        assert!(c[0] < -1.0 && c[34] > c[0] && c[34] < 0.0, "{c:?}");
        let c = curve(&p([3, 3, 3], &[Spike::Level(6)]), Some(&even), 0.0);
        assert!(c[2] == 0.0 && c[10] > 0.5 && c[24] < 0.1, "{c:?}");
    }

    #[test]
    fn every_matchup_has_a_curve_that_fits_and_something_to_say() {
        let all: Vec<Power> = include_str!("power.txt").lines().filter(|l| !l.starts_with('#')).filter_map(line).map(|l| l.1).collect();
        let mut said = std::collections::HashMap::<String, usize>::new();
        for a in &all { for b in &all {
            let c = curve(a, Some(b), 0.0);
            assert!(c.iter().all(|v| v.is_finite() && v.abs() < 6.5));
            let s = advice(&c);
            assert!(s.len() <= 28 && advice_in(&c, "jungle").len() <= 28, "{s}");
            let l = light(&c);
            assert!(l.y.iter().all(|y| (0.0..=1.0).contains(y)) && l.turns.len() <= 2);
            assert!(l.turns.iter().all(|t| (2..=17).contains(t) && s.contains(&t.to_string())), "{s} {:?}", l.turns);
            // What it shows is what it says. It can be even for a while before it turns.
            if s.starts_with("Win before") { assert!(at(&l.whose, l.turns[0] as f32 - 2.0) > -0.5 && l.whose[4] > -0.5 && at(&l.whose, l.turns[0] as f32 + 0.5) < 0.5, "{s} {:?}", l.whose) }
            if s.starts_with("Play safe") { assert!(l.whose[0] < 0.5 && l.y[0] >= 0.5, "{s} {:?}", l.whose) }
            *said.entry(s.split(" level").next().unwrap_or("").into()).or_default() += 1;
        } }
        assert!(said["Even all game"] < all.len() * all.len() / 5, "{said:?}");
    }

    #[test]
    fn without_an_enemy_its_against_the_average_champion() {
        let say = |c| advice(&curve(power(c).unwrap(), None, 0.0));
        assert_eq!(say(103), "Win before level 16", "Ahri is best in the middle and just under the average at the end");
        assert!(say(122).starts_with("Win before level"), "Darius: {}", say(122));
        assert!(say(45).starts_with("Play safe until level"), "Veigar: {}", say(45));
        for i in 0..35 { let sum: f32 = all().values().map(|p| curve(p, None, 0.0)[i]).sum(); assert!((sum / all().len() as f32).abs() < 0.01) }
    }

    #[test]
    fn each_lane_gets_its_levels_at_its_own_time() {
        let at = |lane| [4, 6, 11, 16].map(|l| minute(l, lane).unwrap());
        assert_eq!([at("mid"), at("top"), at("jungle"), at("adc"), at("support")], [[3, 5, 13, 24], [3, 5, 13, 22], [3, 6, 16, 28], [4, 7, 17, 27], [4, 7, 19, 32]]);
        for lane in ["top", "jungle", "mid", "adc", "support"] { assert!((3..=18).all(|l| minute(l, lane) >= minute(l - 1, lane)), "{lane}") }
        assert!(minute(6, "").is_none() && minute(1, "mid").is_none() && minute(19, "mid").is_none());
    }

    #[test]
    fn a_smooth_curve_goes_through_its_points() {
        let c: Curve = std::array::from_fn(|i| (i as f32 / 4.0).sin());
        for (i, v) in c.iter().enumerate() { assert!((smooth(&c, level(i)) - v).abs() < 1e-5) }
        assert!((smooth(&c, 5.25) - at(&c, 5.25)).abs() < 0.03);
    }
}
