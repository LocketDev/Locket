//! Banning and picking: whom to ban and why, which of your champions fits, and what you'd play with it.

use super::kit::*;
use super::lane::{self, TOO_FEW, Top, curve_of, odds, percent, spark, verdict};
use crate::matchup::Matchup;
use super::tip::about;
use super::{Moment, State, build, home};
use crate::counter::{self, Team};
use crate::engine::{Look, View};
use crate::history::Record;
use crate::opgg::Build;
use crate::picks::{self, Ban, Choice, Odds, Why};
use crate::power;
use crate::statics::Statics;
use crate::words::What;
use crate::draft::{Act, Snag};
use std::time::{Duration, Instant};
use rune::{Color, El, LineCap, Shape, Tx, col, el, row};
use std::sync::Arc;

/// The drawer's bar at the foot of the window, while it's shut and open.
pub const SHUT: f32 = 44.0;
const OPEN: f32 = 32.0;
/// The teams' line.
const TEAMS: f32 = 34.0;

/// `high` is the window's height: whatever the lists don't need goes to the art. Last comes the drawer, with how far it stands out of the window's foot.
pub fn view(s: &State, st: &Statics, room: Room, full: f32, width: f32, high: f32) -> (El, El, Option<(El, f32)>) {
    let v = &s.view;
    let a = &v.advice;
    let known = known(s);
    let small = room == Room::Small;
    let gap = if small { 10.0 } else { 14.0 };
    let mut page = col().w_full().gap(gap);
    let mut taken = 28.0;
    if v.mode == "ranked" && (s.ask_lane || v.pick.position.is_empty()) { page = page.child(lane_tabs(s, here(v), State::set_lane)); taken += 50.0 }
    let apart = if small { 14.0 } else { 28.0 };
    let half = (width - apart) / 2.0;
    let two = |a: El, b: El| row().w_full().items_start().gap(apart).child(col().w(half).child(a)).child(col().w(half).child(b));
    if a.banning {
        let bans = a.bans.iter().take(3).collect::<Vec<_>>();
        let on = banned(s);
        let mates = if a.mates.is_empty() { 0.0 } else { HEAD + 58.0 };
        let need = (rows_high(bans.len()) + mates).max(rows_high(known.len().min(5)));
        let tall = (high - taken - need).clamp(if small { 190.0 } else { 230.0 }, 460.0);
        let (who, say, why) = match on {
            Some(b) => (b.champion * 1000, if aim(s).is_some() { st.champion(b.champion).to_string() } else { format!("Ban {}", st.champion(b.champion)) },reason(&b.why, &|c| st.champion(c).to_string()).0),
            None => (known.first().map_or(0, |c| s.worn(c.0.champion)), "Your ban".into(), if here(v).is_empty() { "Which lane are you?".into() } else { lane_name(here(v)).into() }),
        };
        // Without bans there's no heading to change the lane in, and another lane may well have some.
        let below = if on.is_none() && v.mode == "ranked" && !here(v).is_empty() { row().child(place(s, "")) } else { under(why) };
        let below = match act(s, st) { Some(e) => col().items_start().gap(9.0).child(below).child(e), None => below };
        // Still, so that pointing at a ban below costs only the ban itself.
        let lock = s.beat(Moment::Lock).map(super::lit_up);
        let head = rune::memo("m-draft-ban-head", (s.news, s.ask_lane, lock, s.px.get().to_bits(), room as u8, full.to_bits(), tall.to_bits()), || lane::hero(s, room, full, tall, who, &say, below));
        // The lane sits at the end of the picks it filters, not floating between the columns; with no picks it stays on the bans.
        let show_lane = v.mode == "ranked" && !v.pick.position.is_empty();
        let body = rune::memo("m-draft-ban-body", (s.news, s.ask_lane, s.px.get().to_bits(), room as u8, width.to_bits()), || {
            let mut left = col().w_full();
            if !bans.is_empty() { left = left.child(heading(if a.filled { "Strongest now" } else { "Worst for you" }, (show_lane && known.is_empty()).then(|| place(s, "")))).child(col().w_full().gap(GAP).children(bans.iter().map(|b| ban(s, st, room, half, b, b.champion * 1000 == who, known.first().map_or(0, |c| c.0.champion))).collect::<Vec<_>>())) }
            if !a.mates.is_empty() { left = left.child(heading("Your team wants to play", None).mt(12.0)).child(faces(s, &a.mates, 40.0)) }
            two(left, mine(s, st, room, half, &known, 0, (show_lane && !known.is_empty()).then(|| place(s, ""))))
        });
        return (head, page.child(body), None)
    }
    let Some(now) = current(s, &known) else {
        let sub = if v.mode != "ranked" { "Hover a champion to see its build" } else if here(v).is_empty() { "Which lane are you?" } else { lane_name(here(v)) };
        let sub = if v.mode == "ranked" && !here(v).is_empty() { row().child(place(s, "")) } else { under(sub) };
        return (lane::hero(s, room, full, 230.0, 0, "Your pick", sub), page.child(mine(s, st, room, width, &known, 0, None)), None)
    };
    let me = now.0.champion;
    let b = build_of(s, me);
    let list = b.as_deref().map(|b| build::order(s, me, b));
    let need = rows_high(known.len().min(5)).max(HEAD + ROW + GAP + b.as_deref().zip(list.as_ref()).map_or(0.0, |(b, l)| build::list_high(st, b, l, true, 6, build::upgrade(s, me))));
    if v.mode == "ranked" && crate::draft::lane(here(v)).is_some() {
        let pick = s.beat(Moment::Pick).map(f32::to_bits);
        let line = rune::memo("m-draft-teams", (s.news, pick, s.px.get().to_bits(), room as u8, half.to_bits(), me), || teams(s, st, room, half, me).unwrap_or_else(el));
        page = page.child(line);
        taken += TEAMS + gap;
    }
    let rest = everyone(s, &known);
    // A full screen shows everyone at once, in a column of their own; else they're in the drawer.
    let open = room == Room::Full && width >= 1240.0 && !rest.is_empty();
    let (first, second) = if open { ((width - 2.0 * apart) * 0.3, (width - 2.0 * apart) * 0.32) } else { (half, half) };
    let third = width - 2.0 * apart - first - second;
    let across = (third / 50.0).floor().max(1.0) as usize;
    let need = if open { need.max(HEAD + rest.len().div_ceil(across) as f32 * (CELL.1 + CELL.2)) } else { need };
    let tall = (high - taken - need - if rest.is_empty() || open { 0.0 } else { SHUT }).clamp(if small { 200.0 } else { 196.0 }, 460.0);
    // Still, and apart from the teams' line, so a pick drawn there leaves this as it is.
    let lock = s.beat(Moment::Lock).map(super::lit_up);
    let head = rune::memo("m-draft-head", (s.news, s.ask_lane, lock, s.px.get().to_bits(), room as u8, full.to_bits(), tall.to_bits()), || face(s, st, room, full, tall, &now, &known));
    let drawer = (!rest.is_empty() && !open).then(|| {
        let key = (s.news, s.ask_lane, s.drawer, s.px.get().to_bits(), room as u8, full.to_bits(), high.to_bits());
        // Shut, only its bar stands out of the window's foot; open, the rows under it too.
        (rune::memo("m-draft-drawer", key, || drawer(s, st, room, full, high, &rest)), if s.drawer == Some(true) { drawer_high(room, full, high, &rest) } else { SHUT })
    });
    let play = rune::memo("m-draft-play", (s.news, s.ask_lane, s.px.get().to_bits(), room as u8, second.to_bits()), || {
        // Whose build it is, and how often its runes win.
        let won = b.as_deref().filter(|b| b.rune_games >= lane::FEW).map(|b| row().items_center().gap(5.0).child(label(percent(b.rune_games, b.rune_wins), 14.0, 600.0, ink())).child(label(format!("of {}", thousands(b.rune_games)), 14.0, 400.0, dim())).help("Games won with these runes"));
        let name = heading("Build", won);
        match (&b, list) {
            (Some(b), Some(list)) => col().w_full().child(name).child(keystone(s, st, room, second, b)).child(build::list(s, st, b, &list, me, room, true, 6).mt(GAP)),
            _ if v.loading => col().w_full().child(name).child(el().w_full().h(200.0).radius(18.0).fill(card())),
            _ => col().w_full().child(name).child(label(format!("Hover {} in League to see it", st.champion(me)), 14.0, 400.0, dim()).wrap().w_full()),
        }
    });
    let mine = rune::memo("m-draft-mine", (s.news, s.ask_lane, s.px.get().to_bits(), room as u8, first.to_bits()), || mine(s, st, room, first, &known, me, None));
    if !open { return (head, page.child(two(mine, play)), drawer) }
    let others = rune::memo("m-draft-else", (s.news, s.ask_lane, s.px.get().to_bits(), room as u8, third.to_bits()), || {
        let cells = rest.iter().map(|o| other(s, st, o, true)).collect();
        col().w(third).child(heading("Everyone else", None)).child(columns(cells, across, 0.0).gap(CELL.2))
    });
    (head, page.child(row().w_full().items_start().gap(apart).child(col().w(first).child(mine)).child(col().w(second).child(play)).child(others)), None)
}

/// The one thing you can do in League right now, with whom, and what stands in the way of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim { pub act: Act, pub champion: i64, pub snag: Option<Snag> }

/// Whatever has just appeared takes no press for this long: your turn can come, or somebody be banned, under the mouse.
const SETTLES: Duration = Duration::from_millis(400);
/// A question nobody answers goes away.
const ASKS: Duration = Duration::from_secs(5);

pub fn snag(v: &View, act: Act, champion: i64) -> Option<Snag> { v.advice.board.snag(act, champion, v.advice.own.as_deref()) }

/// Nothing while it isn't your turn. A ban is only ever offered on the screen for bans, and a pick on the one for picks.
pub fn aim(s: &State) -> Option<Aim> {
    let v = &s.view;
    if s.screen() != super::Screen::Draft || v.mode != "ranked" || v.pick.locked { return None }
    let act = v.advice.board.act.filter(|a| (*a == Act::Ban) == v.advice.banning)?;
    let champion = if act == Act::Ban { banned(s)?.champion } else { current(s, &known(s))?.0.champion };
    Some(Aim { act, champion, snag: snag(v, act, champion) })
}

/// The ban this screen is about: the one you chose here, or the best that nothing stands in the way of.
fn banned(s: &State) -> Option<&Ban> {
    let all = &s.view.advice.bans[..s.view.advice.bans.len().min(3)];
    all.iter().find(|b| b.champion == s.aim).or_else(|| all.iter().find(|b| snag(&s.view, Act::Ban, b.champion).is_none())).or(all.first())
}

/// The champion this is about by your say: chosen here, or else hovered in League. Not one who's gone.
fn focus(s: &State) -> i64 {
    let here = |c: &i64| *c > 0 && !gone(&s.view, *c);
    Some(s.aim).filter(|c| here(c) && !s.view.advice.banning).or(Some(s.view.pick.champion).filter(here)).unwrap_or(0)
}

fn gone(v: &View, c: i64) -> bool { v.advice.board.banned.contains(&c) || v.advice.board.taken.contains(&c) }

/// Whoever you wanted and can't have any more, in a line: the next best is at the top by then.
pub fn missed(s: &State) -> Option<String> {
    if s.screen() != super::Screen::Draft { return None }
    let (st, b) = (s.view.statics.as_ref()?, &s.view.advice.board);
    let wish = Some(s.wish).filter(|c| *c > 0 && gone(&s.view, *c)).map(|c| (c, if b.banned.contains(&c) { Snag::Banned } else { Snag::Taken }));
    let (c, snag) = s.missed.or(wish)?;
    let name = st.champion(c);
    Some(match snag { Snag::Banned => format!("{name} is banned"), Snag::Wanted => format!("A teammate wants {name}"), _ => format!("{name} is taken") })
}

fn in_the_way(n: Snag) -> &'static str {
    match n { Snag::Banned => "Already banned", Snag::Taken => "Already taken", Snag::NotOwned => "You don't own them", Snag::Wanted => "A teammate wants them", Snag::Yours => "You declared them", Snag::Twice => "A teammate is banning them" }
}

/// Declaring can be changed, so it's one press. A ban and a lock-in ask again, name the champion, and have Cancel where the
/// first press was, so a double click or Enter twice ends there.
fn act(s: &State, st: &Statics) -> Option<El> {
    let a = aim(s)?;
    let name = st.champion(a.champion);
    if let Some(sent) = s.view.sent.filter(|x| (x.act, x.champion) == (a.act, a.champion)) {
        return Some(if sent.no { label("League said no. Do it there", 15.0, 600.0, bad()).max_lines(1).role("alert") } else { act_said(a.act, match a.act { Act::Declare => "Declaring", Act::Ban => "Banning", Act::Lock => "Locking in" }) })
    }
    let line = |t: &'static str, c| label(t, 14.0, 500.0, c).max_lines(1);
    let why = a.snag.map(in_the_way);
    if let (Some(why), true) = (why, a.snag.is_some_and(|n| n.stops(a.act))) { return Some(line(why, dim()).role("status")) }
    if a.act == Act::Declare && s.view.advice.board.shown == a.champion { return Some(act_said(a.act, "Declared")) }
    let verb = match a.act { Act::Declare => "Declare", Act::Ban => "Ban", Act::Lock => "Lock in" };
    let e = col().items_start().gap(6.0);
    Some(if s.arm.is_some() {
        e.children(why.map(|w| line(w, ink()).role("alert"))).child(row().gap(6.0).child(act_cancel(|s, _| if s.may_press() { s.disarm() })).child(act_button(a.act, "act-yes", format!("Yes, {} {name}", verb.to_lowercase()), true, move |s, _| s.confirm(a))))
    } else {
        e.children(why.map(|w| line(w, ink()))).child(act_button(a.act, if a.act == Act::Declare { "declare" } else { "act" }, format!("{verb} {name}"), false, move |s, tx| s.press_act(a, tx)))
    })
}

impl State {
    /// Whether what's there has been there long enough to be meant.
    pub(super) fn may_press(&self) -> bool { self.since.elapsed() >= SETTLES }

    pub(super) fn disarm(&mut self) { if self.arm.take().is_some() | std::mem::take(&mut self.sure) { (self.since, self.news) = (Instant::now(), self.news + 1) } }

    /// Deleting your build asks once.
    pub(super) fn press_bin(&mut self, tx: &mut Tx) {
        if self.sure { if self.may_press() { self.drop_own() } return }
        (self.sure, self.since, self.until, self.news) = (true, Instant::now(), Instant::now() + ASKS, self.news + 1);
        tx.wake_at_key(super::ARM_WAKE, tx.clock() + ASKS.as_secs_f64());
    }

    /// `a` is what the button said, which can be older than the news.
    pub(super) fn press_act(&mut self, a: Aim, tx: &mut Tx) {
        if !self.may_press() || aim(self) != Some(a) || a.snag.is_some_and(|n| n.stops(a.act)) { return }
        (self.since, self.news) = (Instant::now(), self.news + 1);
        if a.act == Act::Declare { return self.do_it(a) }
        (self.arm, self.until) = (Some(a), Instant::now() + ASKS);
        tx.wake_at_key(super::ARM_WAKE, tx.clock() + ASKS.as_secs_f64());
    }

    /// Only what was asked about, as it was asked.
    fn confirm(&mut self, a: Aim) {
        if !self.may_press() || self.arm != Some(a) { return }
        (self.arm, self.since, self.news) = (None, Instant::now(), self.news + 1);
        if aim(self) == Some(a) { self.do_it(a) }
    }

    /// A question nobody answered goes. It's looked at again when the time's up.
    pub(super) fn tire(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.arm.is_none() && !self.sure { return false }
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() { self.disarm(); return true }
        tx.wake_at_key(super::ARM_WAKE, clock + left.as_secs_f64());
        false
    }

    fn do_it(&mut self, a: Aim) { if let Some(e) = &self.engine { e.act(a.act, a.champion, a.snag) } }

    /// While there's something to do, a press on somebody makes it about them, and one on whom it's about opens them.
    fn choose(&mut self, champion: i64) {
        if self.drawer == Some(true) { self.drawer = Some(false) }
        (self.aim, self.arm, self.missed, self.tip, self.since, self.news) = (champion, None, None, None, Instant::now(), self.news + 1);
    }

    /// After news from League: `before` is what could be done until now, and `was` the one hovered there.
    pub(super) fn follow(&mut self, before: Option<Aim>, was: i64) {
        let (now, b) = (self.view.pick.champion, &self.view.advice.board);
        if self.view.phase != super::Phase::Select || self.view.look != Look::No || self.view.pick.locked { (self.aim, self.arm, self.wish, self.missed) = (0, None, 0, None); return }
        if b.shown > 0 && !gone(&self.view, b.shown) { self.wish = b.shown }
        // Whom you were about to ban, and can't.
        let act = self.view.advice.board.act;
        if act != Some(Act::Ban) { self.missed = None }
        if let Some(a) = before.filter(|a| act == Some(a.act) && a.act == Act::Ban && (self.aim == a.champion || self.arm.is_some())) && let Some(n) = snag(&self.view, a.act, a.champion).filter(|n| n.stops(a.act)) { self.missed = Some((a.champion, n)) }
        // Hovering another one in League goes before what you chose here, and so does a new turn.
        if was != now || before.map(|a| a.act) != act { self.aim = 0 }
        if aim(self) != before { (self.arm, self.since) = (None, Instant::now()) }
    }
}

/// The skin at the top here: whom you'd ban, or the champion this screen is about.
pub fn on_top(s: &State) -> i64 {
    let (a, known) = (&s.view.advice, known(s));
    if !a.banning { return current(s, &known).map_or(0, |c| s.worn(c.0.champion)) }
    match banned(s) { Some(b) => b.champion * 1000, None => known.first().map_or(0, |c| s.worn(c.0.champion)) }
}

pub fn here(v: &View) -> &str { if v.position.is_empty() { &v.pick.position } else { &v.position } }

/// Whether the enemy in your lane has picked, as far as anyone can tell.
pub fn unseen(v: &View) -> String {
    let lane = match here(v) { "jungle" => "jungler".into(), l => lane_name(l).to_lowercase() };
    if lane.is_empty() { return String::new() }
    // With the whole team there, one of them is.
    format!("Enemy {lane} {}", if v.advice.chances.is_empty() { "hasn't picked" } else if v.advice.enemies.len() < 5 { "may not have picked" } else { "isn't clear" })
}

/// Your champion alone: how it does into the enemy laner, or while that's not clear, when it's strong. And how likely you win with it.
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
            // One that isn't yours has nothing to be measured with.
            else if me == first || !v.advice.choices.iter().any(|c| c.0.champion == me) { hidden }
            else { format!("{hidden}. {} {}", st.champion(v.advice.late.unwrap_or(first)), if maybe { "looks better" } else { "is safer" }) };
        (curve.as_ref().map_or_else(|| "Your pick".into(), |c| lane::advice(s, c)), tip)
    };
    let wins = chance(s, me).map(|c| label(format!("{c} to win"), 13.0, 500.0, ink()).max_lines(1).help("Counts both teams"));
    let left = col().gap(0.0).child(label(st.champion(me), lane::name_size(room), 600.0, ink()).max_lines(1)).child(row().items_center().gap(10.0).child(place(s, "")).children(wins)).children(act(s, st).map(|e| e.mt(9.0)));
    lane::alone(s, st, room, width, tall, (me, foe), Top { say, under: label(under, 14.0, 400.0, dim()).max_lines(1), left, right: el(), curve, foot: None })
}

/// Both teams over the two lists: who's there, who hasn't picked, and how many of them deal which damage. Before any enemy
/// it's also whom you'd rather not meet. A press on one of yours opens them. `half` is how wide a list is.
fn teams(s: &State, st: &Statics, room: Room, half: f32, me: i64) -> Option<El> {
    let v = &s.view;
    crate::draft::lane(here(v))?;
    let small = room == Room::Small;
    let (z, gap) = if small { (26.0, 5.0) } else { (30.0, 7.0) };
    let side = |faces: El, end: Option<El>| row().w(half).h(TEAMS).items_center().gap(if small { 12.0 } else { 16.0 }).child(faces).children(end);
    let hard = || Some(lane::fears(s, me, if small { 2 } else { 3 })).filter(|h| !h.is_empty()).map(|h| row().items_center().gap(7.0).child(label("Hard into", 13.5, 400.0, dim()).max_lines(1)).child(faces(s, &h, z - 6.0)));
    let theirs = side(lane::foes(s, z, gap, true)?, if v.advice.enemies.is_empty() { hard() } else { deals(s, &v.advice.team, &s.was.theirs, "their") });
    let all = ours(s);
    let ours = all.iter().enumerate().map(|(i, &c)| {
        if c == 0 { return (c, lane::empty(s, z)) }
        let (at, foe) = if c == me { (here(v).to_string(), s.enemy()) } else { (crate::draft::lane_at(i).to_string(), 0) };
        let e = button(row(), format!("ours-{c}"), st.champion(c)).h(z).radius(round(z)).items_center().hover_brightness(1.2).on_press(move |s: &mut State| s.browse(c, &at, foe)).child(super::kit::face(s, c, z));
        (c, if c == me { lane::ring(s, e, false) } else { e })
    }).collect::<Vec<_>>();
    let ours = side(lane::seats(s, z, gap, ours, &s.was.ours), deals(s, &counter::team(&there(&all)), &s.was.ours, "your"));
    Some(row().w_full().gap(if small { 14.0 } else { 28.0 }).child(ours).child(theirs))
}

/// Without the empty places.
fn there(all: &[i64]) -> Vec<i64> { all.iter().copied().filter(|c| *c != 0).collect() }

/// Your team by its places, from top to support, with you on the champion this screen is about. 0 hasn't shown anything.
pub fn ours(s: &State) -> [i64; 5] {
    let (Some(lane), super::Screen::Draft) = (crate::draft::lane(here(&s.view)), s.screen()) else { return [0; 5] };
    let me = current(s, &known(s)).map_or(0, |c| c.0.champion);
    let mut all = s.view.advice.beside.map(|c| if c == me { 0 } else { c });
    all[crate::draft::place(lane)] = me;
    all
}

/// How likely you win with this champion, both teams counted.
fn chance(s: &State, champion: i64) -> Option<String> { s.view.advice.odds.iter().find(|o| o.champion == champion).map(|o| format!("{:.0}%", 100.0 * o.chance)) }

/// The one number of a champion and its colour: how often it wins into the enemy laner, or while that's unclear how likely you win with it.
fn rate(s: &State, champion: i64, m: Option<Matchup>) -> Option<(String, Color)> {
    if s.enemy() == 0 { return Some((chance(s, champion)?, ink())) }
    Some(match m { Some(m) if m.games >= TOO_FEW => (percent(m.games, m.wins), verdict(Some(m)).1), _ => ("New".into(), dim()) })
}

/// From how many games that is.
fn out_of(m: Option<Matchup>) -> String { m.filter(|m| m.games >= TOO_FEW).map_or_else(|| "Too few games".into(), |m| format!("{} games", thousands(m.games))) }

/// How often you'd meet them in this lane, short enough to scan: "1 in 25".
fn met(s: &State, champion: i64) -> Option<String> {
    Some(format!("1 in {}", picks::met(champion, crate::draft::lane(here(&s.view))?, s.view.lanes.as_deref()?)?))
}

/// Everyone for your lane who isn't in your list, in the order of the number they show. Into an enemy laner the sure ones come first: green, white, red.
fn everyone<'a>(s: &'a State, known: &[(Choice, Record)]) -> Vec<&'a Odds> {
    let worth = |o: &Odds| match o.matchup {
        _ if s.enemy() == 0 => o.chance,
        Some(m) if m.games >= TOO_FEW => (match verdict(Some(m)).0 { "Good" => 1.0, "Hard" => -1.0, _ => 0.0 }) + m.wins as f64 / m.games as f64,
        _ => -9.0,
    };
    let mut all: Vec<_> = s.view.advice.odds.iter().filter(|o| !known.iter().take(5).any(|k| k.0.champion == o.champion)).collect();
    all.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    all
}

/// How wide one of them stands at least, how high with the number under it, and what's between two lines of them.
const CELL: (f32, f32, f32) = (41.0, 47.0, 9.0);

fn number(s: &State, o: &Odds, size: f32, weight: f32) -> Option<El> { rate(s, o.champion, o.matchup).map(|(n, colour)| label(n, size, weight, colour).max_lines(1)) }

/// One of them: the face over its number. In a shut drawer, below the window's edge, there's nothing to press.
fn other(s: &State, st: &Statics, o: &Odds, open: bool) -> El {
    let c = o.champion;
    let e = col().w_full().h(CELL.1).gap(4.0).items_center().child(super::kit::face(s, c, 30.0)).children(number(s, o, 11.5, 500.0));
    if !open { return e }
    let e = button(e, format!("else-{c}"), st.champion(c)).radius(round(30.0)).on_press(move |s: &mut State| if to_choose(s, c) { s.choose(c) } else { let (lane, foe) = (here(&s.view).to_string(), s.enemy()); s.browse(c, &lane, foe) });
    if s.enemy() > 0 { e.help_row(out_of(o.matchup)) } else { e }
}

/// How high the drawer's rows stand: the window's foot takes only a part of it.
fn drawer_high(room: Room, width: f32, high: f32, all: &[&Odds]) -> f32 {
    let across = ((width - 2.0 * (if room == Room::Small { 16.0 } else { 28.0 }) + 10.0) / CELL.0).floor().max(1.0) as usize;
    let lines = all.len().div_ceil(across) as f32;
    (OPEN + 2.0 + lines * (CELL.1 + CELL.2) - CELL.2 + 15.0).min(high * 0.6)
}

/// They're in a drawer at the window's foot: low rows of faces on the page itself, so your picks and the build stay in view. Shut, its bar shows the best three.
fn drawer(s: &State, st: &Statics, room: Room, width: f32, high: f32, all: &[&Odds]) -> El {
    let (small, open, c) = (room == Room::Small, s.drawer == Some(true), dim());
    let (pad, gap) = if small { (16.0, 12.0) } else { (28.0, 16.0) };
    let (tip, end) = if open { (9.5, 4.5) } else { (4.5, 9.5) };
    let arrow = Shape::new().line([2.0, end], [7.0, tip], 1.8, LineCap::Round, c).line([7.0, tip], [12.0, end], 1.8, LineCap::Round, c);
    let best = (!open).then(|| row().gap(gap).children(all.iter().take(3).map(|o| row().items_center().gap(7.0).child(bare(s, o.champion, 26.0)).children(number(s, o, 14.0, 600.0))).collect::<Vec<_>>()));
    let bar = button(row(), "drawer", "Everyone else").expanded(open).w_full().h(if open { OPEN } else { SHUT }).px(pad).gap(gap).items_center()
        .on_press(move |s: &mut State| { s.disarm(); (s.drawer, s.news) = (Some(!open), s.news + 1) })
        .child(label("Everyone else", 13.0, 500.0, dim()).group_color(ink())).child(el().grow(1.0)).children(best).child(el().size(14.0, 14.0).shape(arrow));
    let across = ((width - 2.0 * pad + 10.0) / CELL.0).floor().max(1.0) as usize;
    let tall = drawer_high(room, width, high, all);
    // Filled the first time it's opened: most drafts never need those faces.
    let rest = s.drawer.is_some().then(|| col().key("else").w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(col().w_full().px(pad - 5.0).pt(2.0).pb(15.0).child(columns(all.iter().map(|o| other(s, st, o, open)).collect(), across, 0.0).gap(CELL.2))));
    // The page fades out over it.
    let fade = open.then(|| el().absolute(0.0, -46.0).size(width, 46.0).gradient(theme().bg.alpha(0.0), theme().bg));
    col().w(width).h(tall).fill(theme().bg).children(fade).child(bar).children(rest)
}

/// Your lane under your name; a press changes it, for a swap.
pub fn place(s: &State, or: &str) -> El {
    let what = lane_name(here(&s.view));
    let words = label(if what.is_empty() { or } else { what }, 13.0, 400.0, dim());
    // In the Swiftplay lobby a champion's lane is chosen in League.
    if s.view.pick.position.is_empty() || s.view.look == Look::Lobby { return words }
    button(row(), "lane", "Change lane").help("Change lane").radius(4.0).hover_fill(theme().control_off).on_press(|s: &mut State| s.ask_lane = !s.ask_lane).child(words)
}

/// A ban with its reason in sight: there are only seconds to read it. A press shows how `me` does into them, or without one of yours just them.
fn ban(s: &State, st: &Statics, room: Room, w: f32, b: &Ban, on: bool, me: i64) -> El {
    let c = b.champion;
    let (why, more) = reason(&b.why, &|c| st.champion(c).to_string());
    let why = snag(&s.view, Act::Ban, c).map_or(why, |n| in_the_way(n).into());
    // Short and bright enough to scan in the seconds a ban takes, at every window size.
    let end = met(s, c).map(|w| label(w, 13.5, 500.0, ink()));
    let (who, foe) = if me > 0 { (me, c) } else { (c, 0) };
    let e = button(person(s, room, w, c, label(why, 13.5, 400.0, dim()).max_lines(2), end.into_iter().collect(), on), format!("ban-{c}"), st.champion(c)).on_press(move |s: &mut State| if to_choose(s, c) { s.choose(c) } else { let lane = here(&s.view).to_string(); s.browse(who, &lane, foe) });
    if more.is_empty() { e } else { e.help(more) }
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

fn one_decimal(x: f64) -> String { let s = format!("{x:.1}"); s.strip_suffix(".0").map_or_else(|| s.clone(), str::to_string) }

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
    if v.advice.banning { return all }
    // One you hover that isn't among them, or too far down, still belongs in the list.
    let c = focus(s);
    all.retain(|k| !gone(v, k.0.champion));
    if c == 0 || all.iter().take(5).any(|k| k.0.champion == c) { return all }
    let new = || if c != v.pick.champion { (Choice { champion: c, matchup: v.advice.odds.iter().find(|o| o.champion == c).and_then(|o| o.matchup), blind: None }, Record::default()) } else { (Choice { champion: c, matchup: v.advice.versus.as_ref().and_then(|e| e.matchup), blind: None }, v.advice.record) };
    let k = all.iter().position(|k| k.0.champion == c).map(|i| all.remove(i)).unwrap_or_else(new);
    all.insert(all.len().min(4), k);
    all
}

/// The champion this screen is about: the one you chose here or hover in League, or the best.
fn current(s: &State, known: &[(Choice, Record)]) -> Option<(Choice, Record)> { let c = focus(s); known.iter().find(|k| k.0.champion == c).or(known.first()).cloned() }

/// What you'd play with it: as it'll be imported for the one you hover, or as it's saved.
pub fn build_of(s: &State, champion: i64) -> Option<Arc<Build>> {
    let v = &s.view;
    if v.pick.champion == champion && let Some(b) = v.shown() { return Some(Arc::new(b)) }
    v.advice.builds.get(&champion).cloned()
}

/// How many on a team deal physical and magic damage. Too much of one kind and the other side buys against it.
/// While a pick comes in it counts who `were` there until the face lands.
fn deals(s: &State, t: &Team, were: &[i64], who: &str) -> Option<El> {
    let (beat, old) = (s.beat(Moment::Pick), counter::team(&there(were)));
    let count = |icon: &str, n: usize, was: usize, what: &str| {
        let (seen, size) = lane::counted(beat, n, was);
        row().items_center().gap(4.0).help(format!("{n} on {who} team deal {what} damage")).child(mark(s, icon, 17.0)).child(label(seen.to_string(), 14.0, 500.0, ink()).min_w(9.0)).scale(size)
    };
    (t.physical + t.magic > 0).then(|| row().items_center().gap(10.0).child(count("stat-attack", t.physical, old.physical, "physical")).child(count("stat-power", t.magic, old.magic, "magic")))
}

fn mine(s: &State, st: &Statics, room: Room, w: f32, known: &[(Choice, Record)], on: i64, end: Option<El>) -> El {
    if known.is_empty() { return label("Hover a champion in League to see its build here", 14.0, 400.0, dim()).wrap().w_full() }
    let name = if s.enemy() > 0 || !s.view.advice.chances.is_empty() || s.view.advice.filled { "Best picks" } else { "Safest picks" };
    col().w_full().child(heading(name, end)).child(col().w_full().gap(GAP).children(known.iter().take(5).map(|c| choice(s, st, room, w, &c.0, on)).collect::<Vec<_>>()))
}

fn choice(s: &State, st: &Statics, room: Room, w: f32, c: &Choice, on: i64) -> El {
    let (a, small, me) = (&s.view.advice, room == Room::Small, c.champion);
    let line = if s.enemy() > 0 { out_of(c.matchup) } else { home::record(s, me).unwrap_or_else(|| if a.played.get(&me) == Some(&0) { "New to you".into() } else { power::power(me).map_or("", |p| p.plan).to_string() }) };
    let tough = a.tough.contains(&me).then(|| shield(18.0).help("Your team has nobody who can take hits"));
    let mut end: Vec<El> = tough.into_iter().collect();
    // A narrower curve leaves the words their room: a long plan wraps onto a second line instead of clipping mid-sentence.
    let curve_w = match room { Room::Small => 44.0, Room::Full if w > 480.0 => 88.0, _ => 64.0 };
    if let Some(v) = curve_of(me, s.enemy(), c.matchup) { end.push(spark(s, &v, curve_w, 36.0)) }
    if s.enemy() > 0 || !a.chances.is_empty() {
        end.push(row().w(if small { 44.0 } else { 50.0 }).justify_end().children(rate(s, me, c.matchup).map(|(n, colour)| label(n, if small { 15.5 } else { 17.0 }, 600.0, colour).max_lines(1))));
    } else {
        let hard = lane::fears(s, me, 2);
        let e = col().items_end().gap(3.0).w(if small { 44.0 } else { 54.0 });
        end.push(if hard.is_empty() { e } else { e.child(label("Hard into", if small { 11.0 } else { 12.5 }, 400.0, dim())).child(faces(s, &hard, if small { 20.0 } else { 24.0 })) });
    }
    // Two lines rather than one, so a long plan wraps at a word instead of clipping mid-sentence; the whole line on hover while it is still cut.
    let sub = label(line.clone(), 13.5, 400.0, dim()).max_lines(2);
    let sub = if line.is_empty() { sub } else { sub.help_when_truncated(line) };
    button(person(s, room, w, me, sub, end, on == me), format!("mine-{me}"), st.champion(me)).a11y_selected(on == me)
        .on_press(move |s: &mut State| if !s.view.advice.banning && to_choose(s, me) { s.choose(me) } else { let (lane, foe) = (here(&s.view).to_string(), s.enemy()); s.browse(me, &lane, foe) })
}

fn to_choose(s: &State, champion: i64) -> bool { aim(s).is_some_and(|a| a.champion != champion) }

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
