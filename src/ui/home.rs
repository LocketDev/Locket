//! Between games: how you're doing, your champions to look up, who beats you, and the last games.

use super::State;
use super::kit::*;
use super::{find, lane, tip};
use crate::engine::Phase;
use crate::history::{Beat, Game};
use crate::statics::Statics;
use crate::words::What;
use crate::{draft, farm, picks};
use rune::{Color, El, col, el, row};

pub fn view(s: &State, room: Room, width: f32, inner: f32, tall: f32) -> (El, El) {
    let v = &s.view;
    let page = col().w_full().gap(if room == Room::Small { 16.0 } else { 20.0 });
    let top = |say: &str, under: El, champion: i64| {
        let pad = if room == Room::Small { 16.0 } else { 28.0 };
        let wide = (width * if room == Room::Small { 0.56 } else { 0.42 }).min(360.0);
        let field = button(row(), "find", "Find any champion").radius(8.0).w(wide).hover_brightness(1.12).on_press(|s: &mut State| s.type_in(Some(String::new()))).child(search(None, v.phase == Phase::NoClient));
        let over = row().absolute(pad, 7.0).w(width - pad - s.buttons.get() - 6.0).items_center().child(field).child(el().grow(1.0)).child(gear());
        lane::hero(s, room, width, tall, champion, say, under).child(over)
    };
    let Some(st) = v.statics.as_deref() else {
        let (say, words) = if v.phase == Phase::NoClient { ("Waiting for League", "Loading champions") } else { ("Ready", "Loading names and icons") };
        return (top(say, under(words), 0), page)
    };
    // The champion you play most stands for you until there's a draft.
    let me = v.ready.first().map_or(0, |r| r.0);
    let r = v.you.records.get(&me).copied().unwrap_or_default();
    let say = if v.phase == Phase::Game { "In game".into() } else if r.wins + r.losses > 1 { format!("You won {} of {} with {}", r.wins, r.wins + r.losses, st.champion(me)) } else if me > 0 { st.champion(me).to_string() } else if v.phase == Phase::NoClient { "Waiting for League".into() } else { "Ready".into() };
    let under = match &v.you.rank {
        _ if v.phase == Phase::Game => under("hexlite wasn't open in champ select, so there's no plan"),
        Some(r) => row().items_center().gap(6.0).child(mark(s, &format!("rank-{}", r.tier), 22.0)).child(under(&format!("{}, {} LP", r.name(), r.points))),
        None if me == 0 => under("Your build shows up here in champ select"),
        None => under(lane_name(&v.ready[0].1)),
    };
    let few = v.recent.is_empty();
    let across = if room == Room::Full { 4 } else { 2 };
    // All you added are there, in full lines.
    let show = (v.added + 1).max(if few { 8 } else { 4 }).next_multiple_of(across);
    let champions = v.ready.iter().take(show).map(|(c, lane, _)| champion(s, room, st, *c, lane)).collect::<Vec<_>>();
    let mut page = page;
    if !champions.is_empty() { page = page.child(group("Your champions", columns(champions, across, GAP))) }
    let beats = v.you.beats.iter().take(2).map(|b| beat(s, room, st, b)).collect::<Vec<_>>();
    if !beats.is_empty() { page = page.child(group("Who beats you", columns(beats, 2, GAP))) }
    if !few { page = page.child(group("Last games", col().w_full().gap(GAP).children(v.recent.iter().take(5).map(|g| game(s, room, st, g)).collect::<Vec<_>>()))) }
    if v.ready.is_empty() { page = page.child(find::champions(s, st, room, inner)) }
    (top(&say, under, me), page)
}

fn group(name: &str, body: El) -> El { col().w_full().gap(2.0).child(heading(name, None)).child(body) }

/// "5 won, 2 lost", or nothing yet.
pub fn record(s: &State, champion: i64) -> Option<String> {
    let r = s.view.you.records.get(&champion).filter(|r| r.wins + r.losses > 0)?;
    Some(format!("{} won, {} lost", r.wins, r.losses))
}

/// How often you'd meet them in this lane.
pub fn met(s: &State, champion: i64, lane: &str) -> Option<String> {
    let n = picks::met(champion, draft::lane(lane)?, s.view.lanes.as_deref()?)?;
    Some(format!("In 1 of {n} games"))
}

fn champion(s: &State, room: Room, st: &Statics, c: i64, lane: &str) -> El {
    let at = lane.to_string();
    let words = under(record(s, c).unwrap_or_else(|| lane_name(lane).into()));
    let curve = lane::curve_of(c, 0, None).map(|v| lane::spark(s, &v, if room == Room::Small { 76.0 } else { 100.0 }, 36.0));
    button(person(s, room, c, words, curve.into_iter().collect(), false), format!("c-{c}-{lane}"), st.champion(c)).hover_fill(theme().control_off)
        .on_press(move |s: &mut State| s.browse(c, &at, 0))
}

fn beat(s: &State, room: Room, st: &Statics, b: &Beat) -> El {
    let (enemy, with, at) = (b.enemy, b.with, b.lane.clone());
    let often = met(s, enemy, &b.lane).filter(|_| room != Room::Small).map(|w| label(w, 13.5, 400.0, dim()));
    button(person(s, room, enemy, under(format!("Beat you {} of {} times", b.lost, b.games)), often.into_iter().collect(), false), format!("beat-{enemy}"), format!("{} into {}", st.champion(with), st.champion(enemy)))
        .hover_fill(theme().control_off).on_press(move |s: &mut State| s.browse(with, &at, enemy))
}

/// Older games were kept without some of the numbers. Their places stay empty, so the columns line up.
fn game(s: &State, room: Room, st: &Statics, g: &Game) -> El {
    let (me, foe, at) = (g.champion, g.enemy, g.lane.clone());
    let (small, full) = (room == Room::Small, room == Room::Full);
    let size = if small { 34.0 } else { 38.0 };
    let mut e = button(row(), format!("game-{}", g.id), st.champion(me)).w_full().h(if small { 54.0 } else { 58.0 }).pl(if small { 8.0 } else { 10.0 }).pr(if small { 12.0 } else { 14.0 }).gap(if small { 9.0 } else if full { 20.0 } else { 12.0 }).radius(10.0).items_center().fill(card()).hover_fill(theme().control_off)
        .on_press(move |s: &mut State| s.browse(me, &at, foe)).child(face(s, me, size));
    if foe > 0 { e = e.child(title("vs")).child(face(s, foe, size)) }
    let ago = crate::cache::ago(crate::cache::now().saturating_sub(g.at));
    e = e.child(col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.champion(if foe > 0 { foe } else { me }), 15.0, 600.0, ink()).max_lines(1)).child(label(ago, 13.0, 400.0, dim()).max_lines(1)));
    let two = |wide: f32, number: Option<(String, Color)>, under: (String, Color)| {
        let e = col().w(wide).gap(0.0).items_end();
        match number { Some((n, c)) => e.child(label(n, 15.0, 600.0, c).max_lines(1)).child(label(under.0, 12.5, 400.0, under.1).max_lines(1)), None => e }
    };
    if !small {
        let first = g.first.map(|(_, at)| (clock(at), s.view.you.first.get(&g.lane).map_or(ink(), |&u| colour(farm::pace(at, u)))));
        e = e.child(bag(s, st, g, full)).child(two(if full { 76.0 } else { 62.0 }, first, ("First item".into(), dim())));
    }
    let cs = g.cs.map(|n| (format!("{n:.1}"), farm::farming(me, &g.lane, n).map_or(ink(), |f| colour(f.0))));
    let died = g.early.as_ref().map_or(0, Vec::len);
    let e = e.child(two(if full { 76.0 } else { 62.0 }, cs, ("CS/min".into(), dim())))
        .child(two(if full { 104.0 } else { 88.0 }, g.score.map(|[k, d, a]| (format!("{k}/{d}/{a}"), ink())), if died > 1 { (format!("{died} early deaths"), bad()) } else { ("KDA".into(), dim()) }))
        .child(row().w(38.0).justify_end().child(label(if g.won { "Won" } else { "Lost" }, 15.0, 600.0, if g.won { good() } else { bad() })));
    tip::game(e, g.id)
}

/// The keystone and the six places for items.
fn bag(s: &State, st: &Statics, g: &Game, full: bool) -> El {
    let (z, gap) = if full { (28.0, 5.0) } else { (24.0, 3.0) };
    let e = row().w(7.0 * z + 6.0 * gap + 6.0).gap(gap).items_center().mr(if full { 18.0 } else { 0.0 });
    if g.items.is_empty() { return e }
    let key = icon(s, st.rune_icon(g.keystone), "", z, z / 2.0).mr(6.0);
    let key = if g.keystone > 0 { tip::in_game(key, What::Rune(g.keystone), g.id, 0) } else { key };
    e.child(key).children((0..6).map(|n| match g.items.get(n) {
        Some(&i) => tip::in_game(pic(s, Some(st.item_icon(i)), z, 5.0).role("img").label(st.item(i).to_string()), What::Item(i), g.id, n + 1),
        None => pic(s, None, z, 5.0),
    }).collect::<Vec<_>>())
}
