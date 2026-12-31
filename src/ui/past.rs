//! All your saved games, with filters for champion, enemy, lane and patch.

use super::State;
use super::home;
use super::kit::*;
use crate::history::{self, Filter, Game};
use crate::statics::Statics;
use rune::{El, col, el, row};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row { Me, Foe, Patch }

#[derive(Clone)]
pub struct Past { pub games: Arc<Vec<Game>>, pub filter: Filter, /** How many are listed. */ pub shown: usize, /** The row of faces that shows all of its own. */ pub open: Option<Row> }

const FACE: f32 = 34.0;
const EDGE: f32 = 6.0;
const FIRST: usize = 30;

pub fn view(s: &State, st: &Statics, room: Room, width: f32) -> El {
    if s.past.is_none() { return el() }
    // It stands still: pointing at a face or an item in the list costs only the card it shows.
    rune::memo("m-past", (s.news, s.px.get().to_bits(), room as u8, width.to_bits(), s.buttons.get().to_bits()), || listed(s, st, room, width))
}

/// Every game there is to see, with the filters over them.
fn listed(s: &State, st: &Statics, room: Room, width: f32) -> El {
    let Some(p) = s.past.as_ref() else { return el() };
    let games: Vec<&Game> = p.games.iter().filter(|g| p.filter.fits(g)).collect();
    let r = history::won(&games);
    let full = room == Room::Full && width > 900.0;
    let avail = (width - 64.0 - 8.0).max(FACE);
    let fit = (((avail + EDGE) / (FACE + EDGE)).floor() as usize).max(2);
    let champs = history::champions(p.games.as_slice(), &p.filter);
    let foes = history::enemies(p.games.as_slice(), &p.filter);
    let mut page = col().w_full().gap(14.0)
        .child(row().w_full().pr(s.buttons.get()).gap(10.0).items_center().child(back_button()).child(label("Your games", 20.0, 600.0, ink())).child(el().grow(1.0)).child(label(format!("{} won, {} lost", r.wins, r.losses), 15.0, 600.0, ink())))
        .child(lane_tabs(s, &p.filter.lane, pick_lane))
        .child(face_row(s, st, Row::Me, &champs, p.filter.champion, fit, p.open == Some(Row::Me)))
        .child(face_row(s, st, Row::Foe, &foes, p.filter.enemy, fit, p.open == Some(Row::Foe)));
    let patches = history::patches(p.games.as_slice(), &p.filter);
    if patches.len() >= 2 || !p.filter.patch.is_empty() { page = page.child(patch_row(&patches, &p.filter.patch, avail, p.open == Some(Row::Patch))); }
    if games.is_empty() { return page.child(label("No games like that", 14.0, 400.0, dim())) }
    page = page.child(col().w_full().gap(GAP).children(games.iter().take(p.shown).map(|g| home::game(s, room, st, g, full)).collect::<Vec<_>>()));
    if games.len() > p.shown {
        page = page.child(row().w_full().justify_center().child(text_button("past-more", "More", |s, _| {
            if let Some(p) = &mut s.past { p.shown += FIRST }
            s.news += 1;
            s.tip = None;
        })));
    }
    page
}

fn filtered(s: &mut State, change: impl FnOnce(&mut Filter)) {
    if let Some(p) = &mut s.past { change(&mut p.filter); p.shown = FIRST }
    s.news += 1;
    s.tip = None;
}

fn pick_lane(s: &mut State, lane: &'static str) {
    filtered(s, |f| f.lane = if f.lane == lane { String::new() } else { lane.into() });
}

fn toggle_face(s: &mut State, row: Row, c: i64) {
    filtered(s, |f| match row { Row::Me => f.champion = if f.champion == c { 0 } else { c }, Row::Foe => f.enemy = if f.enemy == c { 0 } else { c }, Row::Patch => {} });
}

fn pick_patch(s: &mut State, p: String) {
    filtered(s, move |f| if f.patch == p { f.patch.clear() } else { f.patch = p });
}

fn toggle_open(s: &mut State, row: Row) {
    if let Some(p) = &mut s.past { p.open = if p.open == Some(row) { None } else { Some(row) } }
    s.news += 1;
    s.tip = None;
}

fn title_box(name: &str) -> El { row().w(64.0).h(FACE).items_center().child(title(name)) }

/// What's chosen is in the first line even when it comes far down the list. In that line it stays where it was pressed.
fn ordered<T: Clone + PartialEq>(all: &[T], chosen: &T, first: usize) -> Vec<T> {
    let mut v = all.to_vec();
    if let Some(at) = v.iter().position(|c| c == chosen) && at >= first { let c = v.remove(at); v.insert(0, c) }
    v
}

/// Shows the `left` that didn't fit in the row, or with none left only the first line again.
fn open_button(row_id: Row, key: &'static str, left: usize) -> El {
    let (text, said) = if left > 0 { (format!("+{left}"), format!("Show all, {left} more")) } else { ("Less".into(), "Less".into()) };
    button(row(), key, said).h(28.0).px(8.0).radius(PRESS).items_center().fill(card()).hover_fill(theme().control_off)
        .on_press(move |s: &mut State| toggle_open(s, row_id)).child(label(text, 12.5, 600.0, dim()))
}

fn face_row(s: &State, st: &Statics, row_id: Row, all: &[i64], chosen: i64, fit: usize, open: bool) -> El {
    let key = if row_id == Row::Me { "past-me" } else { "past-foe" };
    let more_key = if row_id == Row::Me { "past-more-me" } else { "past-more-foe" };
    let first = if open { fit } else if all.len() > fit { fit.saturating_sub(1).max(1) } else { all.len() };
    let all = ordered(all, &chosen, first);
    let face_button = |c: i64| {
        let on = c == chosen;
        let e = button(row(), format!("{key}-{c}"), st.champion(c)).a11y_selected(on).size(FACE, FACE).radius(round(FACE)).center().hover_brightness(1.2)
            .on_press(move |s: &mut State| toggle_face(s, row_id, c)).child(face(s, c, FACE));
        if on { e.child(el().absolute(0.0, 0.0).size(FACE, FACE).radius(round(FACE)).border(1.5, accent())) } else if chosen != 0 { e.opacity(0.45) } else { e }
    };
    let body = if open {
        let mut parts: Vec<El> = all.chunks(fit).map(|line| row().items_center().gap(EDGE).children(line.iter().map(|&c| face_button(c)).collect::<Vec<_>>())).collect();
        parts.push(row().items_center().child(open_button(row_id, more_key, 0)));
        col().grow(1.0).min_w(0.0).gap(EDGE).children(parts)
    } else if all.len() > fit {
        row().items_center().gap(EDGE).children(all[..first].iter().map(|&c| face_button(c)).collect::<Vec<_>>()).child(open_button(row_id, more_key, all.len() - first))
    } else {
        row().items_center().gap(EDGE).children(all.iter().map(|&c| face_button(c)).collect::<Vec<_>>())
    };
    row().w_full().items_start().gap(8.0).child(title_box(if row_id == Row::Me { "You" } else { "Against" })).child(body)
}

fn chip_w(p: &str) -> f32 { 20.0 + p.chars().count() as f32 * 7.4 }

fn patch_chip(p: &str, chosen: &str) -> El {
    let on = chosen == p;
    let text = p.to_string();
    let press = text.clone();
    let e = button(row(), format!("past-patch-{p}"), text.clone()).a11y_selected(on).h(28.0).px(10.0).radius(PRESS).items_center()
        .fill(if on { tab_on() } else { card() }).hover_fill(theme().control_off).on_press(move |s: &mut State| pick_patch(s, press.clone())).child(label(text, 13.0, 600.0, if on { ink() } else { dim() }));
    if on { e.border(1.5, accent()) } else if !chosen.is_empty() { e.opacity(0.45) } else { e }
}

fn chip_lines(all: &[String], avail: f32) -> Vec<Vec<String>> {
    let mut lines: Vec<Vec<String>> = vec![];
    let mut line: Vec<String> = vec![];
    let mut used = 0.0;
    for p in all {
        let w = chip_w(p);
        if !line.is_empty() && used + EDGE + w > avail { lines.push(std::mem::take(&mut line)); used = 0.0 }
        used += if line.is_empty() { w } else { EDGE + w };
        line.push(p.clone());
    }
    if !line.is_empty() { lines.push(line) }
    lines
}

fn patch_row(patches: &[String], chosen: &str, avail: f32, open: bool) -> El {
    let chips = |list: &[String]| row().h(FACE).items_center().gap(EDGE).children(list.iter().map(|p| patch_chip(p, chosen)).collect::<Vec<_>>());
    let key = "past-more-patch";
    let lines = chip_lines(patches, avail);
    let body = if lines.len() < 2 {
        chips(patches)
    } else if open {
        let mut parts: Vec<El> = lines.iter().map(|line| chips(line)).collect();
        parts.push(row().items_center().child(open_button(Row::Patch, key, 0)));
        col().grow(1.0).min_w(0.0).gap(EDGE).children(parts)
    } else {
        // One line, with room for the button after it.
        let first = chip_lines(patches, avail - 46.0)[0].len();
        chips(&ordered(patches, &chosen.to_string(), first)[..first]).child(open_button(Row::Patch, key, patches.len() - first))
    };
    row().w_full().items_start().gap(8.0).child(title_box("Patch")).child(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_stays_where_it_was_pressed_unless_it_would_be_hidden() {
        assert_eq!(ordered(&[1, 2, 3, 4], &2, 3), [1, 2, 3, 4], "in the first line");
        assert_eq!(ordered(&[1, 2, 3, 4], &4, 3), [4, 1, 2, 3], "beyond it");
        assert_eq!(ordered(&[1, 2, 3, 4], &0, 3), [1, 2, 3, 4], "nothing chosen");
    }

    #[test]
    fn patches_break_into_lines_that_fit() {
        let all: Vec<String> = (1..=20).map(|n| format!("16.{n}")).collect();
        let lines = chip_lines(&all, 200.0);
        assert_eq!(lines.concat(), all);
        assert!(lines.len() > 1 && lines.iter().all(|l| l.iter().map(|p| chip_w(p)).sum::<f32>() + EDGE * (l.len() - 1) as f32 <= 200.0));
        assert_eq!(chip_lines(&all[..1], 10.0).len(), 1, "one that's too wide still has a line");
    }
}
