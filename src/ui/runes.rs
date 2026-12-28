//! The rune page the way the client shows it: every rune in its own place, the chosen ones lit and joined.

use super::kit::*;
use super::lane::{self, TOO_FEW, percent};
use super::tip::{about, choice};
use super::{Moment, State, alt_pages, ways};
use crate::counter::Page;
use crate::engine::{View, YOURS};
use crate::opgg::Build;
use crate::statics::Statics;
use crate::styles;
use crate::words::What;
use rune::{Color, El, Shape, col, el, row};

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
    let mut ids: Vec<i64> = st.runes.iter().filter(|(id, r)| r.2 == row && **id != style && style_of(&r.1, **id) == Some(style)).map(|(id, _)| *id).collect();
    ids.sort_by_key(|id| (st.rune_place.get(id).copied(), *id));
    let hit = chosen.iter().copied().find(|id| st.runes.get(id).is_some_and(|r| r.2 == row));
    if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
    let at = hit.and_then(|id| ids.iter().position(|&x| x == id));
    (ids, at)
}

struct Line { /** How many chosen runes come before it, in the order they light up. */ nth: usize, /** The rune, unless it's a shard, with its icon and name. */ icons: Vec<(Option<i64>, Option<String>, String)>, at: Option<usize>, y: f32, on: f32, off: f32 }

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
    let lit = shining(s);
    if let Some(c) = colour {
        let points: Vec<_> = from.into_iter().chain(lines.iter().filter(|l| l.nth < lit).filter_map(|l| Some(([x(l.at?, l.icons.len()), l.y], l.on + 4.0)))).collect();
        // From edge to edge: the runes have no ground of their own that would hide it.
        let joined = points.windows(2).filter_map(|p| between(p[0], p[1])).fold(Shape::new(), |s, [a, b]| s.stroke(vec![a, b], 3.0, c));
        if points.len() > 1 { out = out.child(el().absolute(0.0, 0.0).size(w, h).shape(joined)) }
    }
    for l in lines {
        for (i, (id, path, name)) in l.icons.iter().enumerate() {
            let on = l.at == Some(i);
            let (z, now) = (if on { l.on } else { l.off }, on && l.nth < lit);
            let z = if on && !now { z * 0.8 } else { z };
            let key = now && l.nth == 0 && colour.is_some();
            // The newest one is a little larger for as long as it's the newest. With `scale` Rune would draw the window at full speed until it rests.
            let (usual, k) = (z, if now && l.nth + 1 == lit { 1.18 } else { 1.0 });
            let z = z * k;
            // A rune has a card with what it does; a shard is only its name.
            let e = if id.is_some() { pic(s, path.clone(), z, z / 2.0).role("img").label(name.clone()) } else { icon(s, path.clone(), name, z, z / 2.0) };
            let e = if key { e } else if now { match colour { Some(c) => e.outline(2.0 * k, 0.0, c), None => e } } else { e.opacity(0.3) };
            let e = match id { Some(id) => about(e, What::Rune(*id), "rune", ""), None => e };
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
    let rune = |id: i64| (Some(id), st.rune_icon(id), name(id).to_string());
    let (key, step, pad) = (50.0 * u, 36.0 * u, if u < 1.0 { 8.0 } else { 14.0 });
    let y = |r: usize| if r == 0 { key / 2.0 } else { key + step * (r as f32 - 0.5) };
    let h = key + 3.0 * step;
    let line = |style: i64, r: usize, chosen: &[i64], nth: usize| { let (ids, at) = tree_row(st, style, r, chosen); Line { nth, icons: ids.into_iter().map(rune).collect(), at, y: y(r), on: if r == 0 { key } else { 31.0 * u }, off: if r == 0 { 29.0 * u } else { 23.0 * u } } };
    let inner = width - 2.0 * pad;
    let (w1, w2, w3) = (inner * 0.43, inner * 0.31, inner * 0.21);
    let first: Vec<Line> = (0..4).map(|r| line(b.primary_style, r, &b.primary, r)).collect();
    let mut n = 3;
    let second: Vec<Line> = (1..4).map(|r| { let mut l = line(b.sub_style, r, &b.secondary, 0); if l.at.is_some() { n += 1 } l.nth = n; l }).collect();
    let shards: Vec<Line> = (0..3).map(|r| {
        let mut ids = SHARDS[r].to_vec();
        let hit = b.shards.get(r).copied();
        if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
        Line { nth: 6 + r, at: hit.and_then(|id| ids.iter().position(|&x| x == id)), icons: ids.into_iter().map(|id| { let (p, n) = shard(id); (None, Some(p.into()), n.into()) }).collect(), y: y(r + 1), on: 23.0 * u, off: 17.0 * u }
    }).collect();
    let emblem = 27.0 * u;
    let right = column(s, &second, Some(([w2 / 2.0, y(0)], emblem + 4.0)), w2, h, Some(tree(b.sub_style)))
        .child(icon(s, st.rune_icon(b.sub_style), name(b.sub_style), emblem, 0.0).absolute((w2 - emblem) / 2.0, y(0) - emblem / 2.0));
    let head = |w: f32, id: i64, style: i64, size: f32| row().w(w).h(22.0).items_center().justify_center().child(label(name(id), size, 600.0, tree(style)).max_lines(1));
    let names = row().w_full().justify_between().items_center().child(head(w1, b.primary.first().copied().unwrap_or(0), b.primary_style, if u < 1.0 { 14.5 } else { 16.0 })).child(head(w2, b.sub_style, b.sub_style, if u < 1.0 { 13.0 } else { 14.0 })).child(row().w(w3));
    let maps = row().w_full().justify_between().child(column(s, &first, None, w1, h, Some(tree(b.primary_style)))).child(right).child(column(s, &shards, None, w3, h, None));
    // Each tree's light on its side of the board.
    let high = h + 44.0;
    let lamp = |x: f32, far: f32, style: i64, seep: f32| Light { at: [width * x, high * 0.12], reach: [width * far, high * 0.95], colour: tree(style), seep };
    spill(s, col(), [width, high], 18.0, &[lamp(0.15, 0.6, b.primary_style, 0.13), lamp(0.64, 0.52, b.sub_style, 0.10)], None).px(pad).pt(10.0).pb(8.0).gap(4.0).child(names).child(maps)
}

/// How many builds there are to choose from.
pub fn count(v: &View) -> usize { let ways = ways(v).len(); (if ways > 0 { ways } else { 1 + alt_pages(v).len() }) + v.own.is_some() as usize + v.hand.is_some() as usize }

/// The builds to choose from, the most used first: the champion's ways to play, each named after what it is and with the
/// items only that one has, or the rune pages played into this enemy, named after their keystone, with what they're for on hover. Last the one you made, and a page of your own you selected in League. A press picks one, and puts it into League if you're locked in. All of them take `width`, beside each other or `down` a column.
pub fn cards(s: &State, st: &Statics, b: &Build, small: bool, down: bool, width: f32) -> El {
    let v = &s.view;
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let (z, h) = if small { (28.0, 48.0) } else { (34.0, 54.0) };
    let across = if down { 1 } else { count(v) };
    let w = (width - 8.0 * (across as f32 - 1.0)) / across as f32;
    // With yours beside the others there's less room for each: smaller first, and then without how many games.
    let (tight, narrow) = (w < if small { 160.0 } else { 230.0 }, w < 135.0);
    let z = if narrow { 21.0 } else { z };
    let (big, low) = if narrow { (13.0, 12.0) } else if small || tight { (14.0, 13.0) } else { (15.0, 13.5) };
    // Each in the colour of its tree, and Kayn's in that of the form.
    let one = |key: String, say: &str, means: &str, (rune, sub): (i64, i64), played: Option<(i64, i64)>, end: Vec<El>, on: bool| {
        let colour = match say { "Blue" => Color::srgb(0x5b9df0), "Red" => Color::srgb(0xf0636b), _ => tree(st.runes.get(&rune).and_then(|r| style_of(&r.1, rune)).unwrap_or(8000)) };
        let won = played.map(|(games, wins)| if games < TOO_FEW { "Few games".into() } else if narrow { percent(games, wins) } else { format!("{} of {}", percent(games, wins), thousands(games)) }).or_else(|| key.starts_with("own").then(|| name(rune).to_string()));
        // A rune's name is long, so in a small window it has the first line to itself.
        let (end, under) = if small && key.starts_with("page") { (vec![], end) } else { (end, vec![]) };
        let won = won.map(|t| label(t, low, 400.0, dim()).max_lines(1).grow(1.0).min_w(0.0));
        let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(say, big, 600.0, ink()).max_lines(1)).child(row().w_full().items_center().children(won).children(under));
        let runes = format!("{} and {}", name(rune), name(sub));
        let (what, more) = if means.is_empty() { (runes.clone(), String::new()) } else { (means.to_string(), runes.clone()) };
        let e = button(super::kit::lit(s, w, h, Some(colour), on), key.clone(), format!("{say}. {runes}")).a11y_selected(on).px(if narrow { 7.0 } else if small || tight { 8.0 } else { 12.0 }).gap(if narrow { 6.0 } else if small || tight { 8.0 } else { 10.0 }).items_center().child(sheen(w, h))
            .child(pic(s, st.rune_icon(rune), z, z / 2.0)).child(words).children((!end.is_empty()).then(|| row().gap(5.0).items_center().children(end)));
        choice(e, &key, what, more, !down)
    };
    let item = |i: i64, z: f32| pic(s, Some(st.item_icon(i)), z, z / 4.5).role("img").label(st.item(i).to_string());
    let ways = ways(v);
    // Yours, or a page only League has, is on instead of any of these.
    let theirs = v.mine || v.hand.is_some();
    let mut all: Vec<El> = if !ways.is_empty() {
        let now = v.style.as_ref().map(|x| x.name);
        ways.into_iter().enumerate().map(|(i, (set, way))| {
            let on = !theirs && now.map_or(set.is_none(), |n| n == way.name);
            // Without a page of its own it goes with the build's, whichever is chosen now.
            let usual = v.build.as_deref().unwrap_or(b);
            let runes = way.page.as_ref().map_or((&usual.primary, usual.sub_style), |p| (&p.primary, p.sub_style));
            let end = styles::tells(&v.advice.styles, &way).into_iter().map(|i| item(i, if small { 24.0 } else { 27.0 })).collect();
            one(format!("way-{i}"), way.name, "", (runes.0.first().copied().unwrap_or(0), runes.1), way.played, end, on).on_press(move |s: &mut State| { (s.view.mine, s.view.hand) = (false, None); s.apply_style(set.clone()) })
        }).collect()
    } else {
        let usual = v.build.as_deref().unwrap_or(b);
        let first = (usual.primary.first().copied(), usual.sub_style, usual.rune_games, usual.rune_wins, None);
        let signs = v.signs(&[None].into_iter().chain(alt_pages(v).into_iter().map(Some)).collect::<Vec<_>>());
        let all: Vec<_> = [first].into_iter().chain(alt_pages(v).into_iter().map(|p| (p.primary.first().copied(), p.sub_style, p.games, p.wins, Some(p)))).collect();
        let runes: Vec<_> = all.iter().map(|x| (x.0.unwrap_or(0), x.1)).collect();
        all.into_iter().enumerate().map(|(i, (_, sub, games, wins, page))| {
            let on = !theirs && match (&v.page, &page) { (None, None) => true, (Some(a), Some(b)) => a.primary.first() == b.primary.first() && a.sub_style == b.sub_style, _ => false };
            let end = signs.as_ref().map_or_else(|| pic(s, st.rune_icon(sub), if small { 16.0 } else { 18.0 }, 0.0), |all| item(all[i], if small { 19.0 } else { 27.0 }));
            one(format!("page-{i}"), name(runes[i].0), styles::meaning(&runes, i), runes[i], Some((games, wins)), vec![end], on).on_press(move |s: &mut State| { (s.view.mine, s.view.hand) = (false, None); s.apply_page(page.clone()) })
        }).collect()
    };
    let runes = |p: &Page| (p.primary.first().copied().unwrap_or(0), p.sub_style);
    if let Some(o) = &v.own {
        let say = if o.name.is_empty() { YOURS } else { &o.name };
        all.push(one("own".into(), say, "", runes(&o.page), None, vec![], v.mine && v.hand.is_none()).on_press(|s: &mut State| {
            (s.view.mine, s.view.hand, s.tip) = (true, None, None);
            s.news += 1;
            for e in s.choosers() { e.set_own() }
        }));
    }
    if let Some((name, p)) = &v.hand { all.push(one("own-page".into(), name, "", runes(p), None, vec![], true)) }
    columns(all, across, 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_between_two_runes_stops_at_their_edges() {
        assert_eq!(between(([0.0, 0.0], 10.0), ([0.0, 40.0], 20.0)), Some([[0.0, 5.0], [0.0, 30.0]]));
        assert_eq!(between(([0.0, 0.0], 20.0), ([0.0, 20.0], 20.0)), None, "they touch");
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
