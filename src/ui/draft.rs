//! Banning and picking: whom to ban and why, which of your champions fits, and what you'd play with it.

use super::kit::*;
use super::lane::{self, TOO_FEW, Top, curve_of, odds, percent, spark, verdict};
use super::tip::about;
use super::{State, build, home};
use crate::counter::Team;
use crate::engine::{Look, View};
use crate::history::Record;
use crate::opgg::Build;
use crate::picks::{self, Ban, Choice, Why};
use crate::power;
use crate::statics::Statics;
use crate::words::What;
use rune::{El, col, el, row};
use std::sync::Arc;

/// `high` is the window's height: whatever the lists don't need goes to the art.
pub fn view(s: &State, st: &Statics, room: Room, full: f32, width: f32, high: f32) -> (El, El) {
    let v = &s.view;
    let a = &v.advice;
    let known = known(s);
    let small = room == Room::Small;
    let mut page = col().w_full().gap(if small { 10.0 } else { 14.0 });
    let mut taken = 28.0;
    if v.mode == "ranked" && (s.ask_lane || v.pick.position.is_empty()) { page = page.child(lane_tabs(s, here(v), State::set_lane)); taken += 50.0 }
    let grow = |need: f32, least: f32| (high - taken - need).clamp(least, 460.0);
    let apart = if small { 14.0 } else { 28.0 };
    let half = (width - apart) / 2.0;
    let two = |a: El, b: El| row().w_full().items_start().gap(apart).child(col().w(half).child(a)).child(col().w(half).child(b));
    if a.banning {
        let bans = a.bans.iter().take(3).collect::<Vec<_>>();
        let on = bans.iter().find(|b| b.champion == s.ban).or(bans.first());
        let mates = if a.mates.is_empty() { 0.0 } else { HEAD + 58.0 };
        let need = (rows_high(bans.len()) + mates).max(rows_high(known.len().min(5)));
        let tall = grow(need, if small { 190.0 } else { 230.0 });
        let (who, say, why) = match on {
            Some(b) => (b.champion * 1000, format!("Ban {}", st.champion(b.champion)), reason(&b.why, &|c| st.champion(c).to_string()).0),
            None => (known.first().map_or(0, |c| s.worn(c.0.champion)), "Your ban".into(), if here(v).is_empty() { "Which lane are you?".into() } else { lane_name(here(v)).into() }),
        };
        // Without bans there's no heading to change the lane in, and another lane may well have some.
        let below = if on.is_none() && v.mode == "ranked" && !here(v).is_empty() { row().child(place(s, "")) } else { under(why) };
        let head = lane::hero(s, room, full, tall, who, &say, below);
        let mut left = col().w_full();
        if !bans.is_empty() { left = left.child(heading(if a.filled { "Strongest now" } else { "Worst for you" }, (v.mode == "ranked" && !v.pick.position.is_empty()).then(|| place(s, "")))).child(col().w_full().gap(GAP).children(bans.iter().map(|b| ban(s, st, room, half, b,b.champion * 1000 == who)).collect::<Vec<_>>())) }
        if !a.mates.is_empty() { left = left.child(heading("Your team wants to play", None).mt(12.0)).child(faces(s, &a.mates, 40.0)) }
        return (head, page.child(two(left, mine(s, st, room, half, &known, 0))))
    }
    let Some(now) = current(s, &known) else {
        let sub = if v.mode != "ranked" { "Hover a champion to see its build" } else if here(v).is_empty() { "Which lane are you?" } else { lane_name(here(v)) };
        let sub = if v.mode == "ranked" && !here(v).is_empty() { row().child(place(s, "")) } else { under(sub) };
        return (lane::hero(s, room, full, 230.0, 0, "Your pick", sub), page.child(mine(s, st, room, width, &known, 0)))
    };
    let me = now.0.champion;
    let b = build_of(s, me);
    let list = b.as_deref().map(|b| build::order(s, me, b));
    let need = rows_high(known.len().min(5)).max(HEAD + ROW + GAP + b.as_deref().zip(list.as_ref()).map_or(0.0, |(b, l)| build::list_high(st, b, l, true, 6)));
    let head = face(s, st, room, full, grow(need, if small { 210.0 } else { 230.0 }), &now, &known);
    // Whose build it is, and how often its runes win.
    let won = b.as_deref().filter(|b| b.rune_games >= lane::FEW).map(|b| row().items_center().gap(5.0).child(label(percent(b.rune_games, b.rune_wins), 14.0, 600.0, ink())).child(label(format!("of {}", thousands(b.rune_games)), 14.0, 400.0, dim())).help("Games won with these runes"));
    let name = heading(format!("{}'s build", st.champion(me)), won);
    let play = match (&b, list) {
        (Some(b), Some(list)) => col().w_full().child(name).child(keystone(s, st, room, half, b)).child(build::list(s, st, b, &list, me, room, true, 6).mt(GAP)),
        _ if v.loading => col().w_full().child(name).child(el().w_full().h(200.0).radius(18.0).fill(card())),
        _ => col().w_full().child(name).child(label(format!("Hover {} in League to see it", st.champion(me)), 14.0, 400.0, dim()).wrap().w_full()),
    };
    (head, page.child(two(mine(s, st, room, half, &known, me), play)))
}

/// The skin at the top here: whom you'd ban, or the champion this screen is about.
pub fn on_top(s: &State) -> i64 {
    let (a, known) = (&s.view.advice, known(s));
    if !a.banning { return current(s, &known).map_or(0, |c| s.worn(c.0.champion)) }
    let bans = &a.bans[..a.bans.len().min(3)];
    match bans.iter().find(|b| b.champion == s.ban).or(bans.first()) { Some(b) => b.champion * 1000, None => known.first().map_or(0, |c| s.worn(c.0.champion)) }
}

pub fn here(v: &View) -> &str { if v.position.is_empty() { &v.pick.position } else { &v.position } }

/// Whether the enemy in your lane has picked, as far as anyone can tell.
pub fn unseen(v: &View) -> String {
    let lane = match here(v) { "jungle" => "jungler".into(), l => lane_name(l).to_lowercase() };
    if lane.is_empty() { return String::new() }
    // With the whole team there, one of them is.
    format!("Enemy {lane} {}", if v.advice.chances.is_empty() { "hasn't picked" } else if v.advice.enemies.len() < 5 { "may not have picked" } else { "isn't clear" })
}

/// Your champion alone: how it does into the enemy laner, or while that's not clear, when it's strong. Below that the enemies, or whom it fears.
fn face(s: &State, st: &Statics, room: Room, width: f32, tall: f32, now: &(Choice, Record), known: &[(Choice, Record)]) -> El {
    let v = &s.view;
    let me = now.0.champion;
    let first = known.first().map_or(me, |c| c.0.champion);
    let (foe, maybe) = (s.enemy(), !v.advice.chances.is_empty());
    let curve = curve_of(me, foe, now.0.matchup);
    let (say, under) = if foe > 0 {
        let (word, m, r) = (verdict(now.0.matchup).0, now.0.matchup, now.1);
        let won = if r.wins + r.losses > 0 { format!(". You won {} of {}", r.wins, r.wins + r.losses) } else { String::new() };
        let into = if matches!(word, "Good" | "Hard" | "Even") { "into" } else { "against" };
        (format!("{word} {into} {}", st.champion(foe)), format!("{}{won}", if m.is_some_and(|m| m.games >= TOO_FEW) { format!("{} games", odds(m)) } else { "Too few games to tell".into() }))
    } else {
        let hidden = unseen(v);
        let tip = if hidden.is_empty() { "Which lane are you?".into() }
            else if known.len() < 2 { hidden }
            else if me == first { format!("{hidden}. {} {}", if v.advice.filled { "The" } else { "Your" }, if maybe { "best pick so far" } else { "safest pick" }) }
            else { format!("{hidden}. {} {}", st.champion(v.advice.late.unwrap_or(first)), if maybe { "looks better" } else { "is safer" }) };
        (curve.as_ref().map_or_else(|| "Your pick".into(), |c| lane::advice(s, c)), tip)
    };
    let left = col().gap(0.0).child(label(st.champion(me), lane::name_size(room), 600.0, ink()).max_lines(1)).child(place(s, ""));
    let small = room == Room::Small;
    // Both teams, one under the other: who's there, and how many of them deal which damage.
    let (z, words) = (if small { 28.0 } else { 30.0 }, if foe > 0 || !maybe { 64.0 } else if small { 112.0 } else { 118.0 });
    let wide = (width * 0.622 - if small { 16.0 } else { 28.0 }).min(if foe > 0 || !maybe { 340.0 } else { 440.0 });
    let side = |faces: El, deal: Option<El>| row().w(wide).items_center().child(faces).child(el().grow(1.0)).children(deal);
    // Four faces and their chances leave no room for it in a small window.
    let theirs = deals(s, &v.advice.team, "their").filter(|_| foe > 0 || !small || v.advice.enemies.len() < 4);
    let foot = if foe > 0 || maybe { lane::foes(s, z, words).map(|f| side(f, theirs)) } else { lane::partner(s, st, "Facing").or_else(|| lane::hardest(s, me, room)) };
    let mut ours = v.advice.mates.clone();
    ours.retain(|c| *c != me);
    // In a low window the curve matters more.
    let over = (!ours.is_empty() && foot.is_some() && tall >= 250.0).then(|| {
        let place = ["top", "jungle", "mid", "adc", "support"].iter().position(|l| *l == here(v)).unwrap_or(4);
        ours.insert(place.min(ours.len()), me);
        let faces = ours.iter().map(|&c| { let e = super::kit::face(s, c, z); if c == me { e.radius(round(z)).outline(1.5, 1.5, accent().alpha(0.8)) } else { e } }).collect::<Vec<_>>();
        side(row().items_center().gap(7.0).child(label("Your team", 13.5, 400.0, dim()).max_lines(1).min_w(words).mr(2.0)).children(faces), deals(s, &crate::counter::team(&ours), "your"))
    });
    lane::alone(s, st, room, width, tall, (me, foe), Top { say, under: label(under, 14.0, 400.0, dim()).max_lines(1), left, right: el(), curve, foot, over })
}

/// Your lane under your name; a press changes it, for a swap.
pub fn place(s: &State, or: &str) -> El {
    let what = lane_name(here(&s.view));
    let words = label(if what.is_empty() { or } else { what }, 13.0, 400.0, dim());
    // In the Swiftplay lobby a champion's lane is chosen in League.
    if s.view.pick.position.is_empty() || s.view.look == Look::Lobby { return words }
    button(row(), "lane", "Change lane").help("Change lane").radius(4.0).hover_fill(theme().control_off).on_press(|s: &mut State| s.ask_lane = !s.ask_lane).child(words)
}

/// A ban with its reason in sight: there are only seconds to read it.
fn ban(s: &State, st: &Statics, room: Room, w: f32, b: &Ban, on: bool) -> El {
    let c = b.champion;
    let (why, more) = reason(&b.why, &|c| st.champion(c).to_string());
    let often = home::met(s, c, here(&s.view));
    let end = often.clone().filter(|_| room != Room::Small).map(|w| label(w, 13.5, 400.0, dim()));
    let e = button(person(s, room, w, c, under(why), end.into_iter().collect(), on), format!("ban-{c}"), st.champion(c)).on_press(move |s: &mut State| (s.ban, s.news) = (c, s.news + 1));
    let e = if more.is_empty() { e } else { e.help(more) };
    match often { Some(w) if room == Room::Small => e.help(w), _ => e }
}

fn reason(why: &Why, name: &dyn Fn(i64) -> String) -> (String, String) {
    let often = |deaths: f64, usual: f64| format!("{} early deaths a game, usually {}", one_decimal(deaths), one_decimal(usual));
    match *why {
        Why::BeatYou { lost, games } => (format!("Beat you {lost} of {games} times"), String::new()),
        Why::KillsYou { deaths, usual } => ("Kills you early".into(), often(deaths, usual)),
        Why::GanksYou { deaths, usual } => ("Ganks you early".into(), often(deaths, usual)),
        Why::HardFor(c) => (format!("Hard for your {}", name(c)), String::new()),
        Why::Strong { rate } => (format!("Wins {:.1}% in this lane", 100.0 * rate), "Strong and common now".into()),
    }
}

fn one_decimal(x: f64) -> String { let s = format!("{x:.1}"); s.strip_suffix(".0").map_or(s.clone(), str::to_string) }

/// Your champions, the best for this draft first. Never empty while anything is known about you.
fn known(s: &State) -> Vec<(Choice, Record)> {
    let v = &s.view;
    let mut all = v.advice.choices.clone();
    if all.is_empty() {
        // Nothing for this lane, or no lane yet: still better than an empty page.
        let some = |same: bool| v.ready.iter().filter(|r| !same || r.1 == here(v)).map(|(c, _, blind)| (Choice { champion: *c, matchup: None, blind: blind.clone().filter(|_| s.enemy() == 0) }, Record::default())).collect::<Vec<_>>();
        // Yours from other lanes are no pick for this one.
        all = some(!here(v).is_empty());
    }
    // One you hover that isn't among them, or too far down, still belongs in the list.
    let hovered = v.pick.champion;
    if hovered > 0 && !v.advice.banning && !all.iter().take(5).any(|c| c.0.champion == hovered) {
        let c = all.iter().position(|c| c.0.champion == hovered).map(|i| all.remove(i)).unwrap_or_else(|| (Choice { champion: hovered, matchup: v.advice.versus.as_ref().and_then(|e| e.matchup), blind: None }, v.advice.record));
        all.insert(all.len().min(4), c);
    }
    all
}

/// The champion this screen is about: the one you pressed here, the one you hover in League, or the best.
fn current(s: &State, known: &[(Choice, Record)]) -> Option<(Choice, Record)> {
    let find = |c: i64| known.iter().find(|k| k.0.champion == c).cloned();
    find(s.sel).or_else(|| find(s.view.pick.champion)).or_else(|| known.first().cloned())
}

/// What you'd play with it: as it'll be imported for the one you hover, or as it's saved.
pub fn build_of(s: &State, champion: i64) -> Option<Arc<Build>> {
    let v = &s.view;
    if v.pick.champion == champion && let Some(b) = v.shown() { return Some(Arc::new(b)) }
    v.advice.builds.get(&champion).cloned()
}

/// How many on a team deal physical and magic damage. Too much of one kind and the other side buys against it.
fn deals(s: &State, t: &Team, who: &str) -> Option<El> {
    let count = |icon: &str, n: usize, what: &str| row().items_center().gap(4.0).help(format!("{n} on {who} team deal {what} damage")).child(mark(s, icon, 17.0)).child(label(n.to_string(), 14.0, 500.0, ink()).min_w(9.0));
    (t.physical + t.magic > 0).then(|| row().items_center().gap(10.0).child(count("stat-attack", t.physical, "physical")).child(count("stat-power", t.magic, "magic")))
}

fn mine(s: &State, st: &Statics, room: Room, w: f32, known: &[(Choice, Record)], on: i64) -> El {
    if known.is_empty() { return label("Hover a champion in League to see its build here", 14.0, 400.0, dim()).wrap().w_full() }
    let foe = s.enemy();
    let name = if foe > 0 { format!("Best into {} first", st.champion(foe)) } else if !s.view.advice.chances.is_empty() { "Best so far".into() } else { "Safest first".into() };
    let name = if s.view.advice.filled && foe == 0 { format!("Good {} picks", lane_name(here(&s.view)).to_lowercase()) } else if room == Room::Small && on == 0 { "Your champions".into() } else { name };
    col().w_full().child(heading(name, None)).child(col().w_full().gap(GAP).children(known.iter().take(5).map(|c| choice(s, st, room, w, &c.0, on)).collect::<Vec<_>>()))
}

fn choice(s: &State, st: &Statics, room: Room, w: f32, c: &Choice, on: i64) -> El {
    let (a, small, me) = (&s.view.advice, room == Room::Small, c.champion);
    let line = if s.enemy() > 0 { odds(c.matchup) } else { home::record(s, me).unwrap_or_else(|| if a.played.get(&me) == Some(&0) { "New to you".into() } else { power::power(me).map_or("", |p| p.plan).to_string() }) };
    let tough = a.tough.contains(&me).then(|| shield(18.0).help("Your team has nobody who can take hits"));
    let mut end: Vec<El> = tough.into_iter().collect();
    if let Some(v) = curve_of(me, s.enemy(), c.matchup) { end.push(spark(s, &v, if small { 58.0 } else { 104.0 }, 36.0)) }
    if s.enemy() > 0 {
        let (word, colour) = verdict(c.matchup);
        let short = match word { "Few games" => "Few", "New matchup" => "New", w => w };
        end.push(row().w(if small { 38.0 } else { 44.0 }).justify_end().child(label(short, if small { 14.5 } else { 16.0 }, 600.0, colour)));
    } else {
        let hard = lane::fears(s, me, 2);
        let e = col().items_end().gap(3.0).w(if small { 44.0 } else { 54.0 });
        end.push(if hard.is_empty() { e } else { e.child(label("Hard into", if small { 11.0 } else { 12.5 }, 400.0, dim())).child(faces(s, &hard, if small { 20.0 } else { 24.0 })) });
    }
    let e = person(s, room, w, me, under(line), end, on == me);
    if on == 0 { return e }
    button(e, format!("mine-{me}"), st.champion(me)).a11y_selected(on == me).on_press(move |s: &mut State| (s.sel, s.news) = (me, s.news + 1))
}

/// The runes, the one that decides the page largest, and the spells.
fn keystone(s: &State, st: &Statics, room: Room, w: f32, b: &Build) -> El {
    let key = b.primary.first().copied().unwrap_or(0);
    let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
    let z = if room == Room::Small { 27.0 } else { 32.0 };
    let rune = |id: &i64| about(pic(s, st.rune_icon(*id), 20.0, 10.0), What::Rune(*id), "rune", "");
    let rest = row().gap(4.0).children(b.primary.iter().skip(1).map(rune).collect::<Vec<_>>()).child(el().w(4.0)).children(b.secondary.iter().map(rune).collect::<Vec<_>>());
    let words = col().grow(1.0).min_w(0.0).gap(3.0).child(label(name(key), 16.0, 600.0, ink()).max_lines(1)).child(rest);
    let e = lit(s, w, ROW, Some(tree(b.primary_style)), false).pl(10.0).pr(12.0).gap(12.0).items_center().child(about(pic(s, st.rune_icon(key), 44.0, 22.0), What::Rune(key), "keystone", "")).child(words);
    e.child(row().gap(5.0).children(b.spells.iter().map(|&id| build::spell(s, st, id, z)).collect::<Vec<_>>()))
}

/// Whom this champion fears in its lane, from the tables.
pub fn hard(s: &State, champion: i64, n: usize) -> Vec<(i64, i64, i64)> {
    let v = &s.view;
    let (Some(lane), Some(lanes), Some(t)) = (crate::draft::lane(here(v)), v.lanes.as_deref(), v.advice.tables.get(&champion)) else { return vec![] };
    picks::hardest(champion, lane, t, lanes, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ban_says_why_in_a_few_words() {
        let say = |w| reason(&w, &|_| "Yasuo".into());
        assert_eq!(say(Why::BeatYou { lost: 3, games: 4 }).0, "Beat you 3 of 4 times");
        assert_eq!(say(Why::HardFor(157)).0, "Hard for your Yasuo");
        assert_eq!(say(Why::Strong { rate: 0.5234 }), ("Wins 52.3% in this lane".into(), "Strong and common now".into()));
        assert_eq!(say(Why::KillsYou { deaths: 2.0, usual: 1.26 }), ("Kills you early".into(), "2 early deaths a game, usually 1.3".into()));
    }
}
