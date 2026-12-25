//! Between games: how you're doing, your champions to look up, who beats you, and the last games.

use super::State;
use super::kit::*;
use super::{find, lane};
use crate::engine::Phase;
use crate::history::{Beat, Game};
use crate::statics::Statics;
use crate::{draft, picks};
use rune::{El, col, el, row};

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
    let plain = |t: &str| under(t);
    let Some(st) = v.statics.as_deref() else {
        let (say, words) = if v.phase == Phase::NoClient { ("Waiting for League", "Loading champions") } else { ("Ready", "Loading names and icons") };
        return (top(say, plain(words), 0), page)
    };
    // The champion you play most stands for you until there's a draft.
    let me = v.ready.first().map_or(0, |r| r.0);
    let r = v.you.records.get(&me).copied().unwrap_or_default();
    let say = if v.phase == Phase::Game { "In game".into() } else if r.wins + r.losses > 1 { format!("You won {} of {} with {}", r.wins, r.wins + r.losses, st.champion(me)) } else if me > 0 { st.champion(me).to_string() } else if v.phase == Phase::NoClient { "Waiting for League".into() } else { "Ready".into() };
    let under = match &v.you.rank {
        _ if v.phase == Phase::Game => plain("hexlite wasn't open in champ select, so there's no plan"),
        Some(r) => row().items_center().gap(6.0).child(mark(s, &format!("rank-{}", r.tier), 22.0)).child(plain(&format!("{}, {} LP", r.name(), r.points))),
        None if me == 0 => plain("Your build shows up here in champ select"),
        None => plain(lane_name(&v.ready[0].1)),
    };
    let few = v.recent.is_empty();
    let champions = v.ready.iter().take(if few { 8 } else { 4 }).map(|(c, lane, _)| champion(s, room, st, *c, lane)).collect::<Vec<_>>();
    let mut page = page;
    if !champions.is_empty() { page = page.child(group("Your champions", columns(champions, if room == Room::Full { 4 } else { 2 }, GAP))) }
    let beats = v.you.beats.iter().take(2).map(|b| beat(s, room, st, b)).collect::<Vec<_>>();
    if !beats.is_empty() { page = page.child(group("Who beats you", columns(beats, 2, GAP))) }
    if !few { page = page.child(group("Last games", col().w_full().gap(GAP).children(v.recent.iter().take(5).map(|g| game(s, st, g)).collect::<Vec<_>>()))) }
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

fn game(s: &State, st: &Statics, g: &Game) -> El {
    let (me, foe, at) = (g.champion, g.enemy, g.lane.clone());
    let mut e = button(row(), format!("game-{}", g.id), st.champion(me)).w_full().h(46.0).pl(10.0).pr(14.0).gap(10.0).radius(10.0).items_center().fill(card()).hover_fill(theme().control_off)
        .on_press(move |s: &mut State| s.browse(me, &at, foe)).child(face(s, me, 34.0));
    if foe > 0 { e = e.child(title("vs")).child(face(s, foe, 34.0)) }
    e = e.child(fill_line(st.champion(if foe > 0 { foe } else { me }), 14.0, 500.0, ink()));
    if let Some([k, d, a]) = g.score { e = e.child(label(format!("{k}/{d}/{a}"), 14.0, 500.0, ink())) }
    // Older games were kept without a score.
    let more = g.cs.map_or_else(|| crate::cache::ago(crate::cache::now().saturating_sub(g.at)), |cs| format!("{cs:.1} CS/min"));
    e.child(row().min_w(92.0).justify_end().child(label(more, 14.0, 400.0, dim()).max_lines(1))).child(row().w(40.0).justify_end().child(label(if g.won { "Won" } else { "Lost" }, 14.5, 600.0, if g.won { good() } else { bad() })))
}
