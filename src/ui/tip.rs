//! The card next to an item, rune, spell or ability while the mouse is on it: what it does. And for a finished game,
//! what its numbers are compared with.

use super::State;
use super::kit::*;
use crate::farm::{Mark, farming, pace};
use crate::history::Game;
use crate::riot;
use crate::statics::Statics;
use crate::words::{Line, Run, What};
use rune::{Color, Cx, El, Span, col, el, row, text};
use rune::tok::TextStyle;

#[derive(Clone, Default)]
pub struct Tip { /** Without one it's only words. */ pub what: Option<What>, /** The key of what the mouse is on. */ pub at: String, /** Why it's in this build, if there's something to say. */ pub note: String, /** One of your last games instead, by League's number for it. */ pub game: Option<i64>, /** A quieter line after the words. */ pub more: String, /** One of a few to choose from, and whether its card goes under it, so the others beside it stay in sight. */ pub choice: Option<bool> }

const WIDE: f32 = 290.0;
/// A choice's card has only a few words.
const CHOICE: f32 = 230.0;

/// Tells what this is while the mouse is on it. `place` keeps the same item in two places apart.
pub fn about(e: El, what: What, place: &str, note: impl Into<String>) -> El {
    hover(e, Tip { what: Some(what), at: format!("{place} {what:?}"), note: note.into(), ..Tip::default() }, None)
}

/// The same card with only words in it.
pub fn saying(e: El, place: &str, words: impl Into<String>) -> El { hover(e, Tip { at: place.into(), note: words.into(), ..Tip::default() }, None) }

/// One of a few to choose from: what it's for, and more quietly what it is.
pub fn choice(e: El, key: &str, words: impl Into<String>, more: impl Into<String>, below: bool) -> El { hover(e, Tip { at: key.into(), note: words.into(), more: more.into(), choice: Some(below), ..Tip::default() }, None) }

/// What a finished game's numbers are measured against. The things in its row have cards of their own.
pub fn game(e: El, id: i64) -> El { hover(e, of_game(id), None) }
pub fn in_game(e: El, what: What, id: i64, n: usize) -> El { hover(e, Tip { what: Some(what), at: format!("game-{id} {n}"), ..Tip::default() }, Some(id)) }
fn of_game(id: i64) -> Tip { Tip { at: format!("game-{id}"), game: Some(id), ..Tip::default() } }

/// `row` is the game this is in: its card comes back once the mouse is on the rest of the row again.
fn hover(e: El, tip: Tip, row: Option<i64>) -> El {
    e.key(tip.at.clone()).on_hover_change(move |s: &mut State, on, tx| {
        tx.instant(); // Or every change is drawn for most of a second more.
        let open = s.tip.as_ref().map_or("", |t| &t.at);
        let inside = tip.game.is_some() && open.strip_prefix(tip.at.as_str()).is_some_and(|t| t.starts_with(' '));
        if on { if !inside { s.tip = Some(tip.clone()) } } else if inside || open == tip.at { s.tip = row.map(of_game).filter(|r| tx.is_hovered(&r.at)) }
    })
}

/// A number's own line and what it's compared with under it.
fn against(name: &str, number: String, hue: Color, words: String) -> El {
    let head = row().w_full().items_center().gap(10.0).child(fill_line(name, 14.0, 600.0, ink())).child(label(number, 14.0, 600.0, hue));
    col().w_full().mt(3.0).child(head).children((!words.is_empty()).then(|| label(words, 13.5, 400.0, dim()).wrap().w_full()))
}

fn played(s: &State, st: &Statics, g: &Game) -> Vec<El> {
    let who = if g.enemy > 0 { format!("{} against {}", st.champion(g.champion), st.champion(g.enemy)) } else { st.champion(g.champion).into() };
    let mut all = vec![row().w_full().items_center().gap(10.0).child(label(who, 16.0, 600.0, ink()).wrap().max_lines(2).grow(1.0).min_w(0.0)).children(g.minutes.map(|m| label(format!("{m} min"), 13.5, 400.0, dim())))];
    if let Some(cs) = g.cs {
        let (hue, words) = farming(g.champion, &g.lane, cs).map_or((ink(), String::new()), |(m, best, own)| (farmed(m), format!("{} farming. The best {} players get {best:.1}", match m { Mark::Good => "Good", Mark::Fair => "Fair", Mark::Bad => "Low" }, if own { st.champion(g.champion).to_string() } else { lane_name(&g.lane).to_lowercase() })));
        all.push(against("CS/min", format!("{cs:.1}"), hue, words));
    }
    if let Some((item, at)) = g.first {
        let (mark, words) = s.view.you.first.get(&g.lane).map_or((Mark::Fair, String::new()), |&usual| { let m = pace(at, usual); (m, format!("{}. Yours is {} in {}", match m { Mark::Good => "Faster than usual", Mark::Fair => "About as usual", Mark::Bad => "Slower than usual" }, clock(usual), lane_name(&g.lane).to_lowercase())) });
        all.push(against(st.item(item), clock(at), colour(mark), words));
    }
    if let Some(n) = g.early.as_ref().map(Vec::len).filter(|n| *n > 0) { all.push(against("Died before 14:00", if n == 1 { "once".into() } else { format!("{n} times") }, if n > 1 { bad() } else { ink() }, String::new())) }
    all
}

/// A line of words, each run in the colour of what it changes, as in the game's own tooltips.
fn said(runs: &[Run]) -> El {
    let (mut words, mut spans) = (String::new(), vec![]);
    for r in runs {
        let at = words.len();
        words += &r.words;
        let span = match r.tag.as_deref() {
            Some("b") => Some(Span::new(at, words.len()).bold()),
            Some("i") => Some(Span::new(at, words.len()).italic()),
            Some(tag) => hue(tag).map(|c| Span::new(at, words.len()).color(c)),
            None => None,
        };
        if let Some(s) = span { spans.push(s); }
    }
    let e = text(words).font(TextStyle::new(13.5, 400.0)).color(rune::oklch(0.80, 0.005, 265.0)).wrap().w_full();
    if spans.is_empty() { e } else { e.spans(spans) }
}

/// The colour of what a tag changes, as in the game's own tooltips: damage by its kind, stats by
/// theirs, and effects and numbers in gold. A `#rrggbb` tag is Riot's own colour, from `<font color>`.
fn hue(tag: &str) -> Option<Color> {
    if let Some(hex) = tag.strip_prefix('#') { return u32::from_str_radix(hex, 16).ok().map(Color::srgb); }
    Some(match tag {
        "attention" | "keyword" | "keywordmajor" | "status" | "onhit" | "unique" | "spellname" | "spellpassive" | "recast" | "lol-uikit-tooltipped-keyword" | "ornbonus" | "gold" => Color::srgb(0xE8C15A),
        "keywordstealth" => Color::srgb(0x9AA4AE),
        "magicdamage" => Color::srgb(0x00B0F0),
        "physicaldamage" | "scalead" | "raritylegendary" => Color::srgb(0xFF8C34),
        "truedamage" => Color::srgb(0xFFFFFF),
        "healing" | "shield" => Color::srgb(0x60E08F),
        "scaleap" | "magicpen" => Color::srgb(0x7A6DFF),
        "scalehealth" | "health" => Color::srgb(0x35C46A),
        "scalemana" => Color::srgb(0x35A7DF),
        "scalearmor" => Color::srgb(0xFFD900),
        "scalemr" => Color::srgb(0x00FFFF),
        "scalelevel" => Color::srgb(0xA560EB),
        "scalelethality" | "armorpen" => Color::srgb(0xFF6347),
        "scalecrit" => Color::srgb(0xFF4500),
        "speed" | "ms" => Color::srgb(0x9FFF4D),
        "attackspeed" => Color::srgb(0xF5EE99),
        "lifesteal" | "omnivamp" => Color::srgb(0xE0457B),
        "buffedstat" | "jadeunique" | "jadelimit" | "jaderules" => Color::srgb(0x56C456),
        "danger" | "raritymythic" => Color::srgb(0xE34D4C),
        "raritygeneric" => Color::srgb(0xDDDDDD),
        "prismatic" => Color::srgb(0xD158F9),
        _ => return None,
    })
}

/// `w` and `h` are the window's, `k` its zoom.
pub fn card(s: &State, cx: &mut Cx<State>, w: f32, h: f32) -> Option<El> {
    let (tip, st) = (s.tip.as_ref()?, s.view.statics.as_deref()?);
    let [x, y, wide, high] = cx.layout(&tip.at)?;
    let tall = cx.layout_size("tip").map_or(160.0, |s| s[1]);
    // Beside it, on the side with room, and never over the edge. A game's row is as wide as the page, so its card goes
    // under the numbers, or over them where the window ends.
    let (below, own) = (tip.choice == Some(true), if tip.choice.is_some() { CHOICE } else { WIDE });
    let left = if below { x } else if tip.game.is_some() { x + wide - own } else if x + wide + 6.0 + own <= w - 8.0 { x + wide + 6.0 } else { x - 6.0 - own }.clamp(8.0, (w - own - 8.0).max(8.0));
    let top = if tip.game.is_none() && !below { y - 4.0 } else if y + high + 4.0 + tall <= h - 8.0 { y + high + 4.0 } else { y - 4.0 - tall }.min(h - tall - 8.0).max(8.0);
    let look = |all: El| all.key("tip").absolute(left, top).w(own).px(14.0).py(12.0).gap(5.0).radius(8.0).fill(theme().card).border(1.0, Color::WHITE.alpha(0.10)).shadow(10.0, 30.0, Color::BLACK.alpha(0.55));
    if let Some(id) = tip.game {
        let game = s.view.recent.iter().find(|g| g.id == id).or_else(|| s.past.as_ref().and_then(|p| p.games.iter().find(|g| g.id == id)));
        return Some(look(col()).children(played(s, st, game?)));
    }
    if tip.choice.is_some() { return Some(look(col()).px(12.0).py(8.0).gap(0.0).child(label(tip.note.clone(), 14.0, 600.0, ink()).wrap().w_full()).children((!tip.more.is_empty()).then(|| label(tip.more.clone(), 13.0, 400.0, dim()).wrap().w_full()))) }
    let Some(what) = tip.what else { return Some(look(col()).child(label(tip.note.clone(), 14.0, 500.0, ink()).wrap().w_full())) };
    let told = s.told(what);
    let name = match (&told, what) {
        (Some(t), _) => t.name.clone(),
        (None, What::Item(id)) => st.item(id).into(),
        (None, What::Rune(id)) => st.runes.get(&id).map_or(String::new(), |r| r.0.clone()),
        (None, What::Spell(id)) => st.spells.get(&id).map_or(String::new(), |r| r.0.clone()),
        (None, What::Ability(c, k)) => format!("{} {k}", st.champion(c)),
    };
    // The price or the cooldown, with the game's own icon for it.
    let side = match (&told, what) {
        (_, What::Item(id)) => st.gold(id).filter(|g| *g > 0).map(|g| ("stat-gold", thousands(g), gold())),
        (Some(t), _) if !t.cooldown.is_empty() => Some(("stat-haste", format!("{} s", t.cooldown), ink())),
        _ => None,
    }.map(|(icon, words, colour)| row().items_center().gap(4.0).child(mark(s, icon, 17.0)).child(label(words, 14.0, 600.0, colour)));
    let sub = match what { What::Ability(c, k) => format!("{}, {}", st.champion(c), if k == 'P' { "passive".into() } else { k.to_string() }), _ => String::new() };
    let round = if matches!(what, What::Rune(_)) { 20.0 } else { 6.0 };
    let words = col().grow(1.0).min_w(0.0).gap(0.0).child(label(name, 16.0, 600.0, ink()).wrap().max_lines(2)).children((!sub.is_empty()).then(|| label(sub, 13.0, 400.0, dim())));
    let head = row().w_full().items_center().gap(10.0).child(pic(s, told.as_ref().and_then(|t| t.icon.clone()), 38.0, round)).child(words).children(side);
    let mut all = look(col()).child(head);
    if !tip.note.is_empty() { all = all.child(label(tip.note.clone(), 13.5, 500.0, ink()).wrap().w_full()) }
    for l in told.iter().flat_map(|t| &t.lines).take(14) {
        all = all.child(match l {
            Line::Stat(t) => {
                let (n, name) = t.split_once(' ').unwrap_or(("", t));
                let icon = riot::stat(name).map_or_else(|| el().size(17.0, 17.0), |i| mark(s, i, 17.0));
                row().items_center().gap(7.0).child(icon).child(label(n, 14.0, 600.0, ink())).child(label(name, 13.5, 400.0, dim()))
            }
            Line::Name(t) => label(t.clone(), 13.5, 600.0, ink()).mt(3.0),
            Line::Text(runs) => said(runs),
        });
    }
    Some(all)
}
