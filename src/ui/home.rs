//! Between games: you, your champions to look up, who beats you, and the last games.

use super::State;
use super::kit::*;
use super::{build, find, lane, looks, tip};
use crate::engine::Phase;
use crate::history::{Beat, Game};
use crate::statics::Statics;
use crate::words::What;
use crate::{draft, farm, picks};
use rune::{Color, El, col, el, row};

pub fn view(s: &State, room: Room, width: f32, inner: f32, high: f32, tall: f32) -> (El, El) {
    let v = &s.view;
    let pad = if room == Room::Small { 16.0 } else { 28.0 };
    let over = |top: El| {
        // In the middle of the window, clear of its own buttons.
        let wide = (width * 0.42).min(360.0).min(width - 2.0 * (s.buttons.get() + 44.0));
        let field = glass(wide, s.gleam).absolute((width - wide) / 2.0, 6.0).on_press(|s: &mut State| s.type_in(String::new()))
            .on_hover_change(|s: &mut State, on, tx| if on { s.gleam += 1 } else { tx.live_only() });
        let over = row().absolute(pad, 7.0).w(width - pad - s.buttons.get() - 6.0).h(34.0).items_center().child(mark(s, "logo", 28.0)).child(el().grow(1.0)).child(gear());
        top.child(over).child(field)
    };
    let top = |say: &str, under: El, skin: i64| over(lane::hero(s, room, width, tall, skin, say, under));
    let Some(st) = v.statics.as_deref() else {
        let (say, words) = if v.phase == Phase::NoClient { ("Waiting for League", "Loading champions") } else { ("Ready", "Loading names and icons") };
        return (top(say, under(words), 0), col().w_full().gap(if room == Room::Small { 16.0 } else { 20.0 }))
    };
    // The champion you play most stands for you until there's a draft.
    let me = v.ready.first().map_or(0, |r| r.0);
    let skin = on_top(s);
    let known = v.phase != Phase::Game && !v.you.me.name.is_empty();
    let say = if v.phase == Phase::Game { "In game".into() } else if me > 0 { st.champion(me).to_string() } else if v.phase == Phase::NoClient { "Waiting for League".into() } else { "Ready".into() };
    let under = match &v.you.me.rank {
        _ if v.phase == Phase::Game => under("No builds for this game mode"),
        Some(_) => rank(s),
        None if me == 0 => under("Your build shows up here in champ select"),
        None => under(lane_name(&v.ready[0].1)),
    };
    // It stands still, so that pointing at a game or a face costs only what it shows.
    let page = rune::memo("m-home-body", (s.news, s.find_lane, me, s.px.get().to_bits(), room as u8, inner.to_bits(), high.to_bits(), tall.to_bits()), || body(s, st, room, inner, high, tall, me));
    let lock = s.beat(super::Moment::Lock).map(super::lit_up);
    if !known {
        let hero = rune::memo("m-home-hero", (s.news, lock, skin, s.px.get().to_bits(), room as u8, width.to_bits(), tall.to_bits()), || lane::hero(s, room, width, tall, skin, &say, under));
        return (over(hero), page)
    }
    let tall = if skin == 0 { 150.0 } else { tall };
    // The same for the art behind the words: the glass over it moves without it.
    let stage = rune::memo("m-home-stage", (s.news, lock, skin, s.px.get().to_bits(), room as u8, width.to_bits(), tall.to_bits()), || {
        let foot = row().absolute(pad, tall - 84.0).size((width - 2.0 * pad).min(720.0), 68.0).items_center().gap(14.0).child(you(s)).child(el().grow(1.0)).children(v.ready.first().map(|r| main(s, st, r.0, &r.1)));
        lane::stage(s, width, tall, skin).child(foot)
    });
    (over(stage), page)
}

/// What's under the top: your champions, who beats you, the last games, and looking one up.
fn body(s: &State, st: &Statics, room: Room, inner: f32, high: f32, tall: f32, me: i64) -> El {
    let v = &s.view;
    // Home from the Swiftplay lobby, which is still there.
    let mut page = col().w_full().gap(if room == Room::Small { 16.0 } else { 20.0 }).children(build::two(s, st));
    let (few, full) = (v.recent.is_empty(), room == Room::Full);
    // The one you play most is at the top already. All you added are there, in full lines.
    // One you play in two lanes has one card, unless you added the other lane yourself.
    let twice = |n: usize| n > v.added && v.ready[..n].iter().any(|r| r.0 == v.ready[n].0);
    let rest: Vec<_> = v.ready.iter().enumerate().skip(1).filter(|(n, _)| !twice(*n)).map(|(_, r)| r).take(v.added.max(if few || full { 8 } else { 4 }).next_multiple_of(4)).collect();
    let across = if full { rest.len().clamp(4, 8) } else { rest.len().clamp(2, 4) };
    let (gap, half) = (if room == Room::Small { 6.0 } else { 8.0 }, (inner - GAP) / 2.0);
    let wide = (inner - gap * (across as f32 - 1.0)) / across as f32;
    let champions = rest.into_iter().map(|(c, lane, _)| champion(s, st, *c, lane, wide)).collect::<Vec<_>>();
    if !champions.is_empty() { page = page.child(group("Your champions", None, columns(champions, across, gap))) }
    // A full screen has who beats you beside the last games, so there's room for more of both.
    // Until somebody has beaten you twice, whom everybody does worst against with your champion stands there.
    let foes = !v.you.beats.is_empty() || (!few && !v.you.hard.is_empty());
    let beside = full && !few && foes;
    let (games_w, beats_w) = if beside { ((inner - 28.0) * 0.66, (inner - 28.0) * 0.34) } else { (inner, half) };
    let above = tall + 60.0 + if v.ready.len() > 1 { 190.0 } else { 0.0 } + if !foes || beside { 0.0 } else { ROW + 54.0 } + if v.two.is_empty() { 0.0 } else { ROW + 54.0 };
    // As many as there's room for, so that a tall window isn't half empty.
    let fit = |row: f32| ((high - above) / (row + GAP)).clamp(5.0, 10.0) as usize;
    let beats = v.you.beats.iter().take(if beside { fit(ROW) } else { 2 }).map(|b| beat(s, room, st, b, beats_w)).collect::<Vec<_>>();
    let at = v.ready.first().map_or("", |r| &r.1);
    let hard = |n: usize, wide: f32| v.you.hard.iter().take(n).map(|h| {
        let (foe, lane) = (h.0, at.to_string());
        let win = format!("{:.0}% · {} games", 100.0 * h.2 as f64 / h.1.max(1) as f64, thousands(h.1));
        let often = draft::lane(at).and_then(|l| s.view.lanes.as_deref().and_then(|ls| picks::met(foe, l, ls))).filter(|_| room != Room::Small).map(|n| label(format!("1 in {n}"), 13.5, 500.0, ink()));
        button(person(s, room, wide, foe, label(win, 13.5, 400.0, bad()), often.into_iter().collect(), false), format!("hard-{foe}"), format!("{} into {}", st.champion(me), st.champion(foe))).on_press(move |s: &mut State| s.browse(me, &lane, foe))
    }).collect::<Vec<_>>();
    let (name, beats) = if beats.is_empty() && foes { ("Hardest matchups", hard(if beside { 4 } else { 2 }, beats_w)) } else { ("Who beats you", beats) };
    let beats = (!beats.is_empty()).then(|| group(name, None, columns(beats, if beside { 1 } else { 2 }, GAP)));
    let see_all = button(row(), "past", "See all").h(26.0).px(10.0).radius(PRESS).items_center().hover_fill(theme().control_off).on_press(|s: &mut State| s.see_past()).child(label("See all", 13.0, 600.0, dim()));
    let games = (!few).then(|| {
        let body = col().w_full().gap(GAP).children(v.recent.iter().take(fit(if room == Room::Small { 54.0 } else { 58.0 })).map(|g| game(s, room, st, g, full && games_w > 900.0)).collect::<Vec<_>>());
        group("Last games", Some(row().items_center().gap(4.0).children(today(s)).child(see_all)), body)
    });
    page = if beside { page.child(row().w_full().items_start().gap(28.0).child(col().w(games_w).children(games)).child(col().w(beats_w).children(beats))) } else { page.children(beats).children(games) };
    // Before there are games to go by, whom everybody does worst against with it.
    if few && !v.you.hard.is_empty() { let hard = hard(4, if full { (inner - 3.0 * GAP) / 4.0 } else { half }); page = page.child(group("Hardest matchups", None, columns(hard, if full { 4 } else { 2 }, GAP))) }
    if v.ready.is_empty() { page = page.child(find::champions(s, st, room, inner, None)) }
    // Without games a full screen has room for what wins now, as on the first start.
    else if few && full {
        let left = high - above - if v.you.hard.is_empty() { 0.0 } else { ROW + 58.0 } - 20.0;
        let lines = (left / find::CELL) as usize;
        if lines > 0 { page = page.child(find::champions(s, st, room, inner, Some(lines))) }
    }
    page
}

/// The skin at the top: yours, or what's strong in the lane listed while nobody's known.
pub fn on_top(s: &State) -> i64 { if s.view.ready.is_empty() { find::strongest(s) * 1000 } else { s.yours() } }

/// Your rank with its crest. When League isn't open that's said after it, like a friend who's offline.
fn rank(s: &State) -> El {
    let (mark_of, words) = match &s.view.you.me.rank { Some(r) => (format!("rank-{}", r.tier), format!("{}, {} LP", r.name(), r.points)), None => ("rank-unranked".into(), "Unranked".into()) };
    let shut = (s.view.phase == Phase::NoClient).then(|| row().items_center().gap(6.0).ml(10.0).role("status").child(el().size(9.0, 9.0).radius(4.5).border(2.0, dim())).child(under("League is closed")).help("Your build shows up here in champ select"));
    let delta = s.view.you.me.lp_delta(crate::cache::now()).filter(|&d| d != 0).map(|d| {
        label(format!("{}{}", if d > 0 { '+' } else { '−' }, d.abs()), 13.5, 600.0, if d > 0 { good() } else { bad() }).help("LP today")
    });
    row().items_center().gap(6.0).child(mark(s, &mark_of, 22.0)).child(under(words)).children(delta).children(shut)
}

/// "1 won, 1 lost today", with the averages on hover: every game below has its own.
fn today(s: &State) -> Option<El> {
    let t = &s.view.you.session;
    if t.wins + t.losses == 0 { return None }
    let line = label(format!("{} won, {} lost today", t.wins, t.losses), 13.0, 400.0, dim());
    let more: Vec<String> = t.cs.map(|n| format!("{n:.1} CS a minute")).into_iter().chain(t.kda.map(|n| format!("KDA {n:.1}"))).collect();
    Some(if more.is_empty() { line } else { line.help(more.join(", ")) })
}

/// You, as on your profile in League.
fn you(s: &State) -> El {
    let me = &s.view.you.me;
    let face = pic(s, s.view.statics.as_ref().filter(|_| me.icon > 0).map(|st| st.profile_icon(me.icon)), 68.0, 20.0).outline(2.0, 0.0, accent().alpha(0.75));
    let level = row().absolute(0.0, 59.0).size(68.0, 17.0).justify_center().child(row().h(17.0).px(7.0).radius(9.0).items_center().fill(accent()).child(label(me.level.to_string(), 12.0, 600.0, theme().bg)));
    let face = el().size(68.0, 68.0).children(lane::around(s, 68.0, 20.0, 30.0, accent())).child(face);
    row().items_center().gap(14.0).child(if me.level > 0 { face.child(level) } else { face }).child(col().gap(3.0).child(label(me.name.clone(), 28.0, 600.0, ink()).max_lines(1)).child(rank(s)))
}

/// The champion you play most: your mastery and how the last games went. A press opens it.
fn main(s: &State, st: &Statics, c: i64, lane: &str) -> El {
    let (at, form) = (lane.to_string(), &s.view.you.form);
    let games = if form.is_empty() { label("Your most played", 13.0, 400.0, dim()) } else {
        let won = form.iter().filter(|w| **w).count();
        row().h(12.0).items_center().gap(3.0).children(form.iter().map(|w| el().size(13.0, 5.0).radius(2.5).fill(if *w { good() } else { bad() })).collect::<Vec<_>>()).help(format!("Won {won} of your last {}", form.len()))
    };
    button(row(), "main", st.champion(c)).pl(8.0).pr(14.0).py(6.0).gap(8.0).radius(ROUND).items_center().fill(theme().bg.alpha(0.78)).radial_gradient([0.12, 0.5], [220.0, 120.0], [(0.0, accent().alpha(0.09)), (1.0, accent().alpha(0.0))]).hover_fill(theme().control_off.alpha(0.85))
        .on_press(move |s: &mut State| s.browse(c, &at, 0)).children(crest(s, c, 44.0)).child(col().gap(2.0).child(label(st.champion(c), 16.0, 600.0, ink()).max_lines(1)).child(games))
}

/// Your mastery of a champion, from level 5.
pub fn crest(s: &State, champion: i64, z: f32) -> Option<El> {
    let (name, level) = (s.view.you.me.crest(champion)?, s.view.you.me.mastery.get(&champion)?);
    Some(mark(s, &name, z).help(format!("Mastery {level}")))
}

fn group(name: &str, end: Option<El>, body: El) -> El { col().w_full().gap(2.0).child(heading(name, end)).child(body) }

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

/// A card with a champion's art over it, in the skin you wear. Its face stands in when there's none.
pub fn tile(s: &State, st: &Statics, c: i64, cut: looks::Cut, w: f32, h: f32) -> El {
    let skin = s.worn(c);
    let e = el().w(w).h(h).radius(ROUND).clip_rounded(ROUND).fill(card());
    // The art fades into its own colour at the foot, which is known once it's here.
    s.thumb(skin, pixels(s, w) > 340);
    let foot = s.hue(skin, 0.0).map(|colour| Light { at: [w / 2.0, h], reach: [w, h * 0.7], colour, seep: 0.2 });
    match lane::poster(s, skin, cut, w, h, foot.as_slice()) {
        Some(p) => e.child(p.absolute(0.0, 0.0).group_scale(1.06)),
        None if s.no_thumb(skin) => e.child(icon(s, st.champion_icon(c), "", 40.0, 7.0).absolute(11.0, 10.0)),
        None => e,
    }
}

fn champion(s: &State, st: &Statics, c: i64, lane: &str, w: f32) -> El {
    const H: f32 = 136.0;
    let (at, pad) = (lane.to_string(), if w < 160.0 { 9.0 } else { 11.0 });
    let played = record(s, c);
    // One you play somewhere else says where.
    let away = (played.is_some() && s.view.ready.first().is_some_and(|r| r.1 != lane)).then(|| mark(s, &format!("lane-{lane}"), 15.0).role("img").label(lane_name(lane)).help(lane_name(lane)));
    let line = row().items_center().gap(5.0).children(away).child(under(played.unwrap_or_else(|| lane_name(lane).into())));
    let words = col().absolute(pad, H - 73.0).w(w - 2.0 * pad).gap(0.0).child(label(st.champion(c), 15.0, 600.0, ink()).max_lines(1)).child(line);
    let curve = lane::curve_of(c, 0, None).map(|v| lane::spark(s, &v, w, 26.0).absolute(0.0, H - 29.0));
    button(tile(s, st, c, looks::Cut::Tile, w, H), format!("c-{c}-{lane}"), st.champion(c)).on_press(move |s: &mut State| s.browse(c, &at, 0))
        .child(sheen(w, H)).child(words).children(curve).children(crest(s, c, 30.0).map(|e| e.absolute(w - 36.0, 5.0)))
}

/// The row itself, `w` wide.
pub fn rival(s: &State, room: Room, c: i64, under: El, end: Vec<El>, w: f32) -> El {
    let wide = w * 0.52;
    // The row's light goes on under the art.
    let light = s.hue(c * 1000, if room == Room::Small { 40.0 } else { 46.0 }).map(|colour| { let l = from_left(ROW, colour, false); Light { at: [l.at[0] - (w - wide), l.at[1]], ..l } });
    let art = lane::poster(s, c * 1000, looks::Cut::Strip, wide, ROW, light.as_slice()).map(|p| p.absolute(w - wide, 0.0).corners([0.0, ROUND, ROUND, 0.0]));
    person_on(s, room, w, c, art, under, end, false)
}

fn beat(s: &State, room: Room, st: &Statics, b: &Beat, w: f32) -> El {
    let (enemy, with, at) = (b.enemy, b.with, b.lane.clone());
    let often = met(s, enemy, &b.lane).filter(|_| room != Room::Small).map(|o| label(o, 13.5, 500.0, ink()));
    button(rival(s, room, enemy, under(format!("Beat you {} of {} times", b.lost, b.games)), often.into_iter().collect(), w), format!("beat-{enemy}"), format!("{} into {}", st.champion(with), st.champion(enemy)))
        .on_press(move |s: &mut State| s.browse(with, &at, enemy))
}

/// Older games were kept without some of the numbers. Their places stay empty, so the columns line up.
pub fn game(s: &State, room: Room, st: &Statics, g: &Game, full: bool) -> El {
    let (me, foe, at) = (g.champion, g.enemy, g.lane.clone());
    let small = room == Room::Small;
    let size = if small { 34.0 } else { 38.0 };
    let mut e = button(row(), format!("game-{}", g.id), st.champion(me)).w_full().h(if small { 54.0 } else { 58.0 }).pl(if small { 8.0 } else { 10.0 }).pr(if small { 12.0 } else { 14.0 }).gap(if small { 9.0 } else if full { 20.0 } else { 12.0 }).radius(ROUND).items_center().fill(card()).hover_fill(theme().control_off)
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
    let cs = g.cs.map(|n| (format!("{n:.1}"), farm::farming(me, &g.lane, n).map_or(ink(), |f| farmed(f.0))));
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
        Some(&i) => tip::in_game(pic(s, Some(st.item_icon(i)), z, 7.0).role("img").label(st.item(i).to_string()), What::Item(i), g.id, n + 1),
        None => pic(s, None, z, 7.0),
    }).collect::<Vec<_>>())
}
