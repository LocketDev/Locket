//! The card next to an item, rune, spell or ability while the mouse is on it: what it does.

use super::State;
use super::kit::*;
use crate::words::{Line, What};
use crate::riot;
use rune::{Color, Cx, El, col, el, row};

#[derive(Clone)]
pub struct Tip { /** Without one it's only words. */ pub what: Option<What>, /** The key of what the mouse is on. */ pub at: String, /** Why it's in this build, if there's something to say. */ pub note: String }

const WIDE: f32 = 290.0;

/// Tells what this is while the mouse is on it. `place` keeps the same item in two places apart.
pub fn about(e: El, what: What, place: &str, note: impl Into<String>) -> El {
    hover(e, Tip { what: Some(what), at: format!("{place} {what:?}"), note: note.into() })
}

/// The same card with only words in it.
pub fn saying(e: El, place: &str, words: impl Into<String>) -> El { hover(e, Tip { what: None, at: place.into(), note: words.into() }) }

fn hover(e: El, tip: Tip) -> El {
    e.key(tip.at.clone()).on_hover_change(move |s: &mut State, on, tx| {
        tx.instant(); // Or every change is drawn for most of a second more.
        if on { s.tip = Some(tip.clone()) } else if s.tip.as_ref().is_some_and(|t| t.at == tip.at) { s.tip = None }
    })
}

/// `w` and `h` are the window's, `k` its zoom.
pub fn card(s: &State, cx: &mut Cx<State>, w: f32, h: f32) -> Option<El> {
    let (tip, st) = (s.tip.as_ref()?, s.view.statics.as_deref()?);
    let [x, y, wide, _] = cx.layout(&tip.at)?;
    let tall = cx.layout_size("tip").map_or(160.0, |s| s[1]);
    // Beside it, on the side with room, and never over the edge.
    let left = if x + wide + 10.0 + WIDE <= w - 8.0 { x + wide + 10.0 } else { x - 10.0 - WIDE }.clamp(8.0, (w - WIDE - 8.0).max(8.0));
    let top = (y - 8.0).min(h - tall - 8.0).max(8.0);
    let look = |all: El| all.key("tip").absolute(left, top).w(WIDE).px(14.0).py(12.0).gap(5.0).radius(8.0).fill(rune::oklch(0.24, 0.006, 265.0)).border(1.0, Color::WHITE.alpha(0.10)).shadow(10.0, 30.0, Color::BLACK.alpha(0.55));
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
            Line::Text(t) => label(t.clone(), 13.5, 400.0, rune::oklch(0.80, 0.005, 265.0)).wrap().w_full(),
        });
    }
    Some(all)
}
