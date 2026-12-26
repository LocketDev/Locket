//! How the lane goes: both champions face to face, with who's stronger at each level between them.
//! They act out what to do about each other's abilities.

use super::{State, draft};
use super::kit::*;
use super::looks::{self, Look as Pic, Mood, OVER, PLAIN, Side};
use super::tip::{about, saying};
use crate::cards;
use crate::draft::MAYBE;
use crate::duels::{self, Answer, Tone};
use crate::engine::Look;
use crate::matchup::{Matchup, Verdict};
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

/// The curve, and under it the levels where it turns, the same ones as in the sentence. The rest is on hover.
fn graph(s: &State, st: &Statics, c: &Curve, (me, foe): (i64, i64), w: f32, high: f32) -> El {
    const WIDE: f32 = 60.0;
    let l = power::light(c);
    let turns: Vec<_> = l.turns.iter().map(|&t| (t, (t as f32 - 1.0) / 17.0 * w, power::minute(t, draft::here(&s.view)))).collect();
    let timed = turns.iter().any(|t| t.2.is_some());
    let h = high - if turns.is_empty() { 0.0 } else if timed { 35.0 } else { 20.0 };
    let name = |c: i64| if c > 0 { st.champion(c) } else { "the average champion" };
    let mut wave = light_of(s, c, w, h, 3.0, true).help(format!("{} against {}, level 1 to 18", name(me), name(foe))).help_row("Green means you're stronger, red means they are, grey means even");
    for (who, c) in [("You", me), ("They", foe)] { if let Some(p) = power::power(c) { wave = wave.help_row(format!("{who} jump with {}", jumps(p))) } }
    if timed { wave = wave.help_row("The minutes are about right for your lane in a usual game") }
    let mut e = el().size(w, high).role("img").label(advice(s, c)).child(wave.absolute(0.0, 0.0));
    // Two turns close together still leave each other room for their words.
    let near = match turns[..] { [a, b] => (WIDE - (b.1 - a.1)).max(0.0) / 2.0, _ => 0.0 };
    for (i, &(t, x, minute)) in turns.iter().enumerate() {
        let from = 2.0 + power::at(&l.y, t as f32) * (h - 4.0) + 6.0;
        e = e.children((0..).map(|n| from + n as f32 * 5.0).take_while(|y| *y < h + 3.0).map(|y| el().absolute(x - 0.8, y).size(1.6, 1.6).radius(0.8).fill(light())));
        let x = (x + if i == 0 { -near } else { near }).clamp(WIDE / 2.0, w - WIDE / 2.0);
        e = e.child(col().absolute(x - WIDE / 2.0, h + 2.0).w(WIDE).items_center().child(label(format!("Level {t}"), 14.0, 600.0, ink()).max_lines(1)).children(minute.map(|m| label(format!("{m} min"), 12.5, 400.0, dim()).max_lines(1))));
    }
    e
}

/// How high a lane is: it takes some of what a high window has to spare.
pub fn tall(room: Room, high: f32) -> f32 {
    match room { Room::Small => (high * 0.41).clamp(240.0, 310.0), Room::Half => (high * 0.38).clamp(280.0, 340.0), Room::Full => (high * 0.42).clamp(280.0, 340.0) }
}

/// A champion's art that runs out into the page towards the middle and at the bottom, for a place `w` wide. `left` is the side it stands on.
/// There's more of it outside that place. The face stands in when the art takes long. It comes with its size, in whole pixels of the screen.
fn portrait(s: &State, champion: i64, w: f32, h: f32, left: bool, mood: Mood) -> Option<El> {
    let art = s.art(champion);
    if art.is_none() && s.soon(champion) { return None }
    let id = if art.is_some() { champion } else { -champion };
    let from = art.or_else(|| Some(s.image(s.view.statics.as_ref()?.champion_icon(champion)?)?.pixels().clone()))?;
    let px = s.px.get();
    let (pw, ph) = ((w * (1.0 + OVER) * px).round().max(1.0) as u32, (h * px).round().max(1.0) as u32);
    let page = bytes(theme().bg);
    let p = s.looks.borrow_mut().get(Pic::Portrait { champion: id, left, w: pw, h: ph, mood, page }, || from.to_rgba().map(|(w, h, p)| looks::portrait((w, h, &p), pw, ph, left, mood, page)))?;
    Some(el().size(pw as f32 / px, ph as f32 / px).pixels(&p))
}

/// The same, standing still in a place of its own.
fn stand(s: &State, champion: i64, w: f32, h: f32, left: bool) -> El {
    el().size(w, h).children(portrait(s, champion, w, h, left, PLAIN).map(|p| p.absolute(if left { -w * OVER } else { 0.0 }, 0.0)))
}

/// Darkens the art behind the window's buttons.
fn corner(s: &State, width: f32) -> Option<El> {
    let (px, page) = (s.px.get(), bytes(theme().bg));
    let (w, h) = ((320.0 * px).round() as u32, (super::BAR * px).round() as u32);
    let p = s.looks.borrow_mut().get(Pic::Corner { w, h, page }, || Some(looks::corner(w, h, page)))?;
    Some(el().absolute(width - w as f32 / px, 0.0).size(w as f32 / px, h as f32 / px).pixels(&p))
}

/// What the top of a screen says.
pub struct Top { pub say: String, pub under: El, pub left: El, pub right: El, pub curve: Option<Curve>, /** At the bottom, where you stand alone. */ pub foot: Option<El>, /** A row right above that. */ pub over: Option<El> }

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

fn chart(s: &State, st: &Statics, c: &Option<Curve>, who: (i64, i64), w: f32, h: f32) -> Option<El> { c.as_ref().filter(|_| h >= 54.0).map(|c| graph(s, st, c, who, w, h)) }
fn say_size(room: Room) -> f32 { if room == Room::Small { 21.0 } else { 26.0 } }

/// From one row at the bottom to the next.
const ABOVE: f32 = 37.0;

/// You alone: while you pick, and after that until it's clear who you're up against. `foe` is who the curve is against, or 0 for the average champion.
pub fn alone(s: &State, st: &Statics, room: Room, width: f32, high: f32, (me, foe): (i64, i64), t: Top) -> El {
    let (small, size, art_w) = (room == Room::Small, say_size(room), width * 0.42);
    let (pad, up) = if small { (16.0, 12.0) } else { (28.0, 20.0) };
    let words = col().gap(if small { 1.0 } else { 3.0 }).child(label(t.say, size, 600.0, ink()).max_lines(1)).child(t.under);
    let x = art_w * 0.9;
    let w = width - x - pad;
    // Between the words and what's at the bottom.
    let rest = high - up - size * 1.25 - 34.0 - if t.foot.is_some() { 62.0 } else { 14.0 } - if t.over.is_some() { ABOVE } else { 0.0 };
    let graph = chart(s, st, &t.curve, (me, foe), w, rest.min(if width > 1000.0 { 130.0 } else { 180.0 }));
    el().size(width, high).child(stand(s, me, art_w, high, true).absolute(0.0, 0.0))
        .child(col().absolute(x, up).size(w, high - up).gap(if small { 10.0 } else { 14.0 }).child(row().w_full().items_start().child(words).child(el().grow(1.0)).child(t.right)).children(graph))
        .children(t.over.map(|f| row().absolute(x, high - 54.0 - ABOVE).size(w, 40.0).items_center().child(f)))
        .children(t.foot.map(|f| row().absolute(x, high - 54.0).size(w, 40.0).items_center().child(f)))
        .child(row().absolute(pad, high - 58.0).size(art_w, 46.0).items_end().child(t.left))
}

/// Both champions face to face, with the lane between them.
pub fn face_off(s: &State, st: &Statics, room: Room, width: f32, high: f32, (me, foe): (i64, i64), top: impl FnOnce() -> Top) -> El {
    let small = room == Room::Small;
    let size = say_size(room);
    let at = Place::new(room, width, high);
    let all = s.answers(me, foe);
    let now = all.get(s.answer.min(all.len().saturating_sub(1)));
    let p = s.loop_at.unwrap_or_else(|| now.map_or(0.0, play::still));
    let marks = now.map_or_else(|| [Who::Foe, Who::Me].map(|who| Mark::Champion { who, x: at.home(who), y: play::Y, size: 1.0, a: 1.0, stunned: false, flash: 0.0, dim: false }).to_vec(), |a| play::play(a, p, at.stage(), at.edge));
    let still = s.still("top", (width, high), || {
        let t = top();
        let (x, y) = (at.art * 0.86, if small { 56.0 } else { 61.0 });
        el().size(width, high)
            // Its ends lie over the soft inner sides of the portraits.
            .children(chart(s, st, &t.curve, (me, foe), width - 2.0 * x + 68.0, high - y - if small { 153.0 } else { 155.0 }).map(|g| g.absolute(((x - 34.0) * s.px.get()).round() / s.px.get(), y)))
            .child(col().absolute(0.0, 9.0).w(width).items_center().gap(1.0).child(label(t.say, size, 600.0, ink()).max_lines(1)).child(t.under))
            .child(row().absolute(at.pad, high - 69.0).size(width - 2.0 * at.pad, 60.0).items_end().child(t.left).child(el().grow(1.0)).child(t.right))
            .children((!all.is_empty()).then(|| words(s, st, (me, foe), &all, small).absolute(at.pad + 116.0, high - 6.0 - if small { 74.0 } else { 80.0 }).w(width - 2.0 * (at.pad + 116.0))))
    });
    el().size(width, high).child(behind(s, &at, me, foe, &marks).absolute(0.0, 0.0)).children(corner(s, width)).child(still.absolute(0.0, 0.0)).child(before(s, st, &at, me, foe, &marks, p).absolute(0.0, 0.0))
}

/// The answer being played, and the others in one quiet row: a press plays one, or the same again.
/// The longer tip for the matchup, where there is one, is on hover. In a bot lane the last one is for the other enemy.
fn words(s: &State, st: &Statics, (me, foe): (i64, i64), all: &[Answer], small: bool) -> El {
    let on = s.answer.min(all.len() - 1);
    let colour = |a: &Answer| match a.tone { Tone::In => good(), Tone::Out => bad(), _ => ink() };
    let a = &all[on];
    let main = button(col(), "answer", format!("{}. {}. Play again", a.head, a.say)).items_center().radius(6.0).hover_brightness(1.12).on_press(|s: &mut State| s.playing.0 = None)
        .child(label(a.head.clone(), if small { 23.0 } else { 27.0 }, 600.0, colour(a)).max_lines(1)).child(label(a.say.clone(), 14.0, 500.0, rune::oklch(0.85, 0.005, 265.0)).max_lines(1));
    let tip = s.view.advice.versus.as_ref().filter(|v| v.enemy == foe).and_then(|v| v.tip.clone());
    let main = match tip { Some(t) => saying(main, "how to play it", t), None => main };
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
fn behind(s: &State, at: &Place, me: i64, foe: i64, marks: &[Mark]) -> El {
    let mut out = el().size(at.w, at.h);
    let px = s.px.get();
    let whole = |v: f32| (v * px).round() / px;
    let person = |who: Who, x: f32, y: f32, size: f32, a: f32, mood: Mood| {
        let mine = who == Who::Me;
        // They lean where they'd walk: a whole portrait crossing the window would be a lot to look at.
        let far = (x - at.home(who)) * at.k;
        let dx = (far.abs() * 0.36).min(at.art * (OVER - 0.03)).copysign(far);
        // In a few steps, as each size is a picture of its own. A large window leaves it out: those would take too much memory.
        let z = if at.w * px > 1300.0 { 1.0 } else { (size * 30.0).round() / 30.0 };
        let (ox, oy) = looks::anchor(mine);
        let (cx, cy) = (if mine { at.art * 0.4 } else { at.w - at.art * 0.4 } + dx, at.h * oy + (y - play::Y) * at.k * 0.30);
        let e = portrait(s, if mine { me } else { foe }, at.art * z, at.h * z, mine, mood)?;
        // The art never comes loose from the top of the window.
        Some(e.absolute(whole(cx - ox * at.art * (1.0 + OVER) * z), whole(cy - oy * at.h * z).min(0.0)).opacity(a.clamp(0.0, 1.0)))
    };
    for m in marks {
        if let Mark::Champion { who, x, y, size, a, stunned, flash, dim } = *m {
            let hit = if flash > 0.6 { 2 } else if flash > 0.2 { 1 } else { 0 };
            out = out.children(person(who, x, y, size, a, Mood { stunned, dim, hit }));
        }
    }
    for m in marks {
        out = match *m {
            // Over the real one, or that would hide it.
            Mark::Ghost { who, x, y, a } => out.children(person(who, x, y, 1.0, a * 0.5, PLAIN)),
            Mark::Zone { from, to, bad, a } => {
                let side = if from <= 1.0 { Side::Left } else if to >= at.stage() - 1.0 { Side::Right } else { Side::Middle };
                out.children(made(s, Pic::Ground { side, bad }, || Some(looks::ground(side, bad))).map(|p| el().absolute(from * at.k, at.band - at.h * 0.36).size((to - from) * at.k, at.h * 0.70).pixels(&p).opacity(a)))
            }
            _ => out,
        };
    }
    out
}

fn made(s: &State, look: Pic, make: impl FnOnce() -> Option<looks::Picture>) -> Option<Pixels> { s.looks.borrow_mut().get(look, make) }

/// Over the words: abilities on the move, what each side still has, and their life.
fn before(s: &State, st: &Statics, at: &Place, me: i64, foe: i64, marks: &[Mark], p: f32) -> El {
    let champion = |who: Who| if who == Who::Me { me } else { foe };
    let square = |x: f32, y: f32, z: f32| el().absolute(x - z / 2.0, y - z / 2.0).size(z, z);
    let bloom = |x: f32, y: f32, r: f32, a: f32| made(s, Pic::Bloom, || Some(looks::bloom())).map(|p| square(x, y, 2.0 * r).pixels(&p).opacity(a));
    let soft = |who: Who, key: char, part: Part| {
        let path = path(s, st, champion(who), key)?;
        let icon = s.image(path.clone())?;
        made(s, Pic::Soft(path, part), || icon.pixels().to_rgba().map(|(w, h, p)| looks::soft((w, h, &p), part)))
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
                let pic = soft(who, key, part).map(|p| { let e = square(x, y, z).pixels(&p).opacity(a); if turn == 0.0 { e } else { e.rotate(turn) } });
                out.children(pic).children(letter(key, x + z * 0.34, y + z * 0.34, 17.0).filter(|_| !bare && size > 26.0))
            }
            Mark::Ready { who, key, second, on, held, used, secs, left, fill } => {
                const Z: f32 = 30.0;
                if on {
                    // While it's on, it's on them.
                    let lean = marks.iter().find_map(|m| match m { Mark::Champion { who: w, x, .. } if *w == who => Some(x - at.home(who)), _ => None }).unwrap_or(0.0);
                    let x = (at.home(who) + if who == Who::Me { 6.0 } else { -6.0 } + lean * 0.36) * at.k;
                    let z = 62.0 * (1.0 + 0.04 * (p * 60.0).sin()) * if at.roomy { 1.15 } else { 1.0 };
                    out = out.children(soft(who, key, Part::Whole).map(|p| square(x, at.band, z).pixels(&p).opacity(0.88 * (1.0 - 0.45 * (1.0 - left)))));
                }
                let c = champion(who);
                let icon = path(s, st, c, key).and_then(|p| Some((s.image(p.clone())?, p)));
                let named = icon.is_none(); // The letter stands in for the icon.
                let grey = icon.filter(|_| used).and_then(|(i, path)| made(s, Pic::Used(path), || i.pixels().to_rgba().map(|(w, h, p)| looks::used((w, h, &p)))));
                let pic = match grey { Some(p) => el().size(Z, Z).radius(5.0).pixels(&p), None if named && secs > 0 => el().size(Z, Z).fill(theme().control_off), None => ability(s, st, c, key, Z) };
                let mut e = el().size(Z, Z).child(el().size(Z, Z).clip_rounded(5.0).child(pic.opacity(if used { 0.75 } else if held { 0.5 } else { 1.0 })).children(fill.map(|f| el().absolute(0.0, 0.0).size(Z, Z * (1.0 - f)).fill(Color::BLACK.alpha(0.72)))));
                if secs > 0 { e = e.child(row().absolute(0.0, 0.0).size(Z, Z).center().child(label(secs.to_string(), Z * 0.52, 600.0, Color::WHITE))) }
                else if held { for x in [9.0, 17.0] { e = e.child(el().absolute(x, 8.0).size(4.0, 14.0).fill(Color::WHITE)) } }
                else if !named { e = e.children(letter(key, Z * 0.86, Z * 0.86, 14.0)) }
                let place = match (who, second) { (Who::Foe, _) => "theirs", (_, false) => "yours", _ => "yours too" };
                out.child(about(e, What::Ability(c, key), place, "").absolute(at.outer(who, Z, if second { 38.0 } else { 0.0 }), base - if at.roomy { 83.0 } else { 77.0 }))
            }
            Mark::Life { who, full, lag } => {
                let (w, y) = (if at.roomy { 132.0 } else { 106.0 }, base + 2.0);
                let bar = |v: f32, c: Color| el().absolute(at.outer(who, w * v, 0.0), y).size(w * v, 4.0).radius(2.0).fill(c);
                out.child(bar(1.0, Color::WHITE.alpha(0.13))).child(bar(lag, Color::WHITE)).child(bar(full, if who == Who::Me { good() } else { bad() }))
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

/// One champion's art behind a heading, for screens that aren't about a lane yet.
pub fn hero(s: &State, room: Room, width: f32, high: f32, champion: i64, say: &str, under: El) -> El {
    let small = room == Room::Small;
    let (pad, h) = (if small { 16.0 } else { 28.0 }, if champion == 0 { 150.0 } else { high });
    // Wide enough to fill the top, without cutting off more of the art than it has to.
    let w = (h * 2.6).clamp(width * 0.42, width * 0.62);
    let e = el().size(width, h);
    let e = if champion > 0 { e.child(stand(s, champion, w, h, false).absolute(width - w, 0.0)).children(corner(s, width)) } else { e };
    e.child(col().absolute(pad, 0.0).size(width - 2.0 * pad, h - 12.0).justify_end().gap(3.0).child(label(say, if small { 26.0 } else { 32.0 }, 600.0, ink()).max_lines(1)).child(under))
}

/// The enemy laner's name, and who comes with them.
pub fn foe_name(s: &State, st: &Statics, enemy: i64, room: Room) -> El {
    let what = if draft::here(&s.view) == "jungle" { "Their jungler" } else { "In your lane" };
    col().items_end().gap(0.0).child(label(st.champion(enemy), name_size(room), 600.0, ink()).max_lines(1)).child(partner(s, st, "With").unwrap_or_else(|| label(what, 13.0, 400.0, dim())))
}

/// The other one you face in a bot lane, once that's clear.
pub fn partner(s: &State, st: &Statics, say: &str) -> Option<El> {
    let p = s.view.advice.partner?;
    Some(row().h(17.0).items_center().gap(5.0).child(label(say, 13.0, 400.0, dim())).child(face(s, p, 17.0)).child(label(st.champion(p), 13.0, 500.0, ink()).max_lines(1)))
}

pub fn name_size(room: Room) -> f32 { if room == Room::Small { 21.0 } else { 27.0 } }

/// The enemies, to say which one is in your lane. While that isn't clear the likeliest come first, with their chance.
/// After that the hover tells which ability of theirs to respect. The words take at least `words`, to line up with a row above.
pub fn foes(s: &State, size: f32, words: f32) -> Option<El> {
    let (a, browsing) = (&s.view.advice, s.view.look == Look::Browse);
    let st = s.view.statics.as_deref().filter(|_| !a.enemies.is_empty() && s.view.mode == "ranked")?;
    let sure = a.versus.is_some();
    // The small window has no room for the question beside five faces and more than two chances.
    let short = size < 30.0 && a.chances.iter().filter(|c| c.1 >= MAYBE).count() > 2;
    let jungle = draft::here(&s.view) == "jungle";
    let ask = match (jungle, short) { _ if browsing => "Against", _ if sure => "Their team", (true, true) => "Their jungler?", (true, _) => "Who's their jungler?", (_, true) => "Your lane?", _ => "Who's in your lane?" };
    let all: Vec<(i64, f64)> = if sure || a.chances.is_empty() { a.enemies.iter().map(|&c| (c, 0.0)).collect() } else { a.chances.clone() };
    let faces = all.into_iter().take(5).map(|(c, chance)| {
        let e = button(row(), format!("foe-{c}"), if sure { st.champion(c).into() } else { format!("{} is {}", st.champion(c), if jungle { "their jungler" } else { "in your lane" }) }).h(size).radius(size / 5.5).items_center().gap(5.0).hover_brightness(1.2).on_press(move |s: &mut State| s.choose_enemy(c)).child(face(s, c, size));
        let e = if chance >= MAYBE { e.child(label(format!("{:.0}%", chance * 100.0), 14.0, 600.0, ink()).mr(3.0)) } else { e };
        let e = if s.enemy() == c { e.outline(2.0, 1.5, light()) } else if sure && a.partner == Some(c) { e.outline(1.5, 1.5, dim()).help("In your lane too") } else { e };
        match cards::respect(c).filter(|_| sure && !browsing) { Some(k) => about(e, What::Ability(c, k), "team", "Watch for this in fights"), None => e }
    }).collect::<Vec<_>>();
    Some(row().items_center().gap(7.0).child(label(ask, 13.5, 400.0, dim()).max_lines(1).min_w(words).mr(2.0)).children(faces))
}

/// Whom this champion doesn't want to see in its lane.
pub fn fears(s: &State, me: i64, n: usize) -> Vec<i64> {
    let hard: Vec<i64> = draft::hard(s, me, n).into_iter().map(|h| h.0).collect();
    if !hard.is_empty() { return hard }
    let blind = s.view.advice.choices.iter().find(|c| c.0.champion == me).and_then(|c| c.0.blind.as_ref()).or_else(|| s.view.ready.iter().find(|r| r.0 == me).and_then(|r| r.2.as_ref()));
    blind.map_or(vec![], |b| b.fears.iter().copied().take(n).collect())
}

/// The same in one line, with how many of those games are won.
pub fn hardest(s: &State, me: i64, room: Room) -> Option<El> {
    let small = room == Room::Small;
    let (n, z) = if small { (3, 28.0) } else { (4, 34.0) };
    let all = draft::hard(s, me, n);
    if all.is_empty() { return None }
    let gap = if small { 10.0 } else { 16.0 };
    // Its faces start where a team's do.
    Some(row().items_center().gap(gap).child(label("Hardest", 13.5, 400.0, dim()).min_w(73.0 - gap)).children(all.iter().map(|&(c, games, wins)| row().items_center().gap(7.0).child(face(s, c, z).help_row(format!("{} games against you", thousands(games)))).child(label(percent(games, wins), 14.0, 600.0, ink()))).collect::<Vec<_>>()))
}

fn path(s: &State, st: &Statics, champion: i64, key: char) -> Option<String> { st.ability(champion, key).or_else(|| s.told(What::Ability(champion, key))?.icon.clone()) }

/// Whether an ability's icon is there.
pub fn drawn(s: &State, st: &Statics, champion: i64, key: char) -> bool { path(s, st, champion, key).is_some_and(|p| s.image(p).is_some()) }

/// An ability's icon, or its key until that's there.
pub fn ability(s: &State, st: &Statics, champion: i64, key: char, size: f32) -> El {
    match path(s, st, champion, key).filter(|p| s.image(p.clone()).is_some()) {
        Some(p) => pic(s, Some(p), size, 5.0),
        None => row().size(size, size).radius(5.0).center().fill(theme().control_off).child(label(key.to_string(), size * 0.55, 600.0, ink())),
    }
}
