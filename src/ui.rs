//! The window: the champion, its build, and what to import.

use crate::engine::{Engine, Phase, Settings, View};
use crate::statics;
use rune::tok::{self, TextStyle, Theme};
use rune::{App, AppSpec, Color, Cursor, Cx, El, Image, ImageCache, SurfaceFit, Tx, Waker, col, el, row, text};
use std::collections::HashMap;
use std::sync::{Arc, mpsc};

const LANES: [(&str, &str); 5] = [("top", "Top"), ("jungle", "Jungle"), ("mid", "Mid"), ("adc", "Bot"), ("support", "Support")];

pub struct State {
    view: View,
    settings: Settings,
    pub engine: Option<Arc<Engine>>,
    /// Held for its icon, which goes when this drops.
    pub tray: Option<rune::Tray>,
    icons: HashMap<String, Option<Image>>,
    cache: Option<ImageCache>,
    waker: Option<Waker>,
    tx: mpsc::Sender<(String, Vec<u8>)>,
    rx: mpsc::Receiver<(String, Vec<u8>)>,
}

impl State {
    fn new() -> State {
        let (tx, rx) = mpsc::channel();
        State { view: View::default(), settings: Settings::load(), engine: None, tray: None, icons: HashMap::new(), cache: None, waker: None, tx, rx }
    }

    pub fn show(&mut self, v: View) {
        self.view = v;
        self.load_icons();
    }

    /// Load the icons this view needs and doesn't have, off the UI thread.
    fn load_icons(&mut self) {
        let (Some(st), Some(waker)) = (&self.view.statics, &self.waker) else { return };
        let mut want: Vec<String> = st.champion_icon(self.view.pick.champion).into_iter().collect();
        if let Some(b) = &self.view.build {
            want.extend(b.primary.iter().chain(&b.secondary).filter_map(|&r| st.rune_icon(r)));
            want.extend(b.shards.iter().map(|&s| shard(s).0.to_string()));
            want.extend(b.spells.iter().filter_map(|&s| st.spell_icon(s)));
            want.extend(b.starter.iter().chain(&b.boots).chain(&b.core).chain(b.late.iter().flatten()).map(|&i| st.item_icon(i)));
        }
        want.retain(|p| !self.icons.contains_key(p));
        want.sort();
        want.dedup();
        if want.is_empty() { return }
        self.icons.extend(want.iter().map(|p| (p.clone(), None)));
        let web = self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone());
        for part in want.chunks(want.len().div_ceil(4)) {
            let (part, web, tx, waker) = (part.to_vec(), web.clone(), self.tx.clone(), waker.clone());
            std::thread::spawn(move || {
                for p in part { if let Some(b) = statics::icon(&web, &p) { let _ = tx.send((p, b)); waker() } }
            });
        }
    }
}

fn setup(s: &mut State, waker: Waker) {
    s.cache = Some(ImageCache::new(waker.clone()));
    s.waker = Some(waker);
    s.load_icons();
}

fn poll(s: &mut State, _: f64, _: &mut Tx) -> bool {
    let mut changed = false;
    while let (Some(cache), Ok((path, bytes))) = (&s.cache, s.rx.try_recv()) {
        s.icons.insert(path, Some(cache.load_scaled(bytes, 48.0, 2.0)));
        changed = true;
    }
    changed
}

pub fn app() -> App<State> {
    App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        min_size: Some((420.0, 420.0)),
        #[cfg(feature = "dev")]
        scenes: &[
            ("ready", |s| s.view.phase = Phase::Idle),
            ("build", |s| demo(s, Some((true, "Imported runes, items, spells".into())))),
            ("full-pages", |s| demo(s, Some((false, "All your rune pages are in use. Delete one and hexlite will use that slot from then on.".into())))),
            ("hover", |s| { demo(s, None); s.view.pick.locked = false }),
            ("few-games", |s| {
                demo(s, None);
                if let Some(b) = s.view.build.as_mut().map(Arc::make_mut) { (b.rune_games, b.rune_wins) = (41, 24) }
            }),
            ("long-names", |s| {
                demo(s, None);
                if let Some(b) = s.view.build.as_mut().map(Arc::make_mut) {
                    (b.primary_style, b.sub_style) = (8300, 8000);
                    (b.primary, b.secondary) = (vec![8351, 8306, 8321, 8410], vec![9103, 8017]);
                    b.core = vec![3153, 6675, 3036];
                }
            }),
            ("loading", |s| { demo(s, None); s.view.build = None; s.view.loading = true }),
        ],
        ..AppSpec::new("hexlite", (440.0, 690.0), State::new, view)
    })
}

#[cfg(feature = "dev")]
fn demo(s: &mut State, note: Option<(bool, String)>) {
    use crate::opgg::Build;
    let st = statics::Statics::load(&statics::web()).unwrap();
    st.load_items(&statics::web());
    let skills = "QEWQQRQEQERWWEE".chars().map(String::from).collect();
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "top".into(), note, loading: false,
        pick: crate::lcu::Pick { champion: 266, locked: true, position: "top".into(), spells: (4, 14) },
        build: Some(Arc::new(Build {
            position: "top".into(), primary_style: 8000, sub_style: 8400, primary: vec![8010, 9111, 9105, 8299], secondary: vec![8453, 8473],
            shards: vec![5008, 5008, 5001], rune_games: 32980, rune_wins: 16124, spells: vec![4, 14], starter: vec![1055, 2003], boots: vec![3047],
            core: vec![6692, 6610, 6333], late: [vec![6333, 3053, 3156], vec![3026, 2517, 3065], vec![3026]], skills,
        })),
        statics: Some(Arc::new(st)),
    });
}

fn shard(id: i64) -> (&'static str, &'static str) {
    match id {
        5001 => ("cdn/img/perk-images/StatMods/StatModsHealthScalingIcon.png", "Scaling health"),
        5005 => ("cdn/img/perk-images/StatMods/StatModsAttackSpeedIcon.png", "Attack speed"),
        5007 => ("cdn/img/perk-images/StatMods/StatModsCDRScalingIcon.png", "Ability haste"),
        5010 => ("cdn/img/perk-images/StatMods/StatModsMovementSpeedIcon.png", "Move speed"),
        5011 => ("cdn/img/perk-images/StatMods/StatModsHealthPlusIcon.png", "Health"),
        5013 => ("cdn/img/perk-images/StatMods/StatModsTenacityIcon.png", "Tenacity"),
        _ => ("cdn/img/perk-images/StatMods/StatModsAdaptiveForceIcon.png", "Adaptive force"),
    }
}

/// Under `FEW_GAMES` a win rate says little and is greyed; under `TOO_FEW` it isn't shown.
const FEW_GAMES: i64 = 100;
const TOO_FEW: i64 = 30;

/// Green, red, and the light fill of the one thing to press.
fn good() -> Color { rune::oklch(0.78, 0.13, 152.0) }
fn bad() -> Color { rune::oklch(0.76, 0.14, 40.0) }
fn light() -> Color { rune::oklch(0.90, 0.005, 265.0) }

/// A rune tree's own colour, as in the League client. Nothing else in the window uses these.
fn tree(style: i64) -> Color {
    match style {
        8100 => rune::oklch(0.72, 0.15, 22.0),
        8200 => rune::oklch(0.76, 0.11, 285.0),
        8300 => rune::oklch(0.79, 0.09, 205.0),
        8400 => rune::oklch(0.79, 0.12, 145.0),
        _ => rune::oklch(0.82, 0.10, 85.0),
    }
}

fn label(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { text(s.into()).font(TextStyle::new(size, weight)).color(color) }

fn icon(s: &State, path: Option<String>, name: &str, size: f32, radius: f32) -> El {
    let e = el().size(size, size).radius(radius).role("img").label(name.to_string()).help(name.to_string());
    match path.and_then(|p| s.icons.get(&p)).and_then(Option::as_ref) {
        Some(i) => e.pixels_fit(i.pixels(), SurfaceFit::Fill),
        None => e.fill(Color::WHITE.alpha(0.06)),
    }
}

fn section(title: &str, t: &Theme, body: El) -> El {
    col().gap(6.0).child(label(title, 12.0, 500.0, t.text_secondary)).child(body)
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let picked = s.view.phase == Phase::Select && s.view.pick.champion > 0 && s.view.statics.is_some();
    let page = col().w_full().h_full().fill(t.bg);
    let body = |e: El| col().key("body").w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(e);
    if picked { page.child(body(build(s, &t))).child(footer(s, &t)) } else { page.child(body(waiting(s, &t))) }
}

/// Outside champ select there is time to read, so the settings are explained here.
fn waiting(s: &State, t: &Theme) -> El {
    let (head, sub) = match s.view.phase {
        Phase::NoClient => ("Waiting for League", "Start the League client and hexlite connects by itself."),
        Phase::Idle => ("Ready", "Connected to League. Your build shows up here in champ select."),
        Phase::Select => ("Pick a champion", "Its build shows up here as soon as you hover one."),
        Phase::Game => ("In game", "Close this window to free its memory. hexlite stays in the tray."),
    };
    let live = s.view.phase != Phase::NoClient;
    let set = &s.settings;
    let line = |key, name, about: &str, on, flip| row().w_full().items_center().gap(16.0).py(11.0)
        .child(col().grow(1.0).min_w(0.0).gap(2.0).child(label(name, 13.0, 500.0, t.text)).child(label(about, 12.0, 400.0, t.text_secondary).wrap().w_full()))
        .child(switch(key, name, on, false, t, flip));
    let rule = || el().w_full().h(1.0).fill(t.separator);
    let mut page = col().w_full().px(24.0).pt(72.0).pb(24.0).gap(40.0)
        .child(col().w_full().gap(6.0)
            .child(row().items_center().gap(10.0).child(el().size(9.0, 9.0).radius(4.5).fill(if live { good() } else { t.indicator })).child(label(head, 22.0, 600.0, t.text)))
            .child(label(sub, 13.0, 400.0, t.text_secondary).wrap().w_full()));
    if let Some((false, note)) = &s.view.note { page = page.child(label(note.clone(), 13.0, 500.0, bad()).wrap().w_full()) }
    page.child(col().w_full().child(label("When you lock in", 12.0, 500.0, t.text_secondary)).child(el().h(4.0))
        .child(line("runes", "Runes", "Replaces the hexlite page, never your own", set.runes, |s| s.runes = !s.runes)).child(rule())
        .child(line("items", "Items", "Adds an item set to the in-game shop", set.items, |s| s.items = !s.items)).child(rule())
        .child(line("spells", "Spells", "Flash stays on the key you use", set.spells, |s| s.spells = !s.spells)).child(rule())
        .child(line("popup", "Open in champ select", "Off: imports from the tray, with no window", set.popup, |s| s.popup = !s.popup)))
}

fn build(s: &State, t: &Theme) -> El {
    let v = &s.view;
    let Some(st) = &v.statics else { return waiting(s, t) };
    let name = st.champion(v.pick.champion);
    let lane = if v.position.is_empty() { &v.pick.position } else { &v.position };
    let sub = match v.mode.as_str() {
        "ranked" => LANES.iter().find(|l| l.0 == lane).map_or("Finding its main lane".into(), |l| format!("{} build", l.1)),
        "aram" => "ARAM build".into(),
        "urf" => "URF build".into(),
        "nexus_blitz" => "Nexus Blitz build".into(),
        _ => "No builds for this game mode".into(),
    };
    let mut head = row().w_full().items_center().gap(12.0)
        .child(icon(s, st.champion_icon(v.pick.champion), name, 52.0, 10.0))
        .child(col().grow(1.0).min_w(0.0).gap(2.0).child(label(name, 21.0, 600.0, t.text).max_lines(1)).child(label(sub, 13.0, 400.0, t.text_secondary)));
    if let Some(b) = v.build.as_ref().filter(|b| b.rune_games > 0) {
        let n = b.rune_games;
        let mut stat = col().items_end().gap(2.0).help("Win rate with these runes");
        if n >= TOO_FEW {
            let rate = format!("{:.1}%", 100.0 * b.rune_wins as f64 / n as f64);
            stat = stat.child(label(rate, 21.0, 600.0, if n < FEW_GAMES { t.text_secondary } else { t.text }));
        }
        let games = if n < TOO_FEW { "Too few games".into() } else if n < FEW_GAMES { format!("Low sample, {n} games") } else { format!("{} games", thousands(n)) };
        head = head.child(stat.child(label(games, 13.0, 400.0, if n < FEW_GAMES { bad() } else { t.text_secondary })));
    }
    let mut page = col().w_full().px(18.0).pt(16.0).pb(14.0).gap(12.5).child(head);
    if v.mode == "ranked" {
        page = page.child(row().w_full().px(3.0).py(3.0).radius(8.0).fill(t.control_track).children(LANES.map(|(id, name)| {
            let on = lane == id;
            let e = row().key(id).role("button").a11y_selected(on).focusable(true).grow(1.0).flex_basis(0.0).h(28.0).radius(6.0).center().cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| if let Some(e) = &s.engine { e.set_position(id) });
            let e = if on { e.fill(t.indicator) } else { e.hover_fill(t.control_off) };
            e.child(label(name, 12.5, 500.0, if on { t.text } else { t.text_secondary }))
        })));
    }
    let Some(b) = &v.build else {
        // The page's shape, still, so nothing jumps or animates while a slow connection answers.
        if v.loading { for h in [196.0, 56.0, 62.0, 52.0, 46.0] { page = page.child(el().w_full().h(h).radius(10.0).fill(t.control_track)) } }
        return page
    };
    let named = |id: i64, size: f32| {
        let name = st.runes.get(&id).map_or("", |r| &r.0);
        let big = size > 30.0;
        row().w_full().h(size).items_center().gap(if big { 6.0 } else { 10.0 }).child(icon(s, st.rune_icon(id), name, size, size / 2.0).ml(if big { -6.0 } else { 0.0 }))
            .child(label(name, if big { 15.0 } else { 13.0 }, if big { 600.0 } else { 400.0 }, t.text).grow(1.0).min_w(0.0).max_lines(1))
    };
    let title = |style: i64| label(st.runes.get(&style).map_or("", |r| &r.0), 12.0, 600.0, tree(style));
    let shards = row().gap(8.0).children(b.shards.iter().map(|&x| icon(s, Some(shard(x).0.into()), shard(x).1, 22.0, 11.0)).collect::<Vec<_>>());
    let runes = row().w_full().px(14.0).py(14.0).gap(16.0).radius(10.0).fill(t.card)
        .child(col().grow(1.1).flex_basis(0.0).min_w(0.0).gap(7.0).child(title(b.primary_style))
            .children(b.primary.iter().enumerate().map(|(i, &r)| named(r, if i == 0 { 42.0 } else { 26.0 })).collect::<Vec<_>>()))
        .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(7.0).child(title(b.sub_style))
            .children(b.secondary.iter().map(|&r| named(r, 26.0)).collect::<Vec<_>>())
            .child(el().w_full().h(1.0).fill(t.separator)).child(label("Shards", 12.0, 500.0, t.text_secondary)).child(shards));
    let item = |id: i64, size: f32| icon(s, Some(st.item_icon(id)), st.item(id), size, size / 5.5);
    let items = |ids: &[i64]| row().gap(6.0).children(ids.iter().map(|&id| item(id, 36.0)).collect::<Vec<_>>());
    let spells = row().gap(6.0).children(b.spells.iter().map(|&id| icon(s, st.spell_icon(id), st.spells.get(&id).map_or("", |x| &x.0), 36.0, 6.5)).collect::<Vec<_>>());
    let core = row().w_full().gap(10.0).children(b.core.iter().map(|&id| {
        // Names come in the largest file, so they can be missing at first.
        let name = if st.items.get().is_some() { st.item(id) } else { "" };
        row().grow(1.0).flex_basis(0.0).min_w(0.0).items_center().gap(8.0).child(item(id, 40.0))
            .child(label(name, 12.5, 400.0, t.text).grow(1.0).min_w(0.0).wrap().max_lines(2))
    }).collect::<Vec<_>>());
    page = page.child(runes);
    let mut early = row().w_full().gap(28.0);
    if !b.spells.is_empty() { early = early.child(section("Spells", t, spells)) }
    if !b.starter.is_empty() { early = early.child(section("Start", t, items(&b.starter))) }
    if !b.boots.is_empty() { early = early.child(section("Boots", t, items(&b.boots))) }
    page = page.child(early);
    if !b.core.is_empty() { page = page.child(section("Core, in order", t, core).w_full()) }
    // OP.GG also lists core items here, for games that built them later.
    let late = b.late.each_ref().map(|l| l.iter().copied().filter(|i| !b.core.contains(i)).take(3).collect::<Vec<_>>());
    if late.iter().any(|l| !l.is_empty()) {
        // The most built one leads; the others are smaller, not faded, as they are real choices.
        page = page.child(row().w_full().gap(24.0).children(["Fourth", "Fifth", "Sixth"].into_iter().zip(&late).filter(|(_, l)| !l.is_empty())
            .map(|(title, l)| section(title, t, row().items_end().gap(5.0).children(l.iter().enumerate()
                .map(|(i, &id)| item(id, if i == 0 { 36.0 } else { 26.0 })).collect::<Vec<_>>()))).collect::<Vec<_>>()));
    }
    if b.skills.is_empty() { return page }
    page.child(col().w_full().gap(6.0)
        .child(row().gap(8.0).child(label("Skills", 12.0, 500.0, t.text_secondary)).child(label(b.max_order(), 12.0, 600.0, t.text)))
        .child(skills(b, t)))
}

/// One cell a level. The first ability to max stands out from the other two; R is lightest.
fn skills(b: &crate::opgg::Build, t: &Theme) -> El {
    let order = b.max_order();
    row().w_full().gap(3.0).role("img").label(format!("Skill order: {}", b.skills.join(", "))).children(b.skills.iter().map(|k| {
        let (fill, ink) = if k == "R" { (light(), t.bg) } else if order.starts_with(k.as_str()) { (t.indicator, t.text) } else { (t.control_track, t.text_secondary) };
        row().grow(1.0).flex_basis(0.0).h(24.0).radius(5.0).center().fill(fill).child(label(k.clone(), 12.0, 600.0, ink))
    }).collect::<Vec<_>>())
}

/// An on/off setting, saved at once. `named` puts its name beside it.
fn switch(key: &'static str, name: &'static str, on: bool, named: bool, t: &Theme, flip: fn(&mut Settings)) -> El {
    let knob = el().size(12.0, 12.0).radius(6.0).fill(if on { t.bg } else { t.text_secondary });
    let track = row().size(28.0, 16.0).px(2.0).py(2.0).radius(8.0).fill(if on { light() } else { t.control_off });
    let track = if on { track.child(el().grow(1.0)).child(knob) } else { track.child(knob) };
    let e = row().key(key).role("switch").label(name).checked(on).focusable(true).h(28.0).items_center().gap(7.0).cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| {
            flip(&mut s.settings);
            match &s.engine { Some(e) => e.set_settings(s.settings), None => s.settings.save() }
        }).child(track);
    if named { e.child(label(name, 12.5, 500.0, if on { t.text } else { t.text_secondary })) } else { e }
}

/// What happened to the import, what it covers, and doing it by hand.
fn footer(s: &State, t: &Theme) -> El {
    let (v, set) = (&s.view, &s.settings);
    let any = set.runes || set.items || set.spells;
    let (dot, status) = match &v.note {
        Some((fine, n)) => (if *fine { good() } else { bad() }, n.clone()),
        None if v.loading => (t.indicator, "Getting the build".into()),
        None if v.build.is_none() => (t.indicator, "Nothing to import".into()),
        None if !any => (t.indicator, "Importing is off".into()),
        None if v.pick.locked => (t.indicator, "Not imported yet".into()),
        None => (t.indicator, "Imports when you lock in".into()),
    };
    let done = matches!(v.note, Some((true, _)));
    let mut act = row().w_full().items_center().gap(14.0)
        .child(switch("runes", "Runes", set.runes, true, t, |s| s.runes = !s.runes))
        .child(switch("items", "Items", set.items, true, t, |s| s.items = !s.items))
        .child(switch("spells", "Spells", set.spells, true, t, |s| s.spells = !s.spells))
        .child(el().grow(1.0));
    if v.build.is_some() && any {
        // Loud only while there is something left to do.
        let (fill, ink) = if done { (t.control_off, t.text) } else { (light(), t.bg) };
        let name = match v.note { Some((true, _)) => "Import again", Some(_) => "Try again", None => "Import now" };
        act = act.child(row().key("import").role("button").focusable(true).h(34.0).px(14.0).radius(8.0).center().fill(fill).hover_brightness(1.1).cursor(Cursor::Pointer)
            .on_press(|s: &mut State| if let Some(e) = &s.engine { e.import_soon() }).child(label(name, 13.0, 600.0, ink)));
    }
    col().w_full().px(18.0).py(13.0).gap(9.0).fill(t.card).border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
        .child(row().w_full().gap(9.0).child(el().size(8.0, 8.0).radius(4.0).mt(5.0).fill(dot))
            .child(label(status, 13.0, 500.0, t.text).grow(1.0).min_w(0.0).wrap()))
        .child(act)
}

fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}
