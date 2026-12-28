//! What every screen is made of: colours, text, icons and buttons.

use super::State;
pub use super::lane::{Light, spill};
use crate::draft;
pub use crate::hud::thousands;
use rune::tok::{self, TextStyle, Theme};
use rune::{BackdropBlur, Color, Cursor, El, Shape, LineCap, LoopSpec, Path, Tx, col, el, row, text};

pub const LANES: [(&str, &str); 5] = [("top", "Top"), ("jungle", "Jungle"), ("mid", "Mid"), ("adc", "Bot"), ("support", "Support")];
pub fn lane_name(lane: &str) -> &'static str { LANES.iter().find(|l| l.0 == lane).map_or("", |l| l.1) }

/// How much room there is: `Half` puts the lists side by side with larger type, `Full` has three columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Room { Small, Half, Full }

impl Room {
    /// Three columns as soon as a wide window has them, as filling the screen is to see more. A tall one has room for larger type first.
    pub fn of(w: f32, h: f32) -> Room {
        if w < 760.0 { Room::Small } else if w < 1180.0 || w < 1.25 * h - 0.5 && Room::Full.zoom(w, h) < Room::Half.zoom(w, h) { Room::Half } else { Room::Full }
    }

    /// Bigger windows are for looking from further away, so everything grows, but in a full screen only once a whole page fits.
    pub fn zoom(self, w: f32, h: f32) -> f32 {
        let (fits_w, fits_h) = match self { Room::Small => return 1.0, Room::Half => (780.0, 780.0), Room::Full => (1480.0, 860.0) };
        ((w / fits_w).min(h / fits_h).clamp(1.0, 1.8) * 20.0 + 0.01).floor() / 20.0 // A hair more, so 1.19999 stays 1.2.
    }
}

/// The page, a card, what's pointed at, one step lighter still, the light colour of the marks over the game, and quiet words. None is green or red: those mean good and bad.
pub const THEMES: [(&str, [u32; 6]); 6] = [
    ("Graphite", [0x101214, 0x1b1d21, 0x272a2f, 0x34383f, 0xdfe2e5, 0xa0a5ab]), ("Black", [0x000000, 0x111214, 0x1d1f22, 0x2a2d31, 0xf3f4f5, 0x9a9fa5]), ("Navy", [0x0d1220, 0x171e30, 0x232c42, 0x303b55, 0xdfb45a, 0xa3abbd]),
    ("Ice", [0x0c141b, 0x16212b, 0x21303d, 0x2e404f, 0x8fd0f2, 0x9fb0bd]), ("Violet", [0x130f1c, 0x1f192c, 0x2d253f, 0x3b3152, 0xc3a6ff, 0xaca4bd]), ("Pink", [0x170f17, 0x241924, 0x342534, 0x443144, 0xf0a6dc, 0xb8a6b6]),
];
thread_local! { static WORN: std::cell::Cell<(usize, Option<Color>)> = const { std::cell::Cell::new((0, None)) }; }
/// The theme everything is drawn in from now on, and the colour of the champion this screen is about.
pub fn wear(n: usize, accent: Option<Color>) { WORN.set((n.min(THEMES.len() - 1), accent)) }

/// `control_off` is what's pointed at, `indicator` one step lighter.
pub fn theme() -> Theme {
    let [bg, card, control_off, indicator, _, text_secondary] = THEMES[WORN.get().0].1.map(Color::srgb);
    Theme { bg, card, control_off, indicator, text_secondary, ..tok::theme(true) }
}
/// The colour of whatever is chosen: that of the champion at the top.
pub fn accent() -> Color { WORN.get().1.unwrap_or_else(light) }
/// `t` of the way from one colour to another as they look, not as light.
pub fn blend(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (super::lane::bytes(a), super::lane::bytes(b));
    let [r, g, b] = std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
    Color::srgb_u8(r, g, b)
}
pub fn ink() -> Color { theme().text }
pub fn dim() -> Color { theme().text_secondary }
pub fn card() -> Color { theme().card }
pub fn good() -> Color { rune::oklch(0.78, 0.13, 152.0) }
pub fn bad() -> Color { rune::oklch(0.74, 0.15, 32.0) }
pub fn colour(m: crate::farm::Mark) -> Color { use crate::farm::Mark::*; match m { Good => good(), Fair => ink(), Bad => bad() } }
/// Minions a minute always say something: between good and bad they're yellow.
pub fn farmed(m: crate::farm::Mark) -> Color { if m == crate::farm::Mark::Fair { gold() } else { colour(m) } }
/// "9:20" for a moment in a game.
pub fn clock(secs: i64) -> String { format!("{}:{:02}", secs / 60, secs % 60) }
/// What a price is written in, as in the game.
pub fn gold() -> Color { tree(8000) }
/// The theme's light colour, for keys and small signs.
pub fn light() -> Color { Color::srgb(THEMES[WORN.get().0].1[4]) }

/// How round cards are, and what's pressed on them.
pub const ROUND: f32 = 14.0;
pub const PRESS: f32 = 12.0;
/// The same for a small picture this large.
pub fn round(size: f32) -> f32 { (size / 4.2).min(9.0) }

/// The light a picture at the left of a card throws on it; more of it on what's chosen.
pub fn from_left(h: f32, colour: Color, on: bool) -> Light { Light { at: [26.0, h / 2.0], reach: [300.0, 170.0], colour, seep: if on { 0.24 } else { 0.09 } } }

/// A card with that light on it. What's chosen has a thin edge too.
pub fn lit(s: &State, w: f32, h: f32, colour: Option<Color>, on: bool) -> El {
    let Some(c) = colour.or(on.then(accent)) else { return row().w(w).h(h).radius(ROUND).fill(card()) };
    spill(s, row(), [w, h], ROUND, &[from_left(h, c, on)], on.then_some(c))
}

/// What brightens a card you point at, under its words. The light on it is a picture, which can't change its own fill.
pub fn sheen(w: f32, h: f32) -> El { el().absolute(0.0, 0.0).size(w, h).radius(ROUND).fill(Color::TRANSPARENT).group_fill(Color::WHITE.alpha(0.055)) }

/// One line of news, or of what went wrong: its light comes from what it starts with.
pub fn note(w: f32, colour: Color, lead: El, words: El) -> El {
    row().w(w).min_h(46.0).pl(15.0).pr(8.0).py(6.0).gap(11.0).radius(ROUND).items_center().fill(card())
        .radial_gradient([18.0 / w.max(1.0), 0.5], [260.0, 90.0], [(0.0, colour.alpha(0.2)), (1.0, colour.alpha(0.0))]).child(lead).child(words)
}

/// Imported: a line closes into the logo and its core lights up, `t` seconds in. It takes `CLOSES`.
pub fn hexagon(t: f32) -> Shape {
    const RIM: [[f32; 2]; 6] = [[7.5, 1.5], [13.1, 4.7], [13.1, 11.2], [7.5, 14.4], [1.9, 11.2], [1.9, 4.7]];
    const CORE: [[f32; 2]; 6] = [[7.5, 5.2], [9.9, 6.6], [9.9, 9.3], [7.5, 10.7], [5.1, 9.3], [5.1, 6.6]];
    let round = |all: [[f32; 2]; 6]| all.into_iter().enumerate().fold(Path::new(), |p, (i, at)| if i == 0 { p.move_to(at) } else { p.line_to(at) }).close();
    let far = { let x = (t / 0.65).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) * 6.0 };
    let shape = if far >= 6.0 { Shape::new().stroke_path(&round(RIM), 1.8, LineCap::Round, good()) } else {
        let to = |i: usize, part: f32| { let (a, b) = (RIM[i % 6], RIM[(i + 1) % 6]); [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part] };
        let line = (0..far as usize).fold(Path::new().move_to(RIM[0]), |p, i| p.line_to(to(i, 1.0)));
        Shape::new().stroke_path(&line.line_to(to(far as usize, far.fract().max(0.01))), 1.8, LineCap::Round, good())
    };
    let x = ((t - 0.58) / 0.3).clamp(0.0, 1.0);
    if x == 0.0 { return shape }
    let size = if x < 0.6 { 0.2 + 1.15 * x / 0.6 } else { 1.35 - 0.35 * (x - 0.6) / 0.4 };
    shape.fill_path(&round(CORE.map(|[x, y]| [7.5 + (x - 7.5) * size, 8.0 + (y - 8.0) * size])), good())
}
pub const CLOSES: f32 = 0.88;

/// A rune tree's own colour, as in the League client. Nothing else in the window uses these.
pub fn tree(style: i64) -> Color {
    match style {
        8100 => rune::oklch(0.72, 0.15, 22.0),
        8200 => rune::oklch(0.76, 0.11, 285.0),
        8300 => rune::oklch(0.79, 0.09, 205.0),
        8400 => rune::oklch(0.79, 0.12, 145.0),
        _ => rune::oklch(0.82, 0.10, 85.0),
    }
}

pub fn label(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { text(s.into()).font(TextStyle::new(size, weight)).color(color) }
pub fn title(s: impl Into<String>) -> El { label(s, 13.0, 500.0, dim()) }
/// Text that takes the room left in a row and ends in "…" when that's too little.
pub fn fill_line(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { label(s, size, weight, color).grow(1.0).min_w(0.0).max_lines(1) }

pub fn section(name: impl Into<String>, body: El) -> El { col().gap(6.0).child(title(name)).child(body) }

pub fn pic(s: &State, path: Option<String>, size: f32, radius: f32) -> El {
    // In whole pixels, and a picture of just that many: then it's copied each time the window is drawn, not worked out again.
    let px = pixels(s, size);
    let e = el().size(px as f32 / s.px.get(), px as f32 / s.px.get()).radius(radius);
    match path.and_then(|p| s.sized(p, px)) {
        Some(p) => e.pixels(&p),
        None => e.fill(Color::WHITE.alpha(0.06)),
    }
}
pub fn pixels(s: &State, size: f32) -> u32 { (size * s.px.get()).round().max(1.0) as u32 }
/// Whether an icon is there to be drawn this large.
pub fn there(s: &State, path: String, size: f32) -> bool { s.sized(path, pixels(s, size)).is_some() }

pub fn icon(s: &State, path: Option<String>, name: &str, size: f32, radius: f32) -> El {
    pic(s, path, size, radius).role("img").label(name.to_string()).help(name.to_string())
}

/// How a champion usually does, in the lane this screen is about or else its own: "Wins 51.3% in mid", and in how many games.
fn usual(s: &State, champion: i64) -> Option<[String; 2]> {
    // Its lanes say nothing about ARAM.
    if !matches!(s.view.mode.as_str(), "" | "ranked") { return None }
    let (lane, games, wins) = s.view.lanes.as_ref()?.usual(champion, draft::lane(super::draft::here(&s.view)))?;
    (games >= super::lane::TOO_FEW).then(|| [format!("Wins {} in {}", super::lane::percent(games, wins), lane_name(draft::LANES[lane]).to_lowercase()), format!("{} games", thousands(games))])
}

/// A champion's face, with how it usually does on hover.
pub fn face(s: &State, champion: i64, size: f32) -> El { usual(s, champion).into_iter().flatten().fold(bare(s, champion, size), |e, line| e.help_row(line)) }

/// Only its name on hover, where its win rate is in sight.
pub fn bare(s: &State, champion: i64, size: f32) -> El {
    let Some(st) = &s.view.statics else { return el().size(size, size) };
    let (path, name) = (st.champion_icon(champion), st.champion(champion));
    // What you can press comes forward when you point at it.
    let e = icon(s, path.clone(), name, size, round(size)).group_scale(1.06);
    // Until the picture is there its first letter stands in for it.
    if path.is_some_and(|p| there(s, p, size)) { return e }
    e.child(row().absolute(0.0, 0.0).size(size, size).center().child(label(name.chars().take(1).collect::<String>(), size * 0.45, 600.0, dim())))
}

/// One of the icons inside the exe, such as `rank-gold`.
pub fn mark(s: &State, name: &str, size: f32) -> El { pic(s, Some(format!("riot/{name}")), size, 0.0) }

/// A few faces in a row.
pub fn faces(s: &State, all: &[i64], size: f32) -> El { row().gap(size / 6.0).children(all.iter().map(|&c| face(s, c, size)).collect::<Vec<_>>()) }

/// How high every row with a champion in it is, and what's between two of them.
pub const ROW: f32 = 62.0;
pub const GAP: f32 = 6.0;
/// The line over a group, with something at its end.
pub const HEAD: f32 = 36.0;

/// The height of `n` rows under their heading.
pub fn rows_high(n: usize) -> f32 { HEAD + n as f32 * (ROW + GAP) - GAP }

/// A group's name, and something at the end of that line.
pub fn heading(name: impl Into<String>, end: Option<El>) -> El { row().w_full().h(HEAD).items_center().gap(8.0).child(title(name).max_lines(1).grow(1.0).min_w(0.0)).children(end) }

/// The row for a champion, `w` wide: its face with its light, its name with one line under it, and what's said at the end.
pub fn person(s: &State, room: Room, w: f32, champion: i64, under: El, end: Vec<El>, on: bool) -> El { person_on(s, room, w, champion, None, under, end, on) }

/// The same with a picture behind the words.
#[allow(clippy::too_many_arguments)]
pub fn person_on(s: &State, room: Room, w: f32, champion: i64, behind: Option<El>, under: El, end: Vec<El>, on: bool) -> El {
    let small = room == Room::Small;
    let name = s.view.statics.as_ref().map_or("", |st| st.champion(champion));
    let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(name, if small { 15.0 } else { 16.0 }, 600.0, ink()).max_lines(1)).child(under);
    let z = if small { 40.0 } else { 46.0 };
    // The chosen one is at the top too, so it has the colour from there.
    lit(s, w, ROW, if on { Some(accent()) } else { s.hue(champion * 1000, z) }, on).pl(if small { 8.0 } else { 10.0 }).pr(12.0).gap(if small { 9.0 } else { 12.0 }).items_center().children(behind).child(sheen(w, ROW)).child(face(s, champion, z)).child(words).children(end)
}

pub fn under(words: impl Into<String>) -> El { label(words, 13.5, 400.0, dim()).max_lines(1) }

/// Things in even columns, a line at a time.
pub fn columns(all: Vec<El>, across: usize, gap: f32) -> El {
    let mut lines: Vec<Vec<El>> = vec![];
    for e in all { if lines.last().is_none_or(|l| l.len() == across) { lines.push(vec![]) } if let Some(l) = lines.last_mut() { l.push(e) } }
    let cell = |e: El| col().grow(1.0).flex_basis(0.0).min_w(0.0).child(e);
    col().w_full().gap(gap).children(lines.into_iter().map(|l| {
        let empty = across - l.len();
        row().w_full().gap(gap).children(l.into_iter().map(cell).collect::<Vec<_>>()).children((0..empty).map(|_| cell(el())).collect::<Vec<_>>())
    }).collect::<Vec<_>>())
}

/// Something to press: the hand, the focus ring and its name for screen readers.
pub fn button(e: El, key: impl Into<String>, name: impl Into<String>) -> El {
    e.key(key.into()).role("button").label(name.into()).focusable(true).focus_ring(2.0, 2.0, light()).cursor(Cursor::Pointer).hover_group()
}

/// The fill of the tab that's open.
pub fn tab_on() -> Color { blend(theme().control_off, accent(), 0.16) }

/// The lanes to choose from, with League's own icon for each.
pub fn lane_tabs(s: &State, on: &str, press: fn(&mut State, &'static str)) -> El {
    let t = theme();
    row().key("lanes").w_full().px(3.0).py(3.0).radius(PRESS).fill(card()).children(LANES.iter().map(|&(id, name)| {
        let e = button(row(), id, name).a11y_selected(on == id).grow(1.0).flex_basis(0.0).h(30.0).gap(7.0).radius(10.0).center().on_press(move |s: &mut State| press(s, id));
        let e = if on == id { e.fill(tab_on()) } else { e.hover_fill(t.control_off) };
        e.child(mark(s, &format!("lane-{id}"), 17.0).opacity(if on == id { 1.0 } else { 0.45 })).child(label(name, 14.0, 500.0, if on == id { t.text } else { t.text_secondary }))
    }).collect::<Vec<_>>())
}

const GLASS: f32 = 36.0;
fn magnifier(c: Color) -> El { el().size(18.0, 18.0).shape(Shape::new().stroke_path(&circle(8.0, 8.0, 5.6), 1.9, LineCap::Round, c).line([12.2, 12.2], [16.5, 16.5], 2.0, LineCap::Round, c)) }

/// The search between games: light glass over the art, which grows into the field below when it's pressed. A gleam runs over it once for each `turn`.
pub fn glass(w: f32, turn: u32) -> El {
    const WIDE: f32 = 80.0;
    let white = |a: f32| Color::WHITE.alpha(a);
    let gleam = el().key(format!("gleam-{turn}")).absolute(0.0, 0.0).size(WIDE, GLASS).linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, white(0.0)), (0.5, white(0.3)), (1.0, white(0.0))])
        .looping(LoopSpec { delay: if turn == 0 { 0.35 } else { 0.0 }, ..LoopSpec::slide(0.9, [-1.1, 0.0], [w / WIDE + 0.1, 0.0]) }).loop_times(1);
    button(row(), "find", "Find any champion").matched("search").matched_motion(FLIGHT).matched_crop().w(w).h(GLASS).px(14.0).gap(10.0).radius(PRESS).clip_rounded(PRESS).items_center()
        .backdrop_blur(BackdropBlur::new(14.0).saturate(1.4)).fill(white(0.16)).hover_fill(white(0.25)).border(1.0, white(0.18)).hover_border(white(0.35)).shadow(0.0, 22.0, accent().alpha(0.22))
        .child(gleam).child(magnifier(ink())).child(label("Find any champion", 15.0, 400.0, ink()).max_lines(1))
}
/// How the glass grows into the field, and back.
const FLIGHT: rune::Curve = rune::Curve::tween(0.32, rune::Easing::EASE_OUT);

/// Where a champion's name is typed. The window's keys go into it, so it needs no text field of its own.
pub fn search(typed: &str) -> El {
    let c = dim();
    let words = if typed.is_empty() { label("Find any champion", 15.0, 400.0, dim()) } else { label(typed, 15.0, 400.0, ink()) }.max_lines(1);
    let caret = el().size(1.5, 19.0).fill(light());
    let line = if typed.is_empty() { row().items_center().gap(3.0).child(caret).child(words) } else { row().items_center().gap(2.0).child(words).child(caret) };
    let e = row().w_full().h(34.0).px(12.0).gap(9.0).radius(PRESS).fill(card()).items_center().child(magnifier(c)).child(line.grow(1.0).min_w(0.0));
    e.key("search").matched("search").matched_motion(FLIGHT).matched_crop().border(1.5, accent()).role("searchbox").label("Find any champion")
}

pub fn text_button(key: &'static str, name: &'static str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = theme();
    button(row(), key, name).h(30.0).px(12.0).radius(PRESS).items_center().fill(t.control_off).hover_fill(t.indicator).on_press(move |s: &mut State, tx: &mut Tx| press(s, tx)).child(label(name, 13.5, 600.0, t.text))
}

/// A button that deletes or ends something is red, and full red when the next press does it.
pub fn red_button(key: &'static str, name: &'static str, sure: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let e = button(row(), key, name).h(30.0).px(12.0).radius(PRESS).items_center().on_press(move |s: &mut State, tx: &mut Tx| press(s, tx));
    let e = if sure { e.fill(bad()).hover_brightness(1.1) } else { e.fill(bad().alpha(0.13)).hover_fill(bad().alpha(0.24)) };
    e.child(label(name, 13.5, 600.0, if sure { Color::srgb(0x1a0d0b) } else { bad() }))
}

/// How high what you can do in League is, and its colour: grey can be changed, red bans, white locks in. Never the champion's: Ahri's pink looks like a ban.
pub const ACT: f32 = 38.0;
fn act_colour(a: draft::Act) -> Color { match a { draft::Act::Ban => bad(), draft::Act::Declare | draft::Act::Lock => ink() } }

fn act_sign(a: draft::Act, c: Color) -> El {
    let line = |s: Shape, all: &[[f32; 2]]| all.windows(2).fold(s, |s, p| s.line(p[0], p[1], 1.8, LineCap::Round, c));
    let shape = match a {
        draft::Act::Declare => line(Shape::new(), &[[2.0, 3.0], [13.0, 3.0], [13.0, 10.0], [7.0, 10.0], [4.0, 13.0], [4.0, 10.0], [2.0, 10.0], [2.0, 3.0]]),
        draft::Act::Ban => line(Shape::new().stroke_path(&circle(7.5, 7.5, 5.5), 1.8, LineCap::Round, c), &[[3.7, 3.7], [11.3, 11.3]]),
        draft::Act::Lock => line(Shape::new(), &[[3.0, 7.0], [12.0, 7.0], [12.0, 13.0], [3.0, 13.0], [3.0, 7.0]]).stroke_path(&Path::from_svg("M5 7V4.5C5 1.2 10 1.2 10 4.5V7"), 1.8, LineCap::Round, c),
    };
    el().size(15.0, 15.0).shape(shape)
}

/// A plain button like the ones in Settings and the installer: grey to declare, red to ban, white to lock in. The one that confirms is solid.
pub fn act_button(a: draft::Act, key: &'static str, name: String, sure: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = theme();
    let white = Color::srgb(0xffffff);
    let (fill, hover, words, weight) = if sure {
        let c = act_colour(a);
        (c, if a == draft::Act::Ban { Color::srgb(0xff9384) } else { white }, t.bg, 600.0)
    } else {
        match a {
            draft::Act::Declare => (t.control_off, t.indicator, ink(), 500.0),
            draft::Act::Lock => (ink(), white, t.bg, 600.0),
            draft::Act::Ban => (blend(card(), bad(), 0.14), blend(card(), bad(), 0.24), bad(), 600.0),
        }
    };
    button(row(), key, name.clone()).h(ACT).px(15.0).gap(7.0).radius(PRESS).items_center().fill(fill).hover_fill(hover).on_press(move |s: &mut State, tx: &mut Tx| press(s, tx))
        .child(act_sign(a, words)).child(label(name, 15.0, weight, words).max_lines(1))
}

/// It's done, or on its way.
pub fn act_said(a: draft::Act, words: &str) -> El {
    let c = if a == draft::Act::Ban { bad() } else { ink() };
    row().h(ACT).gap(7.0).items_center().child(act_sign(a, c)).child(label(words, 15.0, 600.0, c)).role("status")
}

pub fn act_cancel(press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    button(row(), "act", "Cancel").h(ACT).px(15.0).radius(PRESS).items_center().fill(theme().control_off).hover_fill(theme().indicator).on_press(move |s: &mut State, tx: &mut Tx| press(s, tx)).child(label("Cancel", 15.0, 600.0, ink()))
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Path {
    let mut p = Path::new();
    for i in 0..24 {
        let (sin, cos) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
        let at = [cx + cos * r, cy + sin * r];
        p = if i == 0 { p.move_to(at) } else { p.line_to(at) };
    }
    p.close()
}

/// Changes the build you made, or makes one.
pub fn pencil(z: f32) -> El { sign(z, "M12 3 L15 6 L6.5 14.5 L2.8 15.2 L3.5 11.5 Z", ink()) }
pub fn bin(z: f32, c: Color) -> El { sign(z, "M3.5 5.5 H14.5 M7 5.5 V3.5 H11 V5.5 M5 5.5 L5.7 14.5 H12.3 L13 5.5", c) }
/// Drawn on a square of 18.
fn sign(z: f32, path: &str, c: Color) -> El { el().size(z, z).child(el().absolute((z - 18.0) / 2.0, (z - 18.0) / 2.0).size(18.0, 18.0).shape(Shape::new().stroke_path(&Path::from_svg(path), 1.6, LineCap::Round, c))) }

pub fn gear() -> El {
    let c = light();
    let sliders = Shape::new()
        .line([3.0, 6.0], [10.0, 6.0], 1.8, LineCap::Round, c).line([16.0, 6.0], [17.0, 6.0], 1.8, LineCap::Round, c).stroke_path(&circle(13.0, 6.0, 2.6), 1.8, LineCap::Round, c)
        .line([3.0, 14.0], [4.0, 14.0], 1.8, LineCap::Round, c).line([10.0, 14.0], [17.0, 14.0], 1.8, LineCap::Round, c).stroke_path(&circle(7.0, 14.0, 2.6), 1.8, LineCap::Round, c);
    button(row(), "settings", "Settings").help("Settings").size(28.0, 28.0).radius(6.0).center().hover_fill(theme().control_off).on_press(|s: &mut State| s.open_settings()).child(el().size(20.0, 20.0).shape(sliders))
}

pub fn back_button() -> El {
    let c = ink();
    let arrow = Shape::new().line([12.0, 4.0], [6.0, 10.0], 2.2, LineCap::Round, c).line([6.0, 10.0], [12.0, 16.0], 2.2, LineCap::Round, c);
    button(row(), "back", "Back").help("Back").size(34.0, 34.0).radius(PRESS).center().fill(card().alpha(0.85)).hover_fill(theme().control_off).on_press(|s: &mut State, tx: &mut Tx| s.back(tx)).child(el().size(20.0, 20.0).shape(arrow))
}

/// Filled for a champion of yours; a press adds it or takes it off.
pub fn star(on: bool, press: impl Fn(&mut State) + 'static) -> El {
    let p = Path::from_svg("M10 2.2 12.4 7.300 18 8 13.900 11.900 14.900 17.500 10 14.800 5.100 17.500 6.100 11.900 2 8 7.600 7.300Z");
    let shape = if on { Shape::new().fill_path(&p, ink()) } else { Shape::new().stroke_path(&p, 1.8, LineCap::Round, ink()) };
    let name = if on { "Remove from your champions" } else { "Add to your champions" };
    button(row(), "star", name).a11y_selected(on).help(name).size(34.0, 34.0).radius(PRESS).center().fill(card().alpha(0.85)).hover_fill(theme().control_off).on_press(move |s: &mut State| press(s)).child(el().size(20.0, 20.0).shape(shape))
}

pub fn shield(size: f32) -> El {
    let p = Path::from_svg("M10 1 18 4v6.5c0 5-3.6 7.8-8 9.5C5.6 18.3 2 15.500 2 10.500V4z");
    el().size(20.0, 20.0).shape(Shape::new().fill_path(&p, good())).ml((size - 20.0) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_tells_how_a_champion_usually_does_but_not_in_aram() {
        let mut s = State::new();
        let lanes = draft::Lanes([(103, [(0, 0), (71234, 36543), (0, 0), (0, 0), (0, 0)]), (1, [(0, 0), (29, 20), (0, 0), (0, 0), (0, 0)])].into());
        s.view.lanes = Some(std::sync::Arc::new(lanes));
        assert_eq!(usual(&s, 103), Some(["Wins 51.3% in mid".into(), "71,234 games".into()]));
        assert_eq!((usual(&s, 1), usual(&s, 2)), (None, None), "too few games, and nothing known");
        s.view.mode = "aram".into();
        assert_eq!(usual(&s, 103), None);
    }

    #[test]
    fn the_hexagon_closes_and_then_its_core_lights_up() {
        assert!(hexagon(0.3) != hexagon(0.5) && hexagon(0.7) != hexagon(0.8), "the line, and then the core");
        assert_eq!(hexagon(CLOSES), hexagon(5.0));
        for i in 0..=100 { hexagon(i as f32 / 100.0); }
    }

    #[test]
    fn every_window_size_gets_its_columns_and_keeps_them_when_zoomed() {
        for (w, h, room) in [(420.0, 420.0, Room::Small), (759.0, 1000.0, Room::Small), (960.0, 1040.0, Room::Half), (1179.0, 700.0, Room::Half), (1366.0, 728.0, Room::Full), (1920.0, 1040.0, Room::Full), (3840.0, 2100.0, Room::Full)] {
            assert_eq!(Room::of(w, h), room, "{w}");
            let k = room.zoom(w, h);
            assert!((1.0..=1.8).contains(&k), "{w}: {k}");
        }
        for (w, h) in [(1920.0, 1032.0), (1920.0, 1152.0), (2560.0, 1392.0)] {
            let k = Room::of(w, h).zoom(w, h);
            assert!(k >= Room::Half.zoom(960.0, h).min(1.2) && w / k >= 1480.0 && h / k >= 859.0, "a full screen has larger type and a whole page: {w} x {h}, {k}");
        }
    }

    #[test]
    fn the_zoom_never_wobbles_between_two_values() {
        for w in (420..3840).step_by(4) { for h in (420..2160).step_by(20) {
            let (w, h) = (w as f32, h as f32);
            let room = Room::of(w, h);
            let k = room.zoom(w, h);
            // As the view reads it back: divided by the zoom, then multiplied again.
            let (again_w, again_h) = (w / k * k, h / k * k);
            assert_eq!((Room::of(again_w, again_h), room.zoom(again_w, again_h)), (room, k), "{w} x {h}");
        } }
    }

    #[test]
    fn a_wider_window_makes_the_text_smaller_only_for_a_third_column() {
        for h in (440..2160).step_by(20) {
            let (mut last, mut was) = (0.0, Room::Small);
            for w in 600..2600 {
                let (w, h) = (w as f32, h as f32);
                let room = Room::of(w, h);
                let k = room.zoom(w, h);
                assert!(room > was || room == was && k >= last, "{w} x {h}: {last} to {k}");
                (last, was) = (k, room);
            }
        }
        assert_eq!(Room::of(1180.0, 1000.0), Room::Half, "tall and narrow");
    }
}
