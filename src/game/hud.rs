//! Where hexlite's marks go on League's HUD, and what they're made of (F16). League lays its HUD out on
//! a grid 1600 by 1200, and the loading screen on one 1920 by 1440; so do we, with its own fonts and
//! colours. Each mark is a small `Piece`, and only one that changed is drawn again. No window here.

use crate::live::{Leads, Lane, Look, Next, Plan, Point};
use crate::players::{Player, Teams};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face { /** Beaufort, nearly everything. */ League, /** Spiegel, small print on the loading screen. */ Small }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { Left, Centre }

/// All in pixels, from the piece's own corner.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// `y` is the line the letters stand on. It gets smaller rather than wider than `w`.
    Text { say: String, x: f32, y: f32, w: f32, size: f32, side: Side, face: Face, color: u32, /** An outline, as League gives numbers on icons. */ edge: bool },
    /// League's level-up button, lit.
    Lit { x: f32, y: f32, w: f32, h: f32 },
    Film { x: f32, y: f32, w: f32, h: f32, color: u32 },
    Item { item: i64, x: f32, y: f32, size: f32, alpha: f32 },
    /// Darkens what's behind text, softly at both ends.
    Shade { x: f32, y: f32, w: f32, h: f32 },
}

/// One mark. `key` tells it from the others, and the place is from the game's own corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub key: u8, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub ops: Vec<Op> }

const CREAM: u32 = 0xFFF0E6D2;
const DIM: u32 = 0xFFA09B8C;
const TEAL: u32 = 0xFFA0CECC;
const GOLD: u32 = 0xFFFFF799;
const SCORE: u32 = 0x9EFFF88C;
const BLUE: u32 = 0xFF4FA1EA;
const RED: u32 = 0xFFE73F2C;
const FILM: u32 = 0x77000000;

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
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) { (self.dx + x * self.u, self.dy + y * self.u) }
    #[allow(clippy::too_many_arguments)]
    fn text(&self, say: impl Into<String>, x: f32, y: f32, w: f32, size: f32, side: Side, color: u32, edge: bool) -> Op {
        let (x, y) = self.at(x, y);
        Op::Text { say: say.into(), x, y, w: w * self.u, size: size * self.u, side, face: Face::League, color, edge }
    }
    fn small(&self, say: &str, x: f32, y: f32, w: f32) -> Op {
        let (x, y) = self.at(x, y);
        Op::Text { say: say.into(), x, y, w: w * self.u, size: 17.0 * self.u, side: Side::Centre, face: Face::Small, color: DIM, edge: false }
    }
}

/// League's font sizes are in points on its grid.
const PT: f32 = 4.0 / 3.0;

/// How large League draws its HUD by its own size setting. The grid is 1600 by 1200 at 100%; `GlobalScale` is a
/// multiplier on that, and 0 is League's unset/old default, which still draws at 100% (the client's default is 1.0).
pub fn size(setting: f32) -> f32 { if setting <= 0.0 { 1.0 } else { setting.clamp(0.5, 1.5) } }

/// Two lines about as long as each other: "Play safe" and "until level 12".
fn halves(say: &str) -> [&str; 2] {
    say.match_indices(' ').map(|(i, _)| [&say[..i], &say[i + 1..]]).min_by_key(|h| h[0].len().max(h[1].len())).unwrap_or([say, ""])
}

/// "1,250" from 1250.
pub fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

/// The marks while playing, on a game `w` by `h`. `hud` is what `size` says.
pub fn playing((w, h): (f32, f32), hud: f32, look: &Look) -> Vec<Piece> {
    let u = h / 1200.0 * hud;
    let bottom = Grid { x: w / 2.0 - 800.0 * u, y: h - 1200.0 * u, u };
    let middle = Grid { y: h / 2.0 - 600.0 * u, ..bottom };
    let top = Grid { x: w - 1600.0 * u, y: 0.0, u };
    let care = |say: &String| {
        // Beside your portrait, where League leaves room.
        let two = halves(say);
        bottom.piece(20, [300.0, 984.0, 180.0, 46.0], |p| (0..2).map(|i| p.text(two[i], 390.0, 1005.6 + 18.2 * i as f32, 170.0, 13.0 * PT, Side::Centre, TEAL, false)).collect())
    };
    [look.care.as_ref().map(care), look.point.map(|n| point(bottom, n)), look.next.map(|n| next(bottom, n)), look.cs.map(|c| minions(top, c)), look.leads.map(|l| leads(middle, l))].into_iter().flatten().collect()
}

/// League's own button for the ability to level is lit, and the others you could press step back.
fn point(grid: Grid, n: Point) -> Piece {
    grid.piece(21, [537.0, 985.0, 299.0, 76.0], |p| {
        [547.0, 621.0, 695.0, 768.0].into_iter().enumerate().filter(|(i, _)| n.open[*i]).map(|(i, left)| {
            if i == n.best { let (x, y) = p.at(left, 995.0); return Op::Lit { x, y, w: 58.0 * p.u, h: 56.0 * p.u } }
            let (x, y) = p.at(left + 3.0, 998.0);
            Op::Film { x, y, w: 52.0 * p.u, h: 50.0 * p.u, color: FILM }
        }).collect()
    })
}

/// The next item, faint in the place it will go to, with the gold that's still missing.
fn next(grid: Grid, n: Next) -> Piece {
    let (left, top) = (990.0 + 54.0 * (n.place % 3) as f32, 1052.0 + 52.0 * (n.place / 3) as f32);
    grid.piece(22, [left - 2.0, top - 2.0, 50.0, 50.0], |p| {
        let (x, y) = p.at(left, top);
        let mut ops = vec![Op::Item { item: n.item, x, y, size: 46.0 * p.u, alpha: if n.missing > 0 { 0.38 } else { 0.62 } }];
        if n.missing > 0 { ops.push(p.text(thousands(n.missing), left + 23.0, top + 41.5, 44.0, 12.0 * PT, Side::Centre, GOLD, true)) }
        ops
    })
}

/// Right after League's own number of minions.
fn minions(grid: Grid, (digits, ahead): (usize, i64)) -> Piece {
    let left = 1452.0 + 9.2 * digits as f32;
    grid.piece(23, [left - 2.0, 4.0, 40.0, 26.0], |p| vec![p.text(format!("{ahead:+}"), left, 23.6, 36.0, 13.0 * PT, Side::Left, SCORE, false)])
}

/// Between the two sides of the scoreboard: how much more gold in items your side has.
fn leads(grid: Grid, l: Leads) -> Piece {
    grid.piece(24, [740.0, 312.0, 120.0, 460.0], |p| {
        let one = |n: i64, y: f32, pt: f32| (n != 0).then(|| p.text(format!("{}{}", if n > 0 { '+' } else { '-' }, thousands(n.abs())), 800.0, y + 0.874 * pt * PT, 112.0, pt * PT, Side::Centre, if n > 0 { BLUE } else { RED }, false));
        let lanes = l.lanes.into_iter().flatten().enumerate().filter_map(|(i, n)| one(n, 418.0 + 82.0 * i as f32, 11.0));
        one(l.all, 318.0, 12.0).into_iter().chain(lanes).collect()
    })
}

/// The marks on the loading screen: rank and form on every card, and what to do on your opponent's.
pub fn loading((w, h): (f32, f32), teams: &Teams, plan: &Plan, lane: &Lane) -> Vec<Piece> {
    let u = h / 1440.0;
    let grid = Grid { x: w / 2.0 - 960.0 * u, y: 0.0, u };
    // The enemies are on the side with most of those seen in champ select, and without you when nobody was.
    let foes = |t: &Vec<Player>| 2 * t.iter().filter(|p| [plan.enemy, plan.partner].contains(&p.champion) || plan.foes.contains(&p.champion)).count() as i32 - t.iter().any(|p| p.champion == plan.champion) as i32;
    let theirs = usize::from(foes(&teams[1]) >= foes(&teams[0]));
    let mut all = vec![];
    for (t, team) in teams.iter().enumerate() {
        let n = team.len().min(5);
        for (i, who) in team.iter().take(n).enumerate() {
            let tip = match who.champion { _ if t != theirs => None, c if c == plan.enemy => lane.tip.as_ref(), c if c == plan.partner => lane.partner.as_ref(), _ => None };
            if who.rank.is_empty() && who.form.is_empty() && who.fact.is_empty() && tip.is_none() { continue }
            // The upper row is measured on a real loading screen (25 December), the lower one fits what League puts around it.
            let (left, top) = (960.0 - (n as f32 * 390.0 - 6.0) / 2.0 + 390.0 * i as f32, if t == 0 { 37.0 } else { 740.0 });
            all.push(grid.piece((t * 5 + i) as u8, [left + 24.0, top + 300.0, 336.0, 240.0], |p| {
                let (x, y) = p.at(left + 24.0, top + 300.0);
                let mut ops = vec![Op::Shade { x, y, w: 336.0 * u, h: 240.0 * u }];
                // Above League's own name, the ranks of a team all on one line.
                let centre = left + 192.0;
                if let Some((head, say)) = tip { for (t, line) in [(head, 344.0), (say, 370.0)] { ops.push(p.text(t.as_str(), centre, top + line + 20.9, 324.0, 21.0, Side::Centre, CREAM, false)) } }
                ops.push(p.text(&*who.rank, centre, top + 436.0, 324.0, 24.0, Side::Centre, CREAM, false));
                for (say, line) in [&who.form, &who.fact].into_iter().filter(|s| !s.is_empty()).zip([442.0, 465.0]) { ops.push(p.small(say, centre, top + line + 16.9, 324.0)) }
                ops
            }));
        }
    }
    all
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn full() -> Look {
        Look { care: Some("Play safe until level 12".into()), point: Some(Point { best: 3, open: [true, true, false, true] }), next: Some(Next { place: 4, item: 3118, missing: 650 }), cs: Some((2, 6)), leads: Some(Leads { lanes: Some([-1100, 50, 1550, 0, -975]), all: -475 }) }
    }

    pub fn ten() -> (Teams, Plan, Lane) {
        let p = |champion, rank: &str, form: &str, fact: &str| Player { champion, rank: rank.into(), form: form.into(), fact: fact.into() };
        let blue = vec![p(266, "Gold III", "Won 52% of 41", "Aatrox main"), p(64, "Silver I", "Won 5 of last 12", "Lost last 3"), p(103, "Gold II", "Won 55% of 88", "Ahri main"), p(222, "Platinum IV", "Won 54% of 150", "Won last 4"), p(412, "Gold IV", "Won 3 of last 7", "")];
        let red = vec![p(122, "Gold I", "Won 53% of 203", "Only plays Darius"), p(254, "Platinum III", "Won 51% of 64", "Vi main"), p(238, "Emerald IV", "Won 58% of 311", "Only plays Zed"), p(51, "Grandmaster", "Won 48% of 25", ""), p(267, "Unranked", "", "")];
        ([blue, red], Plan { champion: 103, lane: "mid".into(), enemy: 238, foes: vec![122, 238], ..Default::default() }, Lane { tip: Some(("Hold your E".into(), "Until their W is used".into())), ..Default::default() })
    }

    fn says(p: &Piece) -> Vec<&str> { p.ops.iter().filter_map(|o| match o { Op::Text { say, .. } => Some(say.as_str()), _ => None }).collect() }

    #[test]
    fn marks_sit_on_leagues_hud() {
        let all = playing((1920.0, 1080.0), size(0.0), &full());
        let at = |key| all.iter().find(|p| p.key == key).map(|p| (p.x, p.y, p.w, p.h)).unwrap();
        // League's PlayerFrame layout on its 1600 by 1200 grid at 1080p and the default 100%: the step is .9,
        // the bottom grid's corner is 240, 0, and the level-up buttons sit at 547, 621, 695, 768 by 995.
        assert_eq!(at(21), (723, 886, 270, 69));
        assert_eq!(at(22), (1177, 991, 46, 46));
        assert_eq!(at(20), (510, 885, 162, 42));
        assert_eq!(at(23).1, 3);
        assert!(at(23).0 > 1800 && at(23).0 + at(23).2 <= 1920);
        assert_eq!(at(24).0, 906);
        assert_eq!(all.iter().map(says).collect::<Vec<_>>(), [vec!["Play safe", "until level 12"], vec![], vec!["650"], vec!["+6"], vec!["-475", "-1,100", "+50", "+1,550", "-975"]], "an even lane says nothing");
        assert_eq!(all[1].ops.len(), 3, "E can't be levelled, so it's left alone");
        // The lit R button's screen corner: 960 + (768 - 800) * .9, 1080 + (995 - 1200) * .9 = 931.2, 895.5.
        let Op::Lit { x, y, w, h } = *all[1].ops.last().unwrap() else { panic!("the best button is lit") };
        assert!((all[1].x as f32 + x - 931.2).abs() < 0.2 && (all[1].y as f32 + y - 895.5).abs() < 0.2);
        assert!((w - 58.0 * 0.9).abs() < 0.01 && (h - 56.0 * 0.9).abs() < 0.01);
        assert_eq!(size(0.0), 1.0, "League's unset/old value draws at 100%");
        assert_eq!(size(1.0), 1.0);
        assert_eq!(size(0.8), 0.8);
        assert!(playing((1920.0, 1080.0), 1.0, &Look::default()).is_empty());
    }

    #[test]
    fn marks_stay_inside_the_game() {
        let (teams, plan, lane) = ten();
        for (w, h) in [(1280, 720), (1366, 768), (1920, 1080), (1920, 1200), (2560, 1440), (3440, 1440), (3840, 2160)] {
            for hud in [size(0.0), size(0.5), size(1.5)] {
                for p in playing((w as f32, h as f32), hud, &full()).iter().chain(&loading((w as f32, h as f32), &teams, &plan, &lane)) {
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
        assert_eq!((all[0].x, all[0].y, all[7].x, all[7].y), (249, 252, 834, 780));
        assert_eq!(says(&all[7]), ["Hold your E", "Until their W is used", "Emerald IV", "Won 58% of 311", "Only plays Zed"]);
        assert_eq!(says(&all[9]), ["Unranked"]);
        // In the bot lane both of them get one, and the support's stays when the other isn't known.
        let bot = Lane { partner: Some(("Dodge the bubble".into(), "Stand behind your wave".into())), ..lane.clone() };
        let all = loading((1920.0, 1080.0), &teams, &Plan { partner: 267, enemy: 0, ..plan.clone() }, &bot);
        assert_eq!(says(&all[9]), ["Dodge the bubble", "Stand behind your wave", "Unranked"]);
        assert_eq!(says(&all[7]).len(), 3);
        // The same champion on both sides: the tip belongs to the other one.
        let mirror = [vec![Player { champion: 238, ..Default::default() }], vec![Player { champion: 238, ..Default::default() }, Player { champion: 122, ..Default::default() }]];
        let all = loading((1920.0, 1080.0), &mirror, &Plan { champion: 238, ..plan }, &lane);
        assert_eq!(all.iter().map(|p| p.key).collect::<Vec<_>>(), [5], "and a card with nothing on it stays League's");
    }

    #[test]
    fn numbers_and_lines() {
        assert_eq!([7, 650, 1250, 12005].map(thousands), ["7", "650", "1,250", "12,005"]);
        assert_eq!(halves("Win before level 13"), ["Win before", "level 13"]);
        assert_eq!(halves("Careful from level 6 to 12"), ["Careful from", "level 6 to 12"]);
        assert_eq!(halves("Even"), ["Even", ""]);
    }
}
