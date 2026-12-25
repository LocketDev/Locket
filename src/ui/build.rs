//! Your champion's build: the lane at the top, then runes, items and skills.
//! In champ select, while looking a champion up, and during the game.

use super::State;
use super::kit::*;
use super::lane::{self, FEW, TOO_FEW, Top, odds, percent, verdict};
use super::runes;
use super::tip::about;
use crate::counter::Reason;
use crate::engine::Look;
use crate::live::{self, Plan};
use crate::opgg::Build;
use crate::power;
use crate::statics::Statics;
use crate::words::What;
use rune::{El, col, el, row};

pub fn view(s: &State, room: Room, full: f32, width: f32, tall: f32) -> (El, El) {
    let Some(st) = s.view.statics.as_deref() else { return (el(), el()) };
    let v = &s.view;
    let shown = v.shown();
    let (b, gap, apart) = (shown.as_ref(), if room == Room::Small { 12.0 } else { 18.0 }, if room == Room::Small { 18.0 } else { 24.0 });
    let me = v.pick.champion;
    let head = s.still("head", (full, tall), || head(s, st, b, room, full, tall));

    let mut top = col().w_full().gap(gap);
    if v.mode == "ranked" && (s.ask_lane || v.pick.position.is_empty() && v.look == Look::No) { top = top.child(tabs("lanes", &LANES, here(s), State::set_lane)) }
    let beside = room == Room::Full && b.is_some() && s.enemy() > 0;
    if !beside { top = top.children(lane::opponents(s, false)) }
    top = top.children(bench(s));

    let Some(b) = b else {
        // The page's shape, still, so nothing jumps while a slow connection answers.
        let blank = |h: f32| el().w_full().h(h).radius(12.0).fill(track());
        let rest = if v.loading { col().w_full().gap(gap).child(blank(190.0)).child(blank(60.0)).child(blank(56.0)) } else { col() };
        return (head, top.children(lane::cues(s, st, me, width, false)).child(rest).children(lane::team(s)).children(lane::note(s, false)));
    };
    let column = |w: f32, all: Vec<El>| col().w(w).gap(gap).children(all);
    let levels = || skills(s, st, b);
    let body = match room {
        Room::Small | Room::Half => {
            let small = room == Room::Small;
            let left = (width - apart) * if small { 0.51 } else { 0.52 };
            let mut one = vec![s.still("runes", (left, 0.0), || runes::board(s, st, b, left, if small { 0.8 } else { 1.08 })), first_buys(s, st, b, !small)];
            if !small { one.extend(levels()) }
            one.extend(lane::team(s));
            let two: Vec<El> = [s.still("path", (width, 0.0), || path(s, st, b, small))].into_iter().chain(lane::note(s, false).filter(|_| !small)).collect();
            top.children(lane::cues(s, st, me, width, false)).children(lane::note(s, true).filter(|_| small)).children(levels().filter(|_| small)).child(row().w_full().items_start().gap(apart).child(column(left, one)).child(column(width - apart - left, two)))
        }
        Room::Full => {
            let fight: Vec<El> = lane::opponents(s, true).filter(|_| beside).into_iter().chain(lane::cues(s, st, me, (width - 2.0 * apart) * 0.31, true)).chain(lane::team(s)).chain(lane::note(s, false)).collect();
            let space = width - if fight.is_empty() { apart } else { 2.0 * apart };
            let (w1, w2) = if fight.is_empty() { (0.0, space * 0.5) } else { (space * 0.31, space * 0.37) };
            let one: Vec<El> = [s.still("runes", (w2, 0.0), || runes::board(s, st, b, w2, 1.12)), first_buys(s, st, b, true)].into_iter().chain(levels()).collect();
            let all = row().w_full().items_start().gap(apart);
            let all = if fight.is_empty() { all } else { all.child(column(w1, fight)) };
            top.child(all.child(column(w2, one)).child(column(space - w1 - w2, vec![s.still("path", (width, 0.0), || path(s, st, b, false))])))
        }
    };
    (head, body)
}

fn here(s: &State) -> &str { if s.view.position.is_empty() { &s.view.pick.position } else { &s.view.position } }

fn mode_name(mode: &str) -> &'static str { match mode { "aram" => "ARAM", "urf" => "URF", "nexus_blitz" => "Nexus Blitz", _ => "" } }

fn head(s: &State, st: &Statics, b: Option<&Build>, room: Room, width: f32, tall: f32) -> El {
    let v = &s.view;
    let (me, lane) = (v.pick.champion, here(s));
    let back = |e: El| if v.look == Look::Browse || s.can_list() { e.child(back_button(State::back).absolute(14.0, 12.0)) } else { e };
    if v.mode != "ranked" {
        // ARAM has no lane to win, so there's only you.
        let won = b.filter(|b| b.rune_games >= TOO_FEW).map_or(String::new(), |b| format!(", {} won in {} games", percent(b.rune_games, b.rune_wins), thousands(b.rune_games)));
        return back(lane::hero(s, room, width, tall * 0.8, me, st.champion(me), &format!("{}{won}", mode_name(&v.mode))));
    }
    let what: String = if lane.is_empty() { "Finding its lane".into() } else { lane_name(lane).into() };
    // A lane swap is one press away, without the tabs always taking room.
    let place = label(what, 13.0, 400.0, dim());
    let mut sub = row().items_center().gap(8.0).child(if !v.pick.position.is_empty() {
        button(row(), "lane", "Change lane").help("Change lane").radius(4.0).hover_fill(theme().control_off).on_press(|s: &mut State| s.ask_lane = !s.ask_lane).child(place)
    } else { place });
    if let Some(age) = v.note.as_ref().and_then(|n| old_age(&n.1)) { sub = sub.child(label(age, 13.0, 500.0, bad()).help("The build server doesn't answer, so this is the last saved build")) }
    let left = col().gap(0.0).child(label(st.champion(me), lane::name_size(room), 600.0, ink()).max_lines(1)).child(sub);
    let versus = v.advice.versus.as_ref();
    let foe = versus.map_or(0, |e| e.enemy.champion);
    let small = |words: String, colour| label(words, 15.0, 500.0, colour).max_lines(1);
    let mut under = row().items_center().gap(7.0);
    let curve = lane::curve_of(me, foe, versus.and_then(|e| e.matchup));
    let mut say = curve.as_ref().map(power::advice).unwrap_or_default();
    if let Some(e) = versus {
        let (word, colour) = verdict(e.matchup);
        let r = v.advice.record;
        if curve.is_none() { say = word.into() }
        under = under.child(small(match word { "Good" | "Hard" | "Even" => format!("{word} lane"), _ => word.into() }, colour)).child(small(format!("{} games", odds(e.matchup)).replace("few games games", "few games to tell"), dim()));
        under = under.help(format!("{} into {}", st.champion(me), st.champion(foe)));
        if r.wins + r.losses > 0 { under = under.child(small(format!("You won {} of {}", r.wins, r.wins + r.losses), ink())) }
        if e.matchup.is_some_and(|m| m.unsure()) { under = under.help_row("Mostly from how strong the two champions are") }
    } else {
        if let Some(p) = power::power(me) { say = p.plan.into() }
        if let Some(b) = b.filter(|b| b.rune_games > 0) {
            let (n, few) = (b.rune_games, b.rune_games < FEW);
            let won = if n < TOO_FEW { "Too few games to tell".into() } else { format!("{} won", percent(n, b.rune_wins)) };
            if say.is_empty() { say = won } else { under = under.child(small(won, if few { dim() } else { ink() })) }
            if n >= TOO_FEW { under = under.child(small(format!("{} games", thousands(n)), dim())) }
            under = under.help("Won with these runes").help_row(if b.rank.is_empty() { "All ranks" } else { &b.rank });
        }
    }
    let right = match versus { Some(e) => lane::foe_name(st, foe, e.enemy.likely, room), None => lane::fears(s, me).unwrap_or_else(el) };
    back(lane::face_off(s, st, room, width, tall, Top { me, foe, say, under, left, right, curve }, b))
}

/// ARAM: what you could swap to, the best first.
fn bench(s: &State) -> Option<El> {
    let all = &s.view.advice.bench;
    if all.len() < 2 { return None }
    Some(section("Your options, by games won", row().w_full().flex_wrap().gaps(8.0, 10.0).children(all.iter().map(|&(c, games, share)| {
        let f = face(s, c, 40.0).help_row(format!("{} games", thousands(games)));
        let mine = c == s.view.pick.champion;
        col().items_center().gap(4.0).child(if mine { f.outline(2.0, 1.0, light()) } else { f }).child(label(format!("{:.0}%", share * 100.0), 12.5, 600.0, if mine { ink() } else { dim() }))
    }).collect::<Vec<_>>())).w_full())
}

fn item(s: &State, st: &Statics, id: i64, size: f32) -> El {
    pic(s, Some(st.item_icon(id)), size, size / 5.5).role("img").label(st.item(id).to_string())
}

/// Spells, the start, boots, and the one item this enemy calls for.
/// Without room the last one is left to the list next to it.
fn first_buys(s: &State, st: &Statics, b: &Build, into: bool) -> El {
    let items = |ids: &[i64], place: &str| row().gap(5.0).children(ids.iter().take(3).map(|&id| about(item(s, st, id, 36.0), What::Item(id), place, "")).collect::<Vec<_>>());
    let mut all = row().w_full().gap(18.0);
    if !b.spells.is_empty() { all = all.child(section("Spells", row().gap(5.0).children(b.spells.iter().map(|&id| about(pic(s, st.spell_icon(id), 36.0, 6.5).role("img").label(st.spells.get(&id).map_or("", |x| &x.0).to_string()), What::Spell(id), "spell", "")).collect::<Vec<_>>()))) }
    if !b.starter.is_empty() { all = all.child(section("Start", items(&b.starter, "start"))) }
    if !b.boots.is_empty() { all = all.child(section("Boots", items(&b.boots[..1], "boots"))) }
    let good = &s.view.advice.good;
    if let Some(g) = good.iter().find(|g| g.reason.is_some()).or(good.first()).filter(|_| into && s.enemy() > 0) {
        let why = match g.reason { Some(Reason::Armour) => "Armour", Some(Reason::MagicResist) => "Magic resist", Some(Reason::AntiHeal) => "Cuts healing", None => st.item(g.item) };
        all = all.child(section(format!("Into {}", st.champion(s.enemy())), row().items_center().gap(7.0).child(about(item(s, st, g.item, 36.0), What::Item(g.item), "into", format!("Bought in {} of these games", thousands(g.games)))).child(label(why, 13.5, 500.0, ink()).grow(1.0).min_w(0.0).wrap().max_lines(2))).grow(1.0).min_w(0.0));
    }
    all
}

/// The items after the first three, the most built one first.
fn later(b: &Build) -> Vec<(&'static str, Vec<i64>)> {
    // OP.GG also lists core items here, for games that built them later.
    ["4th", "5th", "6th"].into_iter().zip(&b.late).map(|(n, l)| (n, l.iter().copied().filter(|i| !b.core.contains(i)).take(3).collect::<Vec<_>>())).filter(|l| !l.1.is_empty()).collect()
}

/// Everything to buy, one line each: with the price, and what an item is for.
fn path(s: &State, st: &Statics, b: &Build, small: bool) -> El {
    let (large, less, wide) = if small { (36.0, 28.0, 36.0) } else { (42.0, 32.0, 42.0) };
    let a = &s.view.advice;
    let called: Vec<i64> = a.good.iter().filter(|g| g.reason.is_some()).map(|g| g.item).collect();
    let plan = Plan { enemy: s.enemy(), foes: a.enemies.clone(), ..Default::default() };
    let list = live::path(&b.core, &b.boots, &called, &b.late);
    let first = list.first().and_then(|&i| st.parts(i).iter().copied().max_by_key(|&p| st.gold(p))).filter(|_| s.view.look != Look::Browse);
    let later = later(b);
    let line = |id: i64, big: bool, under: Option<El>| row().w_full().h(if big { large + 5.0 } else { less + 8.0 }).gap(if small { 10.0 } else { 12.0 }).items_center()
        .child(row().w(wide).justify_center().child(about(item(s, st, id, if big { large } else { less }), What::Item(id), "buy", "")))
        .child(col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.item(id), if big && !small { 16.0 } else { 14.5 }, if big { 600.0 } else { 400.0 }, ink()).max_lines(1)).children(under))
        .child(label(st.gold(id).map(thousands).unwrap_or_default(), 14.0, 500.0, dim()));
    let mut all = col().w_full().gap(4.0);
    if let Some(p) = first { all = all.child(line(p, false, Some(label("First trip", 13.0, 400.0, dim())))) }
    for &id in list.iter().take(6) {
        let against = live::reason(id, &plan, st).1;
        // The other items people finish a build with, where this one is a choice.
        let or: Vec<i64> = later.iter().find(|l| l.1[0] == id && !called.contains(&id)).map_or(vec![], |l| l.1[1..].iter().copied().filter(|i| !list.contains(i)).collect());
        let tell = |name: &str, all: Vec<El>| (!all.is_empty()).then(|| row().items_center().gap(4.0).child(label(name.to_string(), 13.0, 400.0, dim()).mr(2.0)).children(all));
        let under = tell("Good against", against.iter().map(|&c| face(s, c, 18.0)).collect()).or_else(|| tell("or", or.iter().map(|&i| about(item(s, st, i, 22.0), What::Item(i), "or", "")).collect()));
        all = all.child(line(id, b.core.contains(&id), under));
    }
    section("Buy, in order", all).w_full()
}

/// What to max first, then one cell a level. The first ability to max stands out from the other two; R is lightest.
fn skills(s: &State, st: &Statics, b: &Build) -> Option<El> {
    if b.skills.is_empty() { return None }
    let (t, order, me) = (theme(), b.max_order(), s.view.pick.champion);
    let mut first = row().items_center().gap(5.0);
    for (i, k) in order.chars().filter(|k| "QWER".contains(*k)).enumerate() {
        if i > 0 { first = first.child(label(">", 14.0, 600.0, dim())) }
        let key = row().absolute(17.0, 17.0).size(16.0, 16.0).radius(4.0).center().fill(if i == 0 { light() } else { t.indicator }).child(label(k.to_string(), 12.0, 600.0, if i == 0 { t.bg } else { t.text }));
        first = first.child(about(el().size(33.0, 33.0).child(lane::ability(s, st, me, k, 29.0)).child(key), What::Ability(me, k), "max", ["Max this first", "Max this second", "Max this last"][i.min(2)]));
    }
    let cells = row().grow(1.0).min_w(0.0).gap(2.0).children(b.skills.iter().map(|k| {
        let (fill, ink) = if k == "R" { (light(), t.bg) } else if order.starts_with(k.as_str()) { (t.indicator, t.text) } else { (t.control_track, t.text_secondary) };
        row().grow(1.0).flex_basis(0.0).h(24.0).radius(4.0).center().fill(fill).child(label(k.clone(), 13.0, 600.0, ink))
    }).collect::<Vec<_>>());
    Some(row().w_full().items_center().gap(14.0).child(first).child(cells.role("img").label(format!("Level by level: {}", b.skills.join(", ")))))
}

/// `2 days old`, from a note that says the build was saved a while ago.
fn old_age(note: &str) -> Option<String> {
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
