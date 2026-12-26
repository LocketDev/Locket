//! The rune page the way the client shows it: every rune in its own place, the chosen ones lit and joined.

use super::kit::*;
use super::lane::{TOO_FEW, percent};
use super::tip::about;
use super::{State, alt_pages, ways};
use crate::engine::View;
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

struct Line { /** The rune, unless it's a shard, with its icon and name. */ icons: Vec<(Option<i64>, Option<String>, String)>, at: Option<usize>, y: f32, on: f32, off: f32 }

/// A column of the board. The chosen ones are joined by a line in the tree's colour.
fn column(s: &State, lines: &[Line], from: Option<[f32; 2]>, w: f32, h: f32, colour: Option<Color>) -> El {
    let x = |i: usize, n: usize| (i as f32 + 0.5) * w / n as f32;
    let mut out = el().size(w, h);
    if let Some(c) = colour {
        let points: Vec<[f32; 2]> = from.into_iter().chain(lines.iter().filter_map(|l| Some([x(l.at?, l.icons.len()), l.y]))).collect();
        if points.len() > 1 { out = out.child(el().absolute(0.0, 0.0).size(w, h).shape(Shape::new().stroke(points, 3.0, c))) }
    }
    for l in lines {
        for (i, (id, path, name)) in l.icons.iter().enumerate() {
            let on = l.at == Some(i);
            let z = if on { l.on } else { l.off };
            // A rune has a card with what it does; a shard is only its name.
            let e = if id.is_some() { pic(s, path.clone(), z, z / 2.0).role("img").label(name.clone()) } else { icon(s, path.clone(), name, z, z / 2.0) };
            // Its own ground, so that the line ends at the edge of the rune.
            let e = if on { let ground = el().size(z, z).radius(z / 2.0).fill(card()).child(e); if colour.is_some() && z < 40.0 { ground.outline(2.0, 0.0, colour.unwrap_or(ink())) } else { ground } } else { e.opacity(0.3) };
            let e = match id { Some(id) => about(e, What::Rune(*id), "rune", ""), None => e };
            out = out.child(e.absolute(x(i, l.icons.len()) - z / 2.0, l.y - z / 2.0));
        }
    }
    out
}

/// `u` is how big: 1 in a small window.
pub fn board(s: &State, st: &Statics, b: &Build, width: f32, u: f32) -> El {
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let rune = |id: i64| (Some(id), st.rune_icon(id), name(id).to_string());
    let (key, step, pad) = (50.0 * u, 36.0 * u, if u < 1.0 { 8.0 } else { 14.0 });
    let y = |r: usize| if r == 0 { key / 2.0 } else { key + step * (r as f32 - 0.5) };
    let h = key + 3.0 * step;
    let line = |style: i64, r: usize, chosen: &[i64]| { let (ids, at) = tree_row(st, style, r, chosen); Line { icons: ids.into_iter().map(rune).collect(), at, y: y(r), on: if r == 0 { key } else { 31.0 * u }, off: if r == 0 { 29.0 * u } else { 23.0 * u } } };
    let inner = width - 2.0 * pad;
    let (w1, w2, w3) = (inner * 0.43, inner * 0.31, inner * 0.21);
    let first: Vec<Line> = (0..4).map(|r| line(b.primary_style, r, &b.primary)).collect();
    let second: Vec<Line> = (1..4).map(|r| line(b.sub_style, r, &b.secondary)).collect();
    let shards: Vec<Line> = (0..3).map(|r| {
        let mut ids = SHARDS[r].to_vec();
        let hit = b.shards.get(r).copied();
        if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
        Line { at: hit.and_then(|id| ids.iter().position(|&x| x == id)), icons: ids.into_iter().map(|id| { let (p, n) = shard(id); (None, Some(p.into()), n.into()) }).collect(), y: y(r + 1), on: 23.0 * u, off: 17.0 * u }
    }).collect();
    let emblem = 27.0 * u;
    let right = column(s, &second, Some([w2 / 2.0, y(0)]), w2, h, Some(tree(b.sub_style)))
        .child(el().absolute((w2 - emblem) / 2.0, y(0) - emblem / 2.0).size(emblem, emblem).radius(emblem / 2.0).fill(card()).child(icon(s, st.rune_icon(b.sub_style), name(b.sub_style), emblem, 0.0)));
    let head = |w: f32, id: i64, style: i64, size: f32| row().w(w).h(22.0).items_center().justify_center().child(label(name(id), size, 600.0, tree(style)).max_lines(1));
    let names = row().w_full().justify_between().items_center().child(head(w1, b.primary.first().copied().unwrap_or(0), b.primary_style, if u < 1.0 { 14.5 } else { 16.0 })).child(head(w2, b.sub_style, b.sub_style, if u < 1.0 { 13.0 } else { 14.0 })).child(row().w(w3));
    let maps = row().w_full().justify_between().child(column(s, &first, None, w1, h, Some(tree(b.primary_style)))).child(right).child(column(s, &shards, None, w3, h, None));
    col().w(width).px(pad).pt(10.0).pb(8.0).gap(4.0).radius(12.0).fill(card()).child(names).child(maps)
}

/// How many builds there are to choose from.
pub fn count(v: &View) -> usize { let ways = ways(v).len(); if ways > 0 { ways } else { 1 + alt_pages(v).len() } }

/// The builds to choose from, the most used first: the champion's two ways to play, or the pages played into this enemy.
/// A press picks one, and puts it into League if you're locked in.
pub fn cards(s: &State, st: &Statics, b: &Build, small: bool, down: bool) -> El {
    let v = &s.view;
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let z = if small { 28.0 } else { 34.0 };
    let one = |key: String, say: String, rune: i64, second: Option<El>, words: El, on: bool| {
        let e = button(row(), key, say).a11y_selected(on).w_full().h(if small { 44.0 } else { 50.0 }).px(if small { 8.0 } else { 12.0 }).gap(8.0).radius(10.0).items_center().fill(card()).hover_fill(theme().control_off)
            .child(pic(s, st.rune_icon(rune), z, z / 2.0)).children(second).child(el().grow(1.0)).child(words);
        if on { e.border(1.5, light()) } else { e }
    };
    let won = |games: i64, wins: i64| {
        if games < TOO_FEW { return label("Few games", 13.5, 400.0, dim()) }
        row().gap(4.0).items_center().child(label(percent(games, wins), if small { 13.5 } else { 14.5 }, 600.0, ink())).child(label(format!("of {}", thousands(games)), if small { 13.0 } else { 14.0 }, 400.0, dim()))
    };
    let ways = ways(v);
    let all: Vec<El> = if !ways.is_empty() {
        let now = v.style.as_ref().map(|x| x.name);
        ways.into_iter().enumerate().map(|(i, (set, way))| {
            let on = now == set.as_ref().map(|x| x.name);
            let key = way.page.as_ref().map_or(&b.primary, |p| &p.primary).first().copied().unwrap_or(0);
            let core = way.core.first().map(|&i| pic(s, Some(st.item_icon(i)), z - 8.0, 4.0));
            let told = row().gap(8.0).items_center().children(core).child(label(way.name, 14.5, 600.0, ink()));
            let words = styles::won(&v.advice.styles, way.name).map_or_else(el, |(games, wins)| won(games, wins));
            one(format!("way-{i}"), way.name.into(), key, Some(told), words, on).help(format!("{} with {}", way.name, name(key))).on_press(move |s: &mut State| s.apply_style(set.clone()))
        }).collect()
    } else {
        let usual = v.build.as_deref().unwrap_or(b);
        let first = (usual.primary.first().copied(), usual.sub_style, usual.rune_games, usual.rune_wins, None);
        let signs = v.signs(&[None].into_iter().chain(alt_pages(v).into_iter().map(Some)).collect::<Vec<_>>());
        [first].into_iter().chain(alt_pages(v).into_iter().map(|p| (p.primary.first().copied(), p.sub_style, p.games, p.wins, Some(p)))).enumerate().map(|(i, (key, sub, games, wins, page))| {
            let key = key.unwrap_or(0);
            let on = match (&v.page, &page) { (None, None) => true, (Some(a), Some(b)) => a.primary.first() == b.primary.first() && a.sub_style == b.sub_style, _ => false };
            let item = signs.as_ref().map(|all| all[i]).map(|i| pic(s, Some(st.item_icon(i)), z - 8.0, 4.0));
            let second = row().gap(8.0).items_center().child(pic(s, st.rune_icon(sub), 18.0, 0.0)).children(item);
            one(format!("page-{i}"), format!("{} and {}", name(key), name(sub)), key, Some(second), won(games, wins), on).help(format!("{} and {}", name(key), name(sub))).on_press(move |s: &mut State| s.apply_page(page.clone()))
        }).collect()
    };
    let across = if down { 1 } else { all.len() };
    columns(all, across, 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_runes_tree_comes_from_its_icon_with_riots_misfiled_ones_put_right() {
        assert_eq!(style_of("perk-images/Styles/Domination/Electrocute/Electrocute.png", 8112), Some(8100));
        assert_eq!(style_of("perk-images/Styles/7201_Precision.png", 8000), None);
        assert_eq!(style_of("perk-images/Styles/Sorcery/LastStand/LastStand.png", 8299), Some(8000));
        assert_eq!(style_of("perk-images/Styles/Resolve/ApproachVelocity/ApproachVelocity.png", 8410), Some(8300));
        assert_eq!(style_of("perk-images/Styles/Sorcery/Unflinching/Unflinching.png", 8242), Some(8400));
    }
}
