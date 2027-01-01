//! The rune page the way the client shows it: every rune in its own place, the chosen ones lit and joined.

use super::kit::*;
use super::lane::{self, TOO_FEW, percent};
use super::tip::{about, choice};
use super::{Moment, Screen, State, alt_pages, ways};
use crate::counter::Page;
use crate::engine::{Play, View, YOURS};
use crate::opgg::Build;
use crate::statics::Statics;
use crate::styles;
use crate::words::What;
use crate::styles::Own;
use rune::{Color, El, Key, KeyEvent, Shape, Tx, col, el, row};

const SHARDS: [[i64; 3]; 3] = [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]];

fn shard(id: i64) -> (&'static str, &'static str) {
    match id {
        5001 => ("cdn/img/perk-images/StatMods/StatModsHealthScalingIcon.png", "Scaling health"),
        5005 => ("cdn/img/perk-images/StatMods/StatModsAttackSpeedIcon.png", "Attack speed"),
        5007 => ("cdn/img/perk-images/StatMods/StatModsCDRScalingIcon.png", "Ability haste"),
        5010 => ("cdn/img/perk-images/StatMods/StatModsMovementSpeedIcon.png", "Move speed"),
        5011 => ("cdn/img/perk-images/StatMods/StatModsHealthPlusIcon.png", "Health"),
        5013 => ("cdn/img/perk-images/StatMods/StatModsTenacityIcon.png", "Tenacity"),
        _ => ("cdn/img/perk-images/StatMods/StatModsAdaptiveForceIcon.png", "Adaptive force"),
    }
}

/// The tree a rune belongs to, from the folder of its icon. Three sit under another tree's in Riot's files.
fn style_of(icon: &str, id: i64) -> Option<i64> {
    if let Some(s) = match id { 8410 => Some(8300), 8299 => Some(8000), 8242 => Some(8400), _ => None } { return Some(s) }
    match icon.strip_prefix("perk-images/Styles/")?.split('/').next()? { "Precision" => Some(8000), "Domination" => Some(8100), "Sorcery" => Some(8200), "Inspiration" => Some(8300), "Resolve" => Some(8400), _ => None }
}

/// One row of a tree: the runes in the client's order, and which one is chosen.
fn tree_row(st: &Statics, style: i64, row: usize, chosen: &[i64]) -> (Vec<i64>, Option<usize>) {
    placed(st, st.runes.iter().filter(|(id, r)| r.2 == row && **id != style && style_of(&r.1, **id) == Some(style)).map(|(id, _)| *id).collect(), row, chosen)
}

/// The runes of one row as it's shown: in the client's order, and where the chosen one stands in it.
fn placed(st: &Statics, mut ids: Vec<i64>, row: usize, chosen: &[i64]) -> (Vec<i64>, Option<usize>) {
    ids.sort_by_key(|id| (st.rune_place.get(id).copied(), *id));
    let hit = chosen.iter().copied().find(|id| st.runes.get(id).is_some_and(|r| r.2 == row));
    if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
    let at = hit.and_then(|id| ids.iter().position(|&x| x == id));
    (ids, at)
}

const TREES: [i64; 5] = [8000, 8100, 8200, 8300, 8400];
/// Which part of a page a rune is in.
const FIRST: usize = 0;
const SECOND: usize = 1;
const SMALL: usize = 2;
/// A name you type is no longer than this.
const LONGEST: usize = 16;

/// Put another rune in its place. The second tree has two from different rows: a third takes the place of the older one.
fn put_rune(st: &Statics, p: &mut Page, part: usize, row: usize, id: i64) {
    match part {
        FIRST => if let Some(x) = p.primary.get_mut(row) { *x = id },
        SMALL => if let Some(x) = p.shards.get_mut(row) { *x = id },
        _ => {
            let same = p.secondary.iter().position(|x| st.runes.get(x).is_some_and(|r| r.2 == row));
            if !p.secondary.is_empty() { p.secondary.remove(same.unwrap_or(0)); }
            p.secondary.push(id);
        }
    }
}

/// Another tree, with the runes that are played most there (from `known`), else the first of each row: the page always works. The same as the other tree makes them change places.
fn put_tree(st: &Statics, p: &mut Page, first: bool, tree: i64, known: &[Page]) {
    let start = |tree: i64, first: bool| {
        let played = known.iter().find_map(|k| if first { Some(&k.primary).filter(|r| k.primary_style == tree && r.len() == 4) } else { Some(&k.secondary).filter(|r| k.sub_style == tree && r.len() == 2) });
        played.cloned().unwrap_or_else(|| (if first { 0..4 } else { 1..3 }).filter_map(|r| tree_row(st, tree, r, &[]).0.first().copied()).collect())
    };
    if tree == if first { p.primary_style } else { p.sub_style } || !first && tree == p.primary_style { return }
    if !first { (p.sub_style, p.secondary) = (tree, start(tree, false)); return }
    if tree == p.sub_style { (p.sub_style, p.secondary) = (p.primary_style, start(p.primary_style, false)) }
    (p.primary_style, p.primary) = (tree, start(tree, true));
}

/// There's no build of yours yet, and one can be made from what's shown.
pub fn fresh(v: &View) -> bool { v.play.own().is_none() && v.copy().is_some() }

impl State {
    /// Whether the runes on screen are being changed.
    fn edits(&self) -> bool { let v = &self.view; self.edit && v.play.mine() && v.hand.is_none() && v.makes() }

    /// Your build as you've just changed it.
    fn tune(&mut self, own: Own) {
        self.view.set_own(Some(own.clone()));
        self.view.hand = None;
        let styles = self.view.advice.styles.clone();
        self.view.take_own(&styles);
        (self.sure, self.news) = (false, self.news + 1);
        for e in self.choosers() { e.change_own(own.clone()) }
    }

    fn play_own(&mut self) {
        (self.view.hand, self.tip, self.sure, self.news) = (None, None, false, self.news + 1);
        let styles = self.view.advice.styles.clone();
        self.view.take_own(&styles);
        for e in self.choosers() { e.set_own() }
    }

    /// Change your build, or make one out of what's shown.
    fn press_pencil(&mut self) {
        if self.edits() { return self.done() }
        match self.view.play { Play::Usual(_, None) => { let Some(o) = self.view.copy() else { return }; self.tune(o) } Play::Yours(..) if self.view.hand.is_none() => {} _ => self.play_own() }
        (self.edit, self.naming, self.sure, self.tip, self.news) = (true, None, false, None, self.news + 1);
    }

    fn done(&mut self) { (self.edit, self.naming, self.news) = (false, None, self.news + 1) }

    pub(super) fn drop_own(&mut self) {
        self.view.set_own(None);
        (self.sure, self.tip) = (false, None);
        self.done();
        for e in self.at().into_iter().chain(self.engine.as_ref().filter(|_| self.drops_under())) { e.drop_own() }
    }

    fn change(&mut self, f: impl FnOnce(&Statics, &mut Page, &[Page])) {
        let (Some(mut o), Some(st)) = (self.view.play.own().cloned().filter(|_| self.edits()), self.view.statics.clone()) else { return };
        let usual = self.view.build.as_deref().map(|b| Page { primary_style: b.primary_style, sub_style: b.sub_style, primary: b.primary.clone(), secondary: b.secondary.clone(), ..Default::default() });
        let known: Vec<Page> = usual.into_iter().chain(self.view.advice.pages.iter().cloned()).collect();
        f(&st, &mut o.page, &known);
        self.tune(o);
    }

    /// Press on your card: play it, or while you change it, name it.
    fn press_own(&mut self) {
        if !self.edits() { return self.play_own() }
        if self.naming.is_none() { self.naming = self.view.play.own().map(|o| o.name.clone()) }
        (self.sure, self.tip, self.news) = (false, None, self.news + 1);
    }
}

/// The name goes before every other use of a key: Space would press the card that was clicked. Enter is done with it all, Esc first with the name only.
pub fn typing(s: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    if s.screen() != Screen::Build || !s.edits() { return false }
    let Some(mut t) = s.naming.clone() else {
        let out = ev.key == Key::Escape && !s.sure;
        if out { s.done() }
        return out
    };
    // Right Alt, which types some letters, is both of these.
    if ev.mods.cmd || ev.mods.ctrl != ev.mods.alt { return false }
    match &ev.key {
        Key::Enter => { s.done(); return true }
        Key::Escape => { (s.naming, s.news) = (None, s.news + 1); return true }
        Key::Backspace => { t.pop(); }
        Key::Text(c) if c.chars().all(|c| !c.is_control()) => if t.chars().count() < LONGEST { t += c },
        _ => return false,
    }
    s.naming = Some(t.clone());
    if let Some(o) = s.view.play.own().cloned() { s.tune(Own { name: t.trim().into(), ..o }) }
    true
}

/// The field the name is typed in.
fn name_field(s: &State, name: &str, size: f32) -> El {
    let typed = s.naming.as_deref();
    let words = match typed.unwrap_or(name) { "" => label("Name it", size, 500.0, dim()), t => label(t.replace(' ', "\u{a0}"), size, 600.0, ink()) }.max_lines(1);
    let caret = typed.is_some().then(|| el().size(1.5, size + 2.0).fill(ink()));
    let line = if typed == Some("") { row().children(caret).child(words.ml(2.0)) } else { row().child(words).children(caret) };
    let foot = if typed.is_some() { ink() } else { ink().alpha(0.3) };
    line.w_full().h(size + 5.0).items_center().border_sides([0.0, 0.0, if typed.is_some() { 1.5 } else { 1.0 }, 0.0], foot)
}

struct Line { part: usize, row: usize, /** How many chosen runes come before it, in the order they light up. */ nth: usize, /** Each rune with its icon and name. */ icons: Vec<(i64, Option<String>, String)>, at: Option<usize>, y: f32, on: f32, off: f32 }

/// How many of the chosen runes are lit.
fn shining(s: &State) -> usize { s.beat(Moment::Lock).map_or(usize::MAX, lit_at) }

/// The same so many seconds after locking in, and when there's one more than `n`.
pub fn lit_at(t: f32) -> usize { ((t - 0.22) / 0.06 + 1.001).floor().max(0.0) as usize }
pub fn lit_from(n: usize) -> f64 { 0.22 + 0.06 * n as f64 }

/// A column of the board. The chosen ones are joined by a line in the tree's colour, which starts at `from`: a place and how large what's there is.
fn column(s: &State, lines: &[Line], from: Option<([f32; 2], f32)>, w: f32, h: f32, colour: Option<Color>) -> El {
    let x = |i: usize, n: usize| (i as f32 + 0.5) * w / n as f32;
    let mut out = el().size(w, h);
    // Locking in lights them one after another; the rest of the time they all are.
    let (lit, edit) = (shining(s), s.edits());
    if let Some(c) = colour {
        let points: Vec<_> = from.into_iter().chain(lines.iter().filter(|l| l.nth < lit).filter_map(|l| Some(([x(l.at?, l.icons.len()), l.y], l.on + 4.0)))).collect();
        // From edge to edge: the runes have no ground of their own that would hide it.
        let joined = points.windows(2).filter_map(|p| between(p[0], p[1])).fold(Shape::new(), |s, [a, b]| s.stroke(vec![a, b], 3.0, c));
        if points.len() > 1 { out = out.child(el().absolute(0.0, 0.0).size(w, h).shape(joined)) }
    }
    for l in lines {
        for (i, (id, path, name)) in l.icons.iter().enumerate() {
            let id = *id;
            let on = l.at == Some(i);
            let (z, now) = (if on { l.on } else { l.off }, on && l.nth < lit);
            let z = if on && !now { z * 0.8 } else { z };
            let key = now && l.nth == 0 && colour.is_some();
            // The newest one is a little larger for as long as it's the newest. With `scale` Rune would draw the window at full speed until it rests.
            let (usual, k) = (z, if now && l.nth + 1 == lit { 1.18 } else { 1.0 });
            let z = z * k;
            // A rune has a card with what it does; a shard is only its name. While it pops for one step it reuses its resting picture instead of making a one-frame size.
            let pic_at = if on && now && (z - l.on).abs() > 0.01 {
                match path.as_ref().and_then(|p| s.sized(p.clone(), pixels(s, l.on))) {
                    Some(p) => el().size(z, z).radius(z / 2.0).pixels(&p),
                    None => el().size(z, z).radius(z / 2.0).fill(Color::WHITE.alpha(0.06)),
                }
            } else { pic(s, path.clone(), z, z / 2.0) };
            let e = if l.part != SMALL { pic_at.role("img").label(name.clone()) } else { pic_at.role("img").label(name.clone()).help(name.clone()) };
            let e = if key { e } else if now { match colour { Some(c) => e.outline(2.0 * k, 0.0, c), None => e } } else if edit { e.group_opacity(if l.part == SMALL { 0.4 } else { 0.6 }, 1.0) } else { e.opacity(0.3) };
            let e = if l.part != SMALL { about(e, What::Rune(id), "rune", "") } else { e };
            // What's pressed is a little larger than what's seen.
            let (e, z) = if edit {
                let (part, at, all) = (l.part, l.row, z + 5.0);
                (button(row(), format!("pick-{part}-{at}-{id}"), name.clone()).a11y_selected(on).size(all, all).radius(all / 2.0).center().on_press(move |s: &mut State| s.change(|st, p, _| put_rune(st, p, part, at, id))).child(e), all)
            } else { (e, z) };
            let (x, whole) = (x(i, l.icons.len()), |v: f32| (v * s.px.get()).round() / s.px.get());
            // The keystone decides the page, so it shines.
            if key && let Some(h) = lane::halo(s, usual, colour.unwrap_or(ink())) { out = out.child(h.absolute(whole(x - usual / 2.0 - lane::RIM), whole(l.y - usual / 2.0 - lane::RIM))) }
            out = out.child(e.absolute(x - z / 2.0, l.y - z / 2.0));
        }
    }
    out
}

/// What's left of the line between two circles, each a middle and a width.
fn between((a, wa): ([f32; 2], f32), (b, wb): ([f32; 2], f32)) -> Option<[[f32; 2]; 2]> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let far = d[0].hypot(d[1]);
    let to = |at: f32| [a[0] + d[0] * at / far, a[1] + d[1] * at / far];
    (far > (wa + wb) / 2.0 + 1.0).then(|| [to(wa / 2.0), to(far - wb / 2.0)])
}

/// `u` is how big: 1 in a small window.
pub fn board(s: &State, st: &Statics, b: &Build, width: f32, u: f32) -> El {
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let rune = |id: i64| (id, st.rune_icon(id), name(id).to_string());
    let (key, step, pad) = (50.0 * u, 36.0 * u, if u < 1.0 { 8.0 } else { 14.0 });
    let y = |r: usize| if r == 0 { key / 2.0 } else { key + step * (r as f32 - 0.5) };
    let h = key + 3.0 * step;
    // The whole board from one look at the runes: a row of each tree, in the client's order, the chosen ones last in theirs.
    let mut first_rows: [Vec<i64>; 4] = Default::default();
    let mut second_rows: [Vec<i64>; 3] = Default::default();
    for (id, r) in st.runes.iter() {
        let Some(tree) = style_of(&r.1, *id) else { continue };
        if tree == b.primary_style && *id != b.primary_style && r.2 < 4 { first_rows[r.2].push(*id) }
        if tree == b.sub_style && *id != b.sub_style && r.2 > 0 && r.2 < 4 { second_rows[r.2 - 1].push(*id) }
    }
    let line = |part: usize, r: usize, nth: usize, (ids, at): (Vec<i64>, Option<usize>)| Line { part, row: r, nth, icons: ids.into_iter().map(rune).collect(), at, y: y(r), on: if r == 0 { key } else { 31.0 * u }, off: if r == 0 { 29.0 * u } else { 23.0 * u } };
    let inner = width - 2.0 * pad;
    let (w1, w2, w3) = (inner * 0.43, inner * 0.31, inner * 0.21);
    let first: Vec<Line> = first_rows.into_iter().enumerate().map(|(r, ids)| line(FIRST, r, r, placed(st, ids, r, &b.primary))).collect();
    let mut n = 3;
    let second: Vec<Line> = second_rows.into_iter().enumerate().map(|(i, ids)| { let (ids, at) = placed(st, ids, i + 1, &b.secondary); if at.is_some() { n += 1 } line(SECOND, i + 1, n, (ids, at)) }).collect();
    let shards: Vec<Line> = (0..3).map(|r| {
        let mut ids = SHARDS[r].to_vec();
        let hit = b.shards.get(r).copied();
        if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
        Line { part: SMALL, row: r, nth: 6 + r, at: hit.and_then(|id| ids.iter().position(|&x| x == id)), icons: ids.into_iter().map(|id| { let (p, n) = shard(id); (id, Some(p.into()), n.into()) }).collect(), y: y(r + 1), on: 23.0 * u, off: 17.0 * u }
    }).collect();
    let emblem = 27.0 * u;
    let right = column(s, &second, Some(([w2 / 2.0, y(0)], emblem + 4.0)), w2, h, Some(tree(b.sub_style)))
        .child(icon(s, st.rune_icon(b.sub_style), name(b.sub_style), emblem, 0.0).absolute((w2 - emblem) / 2.0, y(0) - emblem / 2.0));
    let head = |w: f32, id: i64, style: i64, size: f32| row().w(w).h(22.0).items_center().justify_center().child(label(name(id), size, 600.0, tree(style)).max_lines(1));
    let names = row().w_full().justify_between().items_center().child(head(w1, b.primary.first().copied().unwrap_or(0), b.primary_style, if u < 1.0 { 14.5 } else { 16.0 })).child(head(w2, b.sub_style, b.sub_style, if u < 1.0 { 13.0 } else { 14.0 })).child(row().w(w3));
    let maps = row().w_full().justify_between().child(column(s, &first, None, w1, h, Some(tree(b.primary_style)))).child(right).child(column(s, &shards, None, w3, h, None));
    let edit = s.edits();
    // While you change them, the trees to choose from stand where the names were.
    let names = if !edit { names } else {
        let q = ((w2 - 8.0) / 4.0 - 2.0).min(30.0);
        let z = (q * 0.68).round();
        let trees = |w: f32, first: bool| row().w(w).px(4.0).items_center().children(TREES.into_iter().filter(|t| first || *t != b.primary_style).map(|t| {
            let on = t == if first { b.primary_style } else { b.sub_style };
            let e = button(row(), format!("tree-{}-{t}", first as u8), name(t)).a11y_selected(on).help(name(t)).size(q, 28.0).radius(9.0).center().on_press(move |s: &mut State| s.change(|st, p, known| put_tree(st, p, first, t, known)));
            let i = pic(s, st.rune_icon(t), z, 0.0);
            row().grow(1.0).flex_basis(0.0).justify_center().child(if on { e.fill(tree(t).alpha(0.22)).child(i) } else { e.hover_fill(theme().control_off).child(i.group_opacity(0.5, 1.0)) })
        }).collect::<Vec<_>>());
        let done = button(row(), "done", "Done").h(26.0).px(if u < 1.0 { 8.0 } else { 12.0 }).radius(9.0).items_center().fill(theme().control_off).hover_fill(theme().indicator).on_press(|s: &mut State| s.done()).child(label("Done", 13.0, 600.0, ink()));
        row().key("trees").w_full().h(30.0).justify_between().items_center().child(trees(w1, true)).child(trees(w2, false)).child(row().w(w3).justify_center().child(done))
    };
    // Each tree's light on its side of the board.
    let high = h + if edit { 52.0 } else { 44.0 };
    let lamp = |x: f32, far: f32, style: i64, seep: f32| Light { at: [width * x, high * 0.12], reach: [width * far, high * 0.95], colour: tree(style), seep };
    spill(s, col(), [width, high], 18.0, &[lamp(0.15, 0.6, b.primary_style, 0.13), lamp(0.64, 0.52, b.sub_style, 0.10)], None).px(pad).pt(10.0).pb(8.0).gap(4.0).child(names).child(maps)
}

/// How many builds there are to choose from.
pub fn count(v: &View) -> usize { let ways = if v.build.is_some() { v.advice.styles.len() } else { 0 }; (if ways > 0 { ways } else { 1 + alt_pages(v).len() }) + v.play.own().is_some() as usize + v.hand.is_some() as usize }

/// Green from half of the games won, red below. Grey while there are too few to go by.
fn won_in(games: i64, wins: i64) -> Color { if games < lane::FEW { dim() } else if wins * 2 >= games { good() } else { bad() } }

/// The builds to choose from, the most used first: the champion's ways to play, each named after what it is and with the
/// items only that one has, or the rune pages played into this enemy, named after their keystone, with what they're for on hover. Last the one you made, and a page of your own you selected in League. A press picks one, and puts it into League if you're locked in. All of them take `width`, beside each other or `down` a column.
pub fn cards(s: &State, st: &Statics, b: &Build, small: bool, down: bool, width: f32) -> El {
    let v = &s.view;
    // A pencil at the end makes your own out of the one that's on.
    let (pen, edge) = (fresh(v), if small { 44.0 } else { 50.0 });
    let whole = width;
    let width = if pen && !down { width - edge - 8.0 } else { width };
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let (z, h) = if small { (28.0, 48.0) } else { (34.0, 54.0) };
    let across = if down { 1 } else { count(v) };
    let w = (width - 8.0 * (across as f32 - 1.0)) / across as f32;
    // With yours beside the others there's less room for each: smaller first, and then without how many games.
    let (tight, narrow) = (w < if small { 160.0 } else { 230.0 }, w < 135.0);
    let packed = !small && w < 190.0;
    let z = if narrow { 21.0 } else { z };
    let (big, low) = if narrow { (13.0, 12.0) } else if small || tight { (14.0, 13.0) } else { (15.0, 13.5) };
    // Each in the colour of its tree, and Kayn's in that of the form.
    let changes = v.makes();
    let one = |key: String, say: &str, means: &str, (rune, sub): (i64, i64), played: Option<(i64, i64)>, end: Vec<El>, on: bool| {
        let colour = match say { "Blue" => Color::srgb(0x5b9df0), "Red" => Color::srgb(0xf0636b), _ => tree(st.runes.get(&rune).and_then(|r| style_of(&r.1, rune)).unwrap_or(8000)) };
        // The percentage and its colour, then of how many games.
        let won: Option<(String, Color, String)> = played.map(|(games, wins)| if games < TOO_FEW { ("Too few games".into(), dim(), String::new()) } else {
            (percent(games, wins), won_in(games, wins), if narrow || packed { String::new() } else { format!("of {}", thousands(games)) })
        }).or_else(|| key.starts_with("own").then(|| (name(rune).to_string(), dim(), String::new())));
        // A rune's name is long, so where there's little room it has the first line to itself.
        let (end, under) = if (small || packed) && key.starts_with("page") { (vec![], end) } else { (end, vec![]) };
        let won = won.map(|(t, ink, of)| {
            if of.is_empty() { return label(t, low, 400.0, ink).max_lines(1).grow(1.0).min_w(0.0) }
            row().grow(1.0).min_w(0.0).gap(4.0).child(label(t, low, 400.0, ink).max_lines(1)).child(label(of, low, 400.0, dim()).max_lines(1).grow(1.0).min_w(0.0))
        });
        let mine = key == "own";
        let first = if mine && s.sure { label("Delete?", big, 600.0, bad()).max_lines(1) } else if mine && s.edits() { name_field(s, v.play.own().map_or("", |o| &o.name), big) } else { label(say, big, 600.0, ink()).max_lines(1) };
        let won = if mine && s.sure { Some(label("Press again", low, 400.0, dim()).max_lines(1).grow(1.0).min_w(0.0)) } else { won };
        let words = col().grow(1.0).min_w(0.0).gap(0.0).child(first).child(row().w_full().items_center().children(won).children(under));
        let runes = format!("{} and {}", name(rune), name(sub));
        let (what, more) = if means.is_empty() { (runes.clone(), String::new()) } else { (means.to_string(), runes.clone()) };
        let e = button(super::kit::lit(s, w, h, Some(colour), on), key.clone(), format!("{say}. {runes}")).a11y_selected(on).px(if narrow { 7.0 } else if small || tight { 8.0 } else { 12.0 }).gap(if narrow { 6.0 } else if small || tight { 8.0 } else { 10.0 }).pr(if mine && changes { if small || tight { 31.0 } else { 70.0 } } else if narrow { 7.0 } else if small || tight { 8.0 } else { 12.0 }).items_center().child(sheen(w, h))
            .child(pic(s, st.rune_icon(rune), z, z / 2.0)).child(words).children((!end.is_empty()).then(|| row().gap(5.0).items_center().children(end)));
        choice(e, &key, what, more, !down)
    };
    let item = |i: i64, z: f32| pic(s, Some(st.item_icon(i)), z, z / 4.5).role("img").label(st.item(i).to_string());
    let ways = ways(v);
    // Yours, or a page only League has, is on instead of any of these.
    let theirs = v.play.mine() || v.hand.is_some();
    let mut all: Vec<El> = if !ways.is_empty() {
        let now = v.play.style().map(|x| x.name);
        ways.into_iter().enumerate().map(|(i, (set, way))| {
            let on = !theirs && now.map_or(set.is_none(), |n| n == way.name);
            // Without a page of its own it goes with the build's, whichever is chosen now.
            let usual = v.build.as_deref().unwrap_or(b);
            let runes = way.page.as_ref().map_or((&usual.primary, usual.sub_style), |p| (&p.primary, p.sub_style));
            let end = styles::tells(&v.advice.styles, &way).into_iter().map(|i| item(i, if small { 24.0 } else { 27.0 })).collect();
            one(format!("way-{i}"), way.name, "", (runes.0.first().copied().unwrap_or(0), runes.1), way.played, end, on).on_press(move |s: &mut State| s.apply_style(set.clone()))
        }).collect()
    } else {
        let usual = v.build.as_deref().unwrap_or(b);
        let first = (usual.primary.first().copied(), usual.sub_style, usual.rune_games, usual.rune_wins, None);
        let signs = v.signs(&[None].into_iter().chain(alt_pages(v).into_iter().map(Some)).collect::<Vec<_>>());
        let all: Vec<_> = [first].into_iter().chain(alt_pages(v).into_iter().map(|p| (p.primary.first().copied(), p.sub_style, p.games, p.wins, Some(p)))).collect();
        let runes: Vec<_> = all.iter().map(|x| (x.0.unwrap_or(0), x.1)).collect();
        all.into_iter().enumerate().map(|(i, (_, sub, games, wins, page))| {
            let on = !theirs && match (v.play.page(), &page) { (None, None) => true, (Some(a), Some(b)) => a.primary.first() == b.primary.first() && a.sub_style == b.sub_style, _ => false };
            let end = signs.as_ref().map_or_else(|| pic(s, st.rune_icon(sub), if small { 16.0 } else { 18.0 }, 0.0), |all| item(all[i], if small { 19.0 } else { 27.0 }));
            one(format!("page-{i}"), name(runes[i].0), styles::meaning(&runes, i), runes[i], Some((games, wins)), vec![end], on).on_press(move |s: &mut State| s.apply_page(page.clone()))
        }).collect()
    };
    let runes = |p: &Page| (p.primary.first().copied().unwrap_or(0), p.sub_style);
    if let Some(o) = v.play.own() {
        let say = if o.name.is_empty() { YOURS } else { &o.name };
        let e = one("own".into(), say, "", runes(&o.page), None, vec![], v.play.mine() && v.hand.is_none()).on_press(|s: &mut State| s.press_own());
        // They stand on the card and not in it, so that a press on them is only theirs.
        let (tw, th) = if small || tight { (24.0, 22.0) } else { (28.0, 28.0) };
        let tool = |key: &'static str, name: &'static str, i: El| button(row(), key, name).help(name).size(tw, th).radius(if small || tight { 7.0 } else { 9.0 }).center().child(i);
        let pen = tool("pencil", "Change your runes", pencil(18.0).group_opacity(0.7, 1.0)).hover_fill(ink().alpha(0.09)).on_press(|s: &mut State| s.press_pencil());
        let drop = tool("bin", "Delete yours", if s.sure { bin(18.0, Color::srgb(0x1a0d0b)) } else { bin(18.0, ink()).group_opacity(0.7, 1.0) }).on_press(|s: &mut State, tx: &mut Tx| s.press_bin(tx));
        let drop = if s.sure { drop.fill(bad()).hover_brightness(1.1) } else { drop.hover_fill(bad().alpha(0.2)) };
        let tools = if small || tight { col().absolute(w - tw - 5.0, (h - 2.0 * th) / 2.0) } else { row().absolute(w - 2.0 * tw - 10.0, (h - th) / 2.0).gap(2.0) };
        all.push(if changes { el().size(w, h).child(e).child(tools.child(pen).child(drop)) } else { e });
    }
    if let Some((name, p)) = &v.hand { all.push(one("own-page".into(), name, "", runes(p), None, vec![], true)) }
    let all = columns(all, across, 8.0);
    if !pen { return all }
    let (pw, ph) = if down { (whole, 42.0) } else { (edge, h) };
    let make = button(row(), "pencil", "Make your own").help("Make your own").size(pw, ph).radius(ROUND).center().fill(card()).hover_fill(theme().control_off).on_press(|s: &mut State| s.press_pencil()).child(pencil(18.0).group_opacity(0.7, 1.0));
    if down { col().w(whole).gap(8.0).child(all).child(make) } else { row().w(whole).gap(8.0).child(col().w(width).child(all)).child(make) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comet and First Strike on Lissandra, side by side.
    #[test]
    fn a_builds_percentage_is_green_red_or_grey() {
        assert_eq!([(72_533, 35_686), (137, 83), (200, 100), (99, 80)].map(|(g, w)| won_in(g, w)), [bad(), good(), good(), dim()]);
    }

    #[test]
    fn the_line_between_two_runes_stops_at_their_edges() {
        assert_eq!(between(([0.0, 0.0], 10.0), ([0.0, 40.0], 20.0)), Some([[0.0, 5.0], [0.0, 30.0]]));
        assert_eq!(between(([0.0, 0.0], 20.0), ([0.0, 20.0], 20.0)), None, "they touch");
    }

    /// Five trees of four rows with three runes each: 8112 is in the first row of 8100, 8122 in the second.
    fn trees() -> Statics {
        let mut st = Statics::default();
        for (t, name) in TREES.into_iter().zip(["Precision", "Domination", "Sorcery", "Inspiration", "Resolve"]) {
            st.runes.insert(t, (name.into(), String::new(), 0));
            for r in 0..4 { for n in 1..4 { let id = t * 100 + r as i64 * 10 + n; st.runes.insert(id, (format!("{name} {r} {n}"), format!("perk-images/Styles/{name}/x.png"), r)); st.rune_place.insert(id, n as usize); } }
        }
        st.champions.insert(103, ("Ahri".into(), String::new()));
        st
    }
    fn page() -> Page { styles::own_page(8100, 8200, &[810001, 810011, 810021, 810031, 820011, 820021, 5008, 5008, 5001]).unwrap() }
    fn whole(st: &Statics, p: &Page) -> bool {
        let rows = |ids: &[i64], tree: i64| { let mut r: Vec<_> = ids.iter().filter(|id| **id / 100 == tree).map(|id| st.runes[id].2).collect(); r.sort_unstable(); r };
        let two = rows(&p.secondary, p.sub_style);
        p.primary_style != p.sub_style && rows(&p.primary, p.primary_style) == [0, 1, 2, 3] && two.len() == 2 && two[0] > 0 && two[0] < two[1] && p.shards.len() == 3
    }

    #[test]
    fn whatever_is_pressed_the_page_is_one_league_takes() {
        let (st, mut p) = (trees(), page());
        put_rune(&st, &mut p, FIRST, 2, 810023);
        put_rune(&st, &mut p, SMALL, 0, 5005);
        assert!(whole(&st, &p) && p.primary[2] == 810023 && p.shards[0] == 5005);
        put_rune(&st, &mut p, SECOND, 3, 820032);
        assert_eq!(p.secondary, [820021, 820032], "the older one makes way");
        put_rune(&st, &mut p, SECOND, 2, 820022);
        assert_eq!(p.secondary, [820032, 820022], "one in the same row takes its place");
        put_tree(&st, &mut p, true, 8200, &[]);
        assert!(whole(&st, &p) && (p.primary_style, p.sub_style) == (8200, 8100), "they change places");
        let before = p.clone();
        for (first, t) in [(true, 8200), (false, 8100), (false, 8200)] { put_tree(&st, &mut p, first, t, &[]) }
        assert_eq!(p, before, "nothing to change");
        let played = Page { primary_style: 8400, primary: vec![840002, 840012, 840022, 840032], ..page() };
        put_tree(&st, &mut p, true, 8400, &[played.clone()]);
        assert!(whole(&st, &p) && p.primary == played.primary, "as most play it");
        for t in TREES { put_tree(&st, &mut p, true, t, &[]); assert!(whole(&st, &p), "{t}"); for t in TREES { put_tree(&st, &mut p, false, t, &[]); assert!(whole(&st, &p), "{t}") } }
    }

    fn window() -> rune::Runtime<State> {
        let mut s = State::new();
        let p = page();
        let b = Build { primary_style: 8100, sub_style: 8200, primary: p.primary, secondary: p.secondary, shards: p.shards, core: vec![1, 2, 3], ..Default::default() };
        s.show(View { phase: crate::engine::Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: crate::lcu::Pick { champion: 103, locked: true, position: "mid".into(), ..Default::default() }, statics: Some(std::sync::Arc::new(trees())), build: Some(std::sync::Arc::new(b)), ..View::default() });
        let mut rt = super::super::app().headless_runtime((960.0, 1000.0), rune::Env::new(true, 1.0));
        rt.state = s;
        rt.frame(0.0);
        rt
    }
    fn press(rt: &mut rune::Runtime<State>, key: &str) { assert!(rt.find(key).is_some(), "no {key}"); rt.click(key); rt.frame(0.1); }
    fn hit(rt: &mut rune::Runtime<State>, key: Key) { rt.key(KeyEvent { key, mods: Default::default() }); rt.frame(0.1); }
    fn say(rt: &mut rune::Runtime<State>, t: &str) { for c in t.chars() { hit(rt, Key::Text(c.into())) } }
    fn own(rt: &rune::Runtime<State>) -> &Own { rt.state.view.play.own().unwrap() }

    #[test]
    fn the_pencil_makes_yours_and_a_press_on_a_rune_changes_it() {
        let mut rt = window();
        assert!(rt.find("bin").is_none() && rt.find("done").is_none(), "a usual build can't be deleted or changed");
        press(&mut rt, "pencil");
        assert!(rt.state.edits() && own(&rt).page == page());
        press(&mut rt, "pick-0-1-810012");
        press(&mut rt, "pick-2-0-5007");
        assert_eq!((own(&rt).page.primary[1], own(&rt).page.shards[0]), (810012, 5007));
        press(&mut rt, "tree-0-8300");
        assert!(own(&rt).page.sub_style == 8300 && rt.find("tree-0-8100").is_none(), "not the same tree twice");
        press(&mut rt, "done");
        assert!(!rt.state.edits() && rt.find("pick-0-1-810012").is_none());
        press(&mut rt, "page-0");
        assert!(matches!(rt.state.view.play, Play::Usual(_, Some(_))) &&rt.state.view.shown().unwrap().primary == page().primary, "the usual one is as it was");
    }

    #[test]
    fn a_number_key_does_what_a_press_on_that_card_does() {
        let mut rt = window();
        press(&mut rt, "pencil");
        press(&mut rt, "pick-0-1-810012");
        press(&mut rt, "done");
        hit(&mut rt, Key::Text("1".into()));
        assert_eq!((rt.state.view.play.mine(), rt.state.view.shown().unwrap().primary), (false, page().primary), "the usual one instead of yours");
        rt.state.view.hand = Some(("Old page".into(), styles::own_page(8200, 8100, &[820001, 820011, 820021, 820031, 810011, 810021, 5008, 5008, 5001]).unwrap()));
        hit(&mut rt, Key::Text("1".into()));
        assert!(rt.state.view.hand.is_none(), "and instead of a page selected in League");
    }

    #[test]
    fn the_name_takes_every_key_until_enter_or_esc() {
        let mut rt = window();
        press(&mut rt, "pencil");
        press(&mut rt, "own");
        assert_eq!(rt.state.naming.as_deref(), Some(""));
        say(&mut rt, "Zed 1 killer");
        assert_eq!((own(&rt).name.as_str(), rt.state.find.is_none(), rt.state.edits()), ("Zed 1 killer", true, true), "no search, no other build, and Space presses nothing");
        hit(&mut rt, Key::Backspace);
        press(&mut rt, "pick-0-1-810012");
        assert_eq!(own(&rt).name, "Zed 1 kille");
        say(&mut rt, "r against him");
        assert_eq!(own(&rt).name.chars().count(), LONGEST, "{}", own(&rt).name);
        hit(&mut rt, Key::Escape);
        assert!(rt.state.naming.is_none() && rt.state.edits());
        press(&mut rt, "own");
        hit(&mut rt, Key::Enter);
        assert!(!rt.state.edits());
        press(&mut rt, "pencil");
        hit(&mut rt, Key::Escape);
        assert!(!rt.state.edits() && rt.state.screen() == Screen::Build);
    }

    #[test]
    fn the_bin_asks_once_and_not_by_a_double_click() {
        let mut rt = window();
        press(&mut rt, "pencil");
        press(&mut rt, "bin");
        press(&mut rt, "bin");
        assert!(rt.state.sure && rt.state.view.play.mine(), "too soon to be meant");
        press(&mut rt, "pick-0-1-810012");
        assert!(!rt.state.sure, "anything else takes the question back");
        press(&mut rt, "bin");
        rt.state.since = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap();
        press(&mut rt, "bin");
        assert!(rt.state.view.play == Play::default() &&rt.state.view.shown().unwrap().primary == page().primary);
        assert!(rt.find("bin").is_none() && rt.find("pencil").is_some());
    }

    /// Hovering over your own pick again after locking in, and deleting your build there.
    #[test]
    fn a_build_deleted_over_the_draft_goes_there_too_until_the_game() {
        use crate::engine::{Look, Phase};
        let mut s = window().state;
        assert!(!s.drops_under(), "there's nothing under it");
        let under = s.view.clone();
        (s.view.phase, s.view.look) = (Phase::Idle, Look::Browse);
        let mut on = |phase, look, champion| { let mut v = View { phase, look, ..under.clone() }; v.pick.champion = champion; s.under = Some(v); (s.drops_under(), under.pick.locked) };
        assert_eq!(on(Phase::Select, Look::No, 103), (true, true), "locked in as well");
        assert!(on(Phase::Idle, Look::Lobby, 103).0, "and in the Swiftplay lobby");
        assert!(!on(Phase::Game, Look::Game, 103).0 && !on(Phase::Select, Look::No, 1).0, "not the one you play, and not another champion's");
    }

    #[test]
    fn a_runes_tree_comes_from_its_icon_with_riots_misfiled_ones_put_right() {
        assert_eq!(style_of("perk-images/Styles/Domination/Electrocute/Electrocute.png", 8112), Some(8100));
        assert_eq!(style_of("perk-images/Styles/7201_Precision.png", 8000), None);
        assert_eq!(style_of("perk-images/Styles/Sorcery/LastStand/LastStand.png", 8299), Some(8000));
        assert_eq!(style_of("perk-images/Styles/Resolve/ApproachVelocity/ApproachVelocity.png", 8410), Some(8300));
        assert_eq!(style_of("perk-images/Styles/Sorcery/Unflinching/Unflinching.png", 8242), Some(8400));
    }
}
