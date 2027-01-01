//! Settings: four parts on the left, one at a time on the right, under the art of the champion you play most.

use super::kit::*;
use super::{Delete, State, lane, looks, open, use_borderless};
use crate::engine::Rank;
use crate::statics::Statics;
use rune::{Color, El, LineCap, Path, Shape, Tx, col, el, row};

const LEGAL: &str = "Locket isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse Locket either.";
const RANKS: [(&str, &str); 3] = [("emerald", "Emerald+"), ("mine", "My rank"), ("all", "All ranks")];
/// By `engine::MARKS`.
const MARKS: [(&str, &str); 6] = [("Loading screen", "Ranks, and a tip on your opponent"), ("When to fight", "Top left, until the lane ends"), ("Next item", "By your items, with the gold missing"),("Minions", "Against your usual, while you hold Tab"), ("Gold leads", "While you hold Tab"), ("Objectives", "When dragon, grubs, herald and baron come")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part { #[default] Look, Select, Game, About }

const PARTS: [(Part, &str); 4] = [(Part::Look, "Look"), (Part::Select, "Champ select"), (Part::Game, "In game"), (Part::About, "About")];
const NAV: f32 = 150.0;
const GUTTER: f32 = 20.0;

/// The top and what's under it. `high` is what the window has room for, so Quit stands at its bottom.
pub fn view(s: &State, width: f32, inner: f32, high: f32) -> (El, El) {
    let (wide, skin) = (inner.min(860.0), s.yours());
    let band = if skin > 0 { 156.0 } else { 104.0 };
    let top = lane::stage(s, width, band, skin).child(row().absolute(10.0, 7.0).child(back_button()))
        .child(row().absolute((width - wide) / 2.0, band - 40.0).child(label("Settings", 28.0, 600.0, ink())));
    let nav = col().w(NAV).gap(3.0).min_h(high - band - 28.0).children(PARTS.map(|(p, name)| {
        let on = s.part == p;
        let e = button(row(), name, name).a11y_selected(on).w_full().h(38.0).px(11.0).gap(11.0).radius(PRESS).items_center().on_press(move |s: &mut State| (s.part, s.delete, s.reported) = (p, Delete::Idle, None));
        let e = if on { e.fill(theme().control_off).radial_gradient([20.0 / NAV, 0.5], [130.0, 70.0], [(0.0, accent().alpha(0.26)), (1.0, accent().alpha(0.0))]) } else { e.hover_fill(card()) };
        e.child(sign(Some(p), if on { accent() } else { dim() })).child(label(name, 15.0, 500.0, if on { ink() } else { dim() }))
    })).child(el().grow(1.0)).child(button(row(), "quit", "Quit Locket").w_full().h(38.0).px(11.0).gap(11.0).radius(PRESS).items_center().hover_fill(bad().alpha(0.14)).on_press(|_: &mut State, tx: &mut Tx| tx.quit()).child(sign(None, bad())).child(label("Quit Locket", 15.0, 500.0, bad())));
    let room = wide - NAV - GUTTER;
    let body = match s.part { Part::Look => look(s, room), Part::Select => select(s, room), Part::Game => game(s), Part::About => about(s) };
    (top, col().w_full().items_center().child(row().w(wide).items_start().gap(GUTTER).child(nav).child(col().w(room).gap(20.0).children(body))))
}

/// The small drawing before a part's name, or before Quit.
fn sign(p: Option<Part>, c: Color) -> El {
    let (r, l) = (LineCap::Round, 1.6);
    let path = |s: Shape, d: &str| s.stroke_path(&Path::from_svg(d), l, r, c);
    let s = Shape::new();
    let s = match p {
        Some(Part::Look) => path(s.stroke_path(&circle(9.0, 9.0, 7.0), l, r, c), "M9 2v14").fill_path(&Path::from_svg("M9 2C12.900 2 16 5.100 16 9C16 12.900 12.900 16 9 16Z"), c),
        Some(Part::Select) => path(path(path(s, "M9 2v9"), "M5 7.500l4 4 4-4"), "M2.500 15.500h13"),
        Some(Part::Game) => path(path(s, "M2 3h14v10h-14v-10"), "M6 16h6"),
        Some(Part::About) => path(s.stroke_path(&circle(9.0, 9.0, 7.0), l, r, c), "M9 8.500v4").fill_path(&circle(9.0, 5.600, 1.1), c),
        None => path(path(path(s, "M7 2.500h-3.500v13h3.500"), "M7.500 9h8"), "M12.500 6l3 3-3 3"),
    };
    el().size(18.0, 18.0).shape(s)
}

fn look(s: &State, room: f32) -> Vec<El> {
    let wide = (room - 20.0) / 3.0;
    let tiles = THEMES.iter().enumerate().map(|(i, (name, colours))| {
        choice(s, name, name, s.settings.theme == i, [wide, (wide - 12.0) * MINI], swatch(s, colours.map(Color::srgb), wide - 12.0), move |s| s.settings.theme = i)
    }).collect();
    vec![section("Theme", columns(tiles, 3, 10.0)).w_full()]
}

/// A tile to choose, `w` wide, with a picture `high` over its name.
fn choice(s: &State, key: &'static str, name: &'static str, on: bool, [w, high]: [f32; 2], picture: El, press: impl Fn(&mut State) + 'static) -> El {
    let h = high + 39.0;
    button(lit(s, w, h, on.then(accent), on), key, name).a11y_selected(on).on_press(move |s: &mut State| { press(s); s.push_settings() }).child(sheen(w, h))
        .child(col().size(w, h).pt(6.0).gap(7.0).items_center().child(picture).child(label(name, 14.0, 500.0, ink())))
}

/// How high a swatch is for its width.
const MINI: f32 = 78.0 / 132.0;

/// The first screen in a theme, very small, with your own champion on it.
fn swatch(s: &State, [page, card, on, _, _, dim]: [Color; 6], w: f32) -> El {
    let k = w / 132.0;
    let bar = |x: f32, y: f32, w: f32, h: f32, r: f32, c: Color| el().absolute(x * k, y * k).size(w * k, h * k).radius(r * k).fill(c);
    let p = |x: f32, y: f32| [x * k, y * k];
    let curve = |x: f32| (1..=18).fold(Path::new().move_to(p(x, 63.0)), |c, i| { let t = i as f32 / 18.0; c.line_to(p(x + 27.0 * t, 60.5 + 2.5 * (t * std::f32::consts::TAU).cos())) });
    let lines = Shape::new().stroke_path(&curve(12.0), 1.5 * k, LineCap::Round, good()).stroke_path(&curve(53.0), 1.5 * k, LineCap::Round, good());
    let art = Some(s.yours()).filter(|&c| c > 0).and_then(|c| lane::poster_on(s, c, looks::Cut::Mini, w, 48.0 * k, page, &[]));
    el().size(w, w * MINI).radius(9.0).clip_rounded(9.0).fill(page).children(art.map(|a| a.absolute(0.0, 0.0)))
        .child(bar(8.0, 29.0, 15.0, 15.0, 5.0, on).border(1.5, accent())).child(bar(28.0, 32.0, 32.0, 5.0, 2.5, ink())).child(bar(28.0, 40.0, 21.0, 3.0, 1.5, dim))
        .children([8.0, 49.0, 90.0].map(|x| bar(x, 51.0, 35.0, 19.0, 5.0, card))).child(bar(96.0, 58.5, 23.0, 4.0, 2.0, accent()))
        .child(el().absolute(0.0, 0.0).size(w, 78.0 * k).shape(lines))
}

/// What a switch puts into League, from your last game: faint while it's off.
fn gets(s: &State, on: bool, all: impl Fn(&Statics) -> Vec<Option<String>>) -> Option<El> {
    let st = s.view.statics.as_ref()?;
    Some(row().gap(5.0).opacity(if on { 1.0 } else { 0.3 }).children(all(st).into_iter().map(|p| pic(s, p, 26.0, 7.0)).collect::<Vec<_>>()))
}

fn select(s: &State, room: f32) -> Vec<El> {
    let set = &s.settings;
    let last = s.view.recent.iter().find(|g| g.keystone > 0 && g.items.len() > 2);
    let (key, items) = last.map_or((8112, vec![3118, 3020, 3157]), |g| (g.keystone, g.items[..3].to_vec()));
    let gap = if room < 500.0 { 6.0 } else { 10.0 };
    let ranks = RANKS.iter().map(|&(id, name)| {
        let (rank, crests) = match id { "mine" => (Rank::Mine, vec![s.view.you.me.rank.as_ref().map_or("unranked", |r| r.tier)]), "all" => (Rank::All, vec!["iron", "gold", "diamond"]), _ => (Rank::Emerald, vec!["emerald"]) };
        let z = if crests.len() > 1 { 30.0 } else { 38.0 };
        choice(s, id, name, set.rank == rank, [(room - 2.0 * gap) / 3.0, 44.0], row().h(44.0).items_center().children(crests.iter().map(|c| mark(s, &format!("rank-{c}"), z)).collect::<Vec<_>>()), move |s| s.settings.rank = rank)
    }).collect();
    vec![section("When you lock in", rows(vec![
        switch("runes", "Runes", "Only replaces the Locket page", (None, gets(s, set.runes, |st| vec![st.rune_icon(key)])), set.runes, |s, _| { s.settings.runes = !s.settings.runes; s.push_settings() }),
        switch("items", "Items", "Adds an item set to the shop", (None, gets(s, set.items, |st| items.iter().map(|&i| Some(st.item_icon(i))).collect())), set.items, |s, _| { s.settings.items = !s.settings.items; s.push_settings() }),
        switch("spells", "Spells", "Keeps Flash on your key", (None, gets(s, set.spells, |st| vec![st.spell_icon(4), st.spell_icon(14)])), set.spells, |s, _| { s.settings.spells = !s.settings.spells; s.push_settings() }),
    ])).w_full(), section("Builds from", columns(ranks, 3, gap)).w_full(), section("Locket opens", rows(vec![
        switch("popup", "Open by itself", "With League and in champ select", (None, None), set.popup, |s, _| { s.settings.popup = !s.settings.popup; s.push_settings() }),
        switch("windows", "Start with League", "Waits in the tray once Windows starts", (None, None), s.boot, |s, _| { let want = !s.boot; if crate::win::start_with_windows(want) { s.boot = want } }),
    ])).w_full(), rows(vec![
        switch("accept", "Accept matches for me", "Riot may not allow it. Your risk", (None, None), set.accept, |s, _| { s.settings.accept = !s.settings.accept; s.push_settings() }),
    ])]
}

fn game(s: &State) -> Vec<El> {
    let set = &s.settings;
    let shows = switch("show", "Show over the game", if s.covered { "Hidden while League is in full screen" } else if s.odd_key { "Set League's scoreboard key to Tab" } else { "Drag any while you hold Tab" }, (None, None), set.show, |s, _| { s.settings.show = !s.settings.show; s.push_settings() });
    let shows = if s.odd_key { shows.help("Locket can't tell when your scoreboard is open. Minions, gold leads and dragging wait for that") } else { shows };
    let mut first = vec![shows];
    if s.can_uncover() && set.show { first.push(line("Borderless", "Fills the screen too").child(use_borderless())) }
    // The table of a season nobody has looked at yet: see `live::timed`.
    let late = s.view.statics.as_ref().is_some_and(|st| !crate::live::timed(&st.version));
    let marks = MARKS.iter().enumerate().map(|(i, &(name, about))| switch(name, name, if i == 5 && late { "Back once this season's times are known" } else { about }, (Some(looks_like(s, i, set.marks[i])), None), set.marks[i], move |s, _| if s.settings.show { s.settings.marks[i] = !s.settings.marks[i]; s.push_settings() })).collect();
    let step = |key: &'static str, sign: &'static str, by: f32| button(row(), key, key).size(30.0, 28.0).radius(10.0).center().fill(theme().control_off).hover_fill(theme().indicator).on_press(move |s: &mut State| s.resize_marks(by)).child(label(sign, 17.0, 500.0, ink()));
    let now = if set.hud > 0.0 { format!("{:.0}%", set.hud * 100.0) } else { "Auto".into() };
    let size = line("Size", "If your next item doesn't line up").child(row().gap(4.0).items_center().child(step("Smaller", "-", -0.05)).child(row().w(56.0).center().child(label(now, 14.0, 500.0, ink()))).child(step("Larger", "+", 0.05)));
    let rest = |e: El| e.w_full().opacity(if set.show { 1.0 } else { 0.4 });
    vec![rows(first), rest(section("What shows", rows(marks))), rest(rows(vec![size]))]
}

/// What a mark looks like over the game, with your own rank and item: faint while it's off. By `MARKS`.
fn looks_like(s: &State, mark_: usize, on: bool) -> El {
    let bar = |x: f32, y: f32, w: f32, h: f32, c: Color| el().absolute(x, y).size(w, h).fill(c);
    let brass = Color::srgb(0xC8AA6E);
    let plate = |e: El| e.radius(2.0).fill(Color::srgb(0x081619)).border(1.0, Color::srgb(0x5B4A28));
    let all = match mark_ {
        0 => vec![mark(s, &format!("rank-{}", s.view.you.me.rank.as_ref().map_or("emerald", |r| r.tier)), 28.0).absolute(18.0, 4.0)],
        1 => {
            let half = |shape: Shape, d: &str, c| shape.stroke_path(&Path::from_svg(d), 2.2, LineCap::Round, c);
            let curve = half(half(Shape::new(), "M10 13C19 11 26 13 33 19", Color::srgb(0x26B3A3)), "M33 19C40 25 47 26 54 25", Color::srgb(0xCF4332)).fill_path(&circle(22.0, 13.0, 4.0), brass).fill_path(&circle(22.0, 13.0, 2.8), Color::srgb(0xF0E6D2));
            vec![plate(el().absolute(4.0, 4.0)).size(56.0, 28.0), el().absolute(0.0, 0.0).size(64.0, 36.0).shape(curve)]
        }
        2 => {
            let item = s.view.recent.iter().find(|g| g.items.len() > 2).map_or(3118, |g| g.items[0]);
            vec![row().absolute(0.0, 0.0).size(64.0, 36.0).center().child(plate(row()).px(5.0).py(3.0).gap(5.0).items_center().child(pic(s, s.view.statics.as_ref().map(|st| st.item_icon(item)), 18.0, 0.0)).child(label("650", 13.0, 600.0, Color::srgb(0xF0D878))))]
        }
        3 => vec![row().absolute(0.0, 0.0).size(64.0, 36.0).center().child(label("+9", 17.0, 600.0, Color::srgb(0x68CCB4)))],
        4 => {
            // The teams as League colours them, as over the game.
            let (us, them) = (Color::srgb(0x3C99E6), Color::srgb(0xD93B2B));
            [(8.0, 14.0, us), (18.0, 22.0, them), (28.0, 9.0, us)].into_iter().flat_map(|(y, w, c)| [bar(if c == us { 30.0 - w } else { 34.0 }, y - 1.2, w, 2.4, c), el().absolute(0.0, 0.0).size(64.0, 36.0).shape(Shape::new().fill_path(&Path::from_svg(&format!("M32 {}L34.5 {y}L32 {}L29.5 {y}Z", y - 2.5, y + 2.5)), Color::srgb(0x8C6F39)))]).collect()
        }
        _ => vec![mark(s, "camp-grubs", 24.0).absolute(6.0, 6.0), mark(s, "camp-dragon", 24.0).absolute(34.0, 6.0)],
    };
    el().size(64.0, 36.0).radius(9.0).fill(theme().bg).child(el().absolute(0.0, 0.0).size(64.0, 36.0).opacity(if on { 1.0 } else { 0.3 }).children(all))
}

/// How many games of yours are kept.
fn games(s: &State) -> String {
    match s.view.you.records.values().map(|r| i64::from(r.wins + r.losses)).sum::<i64>() { 0 => "None yet".into(), 1 => "1 game, only on this PC".into(), n => format!("{} games, only on this PC", thousands(n)) }
}

fn about(s: &State) -> Vec<El> {
    let said = match s.reported { None => "Copies a report to paste", Some(true) => "Copied. Paste it on the page that opened", Some(false) => "Couldn't copy the report" };
    let kept = match s.delete { Delete::Done(true) => "Deleted".into(), Delete::Done(false) => "Couldn't delete them".into(), _ => games(s) };
    let results = line("Your results", &kept);
    // The way out takes the first button's place and key, so neither a second click nor a second Enter deletes anything.
    let results = match s.delete {
        Delete::Idle => results.child(red_button("delete", "Delete", false, |s, _| s.delete = Delete::Confirm)),
        Delete::Confirm => results.child(red_button("really", "Really delete?", true, |s, _| s.delete = Delete::Done(s.engine.as_ref().is_some_and(|e| e.forget())))).child(text_button("delete", "Keep", |s, _| s.delete = Delete::Idle)),
        Delete::Done(_) => results,
    };
    let version = row().w_full().px(12.0).py(10.0).gap(12.0).items_center().child(mark(s, "logo", 34.0)).child(words(concat!("Locket ", env!("CARGO_PKG_VERSION")), "Closing the window keeps it in the tray"));
    let links = row().gap(16.0).child(link("op.gg", "Builds by OP.GG", |tx| { if !crate::win::test() { let _ = tx.open_url("https://op.gg"); } })).child(link("privacy", "Privacy", |tx| open(tx, "privacy"))).child(link("licences", "Licences", licences));
    vec![rows(vec![version, line("Something wrong?", said).child(text_button("report", "Report a problem", |s, tx| s.report(tx))), results]),
        col().w_full().gap(8.0).child(links).child(label(LEGAL, 12.0, 400.0, dim()).wrap().w_full())]
}

fn link(key: &'static str, name: &'static str, press: fn(&mut Tx)) -> El {
    button(row(), key, name).role("link").radius(4.0).hover_brightness(1.3).on_press(move |_: &mut State, tx: &mut Tx| press(tx)).child(label(name, 13.0, 500.0, dim()))
}

/// The licences come with the exe, as they ask, and are read in whatever opens text files.
fn licences(tx: &mut Tx) {
    let file = crate::statics::dir().join("THIRD_PARTY_NOTICES.txt");
    if crate::cache::write(&file, include_str!("../../assets/THIRD_PARTY_NOTICES.txt")).is_ok() && !crate::win::test() { let _ = tx.open_path(&file); }
}

fn rows(all: Vec<El>) -> El {
    all.into_iter().enumerate().fold(col().w_full().radius(ROUND).fill(card()), |c, (i, r)| if i > 0 { c.child(el().w_full().h(1.0).fill(theme().separator)).child(r) } else { c.child(r) })
}

fn words(name: &str, about: &str) -> El { col().grow(1.0).min_w(0.0).gap(1.0).child(label(name, 15.0, 500.0, ink())).child(label(about, 13.0, 400.0, dim()).wrap().w_full()) }
fn line(name: &str, about: &str) -> El { row().w_full().px(12.0).py(10.0).gap(8.0).items_center().child(words(name, about)) }

/// `sides` go before its words and before the switch.
fn switch(key: &'static str, name: &'static str, about: &'static str, sides: (Option<El>, Option<El>), on: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = theme();
    let knob = el().size(12.0, 12.0).radius(6.0).fill(if on { Color::srgb(0xf3f4f5) } else { t.text_secondary });
    let track = row().size(28.0, 16.0).px(2.0).py(2.0).radius(8.0).fill(if on { blend(t.control_off, accent(), 0.42) } else { t.indicator });
    let track = if on { track.child(el().grow(1.0)).child(knob) } else { track.child(knob) };
    button(row(), key, name).role("switch").checked(on).w_full().px(12.0).py(10.0).gap(14.0).items_center().on_press(move |s: &mut State, tx: &mut Tx| press(s, tx)).children(sides.0).child(words(name, about)).children(sides.1).child(track)
}
