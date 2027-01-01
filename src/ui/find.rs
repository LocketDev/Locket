//! Looking up any champion: type a few letters, or pick one from a lane.

use super::State;
use super::kit::*;
use crate::draft::{self, Lanes};
use crate::statics::Statics;
use rune::{El, col, row};

pub fn view(s: &State, st: &Statics, room: Room, width: f32) -> El {
    let typed = s.find.as_deref().unwrap_or("");
    col().w_full().gap(14.0).child(row().w_full().pr(s.buttons.get()).gap(10.0).items_center().child(back_button()).child(row().grow(1.0).min_w(0.0).child(search(typed)))).child(champions(s, st, room, width, None))
}

/// The common champion that wins most in the lane listed here, to stand at the top while nobody's known.
pub fn strongest(s: &State) -> i64 {
    let (Some(st), Some(lanes), Some(lane)) = (s.view.statics.as_deref(), s.view.lanes.as_deref(), draft::lane(s.find_lane)) else { return 0 };
    list(st, Some(lanes), s.find_lane, "").into_iter().find(|&c| lanes.share(c, lane) > 0.025).unwrap_or(0)
}

/// How high a line of them is, with what's under it.
pub const CELL: f32 = 114.0;

/// A lane's champions, or those that fit what's typed. On the first screen only the best few `lines`, as yours are there already.
pub fn champions(s: &State, st: &Statics, room: Room, width: f32, lines: Option<usize>) -> El {
    // It stands still: pointing at a face, or scrolling past it, asks nothing of the whole list again.
    rune::memo("m-find-grid", (s.news, s.find_lane, s.px.get().to_bits(), room as u8, width.to_bits(), lines), || grid(s, st, room, width, lines))
}

fn grid(s: &State, st: &Statics, room: Room, width: f32, lines: Option<usize>) -> El {
    let typed = s.find.as_deref().unwrap_or("");
    let lanes = s.view.lanes.as_deref();
    let mut list = list(st, lanes, s.find_lane, typed);
    let across = ((width + 8.0) / 92.0).floor().max(4.0) as usize;
    if let Some(n) = lines { list.truncate(n * across) }
    let win = |c: i64| lanes.zip(draft::lane(s.find_lane)).filter(|_| typed.is_empty()).and_then(|(l, lane)| Some((l.win_rate(c, lane)?, l.0.get(&c)?[lane].0)));
    let cells = list.iter().map(|&c| {
        let won = win(c);
        let face = match won { Some((_, games)) => bare(s, c, 58.0).help_row(format!("{} games", thousands(games))), None => face(s, c, 58.0) };
        let e = button(col(), format!("find-{c}"), st.champion(c)).w_full().py(4.0).gap(3.0).radius(PRESS).items_center().hover_fill(card()).on_press(move |s: &mut State| s.open(c))
            .child(face).child(label(st.champion(c), 13.0, 400.0, ink()).max_lines(1));
        match won { Some((w, _)) => e.child(label(format!("{:.1}%", w * 100.0), 13.0, 400.0, dim())), None => e }
    }).collect::<Vec<_>>();
    let mut page = col().w_full().gap(14.0);
    if typed.is_empty() {
        page = page.child(lane_tabs(s, s.find_lane, |s, l| (s.find_lane, s.news) = (l, s.news + 1)));
        if lines.is_none() && !s.view.ready.is_empty() {
            let mut yours: Vec<i64> = vec![];
            for r in s.view.ready.iter() { if !yours.contains(&r.0) { yours.push(r.0) } }
            page = page.child(row().w_full().items_center().gap(8.0).child(title("You play").mr(4.0)).children(yours.into_iter().take(if room == Room::Small { 8 } else { 10 }).map(|c| button(row(), format!("mine-{c}"), st.champion(c)).radius(9.0).hover_brightness(1.2).on_press(move |s: &mut State| s.open_mine(c)).child(face(s, c, 38.0))).collect::<Vec<_>>()));
        }
    }
    if cells.is_empty() {
        // No champion fits: offer to look the name up as a player instead.
        if !typed.is_empty() {
            let (q, whole) = (typed.to_string(), typed.split_once('#').is_some_and(|(n, t)| !n.trim().is_empty() && !t.trim().is_empty()));
            let words = if whole { format!("Look up {q}") } else { "Add #tag to look up a player".into() };
            return page.child(col().w_full().gap(10.0)
                .children((!typed.contains('#')).then(|| label("No champion by that name", 14.0, 400.0, dim())))
                .child(button(row(), "find-tag", words.clone())
                    .w_full().px(12.0).py(10.0).radius(PRESS).fill(card()).hover_fill(theme().control_off)
                    .on_press(move |s: &mut State| if whole { if let Some(e) = &s.engine { e.lookup_player(&q) } } else if !q.contains('#') { s.type_in(format!("{q}#")) })
                    .child(label(words, 14.0, 500.0, ink()))));
        }
        return page.child(label("No champion by that name", 14.0, 400.0, dim()));
    }
    page.child(columns(cells, across, 8.0))
}

fn flat(name: &str) -> String { name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }

/// What players call some of them, where the letters aren't in the name.
const NICK: [(&str, i64); 6] = [("j4", 59), ("k6", 121), ("gp", 41), ("lb", 7), ("ww", 19), ("asol", 136)];

/// The first letters of a name's words: MF, TF.
fn short(name: &str) -> String { name.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).flat_map(char::to_lowercase).collect() }

/// What fits the letters: the one players call that, then those that start with them. Without letters, the lane's champions
/// by games won, or while that isn't known by how much they're played.
pub fn list(st: &Statics, lanes: Option<&Lanes>, lane: &str, typed: &str) -> Vec<i64> {
    let q = flat(typed);
    let at = draft::lane(lane);
    // Without letters, a lane's champions are known by their numbers before their names are made flat: the rest never is.
    let lane_now = lanes.zip(at).filter(|_| q.is_empty());
    let total = lane_now.map_or(0, |(l, lane)| l.total(lane));
    let usual = at.filter(|_| q.is_empty() && lanes.is_none()).map(draft::usual_in);
    // Below this it's somebody trying things out.
    let common = |c: &i64| usual.as_deref().is_none_or(|u| u.contains(c)) && lane_now.is_none_or(|(l, lane)| total > 0 && l.0.get(c).map_or(0, |x| x[lane].0) as f64 / total as f64 > 0.005);
    let mut all: Vec<(i64, String)> = st.champions.keys().filter(|&c| common(c)).map(|&c| (c, flat(st.champion(c)))).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    if !q.is_empty() {
        let called = |c: i64| NICK.contains(&(q.as_str(), c)) || q.chars().count() > 1 && short(st.champion(c)) == q;
        all.retain(|c| c.1.contains(&q) || called(c.0));
        all.sort_by_key(|c| (!called(c.0), !c.1.starts_with(&q)));
    } else if let Some(lane) = at {
        if let Some(l) = lanes {
            all.sort_by(|a, b| l.win_rate(b.0, lane).unwrap_or(0.0).total_cmp(&l.win_rate(a.0, lane).unwrap_or(0.0)));
        } else {
            let usual = draft::usual_in(lane);
            all.retain(|c| usual.contains(&c.0));
            all.sort_by_key(|c| usual.iter().position(|u| *u == c.0));
        }
    }
    all.into_iter().map(|c| c.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_letters_find_a_champion() {
        let mut st = Statics::default();
        for (id, name) in [(103, "Ahri"), (145, "Kai'Sa"), (266, "Aatrox"), (1, "Annie"), (31, "Cho'Gath"), (36, "Dr. Mundo")] { st.champions.insert(id, (name.into(), String::new())); }
        let find = |q: &str| list(&st, None, "mid", q);
        assert_eq!(find("kais"), [145]);
        assert_eq!(find("Dr M"), [36]);
        assert_eq!(find("a")[..3], [266, 103, 1], "the ones that start with it first");
        assert!(find("zzz").is_empty());
        for (id, name) in [(21, "Miss Fortune"), (4, "Twisted Fate"), (59, "Jarvan IV"), (7, "LeBlanc"), (238, "Mufasa")] { st.champions.insert(id, (name.into(), String::new())); }
        let find = |q: &str| list(&st, None, "mid", q);
        assert_eq!((find("MF"), find("tf"), find("j4"), find("lb")), (vec![21], vec![4], vec![59], vec![7]), "as players call them");
        assert_eq!(find("m")[..2], [21, 238], "one letter is only the start of a name");
        assert_eq!((list(&st, None, "mid", ""), list(&st, None, "adc", "")), (vec![103, 238, 4, 7, 1], vec![145, 21]), "a lane has its own before any numbers are there");
        let mut lanes = Lanes::default();
        for (c, games, wins) in [(103, 1000, 510), (1, 900, 480), (266, 2, 2)] { lanes.0.insert(c, [(0, 0), (games, wins), (0, 0), (0, 0), (0, 0)]); }
        assert_eq!(list(&st, Some(&lanes), "mid", ""), [1, 103], "by games won, without the odd ones");
        let mut s = State::new();
        assert_eq!(strongest(&s), 0);
        (s.view.statics, s.view.lanes) = (Some(std::sync::Arc::new(st)), Some(std::sync::Arc::new(lanes)));
        assert_eq!(strongest(&s), 1);
    }
}
