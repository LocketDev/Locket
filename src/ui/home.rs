//! Outside a draft: your champions to look up, and how the last games went.

use super::State;
use super::kit::*;
use super::lane;
use crate::engine::Phase;
use crate::history::Game;
use crate::picks::Blind;
use crate::statics::Statics;
use rune::{El, col, el, row};

/// Matchups that differ more than this make a champion better picked late.
const LATE_SPREAD: f64 = 2.2;
const SAFE_CHANCE: f64 = 0.10;

pub fn view(s: &State, room: Room, width: f32, tall: f32) -> (El, El) {
    let v = &s.view;
    let some = v.statics.is_some() && !v.ready.is_empty();
    let (head, sub) = match v.phase {
        Phase::NoClient => ("Waiting for League", if some { "hexlite connects by itself. You can already look up a build." } else { "hexlite connects by itself when it starts." }),
        Phase::Game => ("In game", "hexlite wasn't open in champ select, so there's no plan for this one."),
        _ if some => ("Ready", "Your build shows up here in champ select. Until then, look one up."),
        _ => ("Ready", "Your build shows up here in champ select."),
    };
    // The champion you play most stands for you until there's a draft.
    let top = lane::hero(s, room, width, tall, v.ready.first().map_or(0, |r| r.0), head, sub);
    let page = col().w_full().gap(if room == Room::Small { 18.0 } else { 24.0 });
    let Some(st) = v.statics.as_deref() else {
        let words = if v.phase == Phase::NoClient { "Getting the champions of this patch" } else { "Getting the names and icons of this patch" };
        return (top, page.child(label(words, 14.0, 400.0, dim())))
    };
    let champions = champions(s, st, match room { Room::Small | Room::Half => 2, Room::Full => 3 });
    let games = (!v.recent.is_empty()).then(|| section("Last games", col().w_full().gap(6.0).children(v.recent.iter().map(|g| game(s, st, g)).collect::<Vec<_>>())).w_full());
    let page = match games {
        Some(g) if room == Room::Full => page.child(row().w_full().items_start().gap(28.0).child(col().grow(2.4).flex_basis(0.0).min_w(0.0).child(champions)).child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(g))),
        g => page.child(champions).children(g),
    };
    (top, page)
}

fn champions(s: &State, st: &Statics, across: usize) -> El {
    let all: Vec<El> = s.view.ready.iter().take(10).map(|(c, lane, blind)| champion(s, st, *c, lane, blind.as_ref())).collect();
    if all.is_empty() { return row().w_full().px(14.0).py(16.0).radius(10.0).fill(card()).child(label("The champions you play will be listed here, to look up between games", 14.0, 400.0, dim()).wrap().w_full()) }
    let mut rows: Vec<Vec<El>> = vec![];
    for e in all { if rows.last().is_none_or(|r| r.len() == across) { rows.push(vec![]) } if let Some(r) = rows.last_mut() { r.push(e) } }
    let cell = |e: El| col().grow(1.0).flex_basis(0.0).min_w(0.0).child(e);
    section("Your champions", col().w_full().gap(6.0).children(rows.into_iter().map(|r| {
        let empty = across - r.len();
        row().w_full().gap(6.0).children(r.into_iter().map(cell).collect::<Vec<_>>()).children((0..empty).map(|_| cell(el())).collect::<Vec<_>>())
    }).collect::<Vec<_>>())).w_full()
}

fn champion(s: &State, st: &Statics, c: i64, lane: &str, blind: Option<&Blind>) -> El {
    let (name, at) = (st.champion(c), lane.to_string());
    let tip = match blind { Some(b) if b.spread >= LATE_SPREAD => "Better picked late", Some(b) if b.chance < SAFE_CHANCE => "Safe to pick early", _ => "" };
    let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(name, 16.0, 600.0, ink()).max_lines(1)).child(label(lane_name(lane), 13.5, 400.0, dim()).max_lines(1));
    let e = button(row(), format!("c-{c}"), name).w_full().px(10.0).py(8.0).gap(12.0).radius(10.0).items_center().fill(card()).hover_fill(theme().control_off)
        .on_press(move |s: &mut State| if let Some(e) = &s.engine { e.browse(c, &at) })
        .child(face(s, c, 44.0)).child(words);
    let e = if tip.is_empty() { e } else { e.help(tip) };
    match lane::curve_of(c, 0, None) { Some(c) => e.child(lane::spark(&c, 70.0, 34.0)), None => e }
}

fn game(s: &State, st: &Statics, g: &Game) -> El {
    let ago = crate::cache::ago(crate::cache::now().saturating_sub(g.at));
    let mut e = row().w_full().px(10.0).py(7.0).gap(10.0).radius(10.0).items_center().fill(card()).child(face(s, g.champion, 30.0));
    if g.enemy > 0 { e = e.child(title("vs")).child(face(s, g.enemy, 30.0)) }
    e.child(fill_line(if g.enemy > 0 { lane_name(&g.lane) } else { st.champion(g.champion) }, 13.5, 400.0, dim())).child(title(ago)).child(label(if g.won { "Won" } else { "Lost" }, 14.0, 600.0, if g.won { good() } else { bad() }))
}
