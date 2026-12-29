//! Where Locket's marks go on League's HUD, and what they're made of (F16). League lays its HUD out on
//! a grid 1600 by 1200, and the loading screen on one 1920 by 1440; so do we. The look is League's own: its fonts, dark
//! teal plates with a thin brass edge, square icons. Each mark is a small `Piece`, and only one that changed is drawn again. No window here.

use crate::live::{AntiHeal, Beast, Cs, Fight, Lane, Leads, Look, Plan};
use crate::players::{Player, Teams};
use crate::power::{self, Light};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face { /** Beaufort: numbers, ranks. */ League, /** Spiegel SemiBold: words. */ Label, /** Spiegel: the quiet line on a loading screen card. */ Small }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { Left, Centre, Right }

/// What stands in a row of words.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Say(String, u32),
    /// In Beaufort, whatever the rest of the row is in.
    Number(String, u32),
    /// An ability's own icon with its key on it.
    Key { champion: i64, key: char },
    /// An item's icon.
    Item(i64),
    /// A rank's crest or a monster, by its name in `riot`.
    Icon(&'static str),
    /// A thin line between two things.
    Rule,
}

/// The plate behind a row, as wide as the row and what's left free beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Under { pub left: f32, pub right: f32, pub y: f32, pub h: f32, pub lit: bool }

/// All in pixels, from the piece's own corner.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// `y` is the line the letters stand on. It gets smaller rather than wider than `w`.
    Row { bits: Vec<Bit>, x: f32, y: f32, w: f32, size: f32, side: Side, face: Face, under: Option<Under> },
    /// Through all of these, with round ends.
    Line { at: Vec<(f32, f32)>, wide: f32, color: u32 },
    /// Who's ahead over the levels, as the window draws it, on whole pixels. `line` is how wide its line is.
    Curve { light: Box<Light>, at: [i32; 4], line: f32, colors: [u32; 3] },
    Dot { x: f32, y: f32, r: f32, color: u32 },
    /// League's plate, with a shadow: dark teal with a thin brass edge, brighter when it's `lit`.
    Card { x: f32, y: f32, w: f32, h: f32, lit: bool },
    /// A square-cut bar from `x` to `to`, changing from the first colour to the second. `edge` puts a dark line around it.
    Bar { x: f32, to: f32, y: f32, h: f32, colors: [u32; 2], edge: bool },
    /// A small brass square standing on its corner.
    Gem { x: f32, y: f32, r: f32 },
    /// Darkens what's behind text, softly at both ends.
    Shade { x: f32, y: f32, w: f32, h: f32 },
    /// Nothing to see, but the mouse can take hold of it: Windows lets it through where there is no colour at all.
    Grab { x: f32, y: f32, w: f32, h: f32 },
}

/// One mark. `key` tells it from the others, and the place is from the game's own corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub key: u8, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub ops: Vec<Op> }

const CREAM: u32 = 0xFFF0E6D2;
const STONE: u32 = 0xFFA09B8C;
const GOLD: u32 = 0xFFF0D878;
const WHITE: u32 = 0xFFFFFFFF;
const BRASS: u32 = 0xFFC8AA6E;
/// The curve where you're stronger, where they are, and even.
const CURVE: [u32; 3] = [0xFF26B3A3, 0xFFCF4332, 0xFF6B5E42];
/// The teams as League colours them for you: a bar from the middle out, and words.
const US: [u32; 3] = [0xFF2C7CC0, 0xFF5DB0F5, 0xFF8CC4F7];
const THEM: [u32; 3] = [0xFFB82E20, 0xFFEC5B49, 0xFFF28879];

/// Where the player dragged a mark to, as parts of the game's size, so that it's the same place at another one: 0 is the left or the
/// top and 1 the other end. The minions stand in your row, which is another one in another lane, so for them it's how far from there.
pub fn spot(key: u8, usual: [i32; 4], to: (i32, i32), game: (i32, i32)) -> (f32, f32) {
    let part = |from: i32, z: i32, to: i32, all: i32| if key == 22 { (to - from) as f32 / all.max(1) as f32 } else { (to as f32 / (all - z).max(1) as f32).clamp(0.0, 1.0) };
    (part(usual[0], usual[2], to.0, game.0), part(usual[1], usual[3], to.1, game.1))
}
/// And back: where that is now. Never outside the game.
pub fn put(key: u8, usual: [i32; 4], spot: (f32, f32), game: (i32, i32)) -> (i32, i32) {
    let at = |from: i32, z: i32, part: f32, all: i32| { let room = (all - z).max(0); (if key == 22 { from + (part * all as f32).round() as i32 } else { (part * room as f32).round() as i32 }).clamp(0, room) };
    (at(usual[0], usual[2], spot.0, game.0), at(usual[1], usual[3], spot.1, game.1))
}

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
    /// How much larger than `size` words are, so that they never get under `least` pixels however small the player made the HUD.
    fn grow(self, size: f32, least: f32) -> f32 { (least / self.u / size).max(1.0) }
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) { (self.dx + x * self.u, self.dy + y * self.u) }
    fn row(&self, bits: Vec<Bit>, x: f32, y: f32, w: f32, size: f32, side: Side, face: Face) -> Op {
        let (x, y) = self.at(x, y);
        Op::Row { bits, x, y, w: w * self.u, size: size * self.u, side, face, under: None }
    }
    /// A row from the left on a plate from `top`, `h` high, with `left` and `right` free beside it.
    fn plate(&self, bits: Vec<Bit>, x: f32, size: f32, [left, right, top, h]: [f32; 4], lit: bool) -> Op {
        let mut row = self.row(bits, x + left, top + h / 2.0 + 0.35 * size, 999.0, size, Side::Left, Face::League);
        if let Op::Row { under, .. } = &mut row { *under = Some(Under { left: left * self.u, right: right * self.u, y: self.at(0.0, top).1, h: h * self.u, lit }) }
        row
    }
    fn grab(&self, x: f32, y: f32, w: f32, h: f32) -> Op { let (x, y) = self.at(x, y); Op::Grab { x, y, w: w * self.u, h: h * self.u } }
    fn line(&self, at: &[(f32, f32)], wide: f32, color: u32) -> Op { Op::Line { at: at.iter().map(|p| self.at(p.0, p.1)).collect(), wide: wide * self.u, color } }
    fn bar(&self, x: f32, to: f32, y: f32, h: f32, colors: [u32; 2], edge: bool) -> Op { let ((x, y), to) = (self.at(x, y), self.at(to, y).0); Op::Bar { x, to, y, h: h * self.u, colors, edge } }
}

/// League's HUD at the left end of its size slider, of what it is at the right end. Measured on the ability bar of a real game at
/// 1080p (27 December): its icons are 0.595 of a pixel to a step of the grid there, where all of it would be 0.9.
const LEAST: f32 = 0.66;

/// How large League draws its HUD by its own size setting: `GlobalScale` is how far along the slider is, from 0 to 1. The
/// grid is 1600 by 1200 at the right end. What's between the two ends isn't measured.
pub fn size(setting: f32) -> f32 { LEAST + (1.0 - LEAST) * setting.clamp(0.0, 1.0) }

/// Where League has what the marks sit on, on its grid. These are patch 16.24's; League's own layout files say it for later ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    /// The scoreboard's first row: its top, and how high each is.
    row: [f32; 2],
    /// The number of minions in that row: left on the blue side, the same on a mirrored scoreboard, left on the red side, and the top.
    minions: [f32; 4],
    /// The inventory's corner.
    bag: [f32; 2],
    /// The score bar's left and lower edge, and the left of the frame rate under it.
    bar: [f32; 3],
    /// Whether the scoreboard, the inventory and the score bar follow the size of the HUD.
    grows: [bool; 3],
}

impl Default for Places {
    fn default() -> Places { Places { row: [347.0, 82.0], minions: [375.0, 591.0, 974.0, 377.0], bag: [973.0, 1030.0], bar: [1125.0, 37.0, 1443.0], grows: [false, true, false] } }
}

/// One part of a layout file: its place and size, and whether it follows the size of the HUD. Only if it still hangs where we expect.
fn part(v: &Value, name: &str, anchor: [f64; 2]) -> Option<([f32; 4], bool)> {
    let all = v.as_object()?;
    if let Some(p) = v.get("Position").filter(|p| p["UIRect"].is_object() && v["name"].as_str().is_some_and(|n| n.rsplit('/').next() == Some(name))) {
        let (r, a) = (&p["UIRect"], &p["Anchors"]["Anchor"]);
        if [0, 1].map(|i| a[i].as_f64()) != anchor.map(Some) || (r["SourceResolutionWidth"].as_i64(), r["SourceResolutionHeight"].as_i64()) != (Some(1600), Some(1200)) { return None }
        let n = |k: &str, i: usize| r[k][i].as_f64().map(|n| n as f32);
        return Some(([n("Position", 0)?, n("Position", 1)?, n("Size", 0)?, n("Size", 1)?], p["IgnoreGlobalScale"] != true))
    }
    all.values().find_map(|v| part(v, name, anchor))
}

impl Places {
    /// The layout files `read` is made from, in its order.
    pub const FILES: [&str; 4] = ["scoreboard/uibase", "scoreboard/sb_mirrored", "lol/playerinventory/uibase", "lol/lolgameheader/uibase"];

    /// All of it or nothing: with a part gone or somewhere impossible, what we have is the better guess.
    pub fn read([board, mirrored, bag, bar]: &[Value; 4]) -> Option<Places> {
        let ((row, grows), (blue, _), (red, _)) = (part(board, "SB_T1P0_PlayerSlot_Self", [0.5, 0.5])?, part(board, "SB_T1P0_CS_Text", [0.5, 0.5])?, part(board, "SB_T2P0_CS_Text", [0.5, 0.5])?);
        // This one only says what's different.
        let other = mirrored["__patches"].as_object()?.iter().find(|p| p.0.ends_with("/SB_T1P0_CS_Text"))?.1["Position.UIRect"]["Position"][0].as_f64()? as f32;
        let ((bag, bag_grows), (bar, bar_grows), (fps, _)) = (part(bag, "InventoryFrame", [0.5, 1.0])?, part(bar, "GameHeaderRegion", [1.0, 0.0])?, part(bar, "FPS", [1.0, 1.0])?);
        Places { row: [row[1], row[3]], minions: [blue[0], other, red[0], blue[1]], bag: [bag[0], bag[1]], bar: [bar[0], bar[1] + bar[3], fps[0]], grows: [grows, bag_grows, bar_grows] }.sound()
    }

    fn sound(self) -> Option<Places> {
        let Places { row: [top, high], minions: [blue, other, red, y], bag, bar: [left, low, fps], .. } = self;
        ((40.0..=120.0).contains(&high) && top >= 60.0 && top + 5.0 * high <= 1160.0 && (top..top + high).contains(&y) && [blue, other].iter().all(|x| (60.0..760.0).contains(x)) && (800.0..1500.0).contains(&red)
            && (200.0..1400.0).contains(&bag[0]) && (900.0..1180.0).contains(&bag[1]) && (700.0..1400.0).contains(&left) && (10.0..120.0).contains(&low) && (left + 200.0..1600.0).contains(&fps)).then_some(self)
    }

    pub fn pack(&self) -> String { json!([self.row, self.minions, self.bag, self.bar, self.grows]).to_string() }
    pub fn unpack(text: &str) -> Option<Places> { let (row, minions, bag, bar, grows) = serde_json::from_str(text).ok()?; Places { row, minions, bag, bar, grows }.sound() }
}

/// How League's HUD is set up on this PC: its size by `size`, where its parts are, and whether the scoreboard is mirrored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hud { pub size: f32, pub at: Places, pub mirrored: bool }
impl From<f32> for Hud { fn from(size: f32) -> Hud { Hud { size, at: Places::default(), mirrored: false } } }

/// "1,250" from 1250.
pub fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

/// `draw` on a window that League stretches its picture over, as 1920 by 1080 on a screen of 1920 by 1200. It gets the size the
/// picture has before it's squeezed; then each mark goes where that squeeze puts it, itself in its own shape.
pub fn stretched((w, h): (f32, f32), picture: Option<(f32, f32)>, draw: impl FnOnce((f32, f32)) -> Vec<Piece>) -> Vec<Piece> {
    let wide = picture.map_or(w, |(pw, ph)| pw / ph * h);
    // Less than a hundredth is only rounding.
    if (wide / w - 1.0).abs() < 0.01 { return draw((w, h)) }
    let mut all = draw((wide, h));
    for p in &mut all { p.x = (((p.x as f32 + p.w as f32 / 2.0) * w / wide - p.w as f32 / 2.0).round() as i32).clamp(0, (w as i32 - p.w).max(0)) }
    all
}

/// The marks while playing, on a game `w` by `h`. League's scoreboard and score bar stay as large as they are, whatever the size of the HUD.
pub fn playing((w, h): (f32, f32), hud: impl Into<Hud>, look: &Look) -> Vec<Piece> {
    let Hud { size, at, mirrored } = hud.into();
    // `across` and `down` say what a grid hangs from: 0 is the left or the top.
    let grid = |grows: bool, across: f32, down: f32| { let u = h / 1200.0 * if grows { size } else { 1.0 }; Grid { x: (w - 1600.0 * u) * across, y: (h - 1200.0 * u) * down, u } };
    let (middle, bottom, right, left) = (grid(at.grows[0], 0.5, 0.5), grid(at.grows[1], 0.5, 1.0), grid(at.grows[2], 1.0, 0.0), grid(false, 0.0, 0.0));
    [look.fight.as_ref().map(|f| fight(left, f, look.free)), look.cs.map(|c| minions(middle, &at, mirrored, c)), look.leads.map(|l| leads(middle, &at, l)), look.anti_heal.as_ref().map(|a| anti_heal(middle, &at, mirrored, a)), objectives(right, &at, look), buy_card(bottom, &at, look)].into_iter().flatten().collect()
}

/// The app's own curve at the top left: high where you're stronger. The dot is your level now, and the words say where it
/// turns. It's under the place where League shows a unit you clicked, and far above the chat.
fn fight(grid: Grid, f: &Fight, free: bool) -> Piece {
    let k = grid.grow(14.5, 13.5);
    let (left, top, w, h, z) = (17.0, 218.0, 184.0 * k, 75.0 * k, 14.5 * k);
    // The shadow is in pixels.
    let m = 7.0 / grid.u;
    grid.piece(20, [left - m, top - m, w + 2.0 * m, h + 2.0 * m], |p| {
        let s = k * p.u;
        let (x, y) = p.at(left, top);
        let corner = p.at(left + 13.0 * k, top + 8.0 * k);
        let at = [corner.0, corner.1, 158.0 * s, 38.0 * s].map(|n| n.round() as i32);
        let (level, line) = (f.level.clamp(1, 18) as f32, 2.5 * s);
        // On its line, which `looks::light` puts there.
        let dot = |r: f32, color| Op::Dot { x: at[0] as f32 + (level - 1.0) / 17.0 * at[2] as f32, y: at[1] as f32 + line / 2.0 + 0.5 + power::smooth(&f.light.y, level) * (at[3] as f32 - line - 1.0), r: r * s, color };
        let (word, rest) = f.say.split_once(' ').unwrap_or(("", &f.say));
        let mut bits = vec![Bit::Say(word.into(), match word { "Strong" => 0xFF78DBD0, "Even" => CREAM, _ => 0xFFE68576 })];
        match rest.rsplit_once(' ').filter(|r| r.1.parse::<u8>().is_ok()) {
            Some((middle, number)) => bits.extend([Bit::Say(format!(" {middle} "), 0xFFE6DEC8), Bit::Number(number.into(), CREAM)]),
            None => bits.push(Bit::Say(format!(" {rest}"), 0xFFE6DEC8)),
        }
        let mut ops = vec![
            Op::Card { x, y, w: w * p.u, h: h * p.u, lit: free },
            Op::Curve { light: Box::new(f.light.clone()), at, line, colors: CURVE },
            // Like League's own level beside your portrait.
            dot(6.0, BRASS), dot(4.6, 0xFF061214), dot(3.1, CREAM),
            p.row(bits, left + w / 2.0, top + 62.5 * k, w - 10.0 * k, z, Side::Centre, Face::Label),
        ];
        if free {
            // Four arrows: it can be dragged now.
            let (cx, cy) = (left + w - 10.5 * k, top + 10.5 * k);
            for (dx, dy) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
                let to = |along: f32, off: f32| (cx + (dx * along + dy * off) * k, cy + (dy * along + dx * off) * k);
                ops.extend([p.line(&[(cx, cy), to(4.5, 0.0)], 1.2 * k, BRASS), p.line(&[to(3.0, 1.5), to(4.5, 0.0), to(3.0, -1.5)], 1.2 * k, BRASS)]);
            }
        }
        ops
    })
}

/// Next item or component to recall for, on the upper edge of League's inventory. What's missing is white and has no coin, as
/// League's own gold right beside it is yellow. The edge lights up once there's gold for it, and while it can be dragged.
/// About to shop, a ward or trinket reminder stands after it.
fn buy_card(grid: Grid, at: &Places, look: &Look) -> Option<Piece> {
    let k = grid.grow(16.5, 14.5);
    let (left, h) = (at.bag[0] + 13.0, 31.0 * k);
    let top = at.bag[1] + 7.0 - h;
    let ready = look.buy.is_some_and(|b| b.need <= 0);
    let next = look.buy.map(|b| vec![Bit::Item(b.item), if ready { Bit::Say("READY".into(), CREAM) } else { Bit::Say(thousands(b.need), WHITE) }]);
    let all: Vec<Vec<Bit>> = next.into_iter().chain(look.ward.map(|i| vec![Bit::Item(i)])).collect();
    if all.is_empty() { return None }
    let w = if look.buy.is_some() { 130.0 } else { 0.0 } + if look.ward.is_some() { 54.0 } else { 0.0 };
    Some(grid.piece(21, [left - 3.0 * k, top - 3.0 * k, w * k, h + 6.0 * k], |p| {
        vec![p.plate(all.join(&Bit::Rule), left, if ready { 15.0 } else { 16.5 } * k, [5.0 * k, 10.0 * k, top, h], ready || look.free)]
    }))
}

/// A monster's picture, by its name in `riot`.
fn camp(b: Beast) -> &'static str { match b { Beast::Dragon => "camp-dragon", Beast::Elder => "camp-elder", Beast::Grubs => "camp-grubs", Beast::Herald => "camp-herald", Beast::Baron => "camp-baron" } }

/// What's on a clock, right under League's kills and your own score: an inhibitor that's down, the Baron's pit, the dragon's and
/// the next cannon wave. The plate ends left of League's frame rate and grows to the left, so each keeps its place all game,
/// whatever the others say. A buff's time is in the colour of who has it; an inhibitor's icon in its team's, as on the minimap.
fn objectives(grid: Grid, at: &Places, look: &Look) -> Option<Piece> {
    const PALE: u32 = 0xFFC8C3B5;
    let clock = |n: u64| format!("{}:{:02}", n / 60, n % 60);
    let pits = look.beasts.iter().map(|s| (camp(s.beast), match (s.left, s.buff) {
        (None, _) => ("UP".into(), GOLD),
        (Some(n), Some(ours)) => (clock(n), if ours { US[2] } else { THEM[2] }),
        (Some(n), None) => (if n > 60 { format!("{}m", n / 60) } else { clock(n) }, PALE),
    }));
    let all: Vec<_> = look.inhib.map(|i| (if i.ours { "inhib-us" } else { "inhib-them" }, (clock(i.left), PALE))).into_iter().chain(pits).chain(look.cannon.map(|n| ("cannon", (clock(n), PALE)))).collect();
    if all.is_empty() { return None }
    let k = grid.grow(15.0, 12.5);
    let (one, h, z, under) = (74.0 * k, 26.0 * k, 15.0 * k, at.bar[1] + 1.0);
    let (w, top) = (one * all.len() as f32, under + 1.5 / grid.u);
    let left = at.bar[2] - 23.0 - w;
    Some(grid.piece(24, [left - 3.0 * k, under, w + 6.0 * k, h + 6.0], |p| {
        let row = |bits, x| p.row(bits, x, top + h / 2.0 + 0.35 * z, 999.0, z, Side::Left, Face::League);
        let mut ops = vec![p.plate(vec![], left, z, [0.0, w, top, h], look.free)];
        for (i, (icon, (time, color))) in all.into_iter().enumerate() {
            let x = left + one * i as f32;
            if i > 0 { ops.push(row(vec![Bit::Rule], x - 0.8 * z)) }
            ops.push(row(vec![Bit::Icon(icon), Bit::Say(time, color)], x + 0.8 * z));
        }
        ops
    }))
}

/// Under League's own number of minions, in your row of the scoreboard.
fn minions(grid: Grid, at: &Places, mirrored: bool, c: Cs) -> Piece {
    let (x, y, z) = (at.minions[if c.right { 2 } else { mirrored as usize }] + 16.0, at.minions[3] + at.row[1] * c.row as f32 + 20.0, 14.5 * grid.grow(14.5, 13.0));
    let (sign, color) = if c.ahead > 0 { ('+', 0xFF68CCB4) } else { ('\u{2212}', 0xFFDF6C5A) };
    grid.piece(22, [x - z * 1.5, y - 2.0, z * 3.0, z * 1.4], |p| vec![p.row(vec![Bit::Say(format!("{sign}{}", c.ahead.abs()), color)], x, y + z * 0.85, z * 2.8, z, Side::Centre, Face::League), p.grab(x - z * 1.5, y - 2.0, z * 3.0, z * 1.4)])
}

/// On the enemy rows of the Tab scoreboard that heal, under their minions: the anti-heal part to buy.
fn anti_heal(grid: Grid, at: &Places, mirrored: bool, ah: &AntiHeal) -> Piece {
    let (x, z) = (at.minions[if ah.right { 2 } else { mirrored as usize }] + 16.0, 15.0 * grid.grow(15.0, 13.0));
    // As wide as it's high: the picture is 1.27 of a letter, and the space that `panel` leaves after it, 0.35, goes.
    let ([top, high], h) = (at.row, 1.27 * z + 4.0);
    grid.piece(25, [x - h, top, h * 2.0, 5.0 * high], |p| {
        ah.rows.iter().map(|&row| {
            let y = at.minions[3] + high * row as f32 + 18.0;
            p.plate(vec![Bit::Item(ah.item)], x - h / 2.0, z, [2.0, 2.0 - 0.35 * z, y, h], false)
        }).collect()
    })
}

/// `+1.1k`, `+2k` or `+475`.
fn compact_gold(n: i64) -> String {
    let a = n.abs();
    if a >= 1000 { format!("+{}k", format!("{:.1}", a as f64 / 1000.0).trim_end_matches(".0")) } else { format!("+{a}") }
}

/// On the lines between the rows of the scoreboard, where League has neither trinkets nor spells: a bar from the middle
/// towards whoever is ahead, with the gold.
fn leads(grid: Grid, at: &Places, l: Leads) -> Piece {
    let [top, high] = at.row;
    let z = 14.0 * grid.grow(14.0, 12.5);
    let half = 68.0 + z * 3.4;
    let most = l.lanes.iter().flatten().chain([&l.all]).map(|n| n.abs()).max().unwrap_or(0).max(1000) as f32;
    grid.piece(23, [800.0 - half, top - 16.0 - z, 2.0 * half, 5.0 * high + 8.0 + 2.0 * z], |p| {
        let one = |n: i64, y: f32| {
            let ([from, to, words], out) = (if n > 0 { US } else { THEM }, if (n > 0) != l.right { -1.0 } else { 1.0 });
            let w = (n.abs() as f32 / most * 56.0).max(6.0);
            let (gx, gy) = p.at(800.0, y);
            vec![
                p.bar(800.0 + 3.0 * out, 800.0 + (3.0 + w) * out, y, 2.5, [from, to], true),
                Op::Gem { x: gx, y: gy, r: 4.2 * p.u },
                p.row(vec![Bit::Say(compact_gold(n), words)], 800.0 + (w + 8.0) * out, y + z * 0.35, z * 3.4, z, if out < 0.0 { Side::Right } else { Side::Left }, Face::League),
                // Only the line itself: a click on a spell beside it is League's.
                p.grab(800.0 - half, y - z * 0.5, 2.0 * half, z),
            ]
        };
        [(l.all, top - 16.0)].into_iter().chain(l.lanes.into_iter().flatten().enumerate().map(|(i, n)| (n, top + high * (i + 1) as f32 - if i == 4 { 8.0 } else { 2.0 }))).filter(|x| x.0 != 0).flat_map(|(n, y)| one(n, y)).collect()
    })
}

/// A tip's words with the abilities in it as icons. "Your" and "their" say whose the next letter is; without either it's yours,
/// but for "No W for 12s" and "At 3 Q", which are about them.
fn spoken(say: &str, me: i64, them: i64) -> Vec<Bit> {
    let (mut all, mut text, mut theirs) = (vec![], String::new(), false);
    for (i, word) in say.split(' ').enumerate() {
        if i > 0 { text.push(' ') }
        match word.to_ascii_lowercase().as_str() { "your" => theirs = false, "their" | "they" | "them" | "no" | "at" | "the" => theirs = true, _ => {} }
        let bare = word.trim_end_matches(',');
        match bare.chars().next() {
            Some(key) if bare.len() == 1 && "QWER".contains(key) => {
                if !text.is_empty() { all.push(Bit::Say(std::mem::take(&mut text), CREAM)) }
                all.push(Bit::Key { champion: if theirs { them } else { me }, key });
                text.push_str(&word[1..]);
            }
            _ => text.push_str(word),
        }
    }
    if !text.is_empty() { all.push(Bit::Say(text, CREAM)) }
    all
}

/// Two lines, or one where the two halves are one sentence: "Hold E until W is used", as the icons say whose they are.
fn tip((head, say): &(String, String), me: i64, them: i64) -> Vec<Vec<Bit>> {
    let key = |c: &Option<char>| c.is_some_and(|c| "QWER".contains(c));
    let (hold, until) = (head.strip_prefix("Hold your ").filter(|r| r.len() == 1), say.strip_prefix("Until their ").filter(|r| r.as_bytes().get(1) == Some(&b' ')));
    if let (Some(mine), Some(rest)) = (hold.map(|r| r.chars().next()).filter(key).flatten(), until) && let Some(yours) = rest.chars().next().filter(|c| "QWER".contains(*c)) {
        let icon = |champion, key| Bit::Key { champion, key };
        return vec![vec![Bit::Say("Hold ".into(), CREAM), icon(me, mine), Bit::Say(" until ".into(), CREAM), icon(them, yours), Bit::Say(rest[1..].into(), CREAM)]]
    }
    [head, say].map(|s| spoken(s, me, them)).to_vec()
}

const RANKS: [&str; 11] = ["rank-unranked", "rank-iron", "rank-bronze", "rank-silver", "rank-gold", "rank-platinum", "rank-emerald", "rank-diamond", "rank-master", "rank-grandmaster", "rank-challenger"];
/// The crest for "Emerald IV".
fn crest(rank: &str) -> Option<&'static str> { let tier = rank.split(' ').next()?; RANKS.into_iter().find(|r| r[5..].eq_ignore_ascii_case(tier)) }
/// The marks on the loading screen: rank and one fact on every card, and what to do on your opponent's.
pub fn loading((w, h): (f32, f32), teams: &Teams, plan: &Plan, lane: &Lane) -> Vec<Piece> {
    let u = h / 1440.0;
    let grid = Grid { x: w / 2.0 - 960.0 * u, y: 0.0, u };
    let k = grid.grow(15.5, 11.5);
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
            // League's own layout has the upper row at 14. On a real loading screen with one card (25 December) it was 23 lower: that only leaves more room above the name.
            let (left, top) = (960.0 - (n as f32 * 390.0 - 6.0) / 2.0 + 390.0 * i as f32, if t == 0 { 14.0 } else { 736.0 });
            all.push(grid.piece((t * 5 + i) as u8, [left + 24.0, top + 300.0, 336.0, 202.0], |p| {
                let (x, y) = p.at(left + 24.0, top + 330.0);
                let mut ops = vec![Op::Shade { x, y, w: 336.0 * u, h: 172.0 * u }];
                // Everything stands above League's own name, which starts at 498: the ranks of a team all on one line.
                let (centre, up) = (left + 192.0, |by: f32| top + 484.0 - by * k);
                let lines = advice.map_or(vec![], |a| tip(a, plan.champion, who.champion));
                if !lines.is_empty() && !(who.rank.is_empty() && fact.is_none()) {
                    for out in [-1.0, 1.0] { ops.push(p.bar(centre, centre + 74.0 * k * out, up(53.5), 1.0, [0xFF6B5A33, 0x006B5A33], false)) }
                }
                let last = lines.len().saturating_sub(1);
                for (i, bits) in lines.into_iter().enumerate() { ops.push(p.row(bits, centre, up(69.0 + 30.0 * (last - i) as f32), 316.0, 17.0 * k, Side::Centre, Face::Label)) }
                if !who.rank.is_empty() { ops.push(p.row(crest(&who.rank).map(Bit::Icon).into_iter().chain([Bit::Say(who.rank.clone(), CREAM)]).collect(), centre, up(28.5), 316.0, 18.5 * k, Side::Centre, Face::League)) }
                if let Some(say) = fact { ops.push(p.row(vec![Bit::Say(say.clone(), STONE)], centre, up(5.5), 316.0, 15.5 * k, Side::Centre, Face::Small)) }
                ops
            }));
        }
    }
    all
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::live::{Buy, Down, Soon};
    use std::collections::HashMap;

    /// Every mark at once, more than ever shows: Ahri into Zed at level 6.
    pub fn full() -> Look {
        let plan = Plan { champion: 103, lane: "mid".into(), enemy: 238, edge: 0.0093, ..Default::default() };
        Look { fight: Lane::of(&plan).light.and_then(|l| Fight::of(&l, 6)), cs: Some(Cs { row: 2, right: false, ahead: 9 }), leads: Some(Leads { lanes: Some([-1100, 50, 1550, 0, -975]), all: -475, right: false }),
            beasts: vec![soon(Beast::Grubs, None), soon(Beast::Dragon, Some(120))], buy: Some(Buy { item: 3118, need: 650 }), ..Default::default() }
    }
    fn soon(beast: Beast, left: Option<u64>) -> Soon { Soon { beast, left, buff: None } }

    /// Every timer there is, about to shop with a ward reminder and enemy healers on Tab.
    pub fn late() -> Look {
        Look { inhib: Some(Down { ours: false, left: 220 }), beasts: vec![Soon { beast: Beast::Baron, left: Some(130), buff: Some(true) }, soon(Beast::Dragon, Some(240))], cannon: Some(48),
            buy: Some(Buy { item: 3118, need: 0 }), ward: Some(2055), anti_heal: Some(AntiHeal { item: 3916, rows: vec![0, 4], right: true }), ..Default::default() }
    }

    pub fn ten() -> (Teams, Plan, Lane) {
        let p = |champion, rank: &str, form: &str, fact: &str| Player { champion, rank: rank.into(), form: form.into(), fact: fact.into() };
        let blue = vec![p(266, "Gold III", "Won 52% of 41", "Aatrox main"), p(64, "Silver I", "Won 5 of last 12", "Lost last 3"), p(103, "Gold II", "Won 55% of 88", "Ahri main"), p(222, "Platinum IV", "Won 54% of 150", "Won last 4"), p(412, "Gold IV", "Won 3 of last 7", "")];
        let red = vec![p(420, "Gold I", "Won 53% of 203", "Only plays Illaoi"), p(254, "Platinum III", "Won 51% of 64", "Vi main"), p(238, "Emerald IV", "Won 58% of 311", "Only plays Zed"), p(51, "Grandmaster", "Won 48% of 25", ""), p(267, "Unranked", "", "")];
        ([blue, red], Plan { champion: 103, lane: "mid".into(), enemy: 238, foes: vec![420, 238], ..Default::default() }, Lane { tip: Some(("Hold your E".into(), "Until their W is used".into())), ..Default::default() })
    }

    /// Abilities as `238W`, crests not at all.
    fn read(bits: &[Bit]) -> String { bits.iter().map(|b| match b { Bit::Say(say, _) | Bit::Number(say, _) => say.clone(), Bit::Key { champion, key, .. } => format!("{champion}{key}"), Bit::Item(id) => format!("#{id}"), Bit::Icon(name) if name.starts_with("rank-") => String::new(), Bit::Icon(name) => format!("{} ", name.trim_start_matches("camp-")), Bit::Rule => ", ".into() }).collect() }
    /// Without the plates that stand alone, and the lines between things.
    fn says(p: &Piece) -> Vec<String> { p.ops.iter().filter_map(|o| match o { Op::Row { bits, .. } if bits.iter().any(|b| *b != Bit::Rule) => Some(read(bits)), _ => None }).collect() }

    #[test]
    fn marks_sit_on_leagues_hud() {
        let all = playing((1920.0, 1080.0), size(1.0), &full());
        let at = |key| all.iter().find(|p| p.key == key).map(|p| (p.x, p.y, p.w, p.h)).unwrap();
        assert_eq!(all.iter().map(says).collect::<Vec<_>>(), [vec!["Careful until level 12"], vec!["+9"], vec!["+475", "+1.1k", "+50", "+1.6k", "+975"], vec!["grubs UP", "dragon 2m"], vec!["#3118650"]], "an even lane says nothing");
        // Under the unit you clicked, which League shows down to 150 with its buffs under that, and above the chat, which starts at 780.
        let (x, y, w, h) = at(20);
        assert!(x >= 0 && y > 180 && x + w < 220 && y + h < 300, "{x},{y} {w}x{h}");
        // On the upper edge of the inventory, which starts at 973 and 1030 on the grid.
        let (x, y, w, h) = at(21);
        assert!(x >= 1031 && x + w < 1263 && y > 860 && y + h <= 937, "{x},{y} {w}x{h}");
        // On the grid hung from the top right corner League's score bar starts at 1125 and is 38 high, and the frame rate
        // under it starts at 1430: 480 + 1125 * .9 = 1492, 34 and 1767.
        let strip = |hud| playing((1920.0, 1080.0), hud, &full()).into_iter().find(|p| p.key == 24).unwrap();
        let s = strip(1.0);
        assert!(s.x > 1492 && s.x + s.w <= 1767 && s.y >= 34 && s.y + s.h < 64, "under the kills and the score, left of the frame rate: {s:?}");
        assert_eq!(strip(0.6), s, "the score bar doesn't follow the size of the HUD");
        // On 720p the frame rate starts at 320 + 1430 * .6 = 1178.
        let small = playing((1280.0, 720.0), 1.0, &full()).into_iter().find(|p| p.key == 24).unwrap();
        assert!(small.x + small.w <= 1178, "left of the frame rate on a small screen too: {small:?}");
        let last = Look { beasts: vec![soon(Beast::Baron, Some(60)), soon(Beast::Elder, Some(9))], ..Default::default() };
        assert_eq!(says(&playing((1920.0, 1080.0), 1.0, &last)[0]), ["baron 1:00", "elder 0:09"]);
        assert_eq!([size(0.0), size(1.0), size(3.0)], [0.66, 1.0, 1.0]);
        assert!(playing((1920.0, 1080.0), 1.0, &Look::default()).is_empty());
    }

    #[test]
    fn every_timer_keeps_its_place_and_shopping_stays_over_the_inventory() {
        let of = |look: &Look, key| playing((1920.0, 1080.0), 1.0, look).into_iter().find(|p| p.key == key).unwrap();
        let strip = of(&late(), 24);
        assert_eq!(says(&strip), ["inhib-them 3:40", "baron 2:10", "dragon 4m", "cannon 0:48"]);
        assert_eq!(says(&of(&late(), 21)), ["#3118READY, #2055"]);
        assert_eq!(says(&of(&Look { buy: None, ..late() }, 21)), ["#2055"], "with the build done");
        assert_eq!(says(&of(&late(), 25)), ["#3916", "#3916"], "anti-heal on the healing enemy rows");
        // Where a picture stands on the screen: the dragon doesn't move when an inhibitor falls or a time gets shorter.
        let place = |look: &Look, name: &str| { let p = of(look, 24); p.ops.iter().find_map(|o| match o { Op::Row { bits, x, .. } if bits.contains(&Bit::Icon(if name == "dragon" { "camp-dragon" } else { "cannon" })) => Some((p.x as f32 + x).round()), _ => None }).unwrap() };
        let calm = Look { inhib: None, cannon: Some(9), ..late() };
        assert_eq!(["dragon", "cannon"].map(|n| place(&calm, n)), ["dragon", "cannon"].map(|n| place(&late(), n)));
        // Whose buff it is shows in its colour.
        let color = |ours| of(&Look { beasts: vec![Soon { beast: Beast::Elder, left: Some(90), buff: Some(ours) }], ..Default::default() }, 24).ops.iter().find_map(|o| match o { Op::Row { bits, .. } => bits.iter().find_map(|b| match b { Bit::Say(_, c) => Some(*c), _ => None }), _ => None });
        assert_eq!([true, false].map(color), [Some(US[2]), Some(THEM[2])]);
        // Left of the frame rate, which starts at 320 + 1430 * .6 on 720p, and no wider than the inventory, which is 258 wide.
        let small = playing((1280.0, 720.0), 1.0, &late()).into_iter().find(|p| p.key == 24).unwrap();
        assert!(strip.x + strip.w <= 1767 && small.x + small.w <= 1178, "{strip:?} {small:?}");
        let bag = of(&late(), 21);
        assert!(bag.x + bag.w <= 240 + (1231.0 * 0.9) as i32, "{bag:?}");
    }

    #[test]
    fn marks_stay_where_they_were_dragged() {
        let at = |(w, h): (i32, i32), look: &Look| playing((w as f32, h as f32), 1.0, look).into_iter().map(|p| (p.key, [p.x, p.y, p.w, p.h])).collect::<HashMap<_, _>>();
        let (small, large) = ((1920, 1080), (2560, 1440));
        let (a, b) = (at(small, &full()), at(large, &full()));
        for key in 20..=24 {
            let to = (300, 400);
            let s = spot(key, a[&key], to, small);
            assert_eq!(put(key, a[&key], s, small), to, "{key} is where it was let go");
            let (x, y) = put(key, b[&key], s, large);
            assert!((x - 400).abs() < 12 && (y - 533).abs() < 12, "{key} at another size: {x},{y}");
            for far in [(0.0, 0.0), (1.0, 1.0), (-3.0, 7.0)] { let ((x, y), [_, _, w, h]) = (put(key, a[&key], far, small), a[&key]); assert!(x >= 0 && y >= 0 && x + w <= 1920 && y + h <= 1080, "{key} stays in the game") }
        }
        // Moved in one lane, the minions are as far from your row in another one.
        let top = at(small, &Look { cs: Some(Cs { row: 0, right: false, ahead: 9 }), ..full() })[&22];
        let s = spot(22, a[&22], (a[&22][0] + 50, a[&22][1] + 10), small);
        assert_eq!(put(22, top, s, small), (top[0] + 50, top[1] + 10));
        // With Tab held each has something to take hold of, and the plates light up.
        for p in playing((1920.0, 1080.0), 1.0, &Look { free: true, ..full() }) {
            assert!(p.ops.iter().any(|o| match o { Op::Grab { .. } | Op::Card { lit: true, .. } => true, Op::Row { under: Some(u), .. } => u.lit, _ => false }), "{}", p.key);
        }
    }

    #[test]
    fn a_lead_points_at_the_team_that_has_it() {
        // The blue side is on the left for everyone, and your team is blue for you: seen in games of a player on the red side.
        let line = |n: i64, right: bool| {
            let p = leads(Grid { x: 0.0, y: 0.0, u: 1.0 }, &Places::default(), Leads { lanes: None, all: n, right });
            let Op::Bar { to, colors, .. } = &p.ops[0] else { panic!("a bar") };
            (to + p.x as f32 > 800.0, colors[0])
        };
        assert_eq!([line(900, false), line(-900, false), line(900, true), line(-900, true)], [(false, US[0]), (true, THEM[0]), (true, US[0]), (false, THEM[0])]);
        let x = |right| minions(Grid { x: 0.0, y: 0.0, u: 1.0 }, &Places::default(), false, Cs { row: 0, right, ahead: -5 });
        assert!(x(false).x < 800 && x(true).x > 800 && says(&x(true)) == ["\u{2212}5"]);
    }

    #[test]
    fn the_scoreboard_marks_dont_follow_the_size_of_the_hud() {
        let board = |hud: Hud| playing((1920.0, 1080.0), hud, &full()).into_iter().filter(|p| [22, 23].contains(&p.key)).collect::<Vec<_>>();
        let all = board(size(1.0).into());
        assert_eq!(board(size(0.0).into()), all, "League's scoreboard is as large at both ends of its slider");
        // The third row is from 347 + 2 * 82 = 511 to 593 on the grid, so from 460 to 534 at 1080p; the box of
        // League's number ends at 377 + 22 + 164 = 563, so at 507, and our letters start 5 under the mark's own top.
        let m = &all[0];
        assert!(m.y + 5 > 507&& m.y + m.h <= 534 && m.x < 240 + 338 + 16 && m.x + m.w > 240 + 338 + 16, "{m:?}");
        // A lane's line is in its own row, under the spells, which end 70 below the row's top.
        let lines: Vec<f32> = all[1].ops.iter().filter_map(|o| match o { Op::Bar { y, .. } => Some((y + all[1].y as f32) / 0.9), _ => None }).collect();
        for (y, i) in lines[1..].iter().zip([0.0, 1.0, 2.0, 4.0]) { let y = y - 347.0 - 82.0 * i; assert!(y > 72.0 && y < 82.0, "{lines:?}") }
        // Mirrored, League's number on the blue side stands at 591 instead of 375.
        let other = board(Hud { mirrored: true, ..size(0.0).into() });
        assert_eq!((other[0].x - m.x, other[0].y, &other[1]), (194, m.y, &all[1]));
    }

    #[test]
    fn marks_follow_a_stretched_picture() {
        let at = |size, picture| stretched(size, picture, |s| playing(s, 1.0, &full()));
        let plain = playing((1920.0, 1200.0), 1.0, &full());
        assert_eq!([at((1920.0, 1200.0), None), at((1920.0, 1200.0), Some((1920.0, 1200.0)))], [plain.clone(), plain]);
        assert_eq!(at((2560.0, 1440.0), Some((1920.0, 1080.0))), playing((2560.0, 1440.0), 1.0, &full()), "the same shape only gets larger");
        // League's number of minions is at (391 + 160 / 0.9) * 0.9 = 512 + 80 = 592 of 1920 across in its picture, and still is once that's made taller.
        let wide = at((1920.0, 1200.0), Some((1920.0, 1080.0)));
        let m = wide.iter().find(|p| p.key == 22).unwrap();
        assert!((m.x as f32 + m.w as f32 / 2.0 - 592.0).abs() < 2.0, "{m:?}");
        assert!((m.y as f32 - (397.0 + 164.0 - 2.0)).abs() < 2.0, "{m:?}");
        assert!(wide.iter().all(|p| p.x >= 0 && p.x + p.w <= 1920));
    }

    #[test]
    fn places_come_from_leagues_layout() {
        let part = |name: &str, [x, y, w, h]: [i32; 4], anchor: [f32; 2], fixed: bool| {
            let mut p = json!({"UIRect": {"Position": [x, y], "Size": [w, h], "SourceResolutionWidth": 1600, "SourceResolutionHeight": 1200}, "Anchors": {"Anchor": anchor}});
            if fixed { p["IgnoreGlobalScale"] = json!(true) }
            json!({"name": format!("ClientStates/UIBase/{name}"), "Position": p})
        };
        let files = |dy: i32, anchor: f32| [
            json!({"{1}": part("SB_T1P0_PlayerSlot_Self", [167, 347 + dy, 631, 82], [0.5, anchor], true), "{2}": part("SB_T1P0_CS_Text", [375, 377 + dy, 35, 22], [0.5, 0.5], true), "{3}": part("SB_T2P0_CS_Text", [974, 377 + dy, 35, 22], [0.5, 0.5], true)}),
            json!({"__patches": {"ClientStates/SB_T1P0/SB_T1P0_CS_Text": {"Position.UIRect": {"Position": [591, 377 + dy], "Size": [35, 22]}}}}),
            json!({"{4}": part("InventoryFrame", [973, 1030, 258, 178], [0.5, 1.0], false)}),
            json!({"{5}": part("GameHeaderRegion", [1125, -1, 475, 38], [1.0, 0.0], true), "{6}": part("FPS", [1443, 40, 51, 19], [1.0, 1.0], true)})];
        assert_eq!(Places::read(&files(0, 0.5)), Some(Places::default()), "as in patch 16.24");
        // A patch moves the scoreboard: the marks go with it.
        let at = Places::read(&files(40, 0.5)).unwrap();
        assert_eq!(Places::unpack(&at.pack()), Some(at));
        let y = |at| playing((1600.0, 1200.0), Hud { at, ..1.0.into() }, &full()).iter().map(|p| (p.key, p.y)).collect::<HashMap<_, _>>();
        let (old, new) = (y(Places::default()), y(at));
        assert_eq!([20, 21, 22, 23, 24].map(|k| new[&k] - old[&k]), [0, 0, 40, 40, 0]);
        assert_eq!([Places::read(&files(900, 0.5)), Places::read(&files(0, 0.0)), Places::read(&[json!({}), json!({}), json!({}), json!({})])], [None; 3], "nothing we can't make sense of");
        assert_eq!([Places::unpack(""), Places::unpack("[[1,2],[1,2,3,4],[1,2],[1,2,3],[true,true,true]]")], [None; 2]);
    }

    #[test]
    fn words_stay_readable_on_a_small_hud() {
        for (h, hud) in [(720.0, 0.5), (1080.0, 0.65), (1080.0, 1.0), (1440.0, 1.0)] {
            for p in playing((h * 16.0 / 9.0, h), hud, &full()) { for o in &p.ops { match o {
                Op::Row { size, .. } => assert!(*size >= 12.49, "{size} at {h} and {hud}"),
                Op::Curve { at, .. } => assert!(at[2] >= 141 && at[3] >= 34, "{at:?} at {h} and {hud}"),
                _ => {}
            } } }
        }
    }

    #[test]
    fn marks_stay_inside_the_game() {
        let (teams, plan, lane) = ten();
        for (w, h) in [(1280, 720), (1366, 768), (1920, 1080), (1920, 1200), (2560, 1440), (3440, 1440), (3840, 2160)] {
            for hud in [0.5, size(0.0), size(1.0), 1.5] {
                for p in playing((w as f32, h as f32), hud, &full()).iter().chain(&playing((w as f32, h as f32), hud, &late())).chain(&loading((w as f32, h as f32), &teams, &plan, &lane)) {
                    assert!(p.x >= 0 && p.y >= 0 && p.x + p.w <= w && p.y + p.h <= h, "{w}x{h}: {} at {},{} {}x{}", p.key, p.x, p.y, p.w, p.h);
                }
            }
        }
    }

    #[test]
    fn every_card_gets_its_own_rank_and_your_opponent_the_tip() {
        let (teams, plan, lane) = ten();
        let all = loading((1920.0, 1080.0), &teams, &plan, &lane);
        assert_eq!(all.len(), 10);
        assert_eq!((all[0].x, all[0].y, all[7].x, all[7].y), (249, 235, 834, 777));
        assert_eq!(says(&all[7]), ["Hold 103E until 238W is used", "Emerald IV", "Only plays Zed"]);
        assert_eq!((says(&all[8]), says(&all[9])), (vec!["Grandmaster".into(), "Won 48% of 25".into()], vec!["Unranked".into()]), "how much they win only without anything better");
        // In the bot lane both of them get one, and the support's stays when the other isn't known.
        let bot = Lane { partner: Some(("Dodge the bubble".into(), "Stand behind your wave".into())), ..lane.clone() };
        let all = loading((1920.0, 1080.0), &teams, &Plan { partner: 267, enemy: 0, ..plan.clone() }, &bot);
        assert_eq!(says(&all[9]), ["Dodge the bubble", "Stand behind your wave", "Unranked"]);
        assert_eq!(says(&all[7]).len(), 2);
        // The same champion on both sides: the tip belongs to the other one.
        let mirror = [vec![Player { champion: 238, ..Default::default() }], vec![Player { champion: 238, ..Default::default() }, Player { champion: 122, ..Default::default() }]];
        let all = loading((1920.0, 1080.0), &mirror, &Plan { champion: 238, ..plan }, &lane);
        assert_eq!(all.iter().map(|p| p.key).collect::<Vec<_>>(), [5], "and a card with nothing on it stays League's");
    }

    #[test]
    fn a_tip_shows_the_right_champions_ability() {
        let of = |head: &str, say: &str| tip(&(head.into(), say.into()), 1, 2).iter().map(|b| read(b)).collect::<Vec<_>>();
        assert_eq!(of("Parry it", "Your W stuns them instead"), ["Parry it", "Your 1W stuns them instead"]);
        assert_eq!(of("Bait the block", "Q first, E once their W ends"), ["Bait the block", "1Q first, 1E once their 2W ends"]);
        assert_eq!(of("Hold your E", "Until their passive is gone"), ["Hold your 1E", "Until their passive is gone"]);
        // Every letter in every pair's first answer is an ability that answer is really about.
        let all = crate::duels::everyone();
        for &me in &all { for &them in &all {
            let (me_, them_) = (1, 2);
            let Some(a) = crate::duels::answers(me, them).into_iter().next() else { continue };
            for b in tip(&(a.head.clone(), a.say.clone()), me_, them_).into_iter().flatten() {
                if let Bit::Key { champion, key, .. } = b { assert!(if champion == them_ { a.theirs.key == key } else { a.yours.iter().any(|t| t.key == key) }, "{me} into {them}: {} / {}", a.head, a.say) }
            }
        } }
    }

    #[test]
    fn numbers_and_crests() {
        assert_eq!([7, 650, 1250, 12005].map(thousands), ["7", "650", "1,250", "12,005"]);
        assert_eq!([475, -1100, 2040].map(compact_gold), ["+475", "+1.1k", "+2k"]);
        assert!([Beast::Dragon, Beast::Elder, Beast::Grubs, Beast::Herald, Beast::Baron].into_iter().map(camp).chain(["coin"]).all(|n| crate::riot::icon(n).is_some()));
        assert_eq!([crest("Emerald IV"), crest("Unranked"), crest("Grandmaster"), crest("")], [Some("rank-emerald"), Some("rank-unranked"), Some("rank-grandmaster"), None]);
        assert!(RANKS.iter().all(|r| crate::riot::icon(r).is_some()));
    }
}
