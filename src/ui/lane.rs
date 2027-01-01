//! How the lane goes: both champions face to face, with who's stronger at each level between them.
//! They act out what to do about each other's abilities.

use super::{State, draft};
use super::kit::*;
use super::looks::{self, ALL, Ground, Look as Pic, Mood, OVER, PLAIN, REACH, Side};
use super::Moment;
use super::tip::{about, saying};
use crate::cards;
use crate::duels::{self, Answer, Tone};
use crate::engine::Look;
use crate::matchup::{Matchup, Verdict};
use crate::otel::span;
use crate::play::{self, Mark, Part, Who};
use crate::power::{self, Curve, Power, Spike};
use crate::statics::Statics;
use crate::words::What;
use rune::{Color, El, Pixels, col, el, row};

/// Under `FEW` a verdict says little; under `TOO_FEW` there's nothing to say.
pub const FEW: i64 = 100;
pub const TOO_FEW: i64 = 30;

pub fn percent(games: i64, wins: i64) -> String { format!("{:.1}%", 100.0 * wins as f64 / games.max(1) as f64) }

/// The word for a matchup and its colour.
pub fn verdict(m: Option<Matchup>) -> (&'static str, Color) {
    // Even, going by the champions, while these few games say otherwise: no word would be true.
    let torn = |m: &Matchup| m.verdict == Some(Verdict::Even) && (m.wins as f64 / m.games.max(1) as f64 - 0.5).abs() >= 0.04;
    match m {
        Some(m) if m.games >= FEW && !torn(&m) => match m.verdict { Some(Verdict::Good) => ("Good", good()), Some(Verdict::Hard) => ("Hard", bad()), _ => ("Even", ink()) },
        Some(m) if m.games >= TOO_FEW => ("Few games", dim()),
        _ => ("New matchup", dim()),
    }
}

/// The number under the word.
pub fn odds(m: Option<Matchup>) -> String {
    match m { Some(m) if m.games >= TOO_FEW => format!("{} of {}", percent(m.games, m.wins), thousands(m.games)), _ => "Too few games".into() }
}

/// You against the enemy laner over the levels, or against the average champion while nobody's known.
pub fn curve_of(champion: i64, enemy: i64, m: Option<Matchup>) -> Option<Curve> {
    Some(power::curve(power::power(champion)?, power::power(enemy), m.map_or(0.0, |m| m.edge())))
}

/// A colour as bytes.
pub fn bytes(c: Color) -> [u8; 3] { [c.r, c.g, c.b].map(|v| ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8) }

/// Green and high where you're stronger, red and low where they are, grey where it's even.
fn light_of(s: &State, c: &Curve, w: f32, h: f32, line: f32, fade: bool) -> El {
    let px = s.px.get();
    let (pw, ph) = ((w * px).round().max(1.0) as u32, (h * px).round().max(1.0) as u32);
    let look = Pic::Light { curve: c.iter().map(|v| v.to_bits()).collect(), w: pw, h: ph, line: (line * px * 1000.0) as u32, fade };
    let p = made(s, look, || Some(looks::light(&power::light(c), pw, ph, line * px, fade, [bytes(good()), bytes(bad()), [139, 145, 151]])));
    let e = el().size(pw as f32 / px, ph as f32 / px);
    match p { Some(p) => e.pixels(&p), None => e }
}

/// When you're strong, in the words for your lane.
pub fn advice(s: &State, c: &Curve) -> String { power::advice_in(c, draft::here(&s.view)) }

/// The curve small enough for a list.
pub fn spark(s: &State, c: &Curve, w: f32, h: f32) -> El {
    let say = advice(s, c);
    light_of(s, c, w, h, 2.0, false).role("img").label(say.clone()).help(say)
}

/// "level 6, level 9 and the first item"
fn jumps(p: &Power) -> String {
    let mut all = p.spikes.clone();
    all.sort_by(|a, b| a.at().total_cmp(&b.at()));
    let all: Vec<String> = all.iter().map(|j| match j { Spike::Level(n) => format!("level {n}"), Spike::Item(n) => format!("the {} item", ["first", "second", "third"][(*n as usize).clamp(1, 3) - 1]) }).collect();
    match all.split_last() { Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")), Some((last, _)) => last.clone(), None => String::new() }
}

/// The left of a picture up to `front`, in pieces: while it grows only its last piece is new, so only that is drawn again.
fn upto(s: &State, all: impl Fn() -> El, front: f32, h: f32) -> Vec<El> {
    let piece = 64.0 / s.px.get();
    (0..).map(|n| n as f32 * piece).take_while(|x| *x < front).map(|x| el().absolute(x, 0.0).size(piece.min(front - x), h).clip_corners([0.0; 4]).child(all().absolute(-x, 0.0))).collect()
}

/// The curve, and under it the minutes where it turns, with the levels unless the title has `named` them. The rest is on hover.
/// Less than all of it is `drawn` while it comes in, from the left.
fn graph(s: &State, st: &Statics, c: &Curve, (me, foe): (i64, i64), w: f32, high: f32, drawn: f32, named: bool, say: &str) -> El {
    const WIDE: f32 = 60.0;
    let l = power::light(c);
    let turns: Vec<_> = l.turns.iter().map(|&t| (t, (t as f32 - 1.0) / 17.0 * w, power::minute(t, draft::here(&s.view)))).collect();
    let timed = turns.iter().any(|t| t.2.is_some());
    let h = high - if turns.is_empty() { 0.0 } else { (if named { 0.0 } else { 17.5 }) + if timed { 17.5 } else { 0.0 } };
    let name = |c: i64| if c > 0 { st.champion(c) } else { "the average champion" };
    let front = w * drawn;
    let wave = if drawn < 1.0 { el().size(w, h).children(upto(s, || light_of(s, c, w, h, 3.0, true), front, h)) } else { light_of(s, c, w, h, 3.0, true) };
    let mut wave = wave.help(format!("{} against {}, level 1 to 18", name(me), name(foe))).help_row("Green means you're stronger, red means they are, grey means even");
    for (who, c) in [("You", me), ("They", foe)] { if let Some(p) = power::power(c) { wave = wave.help_row(format!("{who} jump with {}", jumps(p))) } }
    if timed { wave = wave.help_row("The minutes are about right for your lane in a usual game") }
    let mut e = el().size(w, high).role("img").label(say.to_string()).child(wave.absolute(0.0, 0.0));
    // Two turns close together still leave each other room for their words.
    let near = match turns[..] { [a, b] => (WIDE - (b.1 - a.1)).max(0.0) / 2.0, _ => 0.0 };
    for (i, &(t, x, minute)) in turns.iter().enumerate() {
        let from = 2.0 + power::at(&l.y, t as f32) * (h - 4.0) + 6.0;
        if x < front { e = e.children((0..).map(|n| from + n as f32 * 5.0).take_while(|y| *y < h + 3.0).map(|y| el().absolute(x - 0.8, y).size(1.6, 1.6).radius(0.8).fill(light()))) }
        let x = (x + if i == 0 { -near } else { near }).clamp(WIDE / 2.0, w - WIDE / 2.0);
        // Its words come with it.
        let seen = (front - x + WIDE / 2.0).min(WIDE);
        if seen <= 0.0 { continue }
        let words = |e: El| if seen < WIDE { el().absolute(x - WIDE / 2.0, 0.0).size(seen, high).clip_corners([0.0; 4]).child(el().absolute(WIDE / 2.0 - x, 0.0).size(w, high).child(e)) } else { e };
        e = e.child(words(col().absolute(x - WIDE / 2.0, h + 2.0).w(WIDE).items_center().children((!named).then(|| label(format!("Level {t}"), 14.0, 600.0, ink()).max_lines(1))).children(minute.map(|m| if named { label(format!("{m} min"), 13.5, 500.0, ink()) } else { label(format!("{m} min"), 12.5, 400.0, dim()) }.max_lines(1)))));
    }
    e
}

/// How high a lane is: it takes some of what a high window has to spare. In a full screen that's what the page under it leaves.
pub fn tall(room: Room, high: f32) -> f32 {
    match room { Room::Small => (high * 0.41).clamp(240.0, 310.0), Room::Half => (high * 0.38).clamp(280.0, 340.0), Room::Full => (high - 590.0).clamp(270.0, 340.0) }
}

/// How far down the light from the art reaches.
const GLOW: f32 = 430.0;

/// The page of a window `width` wide with the light on it from who stands left and right (0 is nobody).
fn ground(s: &State, width: f32, who: [i64; 2]) -> Ground {
    let px = s.px.get();
    Ground { page: bytes(theme().bg), w: (width * px).round().max(1.0) as u32, h: (GLOW * px).round() as u32, x: 0, lit: who.map(|c| if s.tones(c).is_some() { c } else { 0 }) }
}

/// That light, which reaches further down than the art does: under everything else on the page.
fn glow(s: &State, g: &Ground) -> Option<El> {
    if g.lit == [0; 2] { return None }
    let p = made(s, Pic::Glow(g.clone()), || Some(looks::glow(g, g.lit.map(|c| s.tones(c)))))?;
    Some(el().absolute(0.0, 0.0).size(g.w as f32 / s.px.get(), g.h as f32 / s.px.get()).pixels(&p))
}

/// A champion's art in one of its skins, running out into the page towards the middle and at the bottom, for a place `w` wide that starts at `x`.
/// `left` is the side it stands on. With `over` there's more of it on both sides: outside to lean with, inside to run out softly. The face stands in when the art couldn't be had.
/// It comes with its size, in whole pixels of the screen.
#[allow(clippy::too_many_arguments)]
fn portrait(s: &State, skin: i64, x: f32, w: f32, h: f32, left: bool, over: bool, mood: Mood, on: &Ground) -> Option<El> {
    let art = s.art(skin);
    // Only the light until then: a small face blown up to this size, and the art a moment later, looks broken.
    if art.is_none() && !s.artless(skin) { return None }
    let id = if art.is_some() { skin } else { -skin };
    let from = art.or_else(|| Some(s.image(s.view.statics.as_ref()?.champion_icon(skin / 1000)?)?.pixels().clone()))?;
    let px = s.px.get();
    let (all, before) = if over { (ALL, if left { OVER } else { REACH }) } else { (1.0, 0.0) };
    let (pw, ph) = ((w * all * px).round().max(1.0) as u32, (h * px).round().max(1.0) as u32);
    let ground = Ground { x: ((x - w * before) * px).round() as i32, ..on.clone() };
    let tones = ground.lit.map(|c| s.tones(c));
    let p = s.looks.borrow_mut().get(Pic::Portrait { skin: id, left, over, w: pw, h: ph, mood, ground: ground.clone() }, || raw(&from, |art| looks::portrait(art, pw, ph, left, over, mood, &ground, tones)))?;
    Some(el().size(pw as f32 / px, ph as f32 / px).pixels(&p))
}

/// The champion's own light and art, standing still at one side of the window.
fn stand(s: &State, skin: i64, width: f32, w: f32, h: f32, left: bool) -> El {
    s.art(skin);
    let (g, x) = (ground(s, width, if left { [skin, 0] } else { [0, skin] }), if left { 0.0 } else { ((width - w) * s.px.get()).round() / s.px.get() });
    // Locking in lights you up for a moment.
    let hit = s.beat(Moment::Lock).map_or(0, super::lit_up);
    el().absolute(0.0, 0.0).size(width, h).children(glow(s, &g)).children(portrait(s, skin, x, w, h, left, false, Mood { hit, ..PLAIN }, &g).map(|p| p.absolute(x, 0.0)))
}

/// A champion's seamless right-side splash art and ambient glow for full-bleed headers (such as a player page).
pub fn right_hero(s: &State, skin: i64, width: f32, high: f32) -> El {
    if skin <= 0 { return el().size(width, high) }
    let w = width * if width > 1000.0 { 0.46 } else { 0.56 };
    stand(s, skin, width, w, high, false)
}

/// A champion as a small picture on a card. `None` until its art is there.
pub fn poster(s: &State, skin: i64, cut: looks::Cut, w: f32, h: f32, lights: &[Light]) -> Option<El> { poster_on(s, skin, cut, w, h, card(), lights) }

/// The same on any other colour.
pub fn poster_on(s: &State, skin: i64, cut: looks::Cut, w: f32, h: f32, card: Color, lights: &[Light]) -> Option<El> {
    let px = s.px.get();
    let (pw, ph) = ((w * px).round().max(1.0) as u32, (h * px).round().max(1.0) as u32);
    let from = s.thumb(skin, pw > 340)?;
    let (card, lamps) = (bytes(card), lamps(px, lights));
    let p = made(s, Pic::Poster { skin, cut, w: pw, h: ph, card, lamps: lamps.clone() }, || raw(&from, |art| looks::poster(art, pw, ph, cut, card, &lamps)))?;
    Some(el().size(pw as f32 / px, ph as f32 / px).pixels(&p))
}

/// Colour that spills onto a card: where from, how far, whose, and how strong.
#[derive(Clone, Copy)]
pub struct Light { pub at: [f32; 2], pub reach: [f32; 2], pub colour: Color, pub seep: f32 }

fn lamps(px: f32, lights: &[Light]) -> Vec<looks::Lamp> {
    let two = |v: [f32; 2]| ((v[0] * px).round() as i32, (v[1] * px).round() as i32);
    lights.iter().map(|l| looks::Lamp { at: two(l.at), reach: two(l.reach), colour: bytes(l.colour), seep: (l.seep * 1000.0).round() as u32 }).collect()
}

/// A card `w` by `h` with light on it, which is a picture as far as it reaches. `e` is what lies on it.
pub fn spill(s: &State, e: El, [w, h]: [f32; 2], round: f32, lights: &[Light], edge: Option<Color>) -> El {
    let px = s.px.get();
    let whole = |v: f32| (v * px).round().max(1.0) as u32;
    let (all, ph, far) = (whole(w), whole(h), whole(lights.iter().map(|l| l.at[0] + l.reach[0]).fold(0.0, f32::max)));
    let (pw, line) = (far.min(all), px.floor().max(1.0) as u32);
    let (ground, lamps, colour) = (bytes(card()), lamps(px, lights), edge.map(bytes));
    let look = Pic::Card { w: pw, h: ph, all, round: whole(round), line, card: ground, lamps: lamps.clone(), edge: colour };
    let p = made(s, look, || Some(looks::card(pw, ph, all, whole(round), line, ground, &lamps, colour)));
    let e = e.w(w).h(h).radius(round).fill(card());
    let e = match edge { Some(c) => e.border(1.0, blend(card(), c, looks::EDGE)), None => e };
    let right = if pw == all { round } else { 0.0 };
    e.children(p.map(|p| el().absolute(0.0, 0.0).size(pw as f32 / px, ph as f32 / px).corners([round, right, right, round]).pixels(&p)))
}

/// Light around a picture `z` large, `rim` wide.
pub fn around(s: &State, z: f32, round: f32, rim: f32, colour: Color) -> Option<El> {
    let px = s.px.get();
    let [size, round, r] = [z, round, rim].map(|v| (v * px).round() as u32);
    let colour = bytes(colour);
    let p = made(s, Pic::Around { size, round, rim: r, colour }, || Some(looks::around(size, round, r, colour)))?;
    let all = (size + 2 * r) as f32 / px;
    Some(el().absolute(-rim, -rim).size(all, all).pixels(&p))
}

/// The ground of the keystone, shining in its tree's colour, for a rune `z` large. It's larger than that by `RIM` on each side.
pub fn halo(s: &State, z: f32, colour: Color) -> Option<El> {
    let px = s.px.get();
    let (size, rim) = ((z * px).round() as u32, (RIM * px).round() as u32);
    let colour = bytes(colour);
    let p = made(s, Pic::Halo { size, rim, colour }, || Some(looks::halo(size, rim, colour)))?;
    let all = (size + 2 * rim) as f32 / px;
    Some(el().size(all, all).pixels(&p))
}
pub const RIM: f32 = 20.0;

/// Your game's own art, for the strip of it over another page, `width` wide. Whoever's art isn't there yet is left out until it is.
pub fn strip(s: &State, skins: [i64; 2], width: f32, buttons: f32) -> Option<El> {
    let (px, page, w) = (s.px.get(), bytes(theme().bg), (width * s.px.get()).round().max(1.0) as u32);
    let look = |skins| Pic::Strip { skins, w, px: px.to_bits(), buttons: buttons.to_bits(), page };
    // Once it's made the arts can go.
    let have = s.looks.borrow().has(&look(skins));
    let arts = if have { [None, None] } else { skins.map(|k| if k > 0 { s.art(k) } else { None }) };
    let here = if have { skins } else { std::array::from_fn(|i| if arts[i].is_some() { skins[i] } else { 0 }) };
    let all = arts.each_ref().map(|a| a.as_ref().and_then(|p| raw(p, |(w, h, p)| (w, h, p.to_vec()))));
    let p = made(s, look(here), || Some(looks::strip(all.each_ref().map(|a| a.as_ref().map(|(w, h, p)| (*w, *h, &p[..]))), here.map(looks::face_in), w, px, buttons, page)))?;
    Some(el().size(w as f32 / px, ((looks::ABOVE + looks::STRIP + looks::BELOW) * px).round() / px).pixels(&p))
}

/// Darkens what's behind the window's buttons. Over a game those are on the strip.
pub fn corner(s: &State, width: f32) -> Option<El> {
    if s.up.get() == Some(true) { return None }
    let (px, page) = (s.px.get(), bytes(theme().bg));
    let (w, h) = ((210.0 * px).round() as u32, (super::BAR * px).round() as u32);
    let p = s.looks.borrow_mut().get(Pic::Corner { w, h, page }, || Some(looks::corner(w, h, page)))?;
    Some(el().absolute(width - w as f32 / px, 0.0).size(w as f32 / px, h as f32 / px).pixels(&p))
}

/// What the top of a screen says.
pub struct Top { pub say: String, pub under: El, pub left: El, pub right: El, pub curve: Option<Curve>, /** At the bottom, where you stand alone. */ pub foot: Option<El> }

/// Where things are in the top. One unit of `play` is `k` points, and the champions stand where their art is strongest.
struct Place { w: f32, h: f32, art: f32, pad: f32, k: f32, edge: f32, band: f32, roomy: bool }

impl Place {
    fn new(room: Room, w: f32, h: f32) -> Place {
        let roomy = room != Room::Small;
        let (art, k) = (w * if w > 1000.0 { 0.34 } else { 0.37 }, if roomy { 1.62 } else { 1.42 });
        Place { w, h, art, pad: if roomy { 28.0 } else { 16.0 }, k, edge: art * 0.44 / k, band: (h * 0.625).min(h - if roomy { 119.0 } else { 112.0 }), roomy }
    }
    fn stage(&self) -> f32 { self.w / self.k }
    fn home(&self, who: Who) -> f32 { if who == Who::Me { self.edge } else { self.stage() - self.edge } }
    /// `band` is the height they act at, clear of the words in a low window too. Low things stay out of the words, and high ones out of the curve.
    fn y(&self, y: f32) -> f32 { self.band + (y - play::Y) * self.k * if y > play::Y { 0.22 } else { 0.72 } }
    /// The left of something `w` wide at the outer edge, `x` further in.
    fn outer(&self, who: Who, w: f32, x: f32) -> f32 { if who == Who::Me { self.pad + x } else { self.w - self.pad - x - w } }
}

/// `say` is the top's words when they may name the levels; without it the curve's own words do.
fn chart(s: &State, st: &Statics, c: &Option<Curve>, who: (i64, i64), w: f32, h: f32, drawn: f32, say: Option<&str>) -> Option<El> {
    c.as_ref().filter(|_| h >= 54.0).map(|c| { let text = advice(s, c); graph(s, st, c, who, w, h, drawn, say.is_none_or(|s| s == text), &text) })
}
fn say_size(room: Room) -> f32 { if room == Room::Small { 21.0 } else { 26.0 } }

/// You alone: while you pick, and after that until it's clear who you're up against. `foe` is who the curve is against, or 0 for the average champion.
pub fn alone(s: &State, st: &Statics, room: Room, width: f32, high: f32, (me, foe): (i64, i64), t: Top) -> El {
    let (small, size, art_w) = (room == Room::Small, say_size(room), width * 0.42);
    let (pad, up) = if small { (16.0, 12.0) } else { (28.0, 20.0) };
    let words = col().gap(if small { 1.0 } else { 3.0 }).child(label(t.say.clone(), size, 600.0, ink()).max_lines(1)).child(t.under);
    let x = art_w * 0.9;
    let w = width - x - pad;
    // Between the words and what's at the bottom.
    let rest = high - up - size * 1.25 - 34.0 - if t.foot.is_some() { 62.0 } else { 14.0 };
    let graph = chart(s, st, &t.curve, (me, foe), w, rest.min(if width > 1000.0 { 130.0 } else { 180.0 }), 1.0, Some(&t.say));
    el().size(width, high).child(stand(s, s.worn(me), width, art_w, high, true))
        .child(col().absolute(x, up).size(w, high - up).gap(if small { 10.0 } else { 14.0 }).child(row().w_full().items_start().child(words).child(el().grow(1.0)).child(t.right)).children(graph))
        .children(t.foot.map(|f| row().absolute(x, high - 54.0).size(w, 40.0).items_center().child(f)))
        .child(row().absolute(pad, high - 58.0).size(art_w, 46.0).items_end().child(t.left))
}

/// A champion you look up: its art over half the window, when it's strong, and at the bottom what it can do.
pub fn study(s: &State, st: &Statics, room: Room, width: f32, high: f32, me: i64, t: Top) -> El {
    let (small, size) = (room == Room::Small, say_size(room));
    // In a small window the words have no room beside the window's buttons, so they start under them.
    let (pad, up) = if small { (16.0, 42.0) } else { (28.0, 20.0) };
    let (art_w, x) = (width * if width > 1000.0 { 0.5 } else { 0.6 }, width * if width > 1000.0 { 0.42 } else { 0.45 });
    let w = width - x - pad;
    let graph = chart(s, st, &t.curve, (me, 0), w, (high - up - size * 1.25 - 104.0).min(180.0), 1.0, Some(&t.say));
    let words = col().gap(if small { 1.0 } else { 3.0 }).child(label(t.say, size, 600.0, ink()).max_lines(1)).child(t.under);
    el().size(width, high).child(stand(s, s.worn(me), width, art_w, high, true)).children(corner(s, width))
        .child(col().absolute(x, up).size(w, high - up).gap(if small { 8.0 } else { 14.0 }).child(words).children(graph))
        .child(row().absolute(pad, high - 66.0).size(width - 2.0 * pad, 56.0).items_end().child(t.left).child(el().grow(1.0)).children(t.foot))
}

/// The passive and the four abilities, with what they do on hover.
pub fn kit(s: &State, st: &Statics, me: i64, z: f32) -> El {
    row().gap(if z < 40.0 { 7.0 } else { 10.0 }).children("PQWER".chars().map(|k| {
        let key = row().absolute(z - 13.0, z - 13.0).size(17.0, 17.0).radius(5.0).center().fill(light()).child(label(k.to_string(), 12.5, 600.0, theme().bg));
        let e = el().size(z + 4.0, z + 4.0).child(ability(s, st, me, k, z));
        about(if k != 'P' && drawn(s, st, me, k, z) { e.child(key) } else { e }, What::Ability(me, k), "kit", "")
    }).collect::<Vec<_>>())
}

/// Both champions face to face, with the lane between them.
pub fn face_off(s: &State, st: &Statics, room: Room, width: f32, high: f32, (me, foe): (i64, i64), top: impl FnOnce() -> Top) -> El {
    let small = room == Room::Small;
    let size = say_size(room);
    let at = Place::new(room, width, high);
    s.stage.set((at.stage(), at.edge));
    s.laid.borrow_mut().turn();
    let all = s.answers(me, foe);
    let now = all.get(s.answer.min(all.len().saturating_sub(1)));
    let p = s.loop_at.unwrap_or_else(|| now.map_or(0.0, play::still));
    let marks = now.map_or_else(|| [Who::Foe, Who::Me].map(|who| Mark::Champion { who, x: at.home(who), y: play::Y, size: 1.0, a: 1.0, stunned: false, flash: 0.0, dim: false }).to_vec(), |a| play::play(a, p, at.stage(), at.edge));
    // They step in from the side, and the curve is drawn once they stand there.
    let come = s.beat(Moment::Foe);
    let drawn = come.map_or(1.0, |t| 1.0 - (1.0 - ((t - 0.3) / 0.55).clamp(0.0, 1.0)).powi(2));
    // The names stand still while the curve comes in, so each of those drawings only makes the curve anew.
    let still = s.still("top", (width, high), || {
        let names = s.still("versus", (width, high), || {
            let t = top();
            el().absolute(0.0, 0.0).size(width, high)
                .child(col().absolute(0.0, 9.0).w(width).items_center().gap(1.0).child(label(t.say, size, 600.0, ink()).max_lines(1)).child(t.under))
                .child(row().absolute(at.pad, high - 69.0).size(width - 2.0 * at.pad, 60.0).items_end().child(t.left).child(el().grow(1.0)).child(t.right))
        });
        let curve = curve_of(me, foe, s.view.advice.versus.as_ref().and_then(|e| e.matchup));
        let (x, y) = (at.art * 0.86, if small { 56.0 } else { 61.0 });
        el().size(width, high)
            // Its ends lie over the soft inner sides of the portraits.
            .children(chart(s, st, &curve, (me, foe), width - 2.0 * x + 68.0, high - y - if small { 153.0 } else { 155.0 }, drawn, None).map(|g| g.absolute(((x - 34.0) * s.px.get()).round() / s.px.get(), y)))
            .child(names)
            .children((!all.is_empty()).then(|| s.still("words", (width, 0.0), || words(s, st, (me, foe), &all, small)).absolute(at.pad + 116.0, high - 6.0 - if small { 56.0 } else { 62.0 }).w(width - 2.0 * (at.pad + 116.0))))
    });
    el().size(width, high).child(behind(s, &at, me, foe, &marks, come).absolute(0.0, 0.0)).children(corner(s, width)).child(still.absolute(0.0, 0.0)).child(before(s, st, &at, me, foe, &marks, p).absolute(0.0, 0.0))
}

/// The answer being played, and the others in one quiet row: a press plays one, or the same again.
/// The longer tip for the matchup, where there is one, is on hover. In a bot lane the last one is for the other enemy.
fn words(s: &State, st: &Statics, (me, foe): (i64, i64), all: &[Answer], small: bool) -> El {
    let on = s.answer.min(all.len() - 1);
    let colour = |a: &Answer| match a.tone { Tone::In => good(), Tone::Out => bad(), _ => ink() };
    let a = &all[on];
    let main = button(col(), "answer", format!("{}. {}. Play again", a.head, a.say)).items_center().radius(6.0).hover_brightness(1.12).on_press(|s: &mut State| s.playing.0 = None)
        .child(label(a.head.clone(), if small { 23.0 } else { 27.0 }, 600.0, colour(a)).max_lines(1));
    let tip = s.view.advice.versus.as_ref().filter(|v| v.enemy == foe).and_then(|v| v.tip.clone());
    let main = match tip { Some(t) => saying(main, "how to play it", t), None => main.help(a.say.clone()) };
    let partner = s.view.advice.partner.and_then(|p| Some((p, duels::answers(me, p).into_iter().next()?)));
    // With one for the partner there's room for one more, so that's the next each time.
    let rest = (1..all.len()).map(|n| (on + n) % all.len()).take(if partner.is_some() { 1 } else { 9 }).collect::<Vec<_>>();
    let others = all.iter().enumerate().filter(|(i, _)| rest.contains(i)).map(|(i, x)| {
        button(row(), format!("answer-{i}"), format!("{}. {}", x.head, x.say)).items_center().gap(6.0).radius(5.0).opacity(0.85).hover_brightness(1.2).help(x.say.clone())
            .on_press(move |s: &mut State| (s.answer, s.news) = (i, s.news + 1)).child(ability(s, st, foe, x.theirs.key, 20.0)).child(label(x.head.clone(), 14.0, 500.0, colour(x)).max_lines(1))
    }).collect::<Vec<_>>();
    let partner = partner.map(|(p, x)| row().items_center().gap(6.0).opacity(0.85).child(face(s, p, 20.0)).child(label(x.head.clone(), 14.0, 500.0, colour(&x)).max_lines(1)).role("img").label(format!("{}: {}. {}", st.champion(p), x.head, x.say)).help(format!("{}: {}", st.champion(p), x.say)));
    col().items_center().child(main).child(row().h(24.0).mt(4.0).gap(18.0).items_center().children(others).children(partner))
}

/// Under the words: the champions, and the ground one of you can't stand on.
fn behind(s: &State, at: &Place, me: i64, foe: i64, marks: &[Mark], come: Option<f32>) -> El {
    // You in the skin you have on; League doesn't say theirs while you pick.
    let skin = [s.worn(me), foe * 1000];
    for c in skin { s.art(c); }
    let ground = ground(s, at.w, skin);
    let mut out = el().size(at.w, at.h).children(glow(s, &ground));
    let px = s.px.get();
    // How far they still have to come, and what's left of the light they land with.
    let (away, land) = come.map_or((0.0, 0.0), |t| ((1.0 - t / 0.26).max(0.0).powi(2) * at.art * 0.95, if t < 0.26 { 0.0 } else { (1.0 - (t - 0.26) / 0.32).max(0.0) }));
    let whole = |v: f32| (v * px).round() / px;
    let person = |who: Who, x: f32, y: f32, size: f32, a: f32, mood: Mood| {
        let mine = who == Who::Me;
        // They lean where they'd walk: a whole portrait crossing the window would be a lot to look at.
        let far = (x - at.home(who)) * at.k;
        let dx = (far.abs() * 0.36).min(at.art * (OVER - 0.03)).copysign(far);
        // In a few steps, as each size is a picture of its own. A large window leaves it out: those would take too much memory.
        let z = if at.w * px > 1300.0 { 1.0 } else { (size * 20.0).round() / 20.0 };
        let (ox, oy) = looks::anchor(mine);
        let (cx, cy) = (if mine { at.art * 0.4 } else { at.w - at.art * 0.4 } + dx, at.h * oy + (y - play::Y) * at.k * 0.30);
        let e = portrait(s, skin[!mine as usize], if mine { 0.0 } else { at.w - at.art * z }, at.art * z, at.h * z, mine, true, mood, &ground)?;
        // You feel it too.
        let cx = cx + if mine { -9.0 * land } else { away };
        // The art never comes loose from the top of the window.
        Some(e.absolute(whole(cx - ox * at.art * ALL * z), whole(cy - oy * at.h * z).min(0.0)).opacity(a.clamp(0.0, 1.0)))
    };
    for m in marks {
        if let Mark::Champion { who, x, y, size, a, stunned, flash, dim } = *m {
            let flash = if who == Who::Foe { flash.max(land) } else { flash };
            let hit = if flash > 0.6 { 2 } else if flash > 0.2 { 1 } else { 0 };
            out = out.children(person(who, x, y, size, a, Mood { stunned, dim, hit }));
        }
    }
    if land > 0.0 { let r = at.art * 0.42; out = out.children(made(s, Pic::Bloom, || Some(looks::bloom())).and_then(|p| laid(s, &p, [at.w - at.art * 0.4 - r, at.band - r, 2.0 * r, 2.0 * r], 0.5 * land))) }
    for m in marks {
        out = match *m {
            // Over the real one, or that would hide it.
            Mark::Ghost { who, x, y, a } => out.children(person(who, x, y, 1.0, a * 0.5, PLAIN)),
            Mark::Zone { from, to, bad, a } => {
                let side = if from <= 1.0 { Side::Left } else if to >= at.stage() - 1.0 { Side::Right } else { Side::Middle };
                out.children(made(s, Pic::Ground { side, bad }, || Some(looks::ground(side, bad))).and_then(|p| laid(s, &p, [from * at.k, at.band - at.h * 0.36, (to - from) * at.k, at.h * 0.70], a)))
            }
            _ => out,
        };
    }
    out
}

pub fn made(s: &State, look: Pic, make: impl FnOnce() -> Option<looks::Picture>) -> Option<Pixels> { s.looks.borrow_mut().get(look, || { let _sp = span("ui.look"); make() }) }

/// Reads a picture without copying it, where Rune still has it as it was given.
pub fn raw<R>(p: &Pixels, f: impl Fn((u32, u32, &[u8])) -> R) -> Option<R> { p.with_rgba(|w, h, p| f((w, h, p))).or_else(|| p.to_rgba().map(|(w, h, p)| f((w, h, &p)))) }

/// A picture that's another size or fainter in every drawing, at `[x, y, w, h]`. It's made for that one: Rune takes ten times as long to stretch it.
fn laid(s: &State, p: &Pixels, [x, y, w, h]: [f32; 4], a: f32) -> Option<El> {
    let px = s.px.get();
    // From its first whole pixel to its last, as Rune would place it.
    let edge = |v: f32| (v * px).round();
    let (x, y, w, h) = (edge(x), edge(y), (edge(x + w) - edge(x)).max(1.0), (edge(y + h) - edge(y)).max(1.0));
    // In steps like the rest of the lane, so a fade keeps its picture from one drawing to the next.
    let a = (a.clamp(0.0, 1.0) * 32.0).round() as u32 * 8;
    if a == 0 { return None }
    let p = s.laid.borrow_mut().get((p.id(), w as u32, h as u32, a), || raw(p, |p| looks::sized(p, w as u32, h as u32, a)))?;
    Some(el().absolute(x / px, y / px).size(w / px, h / px).pixels(&p))
}

/// Over the words: abilities on the move, and what each side still has.
fn before(s: &State, st: &Statics, at: &Place, me: i64, foe: i64, marks: &[Mark], p: f32) -> El {
    let champion = |who: Who| if who == Who::Me { me } else { foe };
    let square = |x: f32, y: f32, z: f32| el().absolute(x - z / 2.0, y - z / 2.0).size(z, z);
    let bloom = |x: f32, y: f32, r: f32, a: f32| made(s, Pic::Bloom, || Some(looks::bloom())).and_then(|p| laid(s, &p, [x - r, y - r, 2.0 * r, 2.0 * r], a));
    let soft = |who: Who, key: char, part: Part| {
        let path = path(s, st, champion(who), key)?;
        let icon = s.sized(path.clone(), 0)?;
        made(s, Pic::Soft(path, part), || raw(&icon, |i| looks::soft(i, part)))
    };
    let letter = |key: char, x: f32, y: f32, z: f32| (key != 'P').then(|| row().absolute(x - z / 2.0, y - z / 2.0).size(z, z).radius(z * 0.24).center().fill(light()).child(label(key.to_string(), z * 0.76, 600.0, theme().bg)));
    let base = at.h - 9.0;
    let mut out = el().size(at.w, at.h);
    for m in marks {
        out = match *m {
            Mark::Burst { x, y, a } => out.children(bloom(x * at.k, at.y(y), (74.0 - 40.0 * a) * at.k * 0.8, 0.75 * a)),
            Mark::Shot { x, y, turn, a } => out.children(made(s, Pic::Streak, || Some(looks::streak())).map(|p| {
                let e = el().absolute(x * at.k - 46.0, at.y(y) - 4.0).size(60.0, 8.0).pixels(&p).opacity(a);
                if turn == 0.0 { e } else { e.origin(46.0 / 60.0, 0.5).rotate(turn) }
            })),
            Mark::Spell { who, key, x, y, size, turn, a, part, bare, tiny } => {
                let (x, y, z) = (x * at.k, at.y(y), size * at.k * if tiny { 1.15 } else { 1.12 });
                if z < 3.0 { continue }
                let pic = soft(who, key, part).and_then(|p| if turn == 0.0 { laid(s, &p, [x - z / 2.0, y - z / 2.0, z, z], a) } else { Some(square(x, y, z).pixels(&p).opacity(a).rotate(turn)) });
                out.children(pic).children(letter(key, x + z * 0.34, y + z * 0.34, 17.0).filter(|_| !bare && size > 26.0))
            }
            Mark::Ready { who, key, second, on, held, used, secs, left, fill } => {
                const Z: f32 = 30.0;
                if on {
                    // While it's on, it's on them.
                    let lean = marks.iter().find_map(|m| match m { Mark::Champion { who: w, x, .. } if *w == who => Some(x - at.home(who)), _ => None }).unwrap_or(0.0);
                    let x = (at.home(who) + if who == Who::Me { 6.0 } else { -6.0 } + lean * 0.36) * at.k;
                    let z = 62.0 * (1.0 + 0.04 * (p * 60.0).sin()) * if at.roomy { 1.15 } else { 1.0 };
                    out = out.children(soft(who, key, Part::Whole).and_then(|p| laid(s, &p, [x - z / 2.0, at.band - z / 2.0, z, z], 0.88 * (1.0 - 0.45 * (1.0 - left)))));
                }
                let c = champion(who);
                let px = pixels(s, Z);
                let icon = path(s, st, c, key).and_then(|p| Some((s.sized(p.clone(), px)?, p)));
                let named = icon.is_none(); // The letter stands in for the icon.
                let grey = icon.filter(|_| used).and_then(|(i, path)| made(s, Pic::Used(path, px), || raw(&i, looks::used)));
                let pic = match grey { Some(p) => el().size(px as f32 / s.px.get(), px as f32 / s.px.get()).radius(round(Z)).pixels(&p), None if named && secs > 0 => el().size(Z, Z).fill(theme().control_off), None => ability(s, st, c, key, Z) };
                let mut e = el().size(Z, Z).child(el().size(Z, Z).clip_rounded(round(Z)).child(pic.opacity(if used { 0.75 } else if held { 0.5 } else { 1.0 })).children(fill.map(|f| el().absolute(0.0, 0.0).size(Z, Z * (1.0 - f)).fill(Color::BLACK.alpha(0.72)))));
                if secs > 0 { e = e.child(row().absolute(0.0, 0.0).size(Z, Z).center().child(label(secs.to_string(), Z * 0.52, 600.0, Color::WHITE))) }
                else if held { for x in [9.0, 17.0] { e = e.child(el().absolute(x, 8.0).size(4.0, 14.0).fill(Color::WHITE)) } }
                else if !named { e = e.children(letter(key, Z * 0.86, Z * 0.86, 14.0)) }
                let place = match (who, second) { (Who::Foe, _) => "theirs", (_, false) => "yours", _ => "yours too" };
                out.child(about(e, What::Ability(c, key), place, "").absolute(at.outer(who, Z, if second { 38.0 } else { 0.0 }), base - if at.roomy { 83.0 } else { 77.0 }))
            }
            Mark::Casting { full } => {
                let w = if at.roomy { 56.0 } else { 44.0 } * full;
                out.child(el().absolute(at.outer(Who::Foe, w, 0.0), base - if at.roomy { 91.0 } else { 85.0 }).size(w, 3.0).radius(1.5).fill(Color::WHITE))
            }
            _ => out,
        };
    }
    out
}

/// One champion's art at the top of a screen that isn't about a lane yet, in the skin given; 0 is nobody.
pub fn stage(s: &State, width: f32, high: f32, skin: i64) -> El {
    let e = el().size(width, high);
    // A wide window has no need for all of it, and less of it is cut off then.
    if skin > 0 { e.child(stand(s, skin, width, width * if width >= 1200.0 { 0.56 } else { 0.78 }, high, false)).children(corner(s, width)) } else { e }
}

/// The same behind a heading.
pub fn hero(s: &State, room: Room, width: f32, high: f32, skin: i64, say: &str, under: El) -> El {
    let small = room == Room::Small;
    let (pad, h) = (if small { 16.0 } else { 28.0 }, if skin == 0 { 150.0 } else { high });
    // About to be banned: they go dark. Rune's own drawing without the GPU has no grey.
    let back = if s.arm.is_some_and(|a| a.act == crate::draft::Act::Ban) { el().size(width, h).child(stage(s, width, h, skin).absolute(0.0, 0.0).opacity(0.5)) } else { stage(s, width, h, skin) };
    back.child(col().absolute(pad, 0.0).size(width - 2.0 * pad, h - 12.0).justify_end().gap(3.0).child(label(say, if small { 26.0 } else { 32.0 }, 600.0, ink()).max_lines(1)).child(under))
}

/// The enemy laner's name, which opens them, and who comes with them.
/// `under` stands in the partner's place under the name: the scouting pill while in game.
pub fn foe_name(s: &State, st: &Statics, enemy: i64, room: Room, under: Option<El>) -> El {
    let lane = draft::here(&s.view).to_string();
    let name = button(row(), "foe", st.champion(enemy)).on_press(move |s: &mut State| s.browse(enemy, &lane, 0)).child(label(st.champion(enemy), name_size(room), 600.0, ink()).max_lines(1).group_color(accent()));
    col().items_end().gap(0.0).child(name).child(under.unwrap_or_else(|| partner(s, st, "With").unwrap_or_else(|| el().h(17.0))))
}

/// The other one you face in a bot lane, once that's clear.
pub fn partner(s: &State, st: &Statics, say: &str) -> Option<El> {
    let p = s.view.advice.partner?;
    Some(row().h(17.0).items_center().gap(5.0).child(label(say, 13.0, 400.0, dim())).child(face(s, p, 17.0)).child(label(st.champion(p), 13.0, 500.0, ink()).max_lines(1)))
}

pub fn name_size(room: Room) -> f32 { if room == Room::Small { 21.0 } else { 27.0 } }

/// The enemy with the outline: the one in your lane, or while that isn't clear the likeliest. 0 is nobody.
pub fn ringed(s: &State) -> i64 { if s.enemy() > 0 { s.enemy() } else { s.view.advice.chances.first().map_or(0, |c| c.0) } }

/// The outline of whoever matters most in a row. On a new one it closes in as they land.
pub fn ring(s: &State, e: El, new: bool) -> El {
    let r = s.beat(Moment::Pick).filter(|_| new).map_or(1.0, |t| ease((t - 0.1) / 0.3));
    e.outline(1.5, 1.5 + 8.0 * (1.0 - r), accent().alpha(0.8 * r))
}

fn ease(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3) }

/// When a face that comes in is at its largest and brightest, in seconds.
const HITS: f32 = 0.187;

/// How large someone who has just locked in is drawn `t` seconds later, how solid, and how much light is on them. A teammate who hovered first was `there`.
fn landing(t: f32, there: bool) -> (f32, f32, f32) {
    let (up, down) = ((t / HITS).clamp(0.0, 1.0), ((t - HITS) / (0.34 - HITS)).clamp(0.0, 1.0));
    let from = if there { 1.0 } else { 0.55 };
    (from + (1.14 - from) * ease(up) - 0.14 * down, if there { 1.0 } else { (2.0 * up).min(1.0) }, 0.28 * up * (1.0 - down))
}

/// What a team's count of `n` says and how large, `t` seconds into a pick: what it `was` until the face lands, then the new one with a bump if it went up.
pub fn counted(t: Option<f32>, n: usize, was: usize) -> (usize, f32) {
    match t {
        Some(t) if n != was && t < HITS => (was, 1.0),
        Some(t) if n > was => (n, 1.0 + 0.4 * (1.0 - ((t - HITS) / (0.4 - HITS)).min(1.0)).powi(2)),
        _ => (n, 1.0),
    }
}

/// Somebody who hasn't picked: it's five against five from the start.
pub fn empty(s: &State, z: f32) -> El {
    let z = pixels(s, z) as f32 / s.px.get();
    row().size(z, z).radius(round(z)).center().fill(ink().alpha(0.07)).help("Not picked yet").child(label("?", z / 2.0, 600.0, dim().alpha(0.75)))
}

/// Champions `z` large in a row, with 0 for an empty place. While a pick comes in, those who `were` there move to their new places and whoever is new lands in theirs, on the question mark that was there.
pub fn seats(s: &State, z: f32, gap: f32, all: Vec<(i64, El)>, were: &[i64]) -> El {
    let Some(t) = s.beat(Moment::Pick) else { return row().items_center().gap(gap).children(all.into_iter().map(|a| a.1).collect::<Vec<_>>()) };
    let (step, far) = (pixels(s, z) as f32 / s.px.get() + gap, ease(t / 0.22));
    let between = |from: f32, to: f32| from + (to - from) * far;
    // A row that was empty has nothing to push aside.
    let wide = between(if were.is_empty() { all.len() } else { were.len() } as f32, all.len() as f32) * step - gap;
    let (mut under, mut over) = (vec![], vec![]);
    for (i, (c, e)) in all.into_iter().enumerate() {
        if c == 0 { under.insert(0, e.absolute(i as f32 * step, 0.0)); continue }
        if were.get(i) == Some(&0) && t < 0.2 { under.insert(0, empty(s, z).absolute(i as f32 * step, 0.0).opacity(1.0 - t / 0.2)) }
        let from = were.iter().position(|w| *w == c);
        let e = e.absolute(from.map_or(i as f32, |f| between(f as f32, i as f32)) * step, 0.0);
        if !s.was.fresh.contains(&c) { under.push(e); continue }
        let (size, seen, light) = landing(t, from.is_some());
        over.push(e.child(el().absolute(0.0, 0.0).size(z, z).radius(round(z)).fill(Color::WHITE.alpha(light))).scale(size).opacity(seen));
    }
    el().size(wide, z).children(under).children(over)
}

/// The enemies, to say which one is in your lane. While that isn't clear the likeliest has the outline, and the hover
/// tells each one's chance. After that it tells which ability of theirs to respect. `gap` is what's between two of them,
/// and with `five` those who haven't picked have their places too.
pub fn foes(s: &State, size: f32, gap: f32, five: bool) -> Option<El> {
    let (a, browsing) = (&s.view.advice, s.view.look == Look::Browse);
    let st = s.view.statics.as_deref().filter(|_| (five || !a.enemies.is_empty()) && s.view.mode == "ranked")?;
    let sure = a.versus.is_some();
    let jungle = draft::here(&s.view) == "jungle";
    let ask = browsing.then_some("Against");
    let role = if jungle { "their jungler" } else { "in your lane" };
    let mine = ringed(s);
    let there = |all: &[i64]| all.iter().copied().filter(|c| five || *c != 0).take(5).collect::<Vec<_>>();
    let faces = there(&if five { theirs(s).to_vec() } else { a.enemies.clone() }).into_iter().map(|c| {
        if c == 0 { return (c, empty(s, size)) }
        let chance = a.chances.iter().find(|x| x.0 == c && !sure).map(|x| format!("{:.0}% {role}", x.1 * 100.0));
        let pic = match chance { Some(say) => bare(s, c, size).help_row(say), None => face(s, c, size) };
        let e = button(row(), format!("foe-{c}"), if sure { st.champion(c).into() } else { format!("{} is {role}", st.champion(c)) }).h(size).radius(round(size)).items_center().hover_brightness(1.2).on_press(move |s: &mut State| s.choose_enemy(c)).child(pic);
        let e = if c == mine { ring(s, e, s.was.ring != c) } else if a.partner == Some(c) { e.outline(1.0, 1.5, dim()).help("In your lane too") } else { e };
        (c, match cards::respect(c).filter(|_| sure && !browsing) { Some(k) => about(e, What::Ability(c, k), "team", "Watch for this in fights"), None => e })
    }).collect::<Vec<_>>();
    Some(row().items_center().gap(gap).children(ask.map(|a| label(a, 13.5, 400.0, dim()).max_lines(1).mr(2.0))).child(seats(s, size, gap, faces, &there(&s.was.theirs))))
}

/// The enemies by their places, from top to support; 0 hasn't picked. Before it's known who plays where they stand as they came.
pub fn theirs(s: &State) -> [i64; 5] {
    let all = &s.view.advice.enemies;
    let Some(lanes) = s.view.lanes.as_deref() else { return std::array::from_fn(|i| all.get(i).copied().unwrap_or(0)) };
    crate::draft::seats(all, crate::draft::lane(draft::here(&s.view)).filter(|_| s.enemy() > 0).map(|l| (s.enemy(), l)), lanes)
}

/// Whom this champion doesn't want to see in its lane.
pub fn fears(s: &State, me: i64, n: usize) -> Vec<i64> {
    let hard: Vec<i64> = draft::hard(s, me, n).into_iter().map(|h| h.0).collect();
    if !hard.is_empty() { return hard }
    let blind = s.view.advice.choices.iter().find(|c| c.0.champion == me).and_then(|c| c.0.blind.as_ref()).or_else(|| s.view.ready.iter().find(|r| r.0 == me).and_then(|r| r.2.as_ref()));
    blind.map_or(vec![], |b| b.fears.iter().copied().take(n).collect())
}

/// The same in one line `wide` at most, with how many of those games are won. The faces are `z` large.
pub fn hardest(s: &State, me: i64, z: f32, wide: f32) -> Option<El> {
    let gap = if z < 34.0 { 10.0 } else { 16.0 };
    let all = draft::hard(s, me, (((wide - 72.0) / (z + 46.0 + gap)) as usize).min(4));
    if all.is_empty() { return None }
    Some(row().items_center().gap(gap).child(label("Hard into", 13.5, 400.0, dim()).max_lines(1)).children(all.iter().map(|&(c, games, wins)| row().items_center().gap(7.0).child(face(s, c, z).help_row(format!("{} games against you", thousands(games)))).child(label(percent(games, wins), 14.0, 600.0, ink()))).collect::<Vec<_>>()))
}

fn path(s: &State, st: &Statics, champion: i64, key: char) -> Option<String> { st.ability(champion, key).or_else(|| s.told(What::Ability(champion, key))?.icon.clone()) }

/// Whether an ability's icon is there, for one this large.
pub fn drawn(s: &State, st: &Statics, champion: i64, key: char, size: f32) -> bool { path(s, st, champion, key).is_some_and(|p| there(s, p, size)) }

/// An ability's icon, or its key until that's there.
pub fn ability(s: &State, st: &Statics, champion: i64, key: char, size: f32) -> El {
    match path(s, st, champion, key).filter(|p| there(s, p.clone(), size)) {
        Some(p) => pic(s, Some(p), size, round(size)),
        None => row().size(size, size).radius(round(size)).center().fill(theme().control_off).child(label(key.to_string(), size * 0.55, 600.0, ink())),
    }
}
