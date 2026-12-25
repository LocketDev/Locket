//! How the lane goes: both champions face to face with who's stronger at each level between them,
//! and the two moments to go in or leave.

use super::State;
use super::kit::*;
use super::tip::{about, saying};
use crate::notes;
use crate::cards::{self, Act, Scene};
use crate::engine::{Look, Phase};
use crate::matchup::{Matchup, Verdict};
use crate::opgg::Build;
use crate::power::{self, Curve, Power, Spike};
use crate::scene::{self, Mark};
use crate::statics::Statics;
use crate::words::What;
use rune::{Color, El, LineCap, Shape, ShapeGradient, SurfaceFit, col, el, row};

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

/// You against the enemy laner over the levels, or against a middling champion while nobody's known.
pub fn curve_of(champion: i64, enemy: i64, m: Option<Matchup>) -> Option<Curve> {
    Some(power::curve(power::power(champion)?, power::power(enemy), m.map_or(0.0, |m| m.edge())))
}

/// Green where you're stronger, red where they are.
fn trace(c: &Curve, x: f32, y: f32, w: f32, h: f32, line: f32) -> Shape {
    let power::Drawn { middle, pieces } = power::drawn(c);
    let mid = y + middle * h;
    let at = |p: &[f32; 2]| [x + (p[0] - 1.0) / 17.0 * w, y + p[1] * h];
    let mut shape = Shape::new();
    for (up, points) in &pieces {
        let colour = if *up { good() } else { bad() };
        let mut area: Vec<[f32; 2]> = points.iter().map(at).collect();
        area.push([at(&points[points.len() - 1])[0], mid]);
        area.push([at(&points[0])[0], mid]);
        let far = if *up { y } else { y + h };
        shape = shape.fill_gradient(area, ShapeGradient::linear([0.0, far], [0.0, mid], [(0.0, colour.alpha(0.75)), (1.0, colour.alpha(0.22))]));
    }
    shape = shape.line([x, mid], [x + w, mid], 1.0, LineCap::Butt, Color::WHITE.alpha(0.35));
    for (up, points) in &pieces { shape = shape.stroke_with(points.iter().map(at).collect::<Vec<_>>(), false, line, LineCap::Round, if *up { good() } else { bad() }) }
    shape
}

/// The curve small enough for a list.
pub fn spark(c: &Curve, w: f32, h: f32) -> El {
    let say = power::advice(c);
    el().size(w, h).role("img").label(say.clone()).help(say).shape(trace(c, 1.0, 1.0, w - 2.0, h - 2.0, 1.75))
}

/// The curve with its levels, and on it the levels and items that make you jump.
fn graph(s: &State, st: &Statics, c: &Curve, me: &Power, b: Option<&Build>, against: &str, w: f32, h: f32) -> El {
    const EDGE: f32 = 12.0;
    let (wide, high) = (w - 2.0 * EDGE, h - 17.0);
    let x = |level: f32| EDGE + (level - 1.0) / 17.0 * wide;
    let mut e = el().size(w, h).role("img").label(power::advice(c)).child(el().absolute(0.0, 0.0).size(w, high).shape(trace(c, EDGE, 2.0, wide, high - 4.0, 2.75))
        .help(format!("You against {against}, level 1 to 18")).help_row("Green: you're stronger").help_row("Red: they are").help_row("An estimate, not a statistic"));
    e = e.child(row().absolute(EDGE - 1.0, h - 15.0).h(15.0).items_center().child(label("Level 1", 11.0, 500.0, dim())));
    for &l in &power::TICKS[1..] { e = e.child(row().absolute(x(l) - 12.0, h - 15.0).size(24.0, 15.0).center().child(label(format!("{l}"), 11.0, 500.0, dim()))) }
    let points: Vec<[f32; 2]> = power::drawn(c).pieces.into_iter().flat_map(|p| p.1).collect();
    let mut last = -99.0_f32;
    // Before there's a build, there's no item to show.
    let mut jumps: Vec<Spike> = me.spikes.iter().copied().filter(|j| match j { Spike::Level(_) => true, Spike::Item(n) => b.is_some_and(|b| b.core.len() >= *n as usize) }).collect();
    jumps.sort_by(|a, b| a.at().total_cmp(&b.at()));
    for j in jumps {
        let v = points.iter().min_by(|a, b| (a[0] - j.at()).abs().total_cmp(&(b[0] - j.at()).abs())).map_or(0.5, |p| p[1]);
        let (z, cx) = (20.0, x(j.at()).max(last + 23.0));
        last = cx;
        let cy = (2.0 + v * (high - 4.0)).clamp(z / 2.0, high - z / 2.0);
        let chip = match j {
            Spike::Level(n) => row().size(z, z).radius(z / 2.0).center().fill(light()).child(label(n.to_string(), 11.5, 600.0, theme().bg)).help(format!("You jump at level {n}")),
            Spike::Item(n) => {
                let id = b.map_or(0, |b| b.core[n as usize - 1]);
                about(icon(s, Some(st.item_icon(id)), st.item(id), z, 4.0).outline(1.5, 0.0, light()), What::Item(id), "curve", format!("You jump with this, your {} item", ["first", "second", "third"][(n as usize).clamp(1, 3) - 1]))
            }
        };
        e = e.child(chip.absolute(cx - z / 2.0, cy - z / 2.0));
    }
    e
}

/// Riot's art of a champion, or its face until that's there.
fn art(s: &State, champion: i64, w: f32, h: f32) -> El {
    let e = el().size(w, h);
    // Cut from the bottom rather than the top, where the face is.
    let tall = (w * 0.7).max(h);
    if let Some(p) = s.art(champion) { return e.clip_rounded(0.5).child(el().size(w, tall).pixels_fit(&p, SurfaceFit::Fill).absolute(0.0, (h - tall) * 0.3)) }
    match s.view.statics.as_ref().and_then(|st| st.champion_icon(champion)).and_then(|p| s.image(p)) { Some(i) => e.pixels_fit(i.pixels(), SurfaceFit::Fill).opacity(0.6), None => e }
}

/// How high the top is: it takes some of what a high window has to spare.
pub fn tall(room: Room, high: f32) -> f32 { match room { Room::Small => (high * 0.25).clamp(160.0, 230.0), Room::Half => (high * 0.28).clamp(210.0, 290.0), Room::Full => (high * 0.35).clamp(210.0, 290.0) } }

fn fade(w: f32, h: f32, from: [f32; 2], to: [f32; 2]) -> El {
    let bg = theme().bg;
    el().absolute(0.0, 0.0).size(w, h).shape(Shape::new().rect_gradient([0.0, 0.0, w, h], ShapeGradient::linear(from, to, [(0.0, bg.alpha(0.0)), (0.94, bg)])))
}

/// A champion's art that runs out into the page towards the middle and at the bottom. `left` is the side it stands on.
fn portrait(s: &State, champion: i64, w: f32, h: f32, left: bool) -> El {
    let side = if left { fade(w, h, [w * 0.45, 0.0], [w, 0.0]) } else { fade(w, h, [w * 0.55, 0.0], [0.0, 0.0]) };
    // A little smaller than what fades it out, or its edge shows as a hair line.
    el().size(w, h).child(art(s, champion, w - 2.0, h - 2.0).absolute(if left { 0.0 } else { 2.0 }, 0.0)).child(side).child(fade(w, h, [0.0, h * 0.35], [0.0, h]))
}

/// What the top of a screen says.
pub struct Top { pub me: i64, pub foe: i64, pub say: String, pub under: El, pub left: El, pub right: El, pub curve: Option<Curve> }

/// Both champions face to face, with the lane between them.
pub fn face_off(s: &State, st: &Statics, room: Room, width: f32, high: f32, t: Top, b: Option<&Build>) -> El {
    let small = room == Room::Small;
    let (pad, up, size) = if small { (16.0, 12.0, 21.0) } else { (28.0, 20.0, 26.0) };
    let against = if t.foe > 0 { st.champion(t.foe) } else { "a middling champion" };
    let graph = |w: f32, h: f32| t.curve.as_ref().zip(power::power(t.me)).map(|(c, me)| graph(s, st, c, me, b, against, w, h));
    let art_w = width * 0.34;
    let words = col().gap(if small { 1.0 } else { 3.0 }).child(label(t.say.clone(), size, 600.0, ink()).max_lines(1)).child(t.under);
    // Under the words, down to the bottom.
    let rest = high - up - size * 1.25 - 28.0 - if small { 4.0 } else { 10.0 };
    let mut e = el().size(width, high).child(portrait(s, t.me, art_w, high, true).absolute(0.0, 0.0));
    let e = if t.foe > 0 {
        e = e.child(portrait(s, t.foe, art_w, high, false).absolute(width - art_w, 0.0));
        let w = width - 2.0 * art_w * 0.84;
        e.child(col().absolute((width - w) / 2.0, up).size(w, high - up).items_center().gap(6.0).child(words.items_center()).children(graph(w, rest)))
    } else {
        let x = art_w * 0.92;
        let w = width - x - pad;
        return e.child(col().absolute(x, up).size(w, high - up).gap(6.0).child(row().w_full().items_start().child(words).child(el().grow(1.0)).child(t.right)).children(graph(w, rest)))
            .child(row().absolute(pad, high - 58.0).size(art_w, 58.0).items_end().child(t.left));
    };
    e.child(row().absolute(pad, high - 58.0).size(width - 2.0 * pad, 58.0).items_end().child(t.left).child(el().grow(1.0)).child(t.right))
}

/// One champion's art behind a heading, for screens that aren't about a lane yet.
pub fn hero(s: &State, room: Room, width: f32, high: f32, champion: i64, say: &str, under: &str) -> El {
    let small = room == Room::Small;
    let (pad, h) = (if small { 16.0 } else { 28.0 }, if champion == 0 { 92.0 } else if small { high * 0.8 } else { high });
    let w = width * 0.42;
    let e = el().size(width, h);
    let e = if champion > 0 { e.child(portrait(s, champion, w, h, false).absolute(width - w, 0.0)) } else { e };
    e.child(col().absolute(pad, 0.0).size(width - 2.0 * pad, h - 12.0).justify_end().gap(2.0)
        .child(label(say, if small { 26.0 } else { 30.0 }, 600.0, ink()).max_lines(1)).child(label(under, 14.0, 400.0, dim()).wrap().max_lines(2).max_w(width * 0.55)))
}

/// The enemy laner's name. A question mark while it's only a guess; a press asks who it is.
pub fn foe_name(st: &Statics, enemy: i64, likely: bool, room: Room) -> El {
    let e = button(col(), "enemy", "Change lane opponent").help("Not your lane? Press to change").radius(6.0).items_end().gap(0.0).hover_brightness(1.15).on_press(|s: &mut State| s.ask_enemy = !s.ask_enemy);
    let ask = (!likely).then(|| row().size(20.0, 20.0).radius(10.0).center().fill(light()).child(label("?", 13.0, 600.0, theme().bg)));
    e.child(row().items_center().gap(6.0).children(ask).child(label(st.champion(enemy), name_size(room), 600.0, ink()).max_lines(1))).child(label("Your lane", 13.0, 400.0, dim()))
}

pub fn name_size(room: Room) -> f32 { if room == Room::Small { 21.0 } else { 27.0 } }

/// Who's in your lane, when that's not clear or you ask to change it.
pub fn opponents(s: &State, stacked: bool) -> Option<El> {
    let (a, browsing) = (&s.view.advice, s.view.look == Look::Browse);
    let sure = a.versus.as_ref().is_some_and(|v| v.enemy.likely);
    if a.enemies.is_empty() || !browsing && !s.ask_enemy && sure { return None }
    let st = s.view.statics.as_deref()?;
    let ask = if browsing { "Against" } else { "Who's in your lane?" };
    let faces = a.enemies.iter().take(5).map(|&c| {
        let e = button(row(), format!("foe-{c}"), st.champion(c)).size(36.0, 36.0).radius(6.0).hover_brightness(1.2).on_press(move |s: &mut State| s.choose_enemy(c)).child(face(s, c, 36.0));
        if s.enemy() == c { e.outline(2.0, 1.0, light()) } else { e.opacity(0.6) }
    }).collect::<Vec<_>>();
    Some(if stacked { section(ask, row().gap(8.0).children(faces)).w_full() } else { row().w_full().items_center().gap(8.0).child(title(ask)).child(el().grow(1.0)).children(faces) })
}

/// Nobody in your lane yet: whom this champion doesn't want to see there.
pub fn fears(s: &State, me: i64) -> Option<El> {
    if s.view.phase != Phase::Select || s.view.mode != "ranked" { return None }
    let a = &s.view.advice;
    let blind = a.choices.iter().find(|c| c.0.champion == me).and_then(|c| c.0.blind.as_ref()).or_else(|| s.view.ready.iter().find(|r| r.0 == me).and_then(|r| r.2.as_ref()));
    let faces = |all: Vec<i64>| row().gap(5.0).children(all.into_iter().map(|c| face(s, c, 30.0)).collect::<Vec<_>>());
    let group = |name: &str, all: Vec<i64>| col().items_end().gap(4.0).child(label(name, 13.0, 500.0, ink())).child(faces(all));
    let hard = blind.filter(|b| !b.fears.is_empty()).map(|b| group("Hard into", b.fears.iter().copied().take(3).collect()));
    let safer = a.late.map(|c| group("Safer early", vec![c]));
    (hard.is_some() || safer.is_some()).then(|| row().gap(16.0).children(hard).children(safer))
}

/// The two moments that decide the lane, each in the colour of what to do.
pub fn cues(s: &State, st: &Statics, me: i64, width: f32, stacked: bool) -> Option<El> {
    let enemy = s.enemy();
    let all = cards::card(enemy);
    if all.is_empty() { return None }
    let w = if stacked || all.len() == 1 { width } else { (width - 10.0) / 2.0 };
    // Wide enough, and the words stand beside the drawing.
    let beside = w >= 270.0;
    let k = if beside { (w * if w < 340.0 { 0.47 } else { 0.56 } / scene::WIDTH).clamp(0.7, 1.35) } else { (w / scene::WIDTH).clamp(0.9, 1.4) };
    let boxes = all.iter().enumerate().map(|(i, cue)| {
        let (act, colour) = match cue.act { Act::In => ("Go in", good()), Act::Out => ("Leave", bad()) };
        let when = col().grow(1.0).min_w(0.0).gap(0.0).child(label(act, if w >= 340.0 { 21.0 } else { 18.0 }, 600.0, colour).max_lines(1)).child(label(cue.when, 14.0, 500.0, ink()).max_lines(1));
        let mut say = row().items_center().gap(9.0).child(about(ability(s, st, enemy, cue.key, 32.0), What::Ability(enemy, cue.key), &format!("cue{i}"), cue.why)).child(when);
        if cue.back > 0 { say = say.child(label(format!("{}s", cue.back), 14.0, 500.0, dim())) }
        let e = if beside { row() } else { col() };
        button(e, format!("cue-{i}"), format!("{}: {act}", cue.when)).w(w).radius(10.0).fill(colour.alpha(0.11)).clip_rounded(10.0).items_center()
            .on_press(|s: &mut State| s.playing.0 = 0) // Once more.
            .child(stage(s, st, me, enemy, cue.scene, k)).child(if beside { say.grow(1.0).min_w(0.0).pr(14.0) } else { say.w_full().px(10.0).pb(9.0) })
    }).collect::<Vec<_>>();
    Some(if stacked { col().w_full().gap(10.0) } else { row().w_full().gap(10.0) }.children(boxes))
}

/// An ability's icon, or its key until that's there.
pub fn ability(s: &State, st: &Statics, champion: i64, key: char, size: f32) -> El {
    let path = st.ability(champion, key).or_else(|| s.told(What::Ability(champion, key))?.icon.clone());
    match path.filter(|p| s.image(p.clone()).is_some()) {
        Some(p) => pic(s, Some(p), size, 5.0),
        None => row().size(size, size).radius(5.0).center().fill(theme().control_off).child(label(key.to_string(), size * 0.55, 600.0, ink())),
    }
}

/// What a cue looks like in the lane: the same drawing the game panel uses, `k` times as big.
fn stage(s: &State, st: &Statics, me: i64, enemy: i64, what: Scene, k: f32) -> El {
    let token = |champion: i64, x: f32, y: f32, edge: Color, alpha: f32| {
        let z = scene::TOKEN * k;
        pic(s, st.champion_icon(champion), z, z / 2.0).outline(3.0, 0.0, edge).opacity(alpha).absolute(x * k - z / 2.0, y * k - z / 2.0)
    };
    let mut out = el().size(scene::WIDTH * k, scene::HEIGHT * k);
    let room = 7.0 * k; // For a jump over a hook.
    for mark in scene::marks(what, s.loop_at.unwrap_or(scene::still(what))) {
        out = match mark {
            Mark::Foe { x, y, ring, alpha } => {
                if ring > 0.01 {
                    let z = (scene::TOKEN + 6.0 + ring * 2.0) * k;
                    out = out.child(el().absolute(x * k - z / 2.0, y * k - z / 2.0).size(z, z).radius(z / 2.0).fill(tree(8000)));
                }
                out.child(token(enemy, x, y, bad(), alpha))
            }
            Mark::Me { x, y, act, glow } => out.child(token(me, x, y, if act == Act::In { good() } else { bad() }.alpha(glow), 1.0)),
            Mark::Hook { x, y, width, alpha } => {
                let (c, left) = (bad().alpha(alpha), x - width);
                let at = |x: f32, y: f32| [x * k, y * k];
                let barb = vec![at(left + 5.0, y - 5.0), at(left, y - 4.0), at(left - 2.0, y), at(left, y + 4.0), at(left + 5.0, y + 5.0)];
                out.child(el().absolute(0.0, 0.0).size(scene::WIDTH * k, scene::HEIGHT * k).shape(Shape::new().line(at(left, y), at(x, y), 4.0, LineCap::Round, c).stroke_with(barb, false, 3.5, LineCap::Round, c)))
            }
            Mark::Dot { x, y, alpha } => out.child(el().absolute(x * k - 5.0, y * k - 5.0).size(10.0, 10.0).radius(5.0).fill(bad().alpha(alpha))),
            Mark::Meter { x, y, full } => out.child(el().absolute(x * k - 23.0, y * k - 4.0).size(46.0, 8.0).radius(4.0).fill(theme().indicator))
                .child(el().absolute(x * k - 23.0, y * k - 4.0).size(46.0 * full, 8.0).radius(4.0).fill(bad())),
        };
    }
    el().pt(room).child(out)
}

/// The enemy team, each with the one ability to respect.
pub fn team(s: &State) -> Option<El> {
    let foes = &s.view.advice.enemies;
    if s.view.look == Look::Browse || foes.len() < 2 { return None }
    s.view.statics.as_ref()?;
    Some(section("Respect in fights", row().w_full().gap(10.0).children(foes.iter().take(5).map(|&c| {
        let mut f = el().size(48.0, 55.0).child(face(s, c, 48.0));
        if let Some(k) = cards::respect(c) {
            f = f.child(row().absolute(12.0, 35.0).size(24.0, 20.0).radius(4.0).center().fill(light()).child(label(k.to_string(), 14.0, 600.0, theme().bg)));
            return about(f, What::Ability(c, k), "team", "The one to watch for");
        }
        f
    }).collect::<Vec<_>>())).w_full())
}

/// How to play this lane in a sentence or two: your own note, or one from both champions' cards.
/// The longer tip for the matchup, where there is one, is on hover. As one `line` it has no title.
pub fn note(s: &State, line: bool) -> Option<El> {
    let (enemy, st) = (s.enemy(), s.view.statics.as_deref()?);
    if enemy <= 0 { return None }
    let (name, words) = match s.view.advice.note.as_deref().filter(|n| !n.is_empty()) {
        Some(n) => ("Your note", n.to_string()),
        None => ("In lane", notes::note(s.view.pick.champion, enemy, st.champion(enemy))?),
    };
    let tip = s.view.advice.versus.as_ref().filter(|v| v.enemy.champion == enemy).and_then(|v| v.tip.clone());
    let more = tip.as_ref().map(|_| row().size(17.0, 17.0).radius(8.5).center().border(1.5, dim()).child(label("i", 11.5, 600.0, dim())));
    let e = if line { row().w_full().items_center().gap(8.0).child(label(words, 14.5, 500.0, ink()).wrap().max_lines(2).min_w(0.0)).children(more) } else { col().gap(6.0).w_full().child(row().items_center().gap(7.0).child(title(name)).children(more)).child(label(words, 14.5, 500.0, ink()).wrap().max_lines(3).w_full()) };
    Some(match tip { Some(t) => saying(e, "how to play it", t), None => e })
}
