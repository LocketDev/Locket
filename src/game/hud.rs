//! Where hexlite's marks go on League's HUD, and what they're made of (F16). League lays its HUD out on
//! a grid 1600 by 1200, and the loading screen on one 1920 by 1440; so do we. The look is hexlite's own: white
//! Barlow and one thin line. Each mark is a small `Piece`, and only one that changed is drawn again. No window here.

use crate::live::{Buy, Cs, Fight, Lane, Leads, Look, Plan, Soon};
use crate::players::{Player, Teams};
use crate::power::{self, Light};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face { /** Barlow SemiBold, nearly everything. */ Bold, /** Barlow Medium, the quiet line on a loading screen card. */ Medium }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { Left, Centre, Right }

/// What stands in a row of words.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Say(String, u32),
    /// An ability's own icon with its key on it, in the theme's light.
    Key { champion: i64, key: char, light: u32 },
    /// An item's icon.
    Item(i64),
    /// A rank's crest, by its name in `riot`.
    Crest(&'static str),
}

/// All in pixels, from the piece's own corner.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// `y` is the line the letters stand on. It gets smaller rather than wider than `w`. `under` is a thin line below it.
    Row { bits: Vec<Bit>, x: f32, y: f32, w: f32, size: f32, side: Side, face: Face, under: Option<u32> },
    /// Through all of these, with round ends.
    Line { at: Vec<(f32, f32)>, wide: f32, color: u32 },
    /// Who's ahead over the levels, as the window draws it, on whole pixels. `line` is how wide its line is.
    Curve { light: Box<Light>, at: [i32; 4], line: f32, colors: [u32; 3] },
    Dot { x: f32, y: f32, r: f32, color: u32 },
    /// An outline with round corners; `x` to `h` go through the middle of the line.
    Ring { x: f32, y: f32, w: f32, h: f32, r: f32, wide: f32, color: u32 },
    /// A filled rounded rectangle.
    Plate { x: f32, y: f32, w: f32, h: f32, r: f32, color: u32 },
    /// Darkens what's behind text, softly at both ends.
    Shade { x: f32, y: f32, w: f32, h: f32 },
}

/// One mark. `key` tells it from the others, and the place is from the game's own corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub key: u8, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub ops: Vec<Op> }

const INK: u32 = 0xFFF3F4F5;
const DIM: u32 = 0xFFC3C7CC;
const GOOD: u32 = 0xFF6FD08C;
const BAD: u32 = 0xFFFF7B6B;
const EVEN: u32 = 0xFF8B9197;
/// The teams as League colours them for you, for lines and for words.
const US: [u32; 2] = [0xFF4FA1EA, 0xFF8CC4F7];
const THEM: [u32; 2] = [0xFFE73F2C, 0xFFFF8A78];

/// Where a grid's own corner falls, and how large one step of it is.
#[derive(Clone, Copy)]
struct Grid { x: f32, y: f32, u: f32 }

/// Turns places on the grid into the piece's own pixels.
struct Pen { dx: f32, dy: f32, u: f32 }

impl Grid {
    fn piece(self, key: u8, [x, y, w, h]: [f32; 4], ops: impl FnOnce(&Pen) -> Vec<Op>) -> Piece {
        let (l, t) = ((self.x + x * self.u).floor(), (self.y + y * self.u).floor());
        let (r, b) = ((self.x + (x + w) * self.u).ceil(), (self.y + (y + h) * self.u).ceil());
        Piece { key, x: l as i32, y: t as i32, w: (r - l) as i32, h: (b - t) as i32, ops: ops(&Pen { dx: self.x - l, dy: self.y - t, u: self.u }) }
    }
    /// Words, on this grid: 17 of its steps, and never under 15 pixels however small the player made the HUD.
    fn words(self) -> f32 { (15.0 / self.u).max(17.0) }
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) { (self.dx + x * self.u, self.dy + y * self.u) }
    fn row(&self, bits: Vec<Bit>, x: f32, y: f32, w: f32, size: f32, side: Side) -> Op {
        let (x, y) = self.at(x, y);
        Op::Row { bits, x, y, w: w * self.u, size: size * self.u, side, face: Face::Bold, under: None }
    }
    fn text(&self, say: impl Into<String>, x: f32, y: f32, w: f32, size: f32, side: Side, color: u32) -> Op { self.row(vec![Bit::Say(say.into(), color)], x, y, w, size, side) }
    fn line(&self, at: &[(f32, f32)], wide: f32, color: u32) -> Op { Op::Line { at: at.iter().map(|p| self.at(p.0, p.1)).collect(), wide: wide * self.u, color } }
}

/// League's HUD at the left end of its size slider, of what it is at the right end. Measured on the ability bar of a real game at
/// 1080p (27 December): its icons are 0.595 of a pixel to a step of the grid there, where all of it would be 0.9.
const LEAST: f32 = 0.66;

/// How large League draws its HUD by its own size setting: `GlobalScale` is how far along the slider is, from 0 to 1. The
/// grid is 1600 by 1200 at the right end. What's between the two ends isn't measured.
pub fn size(setting: f32) -> f32 { LEAST + (1.0 - LEAST) * setting.clamp(0.0, 1.0) }

/// "1,250" from 1250.
pub fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

/// The marks while playing, on a game `w` by `h`. `hud` is what `size` says, `light` the theme's light colour.
pub fn playing((w, h): (f32, f32), hud: f32, look: &Look, light: u32) -> Vec<Piece> {
    let u = h / 1200.0 * hud;
    let bottom = Grid { x: w / 2.0 - 800.0 * u, y: h - 1200.0 * u, u };
    let middle = Grid { y: h / 2.0 - 600.0 * u, ..bottom };
    // League's score bar stays as large as it is, whatever the size of the HUD (seen in two players' games).
    let u = h / 1200.0;
    let top = Grid { x: w - 1600.0 * u, y: 0.0, u };
    [look.fight.as_ref().map(|f| fight(bottom, f)), look.cs.map(|c| minions(middle, c)), look.leads.map(|l| leads(middle, l)), objectives(top, &look.beasts, light), look.buy.map(|b| buy_card(bottom, b))].into_iter().flatten().collect()
}

/// The app's own curve above your portrait: high where you're stronger. The dot is your level now, and the words say where
/// it turns. It's as large as its words, so a small HUD doesn't make it too small to read.
fn fight(grid: Grid, f: &Fight) -> Piece {
    let z = grid.words();
    let k = z / 17.0;
    let (w, h) = (184.0 * k, 48.0 * k);
    let (px, pt, pb) = (12.0 * k, 11.0 * k, 8.0 * k);
    let (right, foot, wide) = (447.0 - 7.0 * k, 1030.0, (z * 10.5).max(w));
    let (card_w, card_h) = (wide + 2.0 * px, pt + h + 6.0 * k + z * 1.15 + pb);
    let (card_x, card_y) = (right - card_w, foot - card_h);
    grid.piece(20, [card_x - 2.0 * k, card_y - 2.0 * k, card_w + 4.0 * k, card_h + 4.0 * k], |p| {
        let s = k * p.u;
        let (cx, cy) = p.at(card_x, card_y);
        let corner = p.at(card_x + (card_w - w) / 2.0, card_y + pt);
        let at = [corner.0, corner.1, w * p.u, h * p.u].map(|n| n.round() as i32);
        let (level, line) = (f.level.clamp(1, 18) as f32, 2.5 * s);
        // On its line, which `looks::light` puts there.
        let x = at[0] as f32 + (level - 1.0) / 17.0 * at[2] as f32;
        let y = at[1] as f32 + line / 2.0 + 0.5 + power::smooth(&f.light.y, level) * (at[3] as f32 - line - 1.0);
        let bits = match f.say.split_once(' ') {
            Some((word, rest)) => vec![Bit::Say(word.into(), if word == "Strong" { GOOD } else { BAD }), Bit::Say(format!(" {rest}"), INK)],
            None => vec![Bit::Say(f.say.clone(), INK)],
        };
        let (border_w, border_c) = if f.unlocked { ((0.9 * s).max(0.9), 0x40FFFFFF) } else { ((0.7 * s).max(0.7), 0x16FFFFFF) };
        let mut ops = vec![
            Op::Plate { x: cx, y: cy, w: card_w * p.u, h: card_h * p.u, r: 8.0 * s, color: 0xC8101214 },
            Op::Ring { x: cx + 0.5 * s, y: cy + 0.5 * s, w: card_w * p.u - s, h: card_h * p.u - s, r: 8.0 * s, wide: border_w, color: border_c },
            Op::Curve { light: Box::new(f.light.clone()), at, line, colors: [GOOD, BAD, EVEN] },
            Op::Dot { x, y, r: 5.5 * s, color: 0xE6101214 }, Op::Dot { x, y, r: 4.0 * s, color: INK },
            p.row(bits, card_x + card_w / 2.0, foot - pb - z * 0.15, wide, z, Side::Centre),
        ];
        if f.unlocked {
            for dx in [-6.0, 0.0, 6.0] {
                let (gx, gy) = p.at(card_x + card_w / 2.0 + dx * k, card_y + 5.0 * k);
                ops.push(Op::Dot { x: gx, y: gy, r: (1.3 * s).max(1.1), color: 0x88FFFFFF });
            }
        }
        ops
    })
}

/// Next item or component to recall for, aligned above League's item slots.
fn buy_card(grid: Grid, b: Buy) -> Piece {
    let z = grid.words();
    let k = z / 17.0;
    let (w, h) = (96.0 * k, 32.0 * k);
    let (left, foot) = (956.0, 1042.0);
    let top = foot - h;
    grid.piece(21, [left - 2.0 * k, top - 2.0 * k, w + 4.0 * k, h + 4.0 * k], |p| {
        let s = k * p.u;
        let (cx, cy) = p.at(left, top);
        let (label, color) = if b.need <= 0 { ("Ready".into(), GOOD) } else { (format!("{}g", thousands(b.need)), INK) };
        let border = if b.need <= 0 { 0x486FD08C } else { 0x16FFFFFF };
        vec![
            Op::Plate { x: cx, y: cy, w: w * p.u, h: h * p.u, r: 6.0 * s, color: 0xCC101214 },
            Op::Ring { x: cx + 0.5 * s, y: cy + 0.5 * s, w: w * p.u - s, h: h * p.u - s, r: 6.0 * s, wide: (0.7 * s).max(0.7), color: border },
            p.row(vec![Bit::Item(b.item), Bit::Say(format!(" {label}"), color)], left + w / 2.0, foot - h * 0.28, w - 10.0 * k, z, Side::Centre),
        ]
    })
}

/// For a jungler: the next two epic monsters, one under League's kills and one under your own score, so that the four make
/// a block: both start from its middle, in the greys of the score. League's frame rate starts further right, so on a small
/// screen, where the words take more of the grid, the block moves left.
fn objectives(grid: Grid, all: &[Soon], light: u32) -> Option<Piece> {
    const NAME: u32 = 0xFFA3A6A9;
    const TIME: u32 = 0xFFCCCCCC;
    let z = grid.words();
    let each = z * 7.1;
    let middle = (1411.0 - each).min(1289.0);
    let foot = 42.0 + z * 0.8;
    let all = &all[..all.len().min(2)];
    (!all.is_empty()).then(|| grid.piece(24, [middle - each - 9.0, 38.0, 2.0 * each + 18.0, foot + z * 0.55 - 36.0], |p| all.iter().enumerate().map(|(i, s)| {
        let (time, color) = match s.left { Some(n) if n > 60 => (format!("{} min", n / 60), TIME), Some(n) => (format!("{}:{:02}", n / 60, n % 60), TIME), None => ("up".to_string(), light) };
        let (x, side) = match (all.len(), i) { (1, _) => (middle, Side::Centre), (_, 0) => (middle - 7.0, Side::Right), _ => (middle + 7.0, Side::Left) };
        let mut row = p.row(vec![Bit::Say(format!("{} ", s.beast.name()), NAME), Bit::Say(time, color)], x, foot, each, z, side);
        if let Op::Row { under, .. } = &mut row { *under = s.left.is_none().then_some(light) }
        row
    }).collect()))
}

/// Under League's own number of minions, in your row of the scoreboard.
fn minions(grid: Grid, c: Cs) -> Piece {
    let (x, y, z) = (if c.right { 990.0 } else { 391.0 }, 347.0 + 82.0 * c.row as f32 + 52.0, grid.words());
    grid.piece(22, [x - z * 1.5, y - 2.0, z * 3.0, z * 1.3], |p| vec![p.text(format!("{}{}", if c.ahead > 0 { '+' } else { '\u{2212}' }, c.ahead.abs()), x, y + z * 0.85, z * 2.8, z, Side::Centre, if c.ahead > 0 { GOOD } else { BAD })])
}

/// Compact League-style gold lead: `+1.1k` or `+475`.
fn compact_gold(n: i64) -> String {
    let a = n.abs();
    if a >= 1000 { format!("+{:.1}k", a as f64 / 1000.0) } else { format!("+{a}") }
}

/// Between the two sides of the scoreboard: a native-looking bar and compact gold lead toward whoever is ahead.
fn leads(grid: Grid, l: Leads) -> Piece {
    let z = grid.words();
    let half = 88.0 + z * 3.0;
    let most = l.lanes.iter().flatten().chain([&l.all]).map(|n| n.abs()).max().unwrap_or(0).max(1000) as f32;
    grid.piece(23, [800.0 - half, 326.0 - z, 2.0 * half, 427.0 + 2.0 * z], |p| {
        let one = |n: i64, y: f32| {
            let ([line, words], out) = (if n > 0 { US } else { THEM }, if (n > 0) != l.right { -1.0 } else { 1.0 });
            let w = (n.abs() as f32 / most * 64.0).max(6.0);
            let (px, py) = p.at(800.0 - 72.0, y - 10.0);
            let to = [(800.0 + 1.5 * out, y), (800.0 + w * out, y)];
            vec![
                Op::Plate { x: px, y: py, w: 144.0 * p.u, h: 20.0 * p.u, r: 4.0 * p.u, color: 0x990D1117 },
                p.line(&to, 2.5, line),
                p.line(&[(800.0, y - 5.0), (800.0, y + 5.0)], 1.5, 0x99C8CDD2),
                p.text(compact_gold(n), 800.0 + (w + 6.0) * out, y + z * 0.32, z * 3.2, z, if out < 0.0 { Side::Right } else { Side::Left }, words),
            ]
        };
        [(l.all, 326.0)].into_iter().chain(l.lanes.into_iter().flatten().enumerate().map(|(i, n)| (n, 425.0 + 82.0 * i as f32))).filter(|x| x.0 != 0).flat_map(|(n, y)| one(n, y)).collect()
    })
}

/// A tip's words with the abilities in it as icons. "Your" and "their" say whose the next letter is; without either it's yours,
/// but for "No W for 12s" and "At 3 Q", which are about them.
fn spoken(say: &str, me: i64, them: i64, light: u32) -> Vec<Bit> {
    let (mut all, mut text, mut theirs) = (vec![], String::new(), false);
    for (i, word) in say.split(' ').enumerate() {
        if i > 0 { text.push(' ') }
        match word.to_ascii_lowercase().as_str() { "your" => theirs = false, "their" | "they" | "them" | "no" | "at" | "the" => theirs = true, _ => {} }
        let bare = word.trim_end_matches(',');
        match bare.chars().next() {
            Some(key) if bare.len() == 1 && "QWER".contains(key) => {
                if !text.is_empty() { all.push(Bit::Say(std::mem::take(&mut text), INK)) }
                all.push(Bit::Key { champion: if theirs { them } else { me }, key, light });
                text.push_str(&word[1..]);
            }
            _ => text.push_str(word),
        }
    }
    if !text.is_empty() { all.push(Bit::Say(text, INK)) }
    all
}

/// Two lines, or one where the two halves are one sentence: "Hold E until W is used", as the icons say whose they are.
fn tip((head, say): &(String, String), me: i64, them: i64, light: u32) -> Vec<Vec<Bit>> {
    let key = |c: &Option<char>| c.is_some_and(|c| "QWER".contains(c));
    let (hold, until) = (head.strip_prefix("Hold your ").filter(|r| r.len() == 1), say.strip_prefix("Until their ").filter(|r| r.as_bytes().get(1) == Some(&b' ')));
    if let (Some(mine), Some(rest)) = (hold.map(|r| r.chars().next()).filter(key).flatten(), until) && let Some(yours) = rest.chars().next().filter(|c| "QWER".contains(*c)) {
        let icon = |champion, key| Bit::Key { champion, key, light };
        return vec![vec![Bit::Say("Hold ".into(), INK), icon(me, mine), Bit::Say(" until ".into(), INK), icon(them, yours), Bit::Say(rest[1..].into(), INK)]]
    }
    [head, say].map(|s| spoken(s, me, them, light)).to_vec()
}

const RANKS: [&str; 11] = ["rank-unranked", "rank-iron", "rank-bronze", "rank-silver", "rank-gold", "rank-platinum", "rank-emerald", "rank-diamond", "rank-master", "rank-grandmaster", "rank-challenger"];
/// The crest for "Emerald IV".
fn crest(rank: &str) -> Option<&'static str> { let tier = rank.split(' ').next()?; RANKS.into_iter().find(|r| r[5..].eq_ignore_ascii_case(tier)) }

/// The marks on the loading screen: rank and one fact on every card, and what to do on your opponent's.
pub fn loading((w, h): (f32, f32), teams: &Teams, plan: &Plan, lane: &Lane, light: u32) -> Vec<Piece> {
    let u = h / 1440.0;
    let grid = Grid { x: w / 2.0 - 960.0 * u, y: 0.0, u };
    // The enemies are on the side with most of those seen in champ select, and without you when nobody was.
    let foes = |t: &Vec<Player>| 2 * t.iter().filter(|p| [plan.enemy, plan.partner].contains(&p.champion) || plan.foes.contains(&p.champion)).count() as i32 - t.iter().any(|p| p.champion == plan.champion) as i32;
    let theirs = usize::from(foes(&teams[1]) >= foes(&teams[0]));
    let mut all = vec![];
    for (t, team) in teams.iter().enumerate() {
        let n = team.len().min(5);
        for (i, who) in team.iter().take(n).enumerate() {
            let advice = match who.champion { _ if t != theirs => None, c if c == plan.enemy => lane.tip.as_ref(), c if c == plan.partner => lane.partner.as_ref(), _ => None };
            // How much they win only when there's nothing better to say.
            let fact = [&who.fact, &who.form].into_iter().find(|s| !s.is_empty());
            if who.rank.is_empty() && fact.is_none() && advice.is_none() { continue }
            // The upper row is measured on a real loading screen (25 December), the lower one fits what League puts around it.
            let (left, top) = (960.0 - (n as f32 * 390.0 - 6.0) / 2.0 + 390.0 * i as f32, if t == 0 { 37.0 } else { 740.0 });
            all.push(grid.piece((t * 5 + i) as u8, [left + 24.0, top + 300.0, 336.0, 240.0], |p| {
                let (x, y) = p.at(left + 24.0, top + 300.0);
                let mut ops = vec![Op::Shade { x, y, w: 336.0 * u, h: 240.0 * u }];
                // Above League's own name, the ranks of a team all on one line.
                let centre = left + 192.0;
                let lines = advice.map_or(vec![], |a| tip(a, plan.champion, who.champion, light));
                let first = 405.0 - 42.0 * lines.len().saturating_sub(1) as f32;
                for (i, bits) in lines.into_iter().enumerate() { ops.push(p.row(bits, centre, top + first + 42.0 * i as f32, 320.0, 23.0, Side::Centre)) }
                if !who.rank.is_empty() { ops.push(p.row(crest(&who.rank).map(Bit::Crest).into_iter().chain([Bit::Say(who.rank.clone(), INK)]).collect(), centre, top + 458.0, 320.0, 25.0, Side::Centre)) }
                if let Some(say) = fact {
                    let mut row = p.text(say.as_str(), centre, top + 484.0, 320.0, 19.0, Side::Centre, DIM);
                    if let Op::Row { face, .. } = &mut row { *face = Face::Medium }
                    ops.push(row);
                }
                ops
            }));
        }
    }
    all
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::live::Beast;

    pub const LIGHT: u32 = 0xFFDFE2E5;

    /// Every mark at once, more than ever shows: Ahri into Zed at level 6.
    pub fn full() -> Look {
        let plan = Plan { champion: 103, lane: "mid".into(), enemy: 238, edge: 0.0093, ..Default::default() };
        Look { fight: Lane::of(&plan).light.and_then(|l| Fight::of(&l, 6)), cs: Some(Cs { row: 2, right: false, ahead: 9 }), leads: Some(Leads { lanes: Some([-1100, 50, 1550, 0, -975]), all: -475, right: false }),
            beasts: vec![Soon { beast: Beast::Grubs, left: None }, Soon { beast: Beast::Dragon, left: Some(120) }], buy: Some(Buy { item: 3118, need: 650 }) }
    }

    pub fn ten() -> (Teams, Plan, Lane) {
        let p = |champion, rank: &str, form: &str, fact: &str| Player { champion, rank: rank.into(), form: form.into(), fact: fact.into() };
        let blue = vec![p(266, "Gold III", "Won 52% of 41", "Aatrox main"), p(64, "Silver I", "Won 5 of last 12", "Lost last 3"), p(103, "Gold II", "Won 55% of 88", "Ahri main"), p(222, "Platinum IV", "Won 54% of 150", "Won last 4"), p(412, "Gold IV", "Won 3 of last 7", "")];
        let red = vec![p(122, "Gold I", "Won 53% of 203", "Only plays Darius"), p(254, "Platinum III", "Won 51% of 64", "Vi main"), p(238, "Emerald IV", "Won 58% of 311", "Only plays Zed"), p(51, "Grandmaster", "Won 48% of 25", ""), p(267, "Unranked", "", "")];
        ([blue, red], Plan { champion: 103, lane: "mid".into(), enemy: 238, foes: vec![122, 238], ..Default::default() }, Lane { tip: Some(("Hold your E".into(), "Until their W is used".into())), ..Default::default() })
    }

    /// Abilities as `238W`, crests not at all.
    fn read(bits: &[Bit]) -> String { bits.iter().map(|b| match b { Bit::Say(say, _) => say.clone(), Bit::Key { champion, key, .. } => format!("{champion}{key}"), Bit::Item(id) => format!("#{id}"), Bit::Crest(_) => String::new() }).collect() }
    fn says(p: &Piece) -> Vec<String> { p.ops.iter().filter_map(|o| match o { Op::Row { bits, .. } => Some(read(bits)), _ => None }).collect() }

    #[test]
    fn marks_sit_on_leagues_hud() {
        let all = playing((1920.0, 1080.0), size(1.0), &full(), LIGHT);
        let at = |key| all.iter().find(|p| p.key == key).map(|p| (p.x, p.y, p.w, p.h)).unwrap();
        assert_eq!(all.iter().map(says).collect::<Vec<_>>(), [vec!["Careful until level 12"], vec!["+9"], vec!["+475", "+1.1k", "+50", "+1.6k", "+975"], vec!["Grubs up", "Dragon 2 min"], vec!["#3118 650g"]], "an even lane says nothing");
        // Above the portrait, which starts at 1033 on the grid, and left of the buffs, which start at 450.
        let (x, y, w, h) = at(20);
        assert!(x + w <= 645 && y + h <= 1080 - 150, "{x},{y} {w}x{h}");
        // On the grid hung from the top right corner League's score bar starts at 1125 and is 38 high, and the frame rate
        // under it starts at 1430: 480 + 1125 * .9 = 1492, 34 and 1767.
        let strip = |hud| playing((1920.0, 1080.0), hud, &full(), LIGHT).into_iter().find(|p| p.key == 24).unwrap();
        let s = strip(1.0);
        assert!(s.x > 1492 && s.x + s.w <= 1767 && s.y >= 34 && s.y + s.h < 64, "under the kills and the score, left of the frame rate: {s:?}");
        assert_eq!(strip(0.6), s, "the score bar doesn't follow the size of the HUD");
        // On 720p the frame rate starts at 320 + 1430 * .6 = 1178.
        let small = playing((1280.0, 720.0), 1.0, &full(), LIGHT).into_iter().find(|p| p.key == 24).unwrap();
        assert!(small.x + small.w <= 1178, "left of the frame rate on a small screen too: {small:?}");
        let last = Look { beasts: vec![Soon { beast: Beast::Baron, left: Some(60) }, Soon { beast: Beast::Elder, left: Some(9) }], ..Default::default() };
        assert_eq!(says(&playing((1920.0, 1080.0), 1.0, &last, LIGHT)[0]), ["Baron 1:00", "Elder 0:09"]);
        assert_eq!([size(0.0), size(1.0), size(3.0)], [0.66, 1.0, 1.0]);
        assert!(playing((1920.0, 1080.0), 1.0, &Look::default(), LIGHT).is_empty());
    }

    #[test]
    fn a_lead_points_at_the_team_that_has_it() {
        // The blue side is on the left for everyone, and your team is blue for you: seen in games of a player on the red side.
        let line = |n: i64, right: bool| {
            let p = leads(Grid { x: 0.0, y: 0.0, u: 1.0 }, Leads { lanes: None, all: n, right });
            let Op::Line { at, color, .. } = &p.ops[1] else { panic!("a line") };
            (at[1].0 + p.x as f32 > 800.0, *color)
        };
        assert_eq!([line(900, false), line(-900, false), line(900, true), line(-900, true)], [(false, US[0]), (true, THEM[0]), (true, US[0]), (false, THEM[0])]);
        let x = |right| minions(Grid { x: 0.0, y: 0.0, u: 1.0 }, Cs { row: 0, right, ahead: -5 });
        assert!(x(false).x < 800 && x(true).x > 800 && says(&x(true)) == ["\u{2212}5"]);
    }

    #[test]
    fn words_stay_readable_on_a_small_hud() {
        for (h, hud) in [(720.0, 0.5), (1080.0, 0.65), (1080.0, 1.0), (1440.0, 1.0)] {
            for p in playing((h * 16.0 / 9.0, h), hud, &full(), LIGHT) { for o in &p.ops { match o {
                Op::Row { size, .. } => assert!(*size >= 14.99, "{size} at {h} and {hud}"),
                Op::Curve { at, .. } => assert!(at[2] >= 148 && at[3] >= 38, "{at:?} at {h} and {hud}"),
                _ => {}
            } } }
        }
    }

    #[test]
    fn marks_stay_inside_the_game() {
        let (teams, plan, lane) = ten();
        for (w, h) in [(1280, 720), (1366, 768), (1920, 1080), (1920, 1200), (2560, 1440), (3440, 1440), (3840, 2160)] {
            for hud in [0.5, size(0.0), size(1.0), 1.5] {
                for p in playing((w as f32, h as f32), hud, &full(), LIGHT).iter().chain(&loading((w as f32, h as f32), &teams, &plan, &lane, LIGHT)) {
                    assert!(p.x >= 0 && p.y >= 0 && p.x + p.w <= w && p.y + p.h <= h, "{w}x{h}: {} at {},{} {}x{}", p.key, p.x, p.y, p.w, p.h);
                }
            }
        }
    }

    #[test]
    fn every_card_gets_its_own_rank_and_your_opponent_the_tip() {
        let (teams, plan, lane) = ten();
        let all = loading((1920.0, 1080.0), &teams, &plan, &lane, LIGHT);
        assert_eq!(all.len(), 10);
        assert_eq!((all[0].x, all[0].y, all[7].x, all[7].y), (249, 252, 834, 780));
        assert_eq!(says(&all[7]), ["Hold 103E until 238W is used", "Emerald IV", "Only plays Zed"]);
        assert_eq!((says(&all[8]), says(&all[9])), (vec!["Grandmaster".into(), "Won 48% of 25".into()], vec!["Unranked".into()]), "how much they win only without anything better");
        // In the bot lane both of them get one, and the support's stays when the other isn't known.
        let bot = Lane { partner: Some(("Dodge the bubble".into(), "Stand behind your wave".into())), ..lane.clone() };
        let all = loading((1920.0, 1080.0), &teams, &Plan { partner: 267, enemy: 0, ..plan.clone() }, &bot, LIGHT);
        assert_eq!(says(&all[9]), ["Dodge the bubble", "Stand behind your wave", "Unranked"]);
        assert_eq!(says(&all[7]).len(), 2);
        // The same champion on both sides: the tip belongs to the other one.
        let mirror = [vec![Player { champion: 238, ..Default::default() }], vec![Player { champion: 238, ..Default::default() }, Player { champion: 122, ..Default::default() }]];
        let all = loading((1920.0, 1080.0), &mirror, &Plan { champion: 238, ..plan }, &lane, LIGHT);
        assert_eq!(all.iter().map(|p| p.key).collect::<Vec<_>>(), [5], "and a card with nothing on it stays League's");
    }

    #[test]
    fn a_tip_shows_the_right_champions_ability() {
        let of = |head: &str, say: &str| tip(&(head.into(), say.into()), 1, 2, LIGHT).iter().map(|b| read(b)).collect::<Vec<_>>();
        assert_eq!(of("Parry it", "Your W stuns them instead"), ["Parry it", "Your 1W stuns them instead"]);
        assert_eq!(of("Bait the block", "Q first, E once their W ends"), ["Bait the block", "1Q first, 1E once their 2W ends"]);
        assert_eq!(of("Hold your E", "Until their passive is gone"), ["Hold your 1E", "Until their passive is gone"]);
        // Every letter in every pair's first answer is an ability that answer is really about.
        let all = crate::duels::everyone();
        for &me in &all { for &them in &all {
            let (me_, them_) = (1, 2);
            let Some(a) = crate::duels::answers(me, them).into_iter().next() else { continue };
            for b in tip(&(a.head.clone(), a.say.clone()), me_, them_, LIGHT).into_iter().flatten() {
                if let Bit::Key { champion, key, .. } = b { assert!(if champion == them_ { a.theirs.key == key } else { a.yours.iter().any(|t| t.key == key) }, "{me} into {them}: {} / {}", a.head, a.say) }
            }
        } }
    }

    #[test]
    fn numbers_and_crests() {
        assert_eq!([7, 650, 1250, 12005].map(thousands), ["7", "650", "1,250", "12,005"]);
        assert_eq!([crest("Emerald IV"), crest("Unranked"), crest("Grandmaster"), crest("")], [Some("rank-emerald"), Some("rank-unranked"), Some("rank-grandmaster"), None]);
        assert!(RANKS.iter().all(|r| crate::riot::icon(r).is_some()));
    }
}
