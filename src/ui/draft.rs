//! Banning and picking: whom to ban and why, and which of your champions fits.

use super::State;
use super::kit::*;
use super::lane::{self, Top, curve_of, odds, spark, verdict};
use crate::engine::{Look, View};
use crate::history::Record;
use crate::picks::{Ban, Choice, Why};
use crate::power;
use crate::statics::Statics;
use rune::{El, col, el, row};

pub fn view(s: &State, room: Room, full: f32, width: f32, tall: f32) -> (El, El) {
    let v = &s.view;
    let Some(st) = v.statics.as_deref() else { return (el(), el()) };
    let a = &v.advice;
    let known = known(s);
    let banning = a.banning && !a.bans.is_empty();
    let mut page = col().w_full().gap(if room == Room::Small { 16.0 } else { 20.0 });
    if v.mode == "ranked" && (s.ask_lane || v.pick.position.is_empty()) { page = page.child(tabs("lanes", &LANES, here(v), State::set_lane)) }
    page = page.children(lane::opponents(s, false));
    let mine = mine(s, st, room, &known);
    let two = |a: El, b: El, first: f32| row().w_full().items_start().gap(28.0).child(col().w((width - 28.0) * first).child(a)).child(col().w((width - 28.0) * (1.0 - first)).child(b));
    let body = if banning {
        let others = a.bans.iter().skip(1).take(3).map(|b| ban(s, st, b)).collect::<Vec<_>>();
        if others.is_empty() { page.child(mine) } else {
            let bans = section("Or ban", col().w_full().gap(6.0).children(others)).w_full();
            if room == Room::Small {
                let across = a.bans.iter().skip(1).take(3).map(|b| col().grow(1.0).flex_basis(0.0).min_w(0.0).child(ban(s, st, b))).collect::<Vec<_>>();
                page.child(section("Or ban", row().w_full().gap(14.0).children(across)).w_full()).child(mine)
            } else { page.child(two(bans, mine, 0.42)) }
        }
    } else {
        // Whoever you pick, the enemy does the same things: watch the lane before you choose.
        let me = known.first().map_or(0, |c| c.0.champion);
        let w = if room == Room::Small { width } else { (width - 28.0) * 0.42 };
        match lane::cues(s, st, me, w, room != Room::Small).filter(|_| s.enemy() > 0) {
            Some(c) if room == Room::Small => page.child(c).child(mine),
            Some(c) => page.child(two(section(format!("What {} does", st.champion(s.enemy())), c), mine, 0.42)),
            None => page.child(mine),
        }
    };
    (head(s, st, room, full, tall, &known, banning), body)
}

fn here(v: &View) -> &str { if v.position.is_empty() { &v.pick.position } else { &v.position } }

/// The one thing to do now, over the champion it's about.
fn head(s: &State, st: &Statics, room: Room, width: f32, tall: f32, known: &[(Choice, Record)], banning: bool) -> El {
    let v = &s.view;
    let place = lane_name(here(v));
    let best = known.first().map(|c| &c.0);
    let top = if let Some(b) = v.advice.bans.first().filter(|_| banning) {
        lane::hero(s, room, width, tall, b.champion, &format!("Ban {}", st.champion(b.champion)), &reason(&b.why, &|c| st.champion(c).to_string()).0)
    } else if v.advice.banning {
        lane::hero(s, room, width, tall, best.map_or(0, |c| c.champion), "Your ban", if place.is_empty() { "Which lane are you?" } else { place })
    } else if let (Some(e), Some(c)) = (&v.advice.versus, best) {
        // Your best champion into them, as if you had it already.
        let (word, colour) = verdict(c.matchup);
        let curve = curve_of(c.champion, e.enemy.champion, c.matchup);
        let under = row().items_center().gap(7.0).child(label(match word { "Good" | "Hard" | "Even" => format!("{word} lane"), _ => word.into() }, 15.0, 500.0, colour)).child(label(odds(c.matchup), 15.0, 500.0, dim()));
        let left = col().gap(0.0).child(label(st.champion(c.champion), lane::name_size(room), 600.0, ink()).max_lines(1)).child(label(if known.len() > 1 { "Your best pick" } else { "Your pick" }, 13.0, 400.0, dim()));
        let say = curve.as_ref().map_or_else(|| word.to_string(), power::advice);
        lane::face_off(s, st, room, width, tall, Top { me: c.champion, foe: e.enemy.champion, say, under, left, right: lane::foe_name(st, e.enemy.champion, e.enemy.likely, room), curve }, None)
    } else {
        let sub = if v.mode != "ranked" { "Hover a champion to see its build".into() } else if place.is_empty() { "Which lane are you?".into() } else {
            match best { Some(c) if known.len() > 1 => format!("{place}. Safest blind: {}", st.champion(c.champion)), _ => place.to_string() }
        };
        lane::hero(s, room, width, tall, best.map_or(0, |c| c.champion), "Your pick", &sub)
    };
    if s.list { top.child(back_button(|s| s.list = false).absolute(14.0, 12.0)) } else { top }
}

fn card_row() -> El { row().w_full().px(10.0).py(8.0).gap(12.0).radius(10.0).fill(card()).items_center() }

/// A ban with its reason in sight: there are only seconds to read it.
fn ban(s: &State, st: &Statics, b: &Ban) -> El {
    let (why, more) = reason(&b.why, &|c| st.champion(c).to_string());
    let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.champion(b.champion), 16.0, 600.0, ink()).max_lines(1)).child(label(why, 13.5, 400.0, dim()).max_lines(1));
    let e = row().w_full().gap(12.0).items_center().child(face(s, b.champion, 42.0)).child(words);
    if more.is_empty() { e } else { e.help(more) }
}

fn reason(why: &Why, name: &dyn Fn(i64) -> String) -> (String, String) {
    let often = |deaths: f64, usual: f64| format!("{} early deaths a game, usually {}", one_decimal(deaths), one_decimal(usual));
    match *why {
        Why::BeatYou { lost, games } => (format!("Beat you {lost} of {games} times"), String::new()),
        Why::KillsYou { deaths, usual } => ("Kills you early".into(), often(deaths, usual)),
        Why::GanksYou { deaths, usual } => ("Ganks you early".into(), often(deaths, usual)),
        Why::HardFor(c) => (format!("Hard for your {}, and common", name(c)), String::new()),
    }
}

fn one_decimal(x: f64) -> String { let s = format!("{x:.1}"); s.strip_suffix(".0").map_or(s.clone(), str::to_string) }

/// Your champions, the best for this draft first. Never empty while anything is known about you.
fn known(s: &State) -> Vec<(Choice, Record)> {
    let v = &s.view;
    if !v.advice.choices.is_empty() { return v.advice.choices.clone() }
    // Nothing for this lane, or no lane yet: still better than an empty page.
    let all = |same: bool| v.ready.iter().filter(|r| !same || r.1 == here(v)).map(|(c, _, blind)| (Choice { champion: *c, matchup: None, blind: blind.clone().filter(|_| s.enemy() == 0) }, Record::default())).collect::<Vec<_>>();
    let same = all(true);
    if same.is_empty() { all(false) } else { same }
}

fn mine(s: &State, st: &Statics, room: Room, known: &[(Choice, Record)]) -> El {
    if known.is_empty() { return card_row().py(16.0).child(label("Hover a champion in League and its build shows up here", 14.0, 400.0, dim()).wrap().grow(1.0).min_w(0.0)) }
    let rows = known.iter().take(6).enumerate().map(|(i, c)| choice(s, st, room, &c.0, c.1, i == 0 && known.len() > 1)).collect::<Vec<_>>();
    section(if s.enemy() > 0 { "Your champions, best into this enemy first" } else { "Your champions, safest first" }, col().w_full().gap(6.0).children(rows)).w_full()
}

fn choice(s: &State, st: &Statics, room: Room, c: &Choice, r: Record, best: bool) -> El {
    let (a, small) = (&s.view.advice, room == Room::Small);
    let games = a.played.get(&c.champion).copied();
    let line = match games { Some(0) => "New to you".into(), _ if s.enemy() > 0 => odds(c.matchup), _ => power::power(c.champion).map_or("", |p| p.plan).to_string() };
    let mut under = row().w_full().items_center().gap(6.0);
    let tough = a.tough.contains(&c.champion);
    under = under.child(if tough { label(line, 13.5, 400.0, dim()) } else { fill_line(line, 13.5, 400.0, dim()) });
    if tough { under = under.child(shield(18.0).help("Your team has nobody who can take hits")) }
    let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.champion(c.champion), 16.0, 600.0, ink()).max_lines(1)).child(under);
    let mut e = card_row().child(face(s, c.champion, if small { 44.0 } else { 50.0 })).child(words);
    if let Some(v) = curve_of(c.champion, s.enemy(), c.matchup) { e = e.child(spark(&v, match room { Room::Small => 150.0, Room::Half => 130.0, Room::Full => 190.0 }, if small { 36.0 } else { 42.0 })) }
    if s.enemy() > 0 {
        let (word, colour) = verdict(c.matchup);
        e = e.child(row().w(98.0).justify_end().child(label(word, 16.0, 600.0, colour)));
        if r.wins + r.losses > 0 { e = e.help(format!("You won {} of {}", r.wins, r.wins + r.losses)) }
    } else {
        let fears = c.blind.as_ref().map_or(&[][..], |b| &b.fears);
        let faces = col().items_end().gap(3.0).min_w(56.0);
        e = e.child(if fears.is_empty() { faces } else { faces.child(label("Hard into", 12.5, 400.0, dim())).child(row().gap(4.0).children(fears.iter().take(2).map(|&f| face(s, f, 24.0)).collect::<Vec<_>>())) });
    }
    if best && s.view.look == Look::No { e.border(1.5, light()) } else { e }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ban_says_why_in_a_few_words() {
        let say = |w| reason(&w, &|_| "Yasuo".into());
        assert_eq!(say(Why::BeatYou { lost: 3, games: 4 }).0, "Beat you 3 of 4 times");
        assert_eq!(say(Why::HardFor(157)).0, "Hard for your Yasuo, and common");
        assert_eq!(say(Why::KillsYou { deaths: 2.0, usual: 1.26 }), ("Kills you early".into(), "2 early deaths a game, usually 1.3".into()));
    }
}
