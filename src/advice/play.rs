//! An answer acted out: where the two champions and their abilities are at each moment of the loop (F8).
//! Only positions and pictures to show, in units of our own; `ui/lane.rs` draws them. Worked out in `design/duels-play.js` first.

use crate::duels::{Answer, PLAIN, Threat, Tool};

pub const SECONDS: f32 = 4.4;
/// The height both champions stand at.
pub const Y: f32 = 63.0;
const WIDE: f32 = 56.0;
const TALL: f32 = 74.0;
const BIG: f32 = 40.0;
/// The last tenth goes back to the start.
const HOME: f32 = 0.90;
const BACK: f32 = 0.985;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who { Me, Foe }

/// Which part of a picture: one that's stopped breaks in two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part { Whole, Left, Right }

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// Where you don't want to be, or with `bad` off where they don't.
    Zone { from: f32, to: f32, bad: bool, a: f32 },
    Champion { who: Who, x: f32, y: f32, size: f32, a: f32, stunned: bool, flash: f32, dim: bool },
    /// A second one of them.
    Ghost { who: Who, x: f32, y: f32, a: f32 },
    /// An ability on the move. A `bare` one is an echo or a piece of it.
    Spell { who: Who, key: char, x: f32, y: f32, size: f32, turn: f32, a: f32, part: Part, bare: bool, tiny: bool },
    /// What each side still has.
    Ready { who: Who, key: char, second: bool, on: bool, held: bool, used: bool, secs: u32, left: f32, fill: Option<f32> },
    Burst { x: f32, y: f32, a: f32 },
    Shot { x: f32, y: f32, turn: f32, a: f32 },
    Casting { full: f32 },
}

fn cl(x: f32) -> f32 { x.clamp(0.0, 1.0) }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn ease(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }
fn slow_end(t: f32) -> f32 { 1.0 - (1.0 - t).powi(3) }
fn span(p: f32, a: f32, b: f32) -> Option<f32> { (p >= a && p < b).then(|| (p - a) / (b - a)) }
fn hump(t: f32) -> f32 { (t * std::f32::consts::PI).sin() }
fn or(x: f32, zero: f32) -> f32 { if x == 0.0 { zero } else { x } }

/// `(time, value)` points with a soft start and end between them.
fn keys(p: f32, k: &[(f32, f32)]) -> f32 {
    if p <= k[0].0 { return k[0].1 }
    k.windows(2).find(|w| p <= w[1].0).map_or(k[k.len() - 1].1, |w| mix(w[0].1, w[1].1, ease((p - w[0].0) / or(w[1].0 - w[0].0, 1.0))))
}

fn lobbed(shape: &str) -> bool { ["circle", "spikes", "cage", "lob", "bounce", "star", "rain", "mines", "keg"].contains(&shape) }
fn flies(shape: &str) -> bool { ["orb", "heart", "bolt", "spear", "arrow", "blade", "roll", "wave", "tornado", "volley", "pair", "hook", "lash", "scythe", "beam", "cone", "boomerang"].contains(&shape) }

/// An ability as a scene uses it.
#[derive(Clone, Copy)]
struct Ab { who: Who, key: char, shape: &'static str }
impl Ab { fn near(self) -> bool { !flies(self.shape) && !lobbed(self.shape) } }

struct Body { x: f32, y: f32, size: f32, a: f32, stunned: bool, dim: bool }
#[derive(Default)]
struct Has { used: Option<f32>, up: Option<(f32, f32)>, held: Option<f32>, fill: Option<f32>, cast: Option<f32> }

/// One frame. Scenes move the two champions and say when somebody is hit; the rest follows from that.
struct Stage<'a> {
    p: f32, w: f32, l: f32, r: f32,
    me: Body, foe: Body,
    hits: Vec<f32>, hurts: Vec<f32>,
    under: Vec<Mark>, fx: Vec<Mark>, over: Vec<Mark>,
    their: Has, my: Has, my2: Has,
    zone: Option<(f32, f32, bool, f32)>,
    threat: &'a Threat, t: Ab, far: bool,
}

impl Stage<'_> {
    fn spell(ab: Ab, x: f32, y: f32, size: f32, a: f32) -> Mark { Mark::Spell { who: ab.who, key: ab.key, x, y, size, turn: 0.0, a, part: Part::Whole, bare: false, tiny: false } }
    fn put(&mut self, ab: Ab, x: f32, y: f32, size: f32, a: f32) { self.fx.push(Self::spell(ab, x, y, size, a)) }

    /// An ability in the air. Echoes behind it show where it came from.
    fn fly(&mut self, ab: Ab, from: f32, to: f32, a: f32, b: f32) { self.throw(ab, (from, Y), (to, Y), a, b, lobbed(ab.shape), BIG) }
    fn straight(&mut self, ab: Ab, from: f32, to: f32, a: f32, b: f32) { self.throw(ab, (from, Y), (to, Y), a, b, false, BIG) }
    #[allow(clippy::too_many_arguments)]
    fn throw(&mut self, ab: Ab, from: (f32, f32), to: (f32, f32), a: f32, b: f32, lob: bool, size: f32) {
        if self.p >= b { return }
        for (lag, al) in [(0.075, 0.12), (0.05, 0.22), (0.025, 0.38), (0.0, 1.0)] {
            let Some(t) = span(self.p - lag, a, b) else { continue };
            let x = mix(from.0, to.0, if lob { t } else { mix(t, t * t, 0.35) });
            let y = mix(from.1, to.1, t) - if lob { 30.0 * hump(t) } else { 0.0 };
            self.fx.push(Mark::Spell { who: ab.who, key: ab.key, x, y, size: size * mix(0.6, 1.0, cl(t * 5.0)), turn: 0.0, a: al, part: Part::Whole, bare: lag > 0.0, tiny: false });
        }
    }
    /// It's stopped: the picture breaks in two and falls.
    fn crack(&mut self, ab: Ab, x: f32, at: f32) {
        let Some(t) = span(self.p, at, at + 0.16) else { return };
        for (d, part) in [(-1.0, Part::Left), (1.0, Part::Right)] {
            self.fx.push(Mark::Spell { who: ab.who, key: ab.key, x: x + d * (2.0 + 13.0 * slow_end(t)), y: Y - 7.0 * (t * 3.0).sin() + 30.0 * t * t, size: BIG, turn: d * 0.75 * t, a: 1.0 - t * t, part, bare: true, tiny: false });
        }
    }
    fn pop(&mut self, x: f32, y: f32, at: f32) { if let Some(t) = span(self.p, at, at + 0.11) { self.fx.push(Mark::Burst { x, y, a: 1.0 - t }) } }
    fn shot(&mut self, from: f32, to: f32, a: f32, b: f32) { if let Some(q) = span(self.p, a, b) { self.fx.push(Mark::Shot { x: mix(from, to, q), y: Y, turn: 0.0, a: 1.0 }) } }
    /// It does nothing, and glances off.
    fn glance(&mut self, x: f32, a: f32, b: f32) { if let Some(r) = span(self.p, a, b) { self.fx.push(Mark::Shot { x: x - 14.0 * r, y: Y - 28.0 * r, turn: -0.9, a: 1.0 - r }) } }

    /// Held out in front from `a` to `b`, taking a knock at `hit`.
    fn guard(&mut self, ab: Ab, x: f32, a: f32, b: f32, hit: Option<f32>) {
        let g = keys(self.p, &[(a, 0.0), (a + 0.045, 1.18), (a + 0.07, 1.0), (b, 1.0), (b + 0.05, 0.0)]);
        if g <= 0.02 { return }
        let knock = hit.and_then(|h| span(self.p, h, h + 0.10)).map_or(0.0, |t| 9.0 * hump(t)) * if ab.who == Who::Me { -1.0 } else { 1.0 };
        self.put(ab, x + knock, Y, (BIG + 6.0) * g, cl(g * 1.5));
    }

    /// Hitting them: up close with a lunge, or from where you stand.
    fn strike(&mut self, t: f32, x: f32, from: f32) { self.strikes(t, x, from, 2, 0.115) }
    fn strikes(&mut self, t: f32, x: f32, from: f32, n: usize, every: f32) {
        let at = |i: usize| t + i as f32 * every;
        self.hits.extend((0..n).map(at));
        if self.far { for i in 0..n { self.shot(from + 30.0, x - 26.0, at(i) - 0.07, at(i)) } return }
        if self.p < t - 0.10 || self.p > BACK { return }
        let by = x - WIDE - 1.0;
        let mut k = vec![(t - 0.10, from), (t, by)];
        for i in 0..n - 1 { k.extend([(at(i) + every * 0.55, by - 15.0), (at(i + 1), by)]) }
        k.extend([(HOME, by - 6.0), (BACK, self.l)]);
        self.me.x = keys(self.p, &k);
        self.me.y = keys(self.p, &[(t - 0.10, self.me.y), (t, Y)]);
    }

    /// Using yours on somebody at `x`, landing at `e`. By hand you go there with it.
    fn use_on(&mut self, ab: Ab, a: f32, e: f32, x: f32, from: f32) {
        if !ab.near() { self.fly(ab, from + 20.0, x - 14.0, a, e) } else if self.p >= a {
            self.me.x = keys(self.p, &[(a, from), (e, x - WIDE - 1.0), (HOME, x - WIDE - 6.0), (BACK, self.l)]);
            if let Some(t) = span(self.p, a, e + 0.05) { self.put(ab, self.me.x + 30.0, Y, BIG * mix(0.7, 1.0, cl(t * 4.0)), 1.0) }
        }
        self.pop(x - 16.0, Y, e);
        self.hits.push(e);
        self.stun(e + 0.01, 0.86);
    }
    fn use_it(&mut self, ab: Ab, a: f32, e: f32) { self.use_on(ab, a, e, self.r, self.l) }
    /// Where you are once you've used it on them.
    fn after(&self, ab: Ab, else_at: f32) -> f32 { if ab.near() { self.r - WIDE - 1.0 } else { else_at } }

    fn stun(&mut self, a: f32, b: f32) {
        if self.p >= a && self.p < b { self.foe.stunned = true }
    }

    /// They cross the lane with their ability in front of them.
    fn rush(&mut self, to: f32, a: f32, b: f32) {
        let (p, r, blink, t) = (self.p, self.r, self.t.shape == "blink", span(self.p, a, b));
        let home = mix(to, r, ease(cl((p - HOME) / (BACK - HOME))));
        if blink {
            self.foe.x = if p < (a + b) / 2.0 { r } else { home };
            if let Some(t) = t { self.foe.a = (1.0 - 2.0 * t).abs() }
        } else {
            self.foe.x = if p < b { mix(r, to, cl((p - a) / (b - a)).powi(2)) } else { home };
            if let Some(t) = t.filter(|_| self.t.shape == "leap") { self.foe.y = Y - 18.0 * hump(t) }
        }
        if p >= a - 0.05 && p < b + 0.03 { self.put(self.t, self.foe.x - if blink { 0.0 } else { 28.0 }, self.foe.y, BIG * cl((p - a + 0.05) * 18.0), self.foe.a) }
        self.their.used = Some(b);
    }

    fn sidestep(&mut self) {
        let (p, from, to) = (self.p, 0.10, 0.42);
        self.me.y = keys(p, &[(from, Y), (from + 0.09, Y - 22.0), (to - 0.08, Y - 22.0), (to, Y)]);
        self.me.size = 1.0 - (Y - self.me.y) / 22.0 * 0.20;
        self.me.x = self.l + keys(p, &[(from, 0.0), (from + 0.09, 30.0), (to, 30.0), (0.5, 12.0), (HOME, 12.0), (BACK, 0.0)]);
    }
    /// Theirs goes past you, into the ground.
    fn miss(&mut self, a: f32, b: f32) {
        let lob = lobbed(self.t.shape);
        self.throw(self.t, (self.r - 20.0, Y), (if lob { self.l } else { -24.0 }, Y + 31.0), a, b, lob, BIG);
        if lob { self.pop(self.l, Y + 22.0, b) }
        self.their.used = Some(a + 0.02);
    }
    fn incoming(&mut self, to: f32) { self.fly(self.t, self.r - 20.0, to, 0.09, 0.29); self.their.used = Some(0.11) }
    /// Theirs is up on them, and runs out at `end`.
    fn up(&mut self, end: f32) { (self.their.up, self.their.used) = (Some((-1.0, end)), Some(end)) }
    const ON: f32 = 9.0;
    fn grow(&mut self, ab: Ab, x: f32, y: f32, a: f32, b: f32, size: f32, fast: f32) { if let Some(t) = span(self.p, a, b) { self.put(ab, x, y, size * cl(t * fast), 1.0) } }
    fn blip(&mut self, ab: Ab, x: f32, y: f32, a: f32, b: f32, size: f32, (fast, slow): (f32, f32)) { if let Some(t) = span(self.p, a, b) { self.put(ab, x, y, size * cl(t * fast) * cl((1.0 - t) * slow), 1.0) } }
}

fn block(s: &mut Stage, x: Ab) {
    let at = s.l + 48.0;
    if s.threat.is("dash") {
        s.rush(s.l + 94.0, 0.12, 0.27);
        s.guard(x, at, 0.05, 0.36, Some(0.27));
        s.pop(at + 10.0, Y, 0.27);
        s.my.used = Some(0.27);
        if s.p >= 0.27 { s.foe.x = keys(s.p, &[(0.27, s.l + 94.0), (0.33, s.l + 118.0), (HOME, s.l + 118.0), (BACK, s.r)]) }
        return s.strike(0.52, s.l + 118.0, s.me.x);
    }
    s.incoming(at + 32.0);
    s.guard(x, at, 0.05, 0.36, Some(0.29));
    s.crack(s.t, at + 34.0, 0.29);
    s.pop(at, Y, 0.29);
    s.my.used = Some(0.36);
    s.strike(0.60, s.r, s.me.x);
}

/// Your ability `x`, and `x2` after it, against theirs.
fn act(s: &mut Stage, scene: &str, x: Ab, x2: Ab) {
    let (p, l, r, t) = (s.p, s.l, s.r, s.t);
    let dashes = s.threat.is("dash");
    match scene {
        "wall" | "brace" | "shield" => block(s, x),
        "parry" | "parryspin" => {
            let (at, to) = (l + 48.0, if dashes { l + 116.0 } else { r });
            if dashes { s.rush(to, 0.12, 0.27) } else { s.incoming(at + 32.0); s.crack(t, at + 34.0, 0.29) }
            s.guard(x, at, 0.05, 0.31, Some(0.28));
            s.pop(at + 6.0, Y, 0.28);
            s.throw(x, (at, Y), (to - 16.0, Y), 0.33, 0.42, false, BIG + 4.0);
            s.pop(to - 14.0, Y, 0.42);
            s.my.used = Some(0.31);
            s.hits.push(0.42);
            if s.threat.is("cc") { s.stun(0.42, 0.88) }
            s.strike(0.62, to, s.me.x);
        }
        "hop" => {
            let to = l + 100.0;
            if dashes { s.rush(to, 0.14, 0.30) } else { s.fly(t, r - 20.0, -24.0, 0.10, 0.38); s.their.used = Some(0.12) }
            let g = keys(p, &[(0.06, 0.0), (0.13, 1.0), (0.37, 1.0), (0.45, 0.0)]);
            s.me.a = 1.0 - 0.78 * g;
            if g > 0.02 { s.over.push(Stage::spell(x, l, Y - 14.0 * g, BIG * mix(0.5, 1.0, g), g)) }
            s.my.used = Some(0.42);
            s.pop(l, Y, 0.43);
            s.strike(0.60, if dashes { to } else { r }, s.me.x);
        }
        "free" => {
            let (to, at) = (l + 112.0, l + 54.0);
            if dashes { s.rush(to, 0.14, 0.30) } else {
                s.incoming(at);
                if let Some(q) = span(p, 0.29, 0.45) { s.fx.push(Mark::Spell { who: Who::Foe, key: t.key, x: at + 34.0 * q, y: Y - 46.0 * q + 90.0 * q * q, size: BIG * (1.0 - 0.3 * q), turn: 2.4 * q, a: 1.0 - q * q, part: Part::Whole, bare: true, tiny: false }) }
            }
            if p > 0.05 && p < 0.52 { s.my.up = Some((0.05, 0.52)) }
            s.my.used = Some(0.52);
            s.pop(l, Y, 0.29);
            s.strike(0.58, if dashes { to } else { r }, s.me.x);
        }
        "dash" => {
            let x1 = l + 66.0;
            let lob = lobbed(t.shape);
            s.throw(t, (r - 20.0, Y), (if lob { l } else { -24.0 }, Y + 31.0), 0.08, 0.38, lob, BIG);
            s.their.used = Some(0.10);
            s.me.x = keys(p, &[(0.12, l), (0.22, x1), (HOME, x1), (BACK, l)]);
            s.me.y = keys(p, &[(0.12, Y), (0.20, Y - 22.0), (0.32, Y - 22.0), (0.40, Y)]);
            s.me.size = 1.0 - (Y - s.me.y) / 22.0 * 0.20;
            s.blip(x, s.me.x + 30.0, s.me.y, 0.10, 0.26, BIG * 0.85, (5.0, 5.0));
            s.my.used = Some(0.24);
            s.strike(0.58, r, x1);
        }
        "after" => {
            s.sidestep();
            s.miss(0.10, 0.36);
            s.my.used = Some(0.46);
            s.use_on(x, 0.46, 0.57, r, s.me.x);
            s.strike(0.70, r, s.after(x, l + 12.0));
        }
        "field" => {
            let at = l + 104.0;
            s.zone = Some((0.0, at - WIDE / 2.0 + 4.0, false, keys(p, &[(0.02, 0.0), (0.08, 1.0), (0.80, 1.0), (0.90, 0.0)])));
            s.guard(x, l + 44.0, 0.04, 0.40, None);
            s.rush(at + 4.0, 0.16, 0.27);
            s.crack(t, at - 20.0, 0.28);
            s.pop(at - 24.0, Y, 0.27);
            if p >= 0.27 { s.foe.x = keys(p, &[(0.27, at + 4.0), (0.34, at + 26.0), (HOME, at + 26.0), (BACK, r)]) }
            s.my.used = Some(0.42);
            s.stun(0.27, 0.44);
            s.strike(0.52, at + 26.0, s.me.x);
        }
        "stop" => {
            let m = mix(l, r, 0.62);
            s.rush(m, 0.14, 0.27);
            s.straight(x, l + 20.0, m - 22.0, 0.17, 0.27);
            s.pop(m - 20.0, Y, 0.27);
            s.crack(t, m - 26.0, 0.27);
            s.hits.push(0.27);
            if p >= 0.27 { s.foe.x = keys(p, &[(0.27, m), (0.36, r)]) }
            s.my.used = Some(0.17);
            s.stun(0.27, 0.50);
            s.strike(0.60, r, s.me.x);
        }
        "push" => {
            let m = l + 74.0;
            s.rush(m, 0.12, 0.24);
            s.hurts.push(0.24);
            if x.near() { s.grow(x, l + 34.0, Y, 0.30, 0.42, BIG, 6.0) } else { s.straight(x, l + 10.0, m - 18.0, 0.30, 0.37) }
            s.pop(m - 16.0, Y, 0.38);
            s.hits.push(0.38);
            if p >= 0.38 { s.foe.x = keys(p, &[(0.38, m), (0.47, r)]) }
            s.my.used = Some(0.36);
            s.stun(0.38, 0.52);
            if s.far { s.strike(0.64, r, s.me.x) }
        }
        "land" => {
            let m = mix(l, r, 0.60);
            s.rush(m, 0.12, 0.25);
            s.my.used = Some(0.32);
            s.use_on(x, 0.32, 0.42, m, l);
            s.strike(0.58, m, if x.near() { m - WIDE - 1.0 } else { l });
        }
        "retreat" => {
            let (x0, m) = (l + 48.0, l + 116.0);
            s.me.x = keys(p, &[(0.30, x0), (0.39, l), (HOME, l), (BACK, x0)]);
            s.rush(m, 0.12, 0.25);
            s.blip(x, s.me.x - 24.0, Y, 0.27, 0.42, BIG * 0.85, (5.0, 5.0));
            s.my.used = Some(0.38);
            s.strikes(0.56, m, l, 3, 0.115);
        }
        "keep" => {
            let m = if t.shape == "clone" { r } else { r - 46.0 };
            s.my.held = Some(0.44);
            s.foe.x = keys(p, &[(0.14, m), (0.26, r), (HOME, r), (BACK, m)]);
            if t.shape == "blink" {
                s.foe.x = if !(0.20..=BACK).contains(&p) { m } else { mix(r, m, ease(cl((p - HOME) / (BACK - HOME)))) };
                if let Some(q) = span(p, 0.14, 0.26) { s.foe.a = (1.0 - 2.0 * q).abs() }
            }
            if t.shape == "clone" {
                let g = keys(p, &[(0.14, 0.0), (0.24, 1.0), (HOME, 1.0), (BACK, 0.0)]);
                if g > 0.0 { s.under.push(Mark::Ghost { who: Who::Foe, x: r - 64.0 * g, y: Y, a: 0.28 * g }) }
            }
            s.blip(t, s.foe.x - 24.0, Y, 0.10, 0.30, BIG, (5.0, 4.0));
            s.their.used = Some(0.26);
            s.my.used = Some(0.46);
            s.use_it(x, 0.46, 0.57);
            s.strike(0.70, r, s.after(x, l));
        }
        "hold" => {
            s.up(0.40);
            if s.threat.is("gone") { s.foe.a = 1.0 - 0.72 * keys(p, &[(0.0, 1.0), (0.38, 1.0), (0.43, 0.0), (0.93, 0.0), (1.0, 1.0)]) }
            (s.my.held, s.my.used) = (Some(0.44), Some(0.46));
            s.use_it(x, 0.46, 0.57);
            s.strike(0.70, r, s.after(x, l));
        }
        "bait" => {
            let at = r - 50.0;
            s.my2.held = Some(0.48);
            s.straight(x, l + 20.0, at - 34.0, 0.10, 0.25);
            s.my.used = Some(0.12);
            s.guard(t, at, 0.13, 0.40, Some(0.25));
            s.their.used = Some(0.42);
            s.crack(x, at - 34.0, 0.25);
            s.pop(at, Y, 0.25);
            s.my2.used = Some(0.50);
            s.use_it(x2, 0.50, 0.61);
            s.strike(0.73, r, s.after(x2, l));
        }
        "pop" => {
            s.up(0.26);
            s.my2.held = Some(0.42);
            if x.near() {
                s.me.x = keys(p, &[(0.10, l), (0.24, r - WIDE - 1.0), (0.36, l)]);
                s.grow(x, s.me.x + 30.0, Y, 0.10, 0.28, BIG, 5.0);
            } else { s.straight(x, l + 20.0, r - 34.0, 0.10, 0.25) }
            s.my.used = Some(0.12);
            s.crack(x, r - 34.0, 0.25);
            s.pop(r, Y, 0.25);
            s.my2.used = Some(0.44);
            s.use_it(x2, 0.44, 0.55);
            s.strike(0.70, r, s.after(x2, l));
        }
        "through" | "spells" => {
            s.up(Stage::ON);
            for a in [0.10, 0.52] {
                if !x.near() { s.fly(x, l + 20.0, r - 14.0, a, a + 0.15) } else if p > a - 0.02 && p < a + 0.36 {
                    s.me.x = keys(p, &[(a, l), (a + 0.13, r - WIDE - 1.0), (a + 0.24, r - WIDE - 1.0), (a + 0.34, l)]);
                    s.grow(x, s.me.x + 30.0, Y, a, a + 0.17, BIG, 5.0);
                }
                s.pop(r - 16.0, Y, a + 0.15);
                s.hits.push(a + 0.15);
            }
        }
        "walk" => {
            if s.threat.is("wall") { let m = Stage::spell(t, r - 50.0, Y, BIG + 6.0, 0.55); s.under.push(m) } else { s.up(Stage::ON) }
            s.strikes(0.28, r, l, 4, 0.14);
        }
        "wait" => {
            s.up(0.44);
            let (at, wall) = (r - 34.0, s.threat.is("wall"));
            if wall { s.guard(t, r - 50.0, -0.1, 0.40, Some(0.18)) }
            if s.far {
                let at = if wall { r - 76.0 } else { at };
                s.shot(l + 30.0, at, 0.09, 0.18);
                s.glance(at, 0.18, 0.28);
            } else {
                s.me.x = keys(p, &[(0.06, l), (0.17, r - WIDE - 2.0), (0.28, l)]);
                if let Some(q) = span(p, 0.17, 0.28) { s.foe.x = r + 8.0 * hump(q) }
            }
            s.pop(if wall { r - 50.0 } else { r }, Y, 0.18);
            if p < 0.50 && p > 0.24 { s.me.dim = true }
            s.strike(0.62, r, l);
        }
        "miss" => {
            s.up(0.46);
            let m = l + WIDE + 22.0;
            let back = m + 14.0;
            s.foe.x = keys(p, &[(0.02, r), (0.12, back), (0.17, m), (0.22, back), (0.29, m), (0.36, back), (0.44, back), (HOME, back), (BACK, r)]);
            (s.my.up, s.my.used) = (Some((0.04, 0.48)), Some(0.48));
            for at in [0.17, 0.29] {
                s.pop(l + 34.0, Y, at);
                if let Some(q) = span(p, at, at + 0.1) { s.me.x = l - 7.0 * hump(q) }
            }
            s.strike(0.60, back, s.me.x);
        }
        "holdoff" => {
            s.up(Stage::ON);
            let (m, near) = (mix(l, r, 0.62), x.near());
            s.foe.x = keys(p, &[(0.02, r), (0.24, m), (HOME, m), (BACK, r)]);
            s.my.used = Some(0.24);
            if near { s.use_on(x, 0.22, 0.33, m, l) } else { s.fly(x, l + 38.0, m - 14.0, 0.20, 0.33) }
            s.pop(m - 16.0, Y, 0.33);
            s.hits.push(0.33);
            s.stun(0.34, 0.84);
            let from = if near { m - WIDE - 1.0 } else { l + 20.0 };
            if p >= 0.44 { s.me.x = keys(p, &[(0.44, from), (0.62, l - 6.0), (HOME, l - 6.0), (BACK, l)]) } else if !near { s.me.x = keys(p, &[(0.0, l), (0.1, l + 20.0)]) }
        }
        "range" => {
            let at = r - 104.0;
            s.zone = Some((at, s.w, true, 1.0));
            s.up(Stage::ON);
            let out = (l - 4.0).max((l + 6.0).min(at - WIDE / 2.0 - 4.0));
            s.me.x = keys(p, &[(0.08, at + 12.0), (0.24, out), (0.92, out), (1.0, at + 12.0)]);
            for t in [0.42, 0.58, 0.74] { s.hits.push(t); s.shot(out + 30.0, r - 26.0, t - 0.09, t) }
        }
        "cancel" => {
            s.up(0.34);
            s.their.cast = Some(0.34);
            s.hurts.extend([0.08, 0.16, 0.24]);
            for i in 0..3 {
                let i = i as f32;
                if let Some(q) = span(p, 0.02 + i * 0.08, 0.09 + i * 0.08) { s.fx.push(Mark::Spell { who: Who::Foe, key: t.key, x: mix(r - 36.0, l + 20.0, q), y: Y - 8.0 + 8.0 * i, size: 17.0, turn: 0.0, a: 0.9, part: Part::Whole, bare: true, tiny: false }) }
            }
            s.my.used = Some(0.22);
            s.use_it(x, 0.22, 0.33);
            s.crack(t, r - 28.0, 0.34);
            s.strike(0.56, r, s.after(x, l));
        }
        // Out of reach before it's full.
        "out" => {
            let m = if s.far { l + 30.0 } else { r - WIDE - 1.0 };
            s.their.fill = Some(keys(p, &[(0.0, 0.35), (0.36, 1.0), (0.62, 1.0), (0.70, 0.0), (0.92, 0.0), (1.0, 0.35)]));
            s.me.x = keys(p, &[(0.0, m), (0.26, m), (0.38, l - 4.0), (0.88, l - 4.0), (1.0, m)]);
            s.zone = Some((r - 104.0, s.w, true, keys(p, &[(0.36, 0.0), (0.42, 1.0), (0.72, 1.0), (0.78, 0.0)])));
            s.hits.extend([0.08, 0.19]);
            (s.my.held, s.my.used) = (Some(0.24), Some(0.36));
            s.blip(x, s.me.x - 24.0, Y, 0.24, 0.44, BIG * 0.85, (5.0, 5.0));
            s.blip(t, r - 64.0, Y, 0.46, 0.72, BIG, (6.0, 5.0));
        }
        "nodash" => {
            let at = r - 92.0;
            s.zone = Some((at, s.w, true, 1.0));
            s.up(Stage::ON);
            let by = at - WIDE / 2.0 + 8.0;
            s.my.held = Some(Stage::ON);
            s.me.x = keys(p, &[(0.16, l), (0.27, by), (0.38, by - 26.0), (0.46, l)]);
            s.grow(x, s.me.x + 30.0, Y, 0.16, 0.34, BIG * 0.9, 5.0);
            s.crack(x, by + 30.0, 0.34);
            s.pop(at, Y, 0.27);
            s.hurts.push(0.28);
        }
        _ => trade(s),
    }
}

/// They come at you with it, and with every hit one more sits on you.
fn trade(s: &mut Stage) {
    let (p, l, r) = (s.p, s.l, s.r);
    let n = s.threat.what.parse::<usize>().unwrap_or(3).clamp(1, 6);
    let by = if s.far { l + 34.0 } else { r - WIDE - 1.0 };
    s.me.x = keys(p, &[(0.04, l), (0.14, by), (0.50, by), (0.62, l)]);
    for i in 0..n.min(3) {
        let t = 0.17 + i as f32 * 0.10;
        s.hits.push(t);
        if s.far { s.shot(by + 30.0, r - 26.0, t - 0.06, t) }
    }
    let (many, on) = (n as f32, if s.threat.is("self") { s.foe.x } else { s.me.x });
    for i in 0..n {
        let i = i as f32;
        let t = 0.18 + 0.28 * (i + 1.0) / many;
        let g = keys(p, &[(t, 0.0), (t + 0.03, 1.35), (t + 0.05, 1.0), (0.80, 1.0), (0.88, 0.0)]);
        if g > 0.0 { s.fx.push(Mark::Spell { who: Who::Foe, key: s.t.key, x: on + (i - (many - 1.0) / 2.0) * (60.0 / many).min(19.0), y: s.me.y - TALL / 2.0 + 11.0, size: 17.0 * g, turn: 0.0, a: 1.0, part: Part::Whole, bare: true, tiny: true }) }
    }
    s.hurts.push(0.18 + 0.28 / many);
}

/// Nothing of yours helps: the ability itself, and when you may go in or have to leave.
fn plain(s: &mut Stage) {
    let (p, l, r, t) = (s.p, s.l, s.r, s.t);
    match (s.threat.story, s.threat.what) {
        ("stack", _) => trade(s),
        ("miss", _) => { s.sidestep(); s.miss(0.10, 0.36); s.strikes(0.58, r, l + 12.0, 3, 0.115) }
        ("take", _) => { s.incoming(l + 20.0); s.hurts.push(0.29); s.pop(l + 16.0, Y, 0.29); s.strikes(0.50, r, l, 3, 0.115) }
        ("used", _) => { let m = mix(l, r, 0.62); s.rush(m, 0.12, 0.26); s.strikes(0.48, m, l, 4, 0.115) }
        ("over", what) => {
            s.up(0.46);
            if s.threat.is("gone") || ["mist", "fly", "pool", "hide"].iter().any(|w| what.contains(w)) { s.foe.a = 1.0 - 0.7 * keys(p, &[(0.0, 1.0), (0.44, 1.0), (0.49, 0.0), (0.93, 0.0), (1.0, 1.0)]) }
            s.me.x = keys(p, &[(0.0, l), (0.10, l), (0.18, l - 6.0), (0.46, l - 6.0), (0.52, l)]);
            if p < 0.46 { s.me.dim = true }
            s.strikes(0.62, r, l, 3, 0.115);
        }
        ("barin", _) => {
            s.their.fill = Some(keys(p, &[(0.04, 0.0), (0.42, 1.0), (0.92, 1.0), (1.0, 0.0)]));
            s.stun(0.46, 0.90);
            s.pop(r, Y, 0.44);
            s.strikes(0.60, r, l, 3, 0.115);
        }
        ("bar", _) => {
            let m = if s.far { l + 30.0 } else { r - WIDE - 1.0 };
            s.their.fill = Some(keys(p, &[(0.0, 0.35), (0.46, 1.0), (0.90, 1.0), (1.0, 0.35)]));
            s.me.x = keys(p, &[(0.0, m), (0.34, m), (0.48, l - 4.0), (0.90, l - 4.0), (1.0, m)]);
            s.zone = Some((r - 104.0, s.w, true, keys(p, &[(0.44, 0.0), (0.50, 1.0), (0.88, 1.0), (0.94, 0.0)])));
            s.hits.extend([0.10, 0.24]);
            s.blip(t, r - 64.0, Y, 0.52, 0.80, BIG, (6.0, 5.0));
        }
        ("spent", _) => {
            s.their.fill = Some(keys(p, &[(0.0, 1.0), (0.22, 1.0), (0.34, 0.0), (0.94, 0.0), (1.0, 1.0)]));
            s.zone = Some((r - 104.0, s.w, true, keys(p, &[(0.0, 1.0), (0.28, 1.0), (0.36, 0.0), (0.94, 0.0), (1.0, 1.0)])));
            if p < 0.34 { s.me.dim = true }
            s.blip(t, r - 64.0, Y, 0.08, 0.34, BIG, (6.0, 999.0));
            s.crack(t, r - 64.0, 0.34);
            s.strikes(0.52, r, l, 3, 0.115);
        }
        (_, "shield" | "mist") => {
            s.up(0.50);
            s.pop(r, Y, 0.17);
            if s.far { s.shot(l + 30.0, r - 32.0, 0.08, 0.17); s.glance(r - 32.0, 0.17, 0.27) } else { s.me.x = keys(p, &[(0.05, l), (0.16, r - WIDE - 2.0), (0.28, l)]) }
            if p > 0.26 && p < 0.52 { s.me.dim = true }
            s.strike(0.66, r, l);
        }
        (_, "thorns") => {
            s.up(0.54);
            if s.far { s.shot(l + 30.0, r - 32.0, 0.06, 0.15) } else { s.me.x = keys(p, &[(0.05, l), (0.15, r - WIDE - 1.0), (0.26, l)]) }
            s.throw(t, (r - 30.0, Y), (s.me.x + 20.0, Y), 0.16, 0.26, false, 26.0);
            s.hurts.push(0.26);
            if p > 0.28 && p < 0.55 { s.me.dim = true }
            s.strike(0.68, r, s.me.x);
        }
        (_, "hide" | "smoke") => {
            s.their.up = Some((0.10, 0.62));
            s.foe.a = 1.0 - 0.86 * keys(p, &[(0.10, 0.0), (0.18, 1.0), (0.52, 1.0), (0.58, 0.0)]);
            let m = l + 84.0;
            s.foe.x = keys(p, &[(0.20, r), (0.50, m), (0.62, m), (0.80, r)]);
            s.me.x = keys(p, &[(0.14, l + 44.0), (0.36, l - 6.0), (0.90, l - 6.0), (1.0, l + 44.0)]);
        }
        (_, "clone") => {
            let g = keys(p, &[(0.08, 0.0), (0.20, 1.0), (0.62, 1.0), (0.70, 0.0)]);
            s.foe.x = r - 72.0 * g;
            if g > 0.0 { s.under.push(Mark::Ghost { who: Who::Foe, x: r, y: Y, a: if p > 0.56 { cl((0.70 - p) * 7.0) } else { cl(g * 1.4) } }) }
            s.their.up = Some((0.06, 0.62));
            if p < 0.6 { s.me.dim = true }
            s.strikes(0.82, s.foe.x, l, 1, 0.115);
        }
        (_, "bomb") => {
            let g = keys(p, &[(0.16, 0.0), (0.20, 1.2), (0.23, 1.0), (0.60, 1.0), (0.62, 0.0)]);
            s.straight(t, r - 20.0, l + 50.0, 0.06, 0.17);
            s.their.used = Some(0.08);
            s.me.x = keys(p, &[(0.22, l + 44.0), (0.44, l - 6.0), (HOME, l - 6.0), (BACK, l + 44.0)]);
            if g > 0.0 { s.put(t, s.me.x, s.me.y - 20.0, 26.0 * g * (1.0 + 0.10 * (p * 90.0).sin()), 1.0) }
            s.pop(s.me.x, Y - 20.0, 0.61);
            s.hurts.push(0.61);
        }
        // It's on the ground.
        (_, "cage" | "circle" | "mines" | "keg") => {
            let x = mix(l, r, 0.52);
            s.throw(t, (r - 20.0, Y), (x, Y + 14.0), 0.06, 0.18, true, BIG);
            s.zone = Some((x - 44.0, x + 44.0, true, keys(p, &[(0.16, 0.0), (0.20, 1.0), (0.84, 1.0), (0.90, 0.0)])));
            if p > 0.18 && p < 0.88 { let m = Stage::spell(t, x, Y + 14.0, BIG, 1.0); s.under.push(m) }
            s.their.used = Some(0.08);
            s.me.x = keys(p, &[(0.22, l), (0.34, (l + 22.0).min(x - 76.0)), (0.44, l - 6.0), (HOME, l - 6.0), (BACK, l)]);
        }
        _ => {
            let x = r - 104.0;
            s.zone = Some((x, s.w, true, keys(p, &[(0.14, 0.0), (0.24, 1.0), (0.86, 1.0), (0.94, 0.0)])));
            s.their.up = Some((0.12, 0.88));
            s.me.x = keys(p, &[(0.08, x + 26.0), (0.28, l - 4.0), (0.88, l - 4.0), (1.0, x + 26.0)]);
            s.foe.x = keys(p, &[(0.36, r), (0.44, r - 34.0), (0.56, r), (1.0, r)]);
            s.blip(t, s.foe.x - 34.0, Y, 0.36, 0.58, BIG, (6.0, 5.0));
            s.pop(r - 68.0, Y, 0.45);
        }
    }
}

/// What to show for `o` at `p` of the loop, on a stage `w` wide with the champions `edge` from its sides. Drawn in this order.
pub fn play(o: &Answer, p: f32, w: f32, edge: f32) -> Vec<Mark> {
    let (l, r) = (edge, w - edge);
    let body = |x| Body { x, y: Y, size: 1.0, a: 1.0, stunned: false, dim: false };
    let t = Ab { who: Who::Foe, key: o.theirs.key, shape: o.theirs.what };
    let mut s = Stage { p, w, l, r, me: body(l), foe: body(r), hits: vec![], hurts: vec![], under: vec![], fx: vec![], over: vec![], their: Has::default(), my: Has::default(), my2: Has::default(), zone: None, threat: o.theirs, t, far: o.far };
    let mine = |i: usize| o.yours.get(i).map(|x: &&Tool| Ab { who: Who::Me, key: x.key, shape: x.shape });
    let first = mine(0).unwrap_or(t);
    if o.scene == PLAIN { plain(&mut s) } else { act(&mut s, o.scene, first, mine(1).unwrap_or(first)) }

    let mut all = vec![];
    if let Some((from, to, bad, a)) = s.zone.filter(|z| z.3 > 0.0) { all.push(Mark::Zone { from, to, bad, a }) }
    all.append(&mut s.under);
    for (who, b, times, d) in [(Who::Foe, &s.foe, &s.hits, 1.0), (Who::Me, &s.me, &s.hurts, -1.0)] {
        let (mut x, mut flash) = (b.x, 0.0_f32);
        for at in times { if let Some(q) = span(p, *at, at + 0.09) { flash = flash.max(1.0 - q); x += d * 6.0 * hump(q) } }
        all.push(Mark::Champion { who, x, y: b.y, size: b.size, a: b.a, stunned: b.stunned, flash, dim: b.dim });
    }
    let back = p > 0.95;
    let has = |ab: Ab, h: &Has, second: bool| {
        let used = h.used.is_some_and(|u| p >= u) && !back;
        let on = h.up.is_some_and(|(a, b)| p >= a && p < b || b > 1.0);
        let left = h.up.filter(|u| on && u.1 <= 1.0 && u.0 < 0.0).map_or(1.0, |u| cl(p / u.1));
        Mark::Ready { who: ab.who, key: ab.key, second, on, held: h.held.is_some_and(|x| p < x || back), used, secs: if used && ab.who == Who::Foe { o.theirs.back } else { 0 }, left, fill: h.fill }
    };
    all.push(has(t, &s.their, false));
    all.extend(mine(0).map(|x| has(x, &s.my, false)));
    all.extend(mine(1).map(|x| has(x, &s.my2, true)));
    if s.their.cast.is_some_and(|b| p < b) { all.push(Mark::Casting { full: cl(0.35 + p * 1.1) }) }
    all.append(&mut s.fx);
    all.append(&mut s.over);
    all
}

/// Whether `b` of the loop looks just as `a` did, so it needn't be drawn. An ability that's on breathes, so then it never does.
pub fn stands(o: &Answer, a: f32, b: f32, w: f32, edge: f32) -> bool {
    let now = play(o, b, w, edge);
    !now.iter().any(|m| matches!(m, Mark::Ready { on: true, .. })) && now == play(o, a, w, edge)
}

/// The one frame that says most, for when it stands still.
pub fn still(o: &Answer) -> f32 {
    if o.scene == PLAIN { return match o.theirs.story { "miss" | "take" => 0.27, "used" | "over" => 0.30, "barin" => 0.5, "bar" => 0.55, "spent" => 0.41, "stack" => 0.48, _ => 0.40 } }
    match o.scene {
        "parry" | "parryspin" | "hop" | "dash" => 0.27, "free" => 0.33, "after" => 0.52, "field" | "stop" | "nodash" => 0.29, "push" => 0.42, "land" | "retreat" => 0.40, "keep" | "miss" => 0.20,
        "hold" | "bait" | "pop" | "walk" | "wait" => 0.30, "through" | "spells" => 0.22, "holdoff" => 0.36, "range" => 0.55, "out" => 0.52, "trade" => 0.47, _ => 0.31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duels::{answers, everyone};
    use std::collections::HashMap;
    use std::sync::OnceLock;

    /// One of each: many matchups look the same.
    fn different() -> &'static [(String, Answer)] {
        static ALL: OnceLock<Vec<(String, Answer)>> = OnceLock::new();
        ALL.get_or_init(|| {
            let (ids, mut seen) = (everyone(), HashMap::new());
            for &me in &ids { for &foe in &ids { for (i, a) in answers(me, foe).into_iter().enumerate() {
                let t = a.theirs;
                let key = (a.scene, t.story, t.what, a.far, a.yours.iter().map(|x| x.shape).collect::<Vec<_>>(), ["cc", "dash", "wall", "gone"].map(|w| t.is(w)));
                seen.entry(key).or_insert_with(|| (format!("{me}|{foe}|{i}"), a));
            } } }
            let mut all: Vec<_> = seen.into_values().collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            all
        })
    }
    /// How wide the stage is and where the champions stand, for a small, half and full window.
    const STAGES: [(f32, f32); 5] = [(422.5, 68.8), (450.7, 73.4), (469.1, 76.4), (493.8, 80.4), (790.1, 118.2)];

    fn champion(all: &[Mark], me: Who) -> (f32, f32, f32) { all.iter().find_map(|m| match m { Mark::Champion { who, x, y, a, .. } if *who == me => Some((*x, *y, *a)), _ => None }).unwrap() }

    #[test]
    fn only_what_moves_is_drawn_again() {
        let (mut stood, mut all) = (0, 0);
        for (_, o) in different() { for i in 0..105 {
            let (a, b) = (i as f32 / 105.6, (i + 1) as f32 / 105.6);
            let marks = play(o, b, 469.1, 76.4);
            all += 1;
            let quiet = stands(o, a, b, 469.1, 76.4);
            if quiet { stood += 1; assert_eq!(play(o, a, 469.1, 76.4), marks) }
            if marks.iter().any(|m| matches!(m, Mark::Ready { on: true, .. } | Mark::Casting { .. })) { assert!(!quiet) }
        } }
        assert!(stood * 12 > all && stood * 2 < all, "{stood} of {all}");
    }

    #[test]
    fn every_scene_stays_on_the_stage_moves_smoothly_and_loops() {
        let all = different();
        assert!(all.len() > 300, "{}", all.len());
        for (pair, o) in all { for (w, edge) in STAGES {
            let mut last: Option<[(f32, f32, f32); 2]> = None;
            for i in 0..=132 {
                let p = i as f32 / 132.0;
                let marks = play(o, p, w, edge);
                let now = [champion(&marks, Who::Me), champion(&marks, Who::Foe)];
                for (j, c) in now.iter().enumerate() {
                    assert!(c.0 >= 28.0 && c.0 <= w - 28.0 && (38.0..=66.0).contains(&c.1) && (0.0..=1.0).contains(&c.2), "{pair} {:?} {w} at {i}: {c:?}", o.scene);
                    if let Some(l) = last { assert!(l[j].2 <= 0.5 || c.2 <= 0.5 || (c.0 - l[j].0).abs() <= w * 0.12, "{pair} {:?} {w} at {i}: a jump", o.scene) }
                }
                assert!(now[1].0 - now[0].0 >= 44.0 || now.iter().any(|c| c.2 <= 0.5), "{pair} {:?} {w} at {i}: on top of each other", o.scene);
                last = Some(now);
                for m in &marks { match m {
                    Mark::Spell { x, y, size, turn, a, .. } => assert!([*x, *y, *size, *turn].iter().all(|v| v.is_finite()) && *size >= 0.0 && *size < 60.0 && (0.0..=1.0).contains(a), "{pair} {:?} {w} at {i}: {m:?}", o.scene),
                    Mark::Zone { from, to, .. } => assert!(from < to, "{pair} {:?} {w} at {i}: {m:?}", o.scene),
                    _ => {}
                } }
            }
            let ends = |p| [Who::Me, Who::Foe].map(|c| { let (x, y, _) = champion(&play(o, p, w, edge), c); (x.round(), y.round()) });
            assert_eq!(ends(0.0), ends(1.0), "{pair} {:?} {w}", o.scene);
            assert!((0.0..1.0).contains(&still(o)));
        } }
    }
}
