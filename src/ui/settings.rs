//! What goes into League, whose builds, and when hexlite shows itself.

use super::kit::*;
use super::{Delete, State, open, use_borderless};
use crate::engine::Rank;
use rune::{El, Tx, col, el, row};

const LEGAL: &str = "hexlite isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse hexlite either.";
const RANKS: [(&str, &str); 3] = [("emerald", "Emerald+"), ("mine", "My rank"), ("all", "All ranks")];

pub fn view(s: &State) -> El {
    let set = &s.settings;
    let into = section("When you lock in", rows(vec![
        switch("runes", "Runes", "Only replaces the hexlite page", set.runes, |s| { s.settings.runes = !s.settings.runes; s.push_settings() }),
        switch("items", "Items", "Adds an item set to the shop in game", set.items, |s| { s.settings.items = !s.settings.items; s.push_settings() }),
        switch("spells", "Spells", "Keeps Flash on your key", set.spells, |s| { s.settings.spells = !s.settings.spells; s.push_settings() }),
    ])).w_full();
    let show = section("Show hexlite", rows(vec![
        switch("popup", "In champ select", "Works from the tray", set.popup, |s| { s.settings.popup = !s.settings.popup; s.push_settings() }),
        switch("show", "In game", if s.covered { "Hidden while League is in full screen" } else { "Ranks while it loads, then your next item and skill" }, set.show, |s| { s.settings.show = !s.settings.show; s.push_settings() }),
        switch("windows", "Start with Windows", "Waits in the tray for League", s.boot, |s| { let want = !s.boot; if crate::win::start_with_windows(want) { s.boot = want } }),
    ])).w_full().children((s.can_uncover() && set.show).then(|| row().w_full().pl(12.0).gap(12.0).items_center().child(label("Borderless fills the screen", 13.0, 400.0, dim()).grow(1.0).min_w(0.0)).child(use_borderless())));
    let now = match set.rank { Rank::Emerald => "emerald", Rank::Mine => "mine", Rank::All => "all" };
    let rank = section("Builds from", tabs("rank", &RANKS, now, |s, id| { s.settings.rank = match id { "mine" => Rank::Mine, "all" => Rank::All, _ => Rank::Emerald }; s.push_settings() })).w_full();
    let history = section("Your results", delete(s)).w_full();
    let half = |all: Vec<El>| col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(20.0).children(all);
    let page = col().w_full().gap(20.0).child(row().items_center().gap(12.0).child(back_button(State::back)).child(label("Settings", 26.0, 600.0, ink())));
    let page = page.child(row().w_full().items_start().gap(28.0).child(half(vec![into, rank])).child(half(vec![show, history])));
    let said = match s.reported { None => "Closing the window keeps it in the tray", Some(true) => "Copied. Paste it on the page that opened", Some(false) => "Couldn't copy the report" };
    let about = row().w_full().items_center().gap(12.0).child(mark(s, "logo", 34.0))
        .child(col().grow(1.0).min_w(0.0).gap(1.0).child(label(concat!("hexlite ", env!("CARGO_PKG_VERSION")), 15.0, 600.0, ink())).child(label(said, 13.0, 400.0, dim()).max_lines(1)))
        .child(text_button("report", "Report a problem", |s, tx| s.report(tx)))
        .child(text_button("quit", "Quit hexlite", |_, tx| tx.quit()));
    let links = row().gap(16.0).child(link("op.gg", "Builds by OP.GG", |tx| { let _ = tx.open_url("https://op.gg"); })).child(link("privacy", "Privacy", |tx| open(tx, "privacy"))).child(link("licences", "Licences", licences));
    page.child(about).child(col().w_full().gap(6.0).child(links).child(label(LEGAL, 12.0, 400.0, dim()).wrap().w_full()))
}

fn link(key: &'static str, name: &'static str, press: fn(&mut Tx)) -> El {
    button(row(), key, name).role("link").radius(4.0).hover_brightness(1.3).on_press(move |_: &mut State, tx: &mut Tx| press(tx)).child(label(name, 13.0, 500.0, theme().text_secondary))
}

/// The licences come with the exe, as they ask, and are read in whatever opens text files.
fn licences(tx: &mut Tx) {
    let file = crate::statics::dir().join("THIRD_PARTY_NOTICES.txt");
    if crate::cache::write(&file, include_str!("../../assets/THIRD_PARTY_NOTICES.txt")).is_ok() { let _ = tx.open_path(&file); }
}

fn rows(all: Vec<El>) -> El {
    all.into_iter().enumerate().fold(col().w_full().radius(10.0).fill(card()), |c, (i, r)| if i > 0 { c.child(el().w_full().h(1.0).fill(theme().separator)).child(r) } else { c.child(r) })
}

fn switch(key: &'static str, name: &'static str, about: &'static str, on: bool, press: fn(&mut State)) -> El {
    let t = theme();
    let knob = el().size(12.0, 12.0).radius(6.0).fill(if on { t.bg } else { t.text_secondary });
    let track = row().size(28.0, 16.0).px(2.0).py(2.0).radius(8.0).fill(if on { light() } else { t.control_off });
    let track = if on { track.child(el().grow(1.0)).child(knob) } else { track.child(knob) };
    button(row(), key, name).role("switch").checked(on).w_full().px(12.0).py(10.0).gap(14.0).items_center().on_press(move |s: &mut State| press(s))
        .child(col().grow(1.0).min_w(0.0).gap(1.0).child(label(name, 15.0, 500.0, ink())).child(label(about, 13.0, 400.0, dim()).wrap().w_full()))
        .child(track)
}

fn delete(s: &State) -> El {
    // The way out takes the first button's place and key, so neither a second click nor a second Enter deletes anything.
    let name = match s.delete { Delete::Idle => "Delete them", Delete::Confirm => "Keep them", Delete::Done(true) => "Deleted", Delete::Done(false) => "Couldn't delete" };
    let first = text_button("delete", name, |s, _| s.delete = if s.delete == Delete::Idle { Delete::Confirm } else { Delete::Idle });
    let sure = (s.delete == Delete::Confirm).then(|| text_button("really", "Really delete?", |s, _| s.delete = Delete::Done(s.engine.as_ref().is_some_and(|e| e.forget()))));
    row().gap(8.0).child(first).children(sure)
}
