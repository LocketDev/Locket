//! Settings: five parts on the left, one at a time on the right.

use super::kit::*;
use super::{Delete, State, open, use_borderless};
use crate::engine::Rank;
use rune::{Color, El, LineCap, Path, Shape, Tx, col, el, row};

const LEGAL: &str = "hexlite isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse hexlite either.";
const RANKS: [(&str, &str); 3] = [("emerald", "Emerald+"), ("mine", "My rank"), ("all", "All ranks")];
/// By `engine::MARKS`.
const MARKS: [(&str, &str); 6] = [("Loading screen", "Ranks, and a tip on your opponent"), ("When to fight", "By your portrait, until 14:00"), ("Next skill", "Lights its button when you level"), ("Next item", "In your inventory, with the gold missing"), ("Minions", "Ahead or behind your usual"), ("Gold leads", "While you hold Tab")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part { #[default] Look, Importing, Opening, Game, About }

const PARTS: [(Part, &str); 5] = [(Part::Look, "Look"), (Part::Importing, "Importing"), (Part::Opening, "Opening"), (Part::Game, "In game"), (Part::About, "About")];
const NAV: f32 = 150.0;
const GUTTER: f32 = 20.0;

/// `high` is what the window has room for, so Quit stands at its bottom.
pub fn view(s: &State, wide: f32, high: f32) -> El {
    let nav = col().w(NAV).gap(3.0).min_h(high - 34.0 - GUTTER).children(PARTS.map(|(p, name)| {
        let on = s.part == p;
        let e = button(row(), name, name).a11y_selected(on).w_full().h(38.0).px(11.0).gap(11.0).radius(8.0).items_center().on_press(move |s: &mut State| (s.part, s.delete, s.reported) = (p, Delete::Idle, None));
        let e = if on { e.fill(theme().control_off) } else { e.hover_fill(card()) };
        e.child(sign(Some(p), if on { light() } else { dim() })).child(label(name, 15.0, 500.0, if on { ink() } else { dim() }))
    })).child(el().grow(1.0)).child(button(row(), "quit", "Quit hexlite").w_full().h(38.0).px(11.0).gap(11.0).radius(8.0).items_center().hover_fill(bad().alpha(0.14)).on_press(|_: &mut State, tx: &mut Tx| tx.quit()).child(sign(None, bad())).child(label("Quit hexlite", 15.0, 500.0, bad())));
    let room = wide - NAV - GUTTER;
    let body = match s.part { Part::Look => look(s, room), Part::Importing => importing(s), Part::Opening => opening(s), Part::Game => game(s), Part::About => about(s) };
    col().w_full().items_center().child(col().w(wide).gap(GUTTER).child(row().items_center().gap(12.0).child(back_button(State::back)).child(label("Settings", 26.0, 600.0, ink())))
        .child(row().w_full().items_start().gap(GUTTER).child(nav).child(col().w(room).gap(20.0).children(body))))
}

/// The small drawing before a part's name, or before Quit.
fn sign(p: Option<Part>, c: Color) -> El {
    let (r, l) = (LineCap::Round, 1.6);
    let path = |s: Shape, d: &str| s.stroke_path(&Path::from_svg(d), l, r, c);
    let s = Shape::new();
    let s = match p {
        Some(Part::Look) => path(s.stroke_path(&circle(9.0, 9.0, 7.0), l, r, c), "M9 2v14").fill_path(&Path::from_svg("M9 2C12.900 2 16 5.100 16 9C16 12.900 12.900 16 9 16Z"), c),
        Some(Part::Importing) => path(path(path(s, "M9 2v9"), "M5 7.500l4 4 4-4"), "M2.500 15.500h13"),
        Some(Part::Opening) => path(path(s, "M9 2v6.500"), "M5.200 4.200C3.600 5.300 2.700 7 2.700 9.200C2.700 12.700 5.500 15.500 9 15.500C12.500 15.500 15.300 12.700 15.300 9.200C15.300 7 14.400 5.300 12.800 4.200"),
        Some(Part::Game) => path(path(s, "M2 3h14v10h-14v-10"), "M6 16h6"),
        Some(Part::About) => path(s.stroke_path(&circle(9.0, 9.0, 7.0), l, r, c), "M9 8.500v4").fill_path(&circle(9.0, 5.600, 1.1), c),
        None => path(path(path(s, "M7 2.500h-3.500v13h3.500"), "M7.500 9h8"), "M12.500 6l3 3-3 3"),
    };
    el().size(18.0, 18.0).shape(s)
}

fn look(s: &State, room: f32) -> Vec<El> {
    let wide = (room - 20.0) / 3.0;
    let tiles = THEMES.iter().enumerate().map(|(i, (name, colours))| {
        let e = button(col(), *name, *name).a11y_selected(s.settings.theme == i).w_full().px(6.0).pt(6.0).pb(8.0).gap(7.0).radius(10.0).items_center().fill(card())
            .on_press(move |s: &mut State| { s.settings.theme = i; s.push_settings() }).child(swatch(colours.map(Color::srgb), wide - 12.0)).child(label(*name, 14.0, 500.0, ink()));
        if s.settings.theme == i { e.border(2.0, light()) } else { e.hover_fill(theme().control_off) }
    }).collect();
    vec![section("Theme", columns(tiles, 3, 10.0)).w_full()]
}

/// The window in a theme, very small.
fn swatch([page, card, on, light, dim]: [Color; 5], w: f32) -> El {
    let k = w / 132.0;
    let bar = |x: f32, y: f32, w: f32, h: f32, r: f32, c: Color| el().absolute(x * k, y * k).size(w * k, h * k).radius(r * k).fill(c);
    let p = |x: f32, y: f32| [x * k, y * k];
    let curve = Path::new().move_to(p(14.0, 57.0)).line_to(p(20.0, 56.0)).line_to(p(27.0, 51.0)).line_to(p(33.0, 48.0)).line_to(p(39.0, 49.0)).line_to(p(46.0, 55.0)).line_to(p(51.0, 58.0)).line_to(p(57.0, 59.0));
    el().size(w, 78.0 * k).radius(6.0).fill(page).child(bar(84.0, 0.0, 48.0, 30.0, 6.0, card)).child(bar(8.0, 13.0, 42.0, 7.0, 3.5, ink())).child(bar(8.0, 25.0, 28.0, 4.0, 2.0, dim))
        .child(bar(8.0, 40.0, 55.0, 29.0, 5.0, card)).child(bar(69.0, 40.0, 55.0, 29.0, 5.0, card).border(1.5, light)).child(bar(76.0, 47.0, 15.0, 15.0, 3.0, on)).child(bar(96.0, 52.0, 20.0, 5.0, 2.5, light))
        .child(el().absolute(0.0, 0.0).size(w, 78.0 * k).shape(Shape::new().stroke_path(&curve, 2.0, LineCap::Round, good())))
}

fn importing(s: &State) -> Vec<El> {
    let set = &s.settings;
    let now = match set.rank { Rank::Emerald => "emerald", Rank::Mine => "mine", Rank::All => "all" };
    vec![section("When you lock in", rows(vec![
        switch("runes", "Runes", "Only replaces the hexlite page", set.runes, |s, _| { s.settings.runes = !s.settings.runes; s.push_settings() }),
        switch("items", "Items", "Adds an item set to the shop", set.items, |s, _| { s.settings.items = !s.settings.items; s.push_settings() }),
        switch("spells", "Spells", "Keeps Flash on your key", set.spells, |s, _| { s.settings.spells = !s.settings.spells; s.push_settings() }),
    ])).w_full(), section("Builds from", tabs("rank", &RANKS, now, |s, id| { s.settings.rank = match id { "mine" => Rank::Mine, "all" => Rank::All, _ => Rank::Emerald }; s.push_settings() })).w_full()]
}

fn opening(s: &State) -> Vec<El> {
    vec![section("hexlite opens", rows(vec![
        switch("windows", "Start with League", "Waits in the tray once Windows starts", s.boot, |s, _| { let want = !s.boot; if crate::win::start_with_windows(want) { s.boot = want } }),
        switch("popup", "Open in champ select", "Off: imports from the tray", s.settings.popup, |s, _| { s.settings.popup = !s.settings.popup; s.push_settings() }),
    ])).w_full()]
}

fn game(s: &State) -> Vec<El> {
    let set = &s.settings;
    let shows = switch("show", "Show over the game", if s.covered { "Hidden while League is in full screen" } else { "Needs Borderless in League" }, set.show, |s, _| { s.settings.show = !s.settings.show; s.push_settings() });
    let mut first = vec![shows];
    if s.can_uncover() && set.show { first.push(line("Borderless", "Fills the screen too").child(use_borderless())) }
    let marks = MARKS.iter().enumerate().map(|(i, &(name, about))| switch(name, name, about, set.marks[i], move |s, _| if s.settings.show { s.settings.marks[i] = !s.settings.marks[i]; s.push_settings() })).collect();
    let step = |key: &'static str, sign: &'static str, by: f32| button(row(), key, key).size(30.0, 28.0).radius(7.0).center().fill(theme().control_off).hover_fill(theme().indicator).on_press(move |s: &mut State| s.resize_marks(by)).child(label(sign, 17.0, 500.0, ink()));
    let now = if set.hud > 0.0 { format!("{:.0}%", set.hud * 100.0) } else { "Auto".into() };
    let size = line("Size", "If marks don't line up").child(row().gap(4.0).items_center().child(step("Smaller", "-", -0.05)).child(row().w(56.0).center().child(label(now, 14.0, 500.0, ink()))).child(step("Larger", "+", 0.05)));
    let rest = |e: El| e.w_full().opacity(if set.show { 1.0 } else { 0.4 });
    vec![rows(first), rest(section("What shows", rows(marks))), rest(rows(vec![size]))]
}

fn about(s: &State) -> Vec<El> {
    let said = match s.reported { None => "Copies a report to paste", Some(true) => "Copied. Paste it on the page that opened", Some(false) => "Couldn't copy the report" };
    let kept = match s.delete { Delete::Done(true) => "Deleted", Delete::Done(false) => "Couldn't delete them", _ => "Only on this PC" };
    let results = line("Your results", kept);
    // The way out takes the first button's place and key, so neither a second click nor a second Enter deletes anything.
    let results = match s.delete {
        Delete::Idle => results.child(red_button("delete", "Delete", false, |s, _| s.delete = Delete::Confirm)),
        Delete::Confirm => results.child(red_button("really", "Really delete?", true, |s, _| s.delete = Delete::Done(s.engine.as_ref().is_some_and(|e| e.forget())))).child(text_button("delete", "Keep", |s, _| s.delete = Delete::Idle)),
        Delete::Done(_) => results,
    };
    let version = row().w_full().px(12.0).py(10.0).gap(12.0).items_center().child(mark(s, "logo", 34.0)).child(words(concat!("hexlite ", env!("CARGO_PKG_VERSION")), "Closing the window keeps it in the tray"));
    let links = row().gap(16.0).child(link("op.gg", "Builds by OP.GG", |tx| { let _ = tx.open_url("https://op.gg"); })).child(link("privacy", "Privacy", |tx| open(tx, "privacy"))).child(link("licences", "Licences", licences));
    vec![rows(vec![version, line("Something wrong?", said).child(text_button("report", "Report a problem", |s, tx| s.report(tx))), results]),
        col().w_full().gap(8.0).child(links).child(label(LEGAL, 12.0, 400.0, dim()).wrap().w_full())]
}

fn link(key: &'static str, name: &'static str, press: fn(&mut Tx)) -> El {
    button(row(), key, name).role("link").radius(4.0).hover_brightness(1.3).on_press(move |_: &mut State, tx: &mut Tx| press(tx)).child(label(name, 13.0, 500.0, dim()))
}

/// The licences come with the exe, as they ask, and are read in whatever opens text files.
fn licences(tx: &mut Tx) {
    let file = crate::statics::dir().join("THIRD_PARTY_NOTICES.txt");
    if crate::cache::write(&file, include_str!("../../assets/THIRD_PARTY_NOTICES.txt")).is_ok() { let _ = tx.open_path(&file); }
}

fn rows(all: Vec<El>) -> El {
    all.into_iter().enumerate().fold(col().w_full().radius(10.0).fill(card()), |c, (i, r)| if i > 0 { c.child(el().w_full().h(1.0).fill(theme().separator)).child(r) } else { c.child(r) })
}

fn words(name: &str, about: &str) -> El { col().grow(1.0).min_w(0.0).gap(1.0).child(label(name, 15.0, 500.0, ink())).child(label(about, 13.0, 400.0, dim()).wrap().w_full()) }
fn line(name: &str, about: &str) -> El { row().w_full().px(12.0).py(10.0).gap(8.0).items_center().child(words(name, about)) }

fn switch(key: &'static str, name: &'static str, about: &'static str, on: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = theme();
    let knob = el().size(12.0, 12.0).radius(6.0).fill(if on { t.bg } else { t.text_secondary });
    let track = row().size(28.0, 16.0).px(2.0).py(2.0).radius(8.0).fill(if on { light() } else { t.control_off });
    let track = if on { track.child(el().grow(1.0)).child(knob) } else { track.child(knob) };
    button(row(), key, name).role("switch").checked(on).w_full().px(12.0).py(10.0).gap(14.0).items_center().on_press(move |s: &mut State, tx: &mut Tx| press(s, tx)).child(words(name, about)).child(track)
}
