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

pub fn power(champion: i64) -> Option<&'static Power> {
    static ALL: OnceLock<HashMap<i64, Power>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("power.txt").lines().filter(|l| !l.starts_with('#')).filter_map(line).collect()).get(&champion)
}

/// Who is stronger at each half level, from level 1 to 18: above 0 it's you.
pub type Curve = [f32; 35];
pub const TICKS: [f32; 5] = [1.0, 6.0, 11.0, 16.0, 18.0];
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

/// You against `them`, or against a middling champion. `edge` is how much more of these lanes you really win, 0.02 being
/// a good one; that counts most early, as it's the lane it was measured in.
pub fn curve(me: &Power, them: Option<&Power>, edge: f64) -> Curve {
    let raw: Curve = std::array::from_fn(|i| {
        let l = level(i);
        strength(me, l) - them.map_or(3.4, |t| strength(t, l)) + (edge as f32 * 45.0).clamp(-1.6, 1.6) * (1.0 - (l - 1.0) / 26.0)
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
pub fn advice(c: &Curve) -> String {
    let at = |i: usize| level(i).round() as i32;
    match sides(c)[..] {
        [] => "Even all game".into(),
        [(true, a, b)] if a <= 6 && b >= 28 => "You're stronger all game".into(),
        [(false, a, b)] if a <= 6 && b >= 28 => "They're stronger all game".into(),
        [(true, a, b)] | [(false, _, _), (true, a, b), (false, _, _), ..] if a > 4 && b < 30 => format!("Your time: level {} to {}", at(a), at(b)),
        [(true, a, _)] if a > 4 => format!("You take over at level {}", at(a)),
        [(true, _, b)] => format!("Win before level {}", at(b + 1)),
        [(false, a, b)] | [(true, _, _), (false, a, b), (true, _, _), ..] if a > 4 && b < 30 => format!("Careful from level {} to {}", at(a), at(b)),
        [(false, a, _)] if a > 4 => format!("Win before level {}", at(a)),
        [(false, _, b)] => format!("Play safe until level {}", at(b + 1)),
        [(true, _, _), (false, a, _), ..] => format!("Win before level {}", at(a)),
        [(false, _, _), (true, a, _), ..] => format!("Play safe until level {}", at(a)),
        _ => unreachable!("two sides next to each other always differ"),
    }
}

/// The curve to draw, cut where it crosses the middle: each piece with whose it is and its points, as level and
/// height from 0 at the top to 1 at the bottom.
pub struct Drawn { pub middle: f32, pub pieces: Vec<(bool, Vec<[f32; 2]>)> }

pub fn drawn(c: &Curve) -> Drawn {
    // One side can take most of the room, but a small difference has to look small.
    let (mut top, mut bottom) = c.iter().fold((0.5_f32, -0.5_f32), |(t, b), v| (t.max(*v), b.min(*v)));
    let short = (2.4 - (top - bottom)).max(0.0) / 2.0;
    (top, bottom) = (top + short, bottom - short);
    let y = |v: f32| (top - v) / (top - bottom);
    let mut all: Vec<(bool, Vec<[f32; 2]>)> = vec![];
    for (i, &v) in c.iter().enumerate() {
        let (up, at) = (v >= 0.0, [level(i), y(v)]);
        match all.last_mut() {
            Some(l) if l.0 == up => l.1.push(at),
            Some(l) => {
                let cross = [level(i - 1) + 0.5 * c[i - 1] / (c[i - 1] - v), y(0.0)];
                l.1.push(cross);
                all.push((up, vec![cross, at]));
            }
            None => all.push((up, vec![at])),
        }
    }
    Drawn { middle: y(0.0), pieces: all }
}

/// About the level a solo laner is by a time in seconds, in half levels so the panel seldom has to redraw.
pub fn level_by(seconds: f64) -> f32 {
    const AT: [(f64, f64); 7] = [(90.0, 1.0), (180.0, 3.0), (420.0, 6.0), (870.0, 11.0), (1500.0, 16.0), (1950.0, 18.0), (f64::MAX, 18.0)];
    let i = AT.iter().position(|a| seconds < a.0).unwrap_or(6);
    let l = if i == 0 { 1.0 } else { let (a, b) = (AT[i - 1], AT[i]); a.1 + (b.1 - a.1) * ((seconds - a.0) / (b.0 - a.0)) };
    ((l * 2.0).round() / 2.0) as f32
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
            assert!(s.len() <= 28, "{s}");
            let d = drawn(&c);
            let fits = |up: bool, y: f32| (0.0..=1.0).contains(&y) && if up { y <= d.middle + 1e-4 } else { y >= d.middle - 1e-4 };
            assert!((0.07..=0.93).contains(&d.middle) && d.pieces.iter().all(|p| p.1.len() >= 2 && p.1.iter().all(|[l, y]| (1.0..=18.0).contains(l) && fits(p.0, *y))), "{:?}", d.pieces);
            *said.entry(s.split(" level").next().unwrap_or("").into()).or_default() += 1;
        } }
        assert!(said["Even all game"] < all.len() * all.len() / 5, "{said:?}");
    }

    #[test]
    fn the_clock_gives_about_the_right_level() {
        assert_eq!([0.0, 180.0, 420.0, 870.0, 1500.0, 3000.0].map(level_by), [1.0, 3.0, 6.0, 11.0, 16.0, 18.0]);
    }
}
