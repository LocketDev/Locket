//! Your champion's build: the lane at the top, then runes, what to buy and skills.
//! Once you're locked in, while looking a champion up, and during the game.

use super::State;
use super::draft::{here, place, unseen};
use super::kit::*;
use super::lane::{self, TOO_FEW, Top, odds, percent, verdict};
use super::{home, looks, runes};
use super::tip::about;
use crate::counter;
use crate::engine::{Look, Phase, Timers};
use crate::live::{self, Plan};
use crate::opgg::Build;
use crate::statics::Statics;
use crate::words::What;
use crate::picks;
use rune::{El, col, el, row};

pub fn view(s: &State, st: &Statics, room: Room, full: f32, width: f32, tall: f32) -> (El, El) {
    let v = &s.view;
    // Only worked out when something is built with it, which isn't so while the lane plays.
    let shown = std::cell::LazyCell::new(|| v.shown());
    let small = room == Room::Small;
    let (gap, apart) = (if small { 12.0 } else { 14.0 }, if small { 14.0 } else { 28.0 });
    let head = head(s, st, &|| shown.as_ref(), room, full, tall);

    let mut top = col().w_full().gap(gap);
    if v.mode == "ranked" && (s.ask_lane || v.pick.position.is_empty() && v.look == Look::No) { top = top.child(lane_tabs(s, here(v), State::set_lane)) }
    top = top.children(two(s, st)).children(timers(s, width)).children(bench(s, st, room, width));
    // Until it's clear who's in your lane, the enemies are at the top. In game, the scouting row beside "Buy in order" takes its place.
    let foes = || lane::foes(s, 28.0, 7.0, false).filter(|_| s.enemy() > 0 && !(v.phase == Phase::Game && !v.scouts.is_empty()));
    if v.build.is_none() {
        // The page's shape, still, so nothing jumps while a slow connection answers.
        let blank = |w: f32, h: f32| el().w(w).h(h).radius(18.0).fill(card());
        let half = (width - apart) / 2.0;
        let rest = if v.loading { col().w_full().gap(gap).child(blank(width, 50.0)).child(row().gap(apart).child(blank(half, 230.0)).child(blank(half, 230.0))) } else { col() };
        return (head, top.children(foes()).child(rest));
    }
    (head, top.child(s.still("rest", (width, room as u8 as f32), || shown.as_ref().map_or_else(el, |b| rest(s, st, b, room, width, (gap, apart), foes())))))
}

/// The runes, what to buy and everything else of the build.
fn rest(s: &State, st: &Statics, b: &Build, room: Room, width: f32, (gap, apart): (f32, f32), foes: Option<El>) -> El {
    let (v, small) = (&s.view, room == Room::Small);
    let mut top = col().w_full().gap(gap);
    // Each part of the build that doesn't move is kept while the runes light up, so locking in only builds the board anew.
    let cards = |down: bool, w: f32| s.still("cards", (w, (room as u8 * 2 + down as u8) as f32), || runes::cards(s, st, b, small, down, w));
    let any = runes::count(v) > 1 || runes::fresh(v);
    let choose = if v.build.is_none() || v.advice.styles.is_empty() { "Runes" } else { "Ways to play" };
    let column = |w: f32, all: Vec<El>| col().w(w).gap(gap).children(all);
    let board = |w: f32, u: f32| s.still("runes", (w, 0.0), || runes::board(s, st, b, w, u));
    // What's bought is the same while the runes light up, so its order is only worked out when it's built anew.
    let buy = |w: f32| s.still("path", (w, 0.0), || {
        let order = order(s, v.pick.champion, b);
        let faces = scout_faces(s, st, room);
        let high = if faces.is_some() { 32.0 } else { 24.0 };
        col().w_full().child(heading("Buy in order", faces).h(high)).child(list(s, st, b, &order, v.pick.champion, room, false, 9))
    });
    let extremes = extremes(s, st, room, width);
    let body = if room == Room::Full {
        let space = width - 2.0 * apart;
        let first: Vec<El> = [foes, any.then(|| title(choose)), any.then(|| cards(true, space * 0.225))].into_iter().flatten().collect();
        // Without a choice or an enemy there's nothing for a column of its own.
        let (w1, w2) = if first.is_empty() { (0.0, space * 0.46) } else { (space * 0.225, space * 0.395) };
        let all = row().w_full().items_start().gap(apart);
        let all = if first.is_empty() { all } else { all.child(col().w(w1).gap(10.0).children(first)) };
        let more = row().w_full().gap(20.0).child(s.still("small", (32.0, 0.0), || small_things(s, st, b, 32.0))).child(s.still("skills", (32.0, 0.0), || skills(s, st, b, 32.0)));
        let mut mid = vec![board(w2, 1.12), more];
        if !crate::advice::combos::of(v.pick.champion).is_empty() { mid.push(s.still("combos", (32.0, 0.0), || combos(s, st, 32.0))) }
        all.child(column(w2, mid)).child(column(space - w1 - w2, vec![buy(space - w1 - w2)]))
    } else {
        let left = (width - apart) * if small { 0.51 } else { 0.485 };
        let z = if small { 30.0 } else { 34.0 };
        if any || foes.is_some() { top = top.child(col().w_full().child(heading(if any { choose } else { "" }, foes)).children(any.then(|| cards(false, width)))) }
        let mut one = vec![board(left, if small { 0.8 } else { 1.04 }), s.still("small", (z, 0.0), || small_things(s, st, b, z)), s.still("skills", (z, 0.0), || skills(s, st, b, z))];
        if !crate::advice::combos::of(v.pick.champion).is_empty() { one.push(s.still("combos", (z, 0.0), || combos(s, st, z))) }
        row().w_full().items_start().gap(apart).child(column(left, one)).child(column(width - apart - left, vec![buy(width - apart - left)]))
    };
    top.child(body).children(extremes)
}

fn mode_name(mode: &str) -> &'static str { match mode { "aram" => "ARAM", "urf" => "URF", "nexus_blitz" => "Nexus Blitz", _ => "" } }

fn head<'a>(s: &State, st: &Statics, b: &dyn Fn() -> Option<&'a Build>, room: Room, width: f32, tall: f32) -> El {
    let v = &s.view;
    let me = v.pick.champion;
    // As on the first screen, beside the window's own buttons. A champion looked up is on top of one that has it.
    let gear = |e: El| if v.look == Look::Browse { e } else { e.child(gear().absolute(width - s.buttons.get() - 6.0 - 28.0, 10.0)) };
    let back = |e: El| match v.look {
        Look::Browse => e.child(back_button().absolute(10.0, 7.0)).children(s.is_mine().map(|on| star(on, move |s| s.keep(!on)).absolute(50.0, 7.0))),
        Look::Lobby => gear(e.child(back_button().absolute(10.0, 7.0))),
        _ => gear(e),
    };
    if v.mode != "ranked" {
        // ARAM has no lane to win, so there's only you. It's the number the bench has, or without it how often these runes win.
        let of = |b: &Build| b.overall.map_or((b.rune_games, percent(b.rune_games, b.rune_wins)), |(n, rate)| (n, format!("{:.1}%", 100.0 * rate)));
        let won = b().map(of).filter(|o| o.0 >= TOO_FEW).map_or(String::new(), |(n, won)| format!(", {won} won in {} games", thousands(n)));
        return s.still("head", (width, tall), || back(lane::hero(s, room, width, tall * 0.62, s.worn(me), st.champion(me), row().items_center().gap(10.0).child(under(format!("{}{won}", mode_name(&v.mode)))).children(imported(s)))));
    }
    let foe = s.enemy();
    let hero_foe = if v.phase == Phase::Game && s.scout_view > 0 { s.scout_view } else { foe };
    if s.solo() { return s.still("head", (width, tall), || back(lane::study(s, st, room, width, tall, me, top(s, st, b(), room)))) }
    if foe > 0 { return back(lane::face_off(s, st, room, width, tall, (me, hero_foe), || top(s, st, b(), room))) }
    s.still("head", (width, tall), || back(lane::alone(s, st, room, width, tall * 0.86, (me, 0), top(s, st, b(), room))))
}

/// What's said around the two champions.
fn top(s: &State, st: &Statics, b: Option<&Build>, room: Room) -> Top {
    let v = &s.view;
    let me = v.pick.champion;
    let mut sub = row().items_center().gap(8.0).child(place(s, "Finding its lane"));
    if let Some(done) = imported(s) { sub = sub.child(done) }
    if let Some(age) = v.note.as_ref().and_then(|n| old_age(&n.1)) { sub = sub.child(label(age, 13.0, 500.0, bad()).help("The last saved build")) }
    let name = label(st.champion(me), lane::name_size(room) + if s.solo() { 7.0 } else { 0.0 }, 600.0, ink()).max_lines(1);
    let left = col().gap(0.0).child(name).child(sub);
    // Looking a champion up, how well you know it is worth a crest.
    let left = match home::crest(s, me, 46.0).filter(|_| s.solo()) { Some(c) => row().items_center().gap(10.0).child(c).child(left), None => left };
    let versus = v.advice.versus.as_ref();
    let foe = versus.map_or(0, |e| e.enemy);
    let small = |words: String, colour| label(words, 14.0, 500.0, colour).max_lines(1);
    let mut under = row().items_center().gap(7.0);
    let curve = lane::curve_of(me, foe, versus.and_then(|e| e.matchup));
    let mut say = curve.as_ref().map(|c| lane::advice(s, c)).unwrap_or_default();
    if let Some(e) = versus {
        let (word, colour) = verdict(e.matchup);
        let r = v.advice.record;
        if curve.is_none() { say = word.into() }
        under = under.child(small(match word { "Good" | "Hard" | "Even" => format!("{word} matchup"), _ => word.into() }, colour)).child(small(match e.matchup { Some(m) if m.games >= TOO_FEW => format!("{} games", odds(e.matchup)), _ => "Too few games to tell".into() }, dim()));
        under = under.help(format!("{} into {}", st.champion(me), st.champion(foe)));
        if r.wins + r.losses > 0 { under = under.child(small(format!("You won {} of {}", r.wins, r.wins + r.losses), ink())) }
        if e.matchup.is_some_and(|m| m.unsure()) { under = under.help_row("Based on champion strength") }
    } else if s.solo() {
        if say.is_empty() { say = st.champion(me).into() }
        let at = crate::draft::lane(here(v)).zip(v.lanes.as_deref()).and_then(|(l, all)| Some(all.0.get(&me)?[l])).filter(|g| g.0 >= TOO_FEW);
        if let Some((games, wins)) = at { under = under.child(small(format!("{} of {} games", percent(games, wins), thousands(games)), dim()).help(format!("Won in {}", lane_name(here(v)).to_lowercase()))) }
        if let Some(r) = v.you.records.get(&me).filter(|r| r.wins + r.losses > 0) { under = under.child(small(format!("You won {} of {}", r.wins, r.wins + r.losses), ink())) }
    } else {
        if say.is_empty() { say = st.champion(me).into() }
        let unseen = unseen(v);
        if v.phase == Phase::Select && !unseen.is_empty() { under = under.child(small(unseen, dim())) }
        if let Some(b) = b.filter(|b| b.rune_games >= TOO_FEW) {
            under = under.child(small(format!("{} of {} games", percent(b.rune_games, b.rune_wins), thousands(b.rune_games)), ink())).help("Won with these runes").help_row(if b.rank.is_empty() { "All ranks" } else { &b.rank });
        }
    }
    let hero_foe = if v.phase == Phase::Game && s.scout_view > 0 { s.scout_view } else { foe };
    let right = versus.map_or_else(el, |e| lane::foe_name(s, st, hero_foe, room, scout_pill(s, e.enemy)));
    Top { say, under, left, right, curve, foot: if foe > 0 { None } else if s.solo() { Some(lane::kit(s, st, me, if room == Room::Small { 34.0 } else { 42.0 })) } else if !v.advice.chances.is_empty() { lane::foes(s, if room == Room::Small { 28.0 } else { 32.0 }, 7.0, false) } else if v.advice.partner.is_some() { lane::partner(s, st, "Facing") } else if v.phase == Phase::Select { None } else { if room == Room::Small { lane::hardest(s, me, 28.0, 380.0) } else { lane::hardest(s, me, 34.0, 470.0) } } }
}

/// While in game, the enemy shown in the hero: a small glass pill with their visible name, opening their page.
/// Hidden by streamer mode or a bot, it says so and opens nothing.
fn scout_pill(s: &State, laner: i64) -> Option<El> {
    let v = &s.view;
    if v.phase != Phase::Game || v.scouts.is_empty() { return None }
    let viewed = if s.scout_view > 0 { s.scout_view } else { laner };
    let e = v.scouts.iter().find(|e| e.champion == viewed).or_else(|| v.scouts.iter().find(|e| e.champion == laner))?;
    let (champion, puuid, lane) = (e.champion, e.puuid.clone(), e.lane.clone());
    let visible = e.visible();
    let mut pill = row().h(22.0).px(9.0).gap(5.0).items_center().radius(11.0).fill(theme().control_off);
    if visible && !e.rank.is_empty() && e.rank != "Unranked" {
        let tier = e.rank.split(' ').next().unwrap_or("").to_lowercase();
        pill = pill.child(mark(s, &format!("rank-{tier}"), 13.0));
    }
    pill = pill.child(label(if visible { e.name.clone() } else { "Name hidden".into() }, 12.5, 500.0, if visible { ink() } else { dim() }).max_lines(1));
    if visible { pill = pill.child(label("›", 13.0, 500.0, dim())) }
    let pill = if visible {
        button(pill, "scout-pill", format!("Open {}'s player page", e.name))
            .on_press(move |s: &mut State| if let Some(engine) = &s.engine { engine.open_profile(&puuid, champion, &lane, true) })
    } else {
        pill.opacity(0.7)
    };
    let mut r = row().items_center().gap(6.0);
    if viewed != laner && viewed > 0 {
        r = r.child(text_button("in-my-lane", "In my lane", move |s, _| if let Some(e) = &s.engine { e.set_lane_opponent(viewed) }));
    }
    Some(r.child(pill))
}

/// The five enemies of the running game, at the right end of "Buy in order": a press shows one in the hero
/// and smoothly pops open their lane badge beside their face. Your real laner always keeps a small lane badge.
/// Hovering tells who they are, never their cooldowns; Esc returns to your laner.
fn scout_faces(s: &State, st: &Statics, room: Room) -> Option<El> {
    let v = &s.view;
    if v.phase != Phase::Game || v.scouts.is_empty() { return None }
    let laner = v.advice.versus.as_ref().map_or(0, |e| e.enemy);
    let viewed = if s.scout_view > 0 { s.scout_view } else { laner };
    let anim = rune::Curve::tween(0.18, rune::Easing::EASE_OUT);
    let small = room == Room::Small;
    let all = row().items_center().gap(5.0).children(v.scouts.iter().map(|e| {
        let champion = e.champion;
        let on = champion == viewed;
        let is_laner = champion == laner;
        let lane_word = lane_name(&e.lane);
        let show_word = on && !small && !lane_word.is_empty();
        let show_icon = (on || is_laner) && !e.lane.is_empty();
        let badge_w = if show_word {
            // Icon + gap + lane name ("Top"/"Mid"/"Bot" are short; "Jungle"/"Support" need a touch more).
            18.0 + match lane_word { "Jungle" => 44.0, "Support" => 52.0, _ => 28.0 }
        } else if show_icon {
            16.0
        } else {
            0.0
        };
        let mut badge_inner = row().items_center().gap(4.0).pl(3.0);
        if !e.lane.is_empty() {
            badge_inner = badge_inner.child(mark(s, &format!("lane-{}", e.lane), 12.0));
        }
        if show_word {
            badge_inner = badge_inner.child(label(lane_word, 11.5, 600.0, ink()).max_lines(1));
        }
        let lane_pop = el().key(format!("scout-lane-{champion}")).h(20.0).clip_x().animated_width(badge_w, anim).child(badge_inner);
        let mut b = button(row(), format!("scout-{champion}"), format!("Scout {}", st.champion(champion)))
            .px(3.0).py(3.0).gap(1.0).radius(9.0).items_center()
            .help(if e.visible() { e.name.clone() } else { "Name hidden".into() })
            .on_press(move |s: &mut State| (s.scout_view, s.news) = (champion, s.news + 1))
            .child(bare(s, champion, 24.0))
            .child(lane_pop);
        for line in [&e.rank, &e.form, &e.fact] {
            if !line.is_empty() { b = b.help_row(line.clone()) }
        }
        if on { b.fill(theme().control_off).outline(1.5, 1.5, accent().alpha(0.8)) } else { b.opacity(if e.visible() { 1.0 } else { 0.45 }) }
    }).collect::<Vec<_>>());
    Some(all)
}

/// What went into League, while that's worth saying.
pub fn went_in(s: &State) -> Option<&str> {
    let v = &s.view;
    let Some((true, said)) = v.note.as_ref().filter(|_| v.phase == Phase::Select && v.pick.locked || v.look == Look::Lobby) else { return None };
    said.split(". ").next().filter(|d| d.ends_with("imported"))
}

/// It worked: the logo closes, with what went into League on hover. What went wrong has a line of its own.
fn imported(s: &State) -> Option<El> {
    let done = went_in(s)?;
    Some(row().items_center().gap(5.0).role("status").label(done).help(done.to_string()).child(el().size(15.0, 16.0).live_shape(&s.hex)).child(label("Imported", 13.0, 500.0, ink())))
}

/// Swiftplay: both champions you have ready, to look at either build. On the first screen neither is open.
pub fn two(s: &State, st: &Statics) -> Option<El> {
    let v = &s.view;
    if v.two.len() < 2 || v.look != Look::Lobby && (v.look != Look::No || v.phase != Phase::Idle) { return None }
    Some(row().w_full().px(3.0).py(3.0).radius(PRESS).fill(card()).children(v.two.iter().map(|(c, lane)| {
        let (c, lane) = (*c, lane.clone());
        let on = v.look == Look::Lobby && v.pick.champion == c && v.pick.position == lane;
        let words = format!("{} {}", st.champion(c), lane_name(&lane).to_lowercase());
        let which = mark(s, &format!("lane-{lane}"), 18.0).help(lane_name(&lane)).opacity(if on { 1.0 } else { 0.6 });
        let e = button(row(), format!("two-{c}-{lane}"), words).a11y_selected(on).grow(1.0).flex_basis(0.0).h(34.0).gap(8.0).radius(10.0).center();
        let e = if on { e.fill(tab_on()) } else { e.hover_fill(theme().control_off) };
        e.on_press(move |s: &mut State| if let Some(e) = &s.engine { e.show_slot(c, &lane) }).child(face(s, c, 24.0)).child(label(st.champion(c), 14.0, 500.0, if on { ink() } else { dim() }).max_lines(1)).child(which)
    }).collect::<Vec<_>>()))
}

/// League has camp timers of its own, for a jungler who doesn't have them on.
fn timers(s: &State, w: f32) -> Option<El> {
    let v = &s.view;
    let now = v.timers.filter(|_| here(v) == "jungle" && v.mode == "ranked" && (v.phase == Phase::Select || v.look == Look::Lobby))?;
    let words = match now { Timers::Off => "Camp timers are off", Timers::On => "Camp timers are on", Timers::Stuck => "Turn on camp timers in League's settings" };
    let e = note(w, accent(), mark(s, "camp-dragon", 24.0), fill_line(words, 14.0, 500.0, ink()));
    Some(if now == Timers::Off { e.child(text_button("timers", "Turn on", |s, _| if let Some(e) = &s.engine { e.show_timers() }).help("Shows on the minimap when camps come back")) } else { e })
}

/// ARAM: what you could swap to, the best first. A press shows its build; yours keeps the outline.
fn bench(s: &State, st: &Statics, room: Room, width: f32) -> Option<El> {
    let all = &s.base().advice.bench;
    if all.len() < 2 { return None }
    let (across, h) = if all.len() <= 4 { (4, 104.0) } else if room == Room::Full { (all.len().min(10), 84.0) } else { (5, 84.0) };
    let w = (width - GAP * (across as f32 - 1.0)) / across as f32;
    let tiles = all.iter().map(|&(c, games, share)| {
        let e = button(home::tile(s, st, c, looks::Cut::Low, w, h), format!("bench-{c}"), format!("{} {:.0}%", st.champion(c), share * 100.0)).on_press(move |s: &mut State| s.peek(c)).help(st.champion(c)).help_row(format!("{} games", thousands(games)));
        let words = col().absolute(10.0, h - 50.0).w(w - 20.0).gap(0.0).child(label(st.champion(c), 13.5, 500.0, ink()).max_lines(1)).child(label(format!("{:.0}%", share * 100.0), 20.0, 600.0, ink()));
        let e = e.child(words);
        if c == s.base().pick.champion { e.child(el().absolute(0.0, 0.0).size(w, h).radius(ROUND).border(1.5, accent().alpha(0.8))) } else { e }
    }).collect::<Vec<_>>();
    Some(col().w_full().gap(6.0).child(title("Your options by games won")).child(columns(tiles, across, GAP)))
}

fn item(s: &State, st: &Statics, id: i64, size: f32) -> El { pic(s, Some(st.item_icon(id)), size, round(size)).role("img").label(st.item(id).to_string()) }

pub fn spell(s: &State, st: &Statics, id: i64, size: f32) -> El {
    about(pic(s, st.spell_icon(id), size, round(size)).role("img").label(st.spells.get(&id).map_or("", |x| &x.0).to_string()), What::Spell(id), "spell", "")
}

/// Spells and the start.
fn small_things(s: &State, st: &Statics, b: &Build, z: f32) -> El {
    let mut all = row().gap(if z < 34.0 { 16.0 } else { 22.0 });
    if !b.spells.is_empty() { all = all.child(section("Spells", row().gap(5.0).children(b.spells.iter().map(|&id| spell(s, st, id, z)).collect::<Vec<_>>()))) }
    let mut start = b.starter.clone();
    start.dedup();
    if !start.is_empty() { all = all.child(section("Start", row().gap(5.0).children(start.iter().take(3).map(|&id| about(item(s, st, id, z), What::Item(id), "start", "")).collect::<Vec<_>>()))) }
    all
}

/// One ability's icon, with its key when the icon is there.
fn one(s: &State, st: &Statics, me: i64, k: char, z: f32, place: &str, note: &str) -> El {
    let key = row().absolute(z - 13.0, z - 12.0).size(16.0, 16.0).radius(5.0).center().fill(light()).child(label(k.to_string(), 12.0, 600.0, theme().bg));
    // Until its icon is there the letter stands in for it, and once is enough.
    let e = el().size(z + 4.0, z + 4.0).child(lane::ability(s, st, me, k, z));
    about(if lane::drawn(s, st, me, k, z) { e.child(key) } else { e }, What::Ability(me, k), place, note)
}

/// The first three levels, then what to max.
fn skills(s: &State, st: &Statics, b: &Build, z: f32) -> El {
    if b.skills.len() < 3 { return el() }
    let me = s.view.pick.champion;
    let first = b.skills.iter().take(3).enumerate().filter_map(|(i, k)| Some(one(s, st, me, k.chars().next()?, z, &format!("level {i}"), ""))).collect::<Vec<_>>();
    let mut max = row().items_center().gap(4.0);
    for (i, k) in b.max_order().chars().filter(|k| "QWE".contains(*k)).enumerate() {
        if i > 0 { max = max.child(label("›", 15.0, 500.0, dim())) }
        max = max.child(one(s, st, me, k, z, "max", ["Max this first", "Max this second", "Max this last"][i.min(2)]));
    }
    row().gap(if z < 34.0 { 16.0 } else { 22.0 }).role("img").label(format!("Level by level {}", b.skills.join(" "))).child(section("Levels 1 to 3", row().gap(4.0).children(first))).child(section("Max order", max))
}

/// Short ability combos to press once you're in range. Only called for a champion that has any.
fn combos(s: &State, st: &Statics, z: f32) -> El {
    let me = s.view.pick.champion;
    let all = crate::advice::combos::of(me);
    let rows = all.iter().enumerate().map(|(i, c)| {
        let steps = c.steps.iter().enumerate().map(|(j, &k)| {
            let place = format!("combo {i} {j}");
            match k {
                // As wide as an ability with its key, so they're evenly apart.
                'A' => el().size(z + 4.0, z + 4.0).child(row().size(z, z).radius(round(z)).fill(theme().control_off).center().child(mark(s, "stat-attack", z * 0.6))).role("img").label("Attack").help("Attack"),
                'F' => about(el().size(z + 4.0, z + 4.0).child(pic(s, st.spell_icon(4), z, round(z))).role("img").label(st.spells.get(&4).map_or("", |x| &x.0).to_string()), What::Spell(4), &place, ""),
                _ => one(s, st, me, k, z, &place, ""),
            }
        }).collect::<Vec<_>>();
        let keys = c.steps.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(" ");
        // Seven steps have to fit beside what to buy in the smallest window.
        row().items_center().gap(if z < 32.0 { 0.0 } else { 4.0 }).child(row().w(56.0).child(label(c.name, 13.5, 500.0, ink())).help(c.why)).children(steps).role("img").label(format!("{}: {keys}", c.name))
    }).collect::<Vec<_>>();
    section("Combos", col().gap(4.0).children(rows))
}

/// The items to get, the first one first, with what this enemy calls for.
pub fn order(s: &State, me: i64, b: &Build) -> Vec<i64> {
    let mut list = live::path(&b.core, &b.boots, &called(s, me), &b.late);
    match upgrade(s, me) {
        // It takes one of the six places, and comes by itself after about two items.
        Some(i) => { list.truncate(5); list.insert(list.len().min(2), i) }
        // A bot laner's boots get a place of their own.
        None => list.truncate(if s.view.mode == "ranked" && here(&s.view) == "adc" { 7 } else { 6 }),
    }
    list
}

/// What a support's World Atlas becomes.
pub fn upgrade(s: &State, me: i64) -> Option<i64> {
    let v = &s.view;
    (v.mode == "ranked" && here(v) == "support").then(|| counter::quest(me, v.statics.as_ref().is_some_and(|st| st.tanks.contains(&me))))
}

fn called(s: &State, me: i64) -> Vec<i64> {
    // One you put something else in the place of isn't called for any more.
    let gone = |i: i64| s.view.swaps.iter().any(|x| x.0 == i);
    if s.view.pick.champion == me { s.view.advice.good.iter().filter(|g| g.reason.is_some() && !gone(g.item)).map(|g| g.item).collect() } else { vec![] }
}

/// The part to come back with from the first trip.
fn trip(st: &Statics, list: &[i64]) -> Option<i64> { list.first().and_then(|&i| st.parts(i).iter().copied().max_by_key(|&p| st.gold(p))) }

const HIGH: [(f32, f32); 2] = [(45.0, 52.0), (41.0, 47.0)];

/// How high that list will be.
pub fn list_high(st: &Statics, b: &Build, list: &[i64], tight: bool, max: usize, free: Option<i64>) -> f32 {
    let (low, tall) = HIGH[tight as usize];
    let trip = trip(st, list).is_some() as usize;
    trip as f32 * low + list.iter().take(max - trip).map(|i| if Some(*i) != free && b.core.contains(i) { tall } else { low }).sum::<f32>()
}

/// Everything to buy, one line each: with the price, what an item is for, and what else is bought there. A press on one of those takes it instead.
#[allow(clippy::too_many_arguments)]
pub fn list(s: &State, st: &Statics, b: &Build, list: &[i64], me: i64, room: Room, tight: bool, max: usize) -> El {
    let small = room == Room::Small;
    let (low, tall) = HIGH[tight as usize];
    let (large, less) = match (small, tight) { (true, _) => (36.0, 29.0), (_, true) => (40.0, 33.0), _ => (43.0, 34.0) };
    let (a, free) = (&s.view.advice, upgrade(s, me));
    let plan = Plan { enemy: s.enemy(), foes: if s.view.look == Look::Browse { Some(s.enemy()).filter(|e| *e > 0).into_iter().collect() } else { a.enemies.clone() }, ..Default::default() };
    let line = |id: i64, big: bool, under: Option<El>, others: Vec<El>| row().w_full().h(if big { tall } else { low }).gap(if small { 9.0 } else { 12.0 }).items_center()
        .child(row().w(large).justify_center().child(about(item(s, st, id, if big { large } else { less }), What::Item(id), "buy", "")))
        .child(col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.item(id), if big && !small { 16.0 } else { 14.5 }, if big { 600.0 } else { 400.0 }, ink()).max_lines(1)).children(under))
        .child(row().gap(4.0).children(others))
        // The price as the item's own card writes it (tip.rs): the game's coin, and the number in gold.
        .child(row().w(if small { 52.0 } else { 58.0 }).justify_end().items_center().gap(4.0).children(st.gold(id).filter(|_| Some(id) != free).map(|g| vec![mark(s, "stat-gold", if small { 13.0 } else { 14.0 }), label(thousands(g), if small { 13.0 } else { 14.0 }, 600.0, gold())]).unwrap_or_default()));
    let first = trip(st, list);
    // The first tree's colour runs on down the line of what you buy, from the middle of the first item to that of the last.
    let highs = [low].into_iter().filter(|_| first.is_some()).chain(list.iter().take(max - first.is_some() as usize).map(|i| if Some(*i) != free && b.core.contains(i) { tall } else { low })).collect::<Vec<_>>();
    let ends = highs.first().map_or(0.0, |h| h / 2.0) + highs.last().map_or(0.0, |h| h / 2.0);
    let mut all = col().w_full().child(el().absolute((large - 1.0) / 2.0, highs.first().map_or(0.0, |h| h / 2.0)).size(1.0, highs.iter().sum::<f32>() - ends).fill(tree(b.primary_style).alpha(0.38)));
    if let Some(p) = first { all = all.child(line(p, false, Some(label("First trip", 13.0, 400.0, dim())), vec![])) }
    for &id in list.iter().take(max - first.is_some() as usize) {
        if Some(id) == free { all = all.child(line(id, false, Some(label("Free, from World Atlas", 13.0, 400.0, dim()).max_lines(1)), vec![])); continue }
        let against = live::against(id, &plan, st);
        let why = (!against.is_empty()).then(|| row().items_center().gap(4.0).child(label("Good against", 13.0, 400.0, dim()).mr(2.0)).children(against.iter().take(if small { 1 } else { 3 }).map(|&c| face(s, c, 18.0)).collect::<Vec<_>>()));
        let z = if small { 22.0 } else { 26.0 };
        let others = if me != s.view.pick.champion { vec![] } else { others(s, st, b, list, id) }.into_iter().map(|(i, share)| {
            let note = share.map_or(String::new(), |p| format!("{p}% buy it here"));
            let e = item(s, st, i, z);
            // The same item can be offered in two rows.
            let place = format!("or for {id}");
            if tight { return about(e.opacity(0.6), What::Item(i), &place, note) }
            let e = button(row(), format!("swap-{id}-{i}"), format!("Buy {} instead", st.item(i))).size(z, z).radius(round(z)).hover_brightness(1.8).on_press(move |s: &mut State| s.swap(id, i)).child(e.opacity(0.6));
            row().child(about(e, What::Item(i), &place, note))
        }).collect();
        all = all.child(line(id, b.core.contains(&id), why, others));
    }
    all
}

/// What else people buy at this point, with how many in a hundred where that's known.
fn others(s: &State, st: &Statics, b: &Build, list: &[i64], id: i64) -> Vec<(i64, Option<i64>)> {
    // Not something you'd have already, nor only a part of it.
    let new = |i: &i64| !list.contains(i) && !list.iter().any(|&l| st.parts(l).contains(i));
    if b.boots.first() == Some(&id) { return b.boots[1..].iter().copied().filter(new).take(2).map(|i| (i, None)).collect() }
    if let Some(n) = b.core.iter().position(|c| *c == id) {
        let slots = s.view.slots();
        let Some(slot) = slots.get(n) else { return vec![] };
        let all: i64 = slot.iter().map(|x| x.1).sum();
        return slot.iter().filter(|x| x.1 >= TOO_FEW && new(&x.0) && !b.boots.contains(&x.0)).take(2).map(|x| (x.0, Some(100 * x.1 / all.max(1)))).collect()
    }
    b.late.iter().find(|l| l.contains(&id)).map_or(vec![], |l| l.iter().copied().filter(new).take(2).map(|i| (i, None)).collect())
}

/// While studying a champion: whom it beats, and who beats it.
fn extremes(s: &State, st: &Statics, room: Room, width: f32) -> Option<El> {
    let v = &s.view;
    let table = v.advice.tables.get(&v.pick.champion).filter(|_| v.look == Look::Browse)?;
    let [best, worst] = picks::extremes(table, 4);
    if best.is_empty() { return None }
    // Kept while the runes light up, as it's beside them and doesn't change with them.
    Some(rune::memo("m-build-extremes", (s.news, s.px.get().to_bits(), room as u8, width.to_bits()), || {
        let gap = if room == Room::Small { 14.0 } else { 28.0 };
        // A full screen has them two by two, so they fit under the build.
        let across = if room == Room::Full { 2 } else { 1 };
        let w = ((width - gap) / 2.0 - GAP * (across as f32 - 1.0)) / across as f32;
        let side = |name: &str, all: &[(i64, i64, i64)], colour| col().w((width - gap) / 2.0).child(heading(name, None)).child(columns(all.iter().map(|&(c, games, wins)| {
            let end = vec![label(percent(games, wins), 16.0, 600.0, colour)];
            button(home::rival(s, room, c, under(format!("{} games", thousands(games))), end, w), format!("into-{c}"), format!("{} into {}", st.champion(v.pick.champion), st.champion(c))).on_press(move |s: &mut State| s.look_into(c))
        }).collect(), across, GAP));
        row().w_full().gap(gap).child(side("Best against", &best, good())).child(side("Hardest against", &worst, bad()))
    }))
}

/// `2 days old`, from a note that says the build was saved a while ago.
pub fn old_age(note: &str) -> Option<String> {
    let rest = note.split("Build saved ").nth(1)?;
    let ago = rest.split(", patch").next()?.trim_end_matches('.');
    Some(ago.strip_suffix(" ago").map_or_else(|| ago.to_string(), |s| format!("{s} old")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchup::Matchup;

    #[test]
    fn old_build_age_reads_short() {
        assert_eq!(old_age("Couldn't refresh. Build saved 2 days ago, patch 16.23").as_deref(), Some("2 days old"));
        assert_eq!(old_age("Build saved 1 hour ago, patch 16.24").as_deref(), Some("1 hour old"));
        assert_eq!(old_age("All your rune pages are in use. Delete one."), None);
    }

    #[test]
    fn a_verdict_needs_enough_games() {
        assert_eq!(verdict(Some(Matchup::new(2000, 1100, None, None))).0, "Good");
        assert_eq!(verdict(Some(Matchup::new(60, 50, None, None))).0, "Few games");
        assert_eq!((verdict(None).0, odds(Some(Matchup::new(9, 9, None, None))).as_str()), ("New matchup", "Too few games"));
    }
}
