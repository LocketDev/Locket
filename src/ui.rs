//! The window: ready, picking, the build, and settings.

use crate::cards::{self, Act, Scene};
use crate::counter::{self, Damage, Page, Reason};
use crate::engine::{Engine, Phase, Rank, Settings, View};
use crate::matchup::{Matchup, Verdict, Versus};
use crate::opgg::Build;
use crate::picks::{Blind, Why};
use crate::scene::{self, Mark};
use crate::statics::{self, Statics};
use crate::styles::{self, Style};
use rune::tok::TextStyle;
use rune::{Align, App, AppSpec, Color, Cursor, Cx, El, Image, ImageCache, Key, KeyEvent, LineCap, Path, Shape, SurfaceFit, TextEdit, Tx, WakeKey, Waker, col, el, row, text, text_input};
use std::collections::HashMap;
use std::sync::{Arc, mpsc};

const LANES: [(&str, &str); 5] = [("top", "Top"), ("jungle", "Jungle"), ("mid", "Mid"), ("adc", "Bot"), ("support", "Support")];
/// Under `FEW_GAMES` a verdict isn't shown; under `TOO_FEW` there are too few games to name.
const FEW_GAMES: i64 = 100;
const TOO_FEW: i64 = 30;
const LATE_SPREAD: f64 = 2.2;
const SAFE_CHANCE: f64 = 0.10;
const RETRY_SECS: [f64; 3] = [5.0, 15.0, 60.0];
/// How many times the lane scenes play before they stand still.
const PLAY_LOOPS: f64 = 3.0;
const RETRY_WAKE: WakeKey = WakeKey::new(1);
const SHARDS: [[i64; 3]; 3] = [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]];
const LEGAL: &str = "hexlite isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.";

// The League client's colours, as in design/ui.html.
fn ground() -> Color { Color::srgb(0x0f1d30) }
fn raised() -> Color { Color::srgb(0x1d2f47) }
fn slot() -> Color { Color::srgb(0x4a607c) }
fn ink() -> Color { Color::srgb(0xf3ead7) }
fn dim() -> Color { Color::srgb(0x98a6b8) }
fn on_c() -> Color { Color::srgb(0xd0ae6c) }
fn on_ink() -> Color { Color::srgb(0x0f1d30) }
fn good() -> Color { Color::srgb(0x5fd38a) }
fn bad() -> Color { Color::srgb(0xff7468) }
fn tree(style: i64) -> Color {
    match style {
        8000 => Color::srgb(0xf0c75e),
        8100 => Color::srgb(0xf0636b),
        8200 => Color::srgb(0xa79bff),
        8300 => Color::srgb(0x5cc8dc),
        8400 => Color::srgb(0x7fd47a),
        _ => ink(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen { Ready, Pick, Build, Settings }

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Delete { #[default] Idle, Confirm, Done(bool) }

struct Retry { done: u8, due: f64 }

pub struct State {
    view: View,
    settings: Settings,
    pub engine: Option<Arc<Engine>>,
    /// Held for its icon, which goes when this drops.
    pub tray: Option<rune::Tray>,
    icons: HashMap<String, Option<Image>>,
    retries: HashMap<String, Retry>,
    cache: Option<ImageCache>,
    waker: Option<Waker>,
    tx: mpsc::Sender<(String, Option<Vec<u8>>)>,
    rx: mpsc::Receiver<(String, Option<Vec<u8>>)>,
    settings_open: bool,
    boot: bool,
    delete: Delete,
    back: bool,
    ask_enemy: bool,
    note_edit: TextEdit,
    note_key: (i64, i64),
    note_seen: String,
    editing_note: bool,
    /// The enemy whose lane scenes are playing, since when, and how far the loop is. None stands still.
    playing: (i64, f64),
    loop_at: Option<f32>,
}

impl State {
    fn new() -> State {
        let (tx, rx) = mpsc::channel();
        let mut s = State {
            view: View::default(), settings: Settings::load(), engine: None, tray: None, icons: HashMap::new(), retries: HashMap::new(), cache: None, waker: None,
            tx, rx, settings_open: false, boot: false, delete: Delete::Idle, back: false, ask_enemy: false,
            note_edit: TextEdit::new(""), note_key: (0, 0), note_seen: String::new(), editing_note: false, playing: (0, 0.0), loop_at: None,
        };
        s.note_key = (0, 0);
        s
    }

    fn screen(&self) -> Screen {
        if self.settings_open { return Screen::Settings }
        let v = &self.view;
        if v.phase == Phase::Select {
            if v.mode == "ranked" && v.pick.champion == 0 { return Screen::Pick }
            if v.pick.champion > 0 && v.statics.is_some() {
                if v.mode == "ranked" && !v.pick.locked && self.back { return Screen::Pick }
                return Screen::Build
            }
        }
        Screen::Ready
    }

    pub fn show(&mut self, v: View) {
        let old_champion = self.view.pick.champion;
        let old_enemy = self.view.advice.versus.as_ref().map(|x| x.enemy.champion).unwrap_or(0);
        let enemy = v.advice.versus.as_ref().map(|x| x.enemy.champion).unwrap_or(0);
        let key = (v.pick.champion, enemy);
        let note = v.advice.note.clone().unwrap_or_default();
        if key != self.note_key {
            self.note_edit.replace_text(&note);
            self.note_key = key;
            self.note_seen = note;
            self.editing_note = false;
        } else if note != self.note_seen {
            if self.note_edit.text == self.note_seen { self.note_edit.replace_text(&note); }
            self.note_seen = note;
        }
        if v.phase != Phase::Select { self.editing_note = false }
        if v.pick.champion != old_champion || v.pick.locked || v.phase != Phase::Select {
            self.back = false;
            self.ask_enemy = false;
        } else if enemy != old_enemy {
            self.ask_enemy = false;
        }
        self.view = v;
        self.load_icons();
    }

    fn open_settings(&mut self) {
        self.settings_open = true;
        self.boot = crate::win::starts_with_windows();
        self.delete = Delete::Idle;
    }

    fn done_settings(&mut self) {
        self.settings_open = false;
        self.delete = Delete::Idle;
        self.load_icons();
    }

    fn push_settings(&mut self) {
        match &self.engine { Some(e) => e.set_settings(self.settings), None => self.settings.save() }
    }

    fn save_note(&mut self) {
        let text = self.note_edit.text.clone();
        if text == self.note_seen { return }
        self.note_seen = text.clone();
        if let Some(e) = &self.engine { e.set_note(&text) }
    }

    fn choose_enemy(&mut self, champion: i64) {
        self.ask_enemy = false;
        if let Some(e) = &self.engine { e.set_enemy(champion) }
    }

    fn apply_page(&mut self, page: Option<Page>) {
        (self.view.page, self.view.style) = (page.clone(), None);
        if let Some(e) = &self.engine { e.set_page(page) }
        self.load_icons();
    }

    fn apply_style(&mut self, style: Option<Style>) {
        (self.view.page, self.view.style) = (None, style.clone());
        if let Some(e) = &self.engine { e.set_style(style) }
        self.load_icons();
    }

    fn choose_page_slot(&mut self, slot: usize) -> bool {
        let ways = ways(&self.view);
        if !ways.is_empty() {
            let Some((style, _)) = slot.checked_sub(1).and_then(|i| ways.get(i)) else { return false };
            self.apply_style(style.clone());
            return true
        }
        let alt = alt_pages(&self.view);
        let page = match slot {
            1 => None,
            n if n >= 2 && n - 2 < alt.len() => Some(alt[n - 2].clone()),
            _ => return false,
        };
        self.apply_page(page);
        true
    }

    /// Load the icons this screen needs and doesn't have, off the UI thread.
    fn load_icons(&mut self) {
        let (Some(st), Some(waker)) = (&self.view.statics, &self.waker) else { return };
        let v = &self.view;
        let mut want: Vec<String> = Vec::new();
        match self.screen() {
            Screen::Settings => return,
            Screen::Ready => if v.phase == Phase::Idle {
                for (c, _, _) in v.ready.iter().take(10) { add_champ(st, &mut want, *c) }
            },
            Screen::Pick => {
                if let Some(e) = &v.advice.versus { add_champ(st, &mut want, e.enemy.champion) }
                for &c in &v.advice.enemies { add_champ(st, &mut want, c) }
                for b in &v.advice.bans { add_champ(st, &mut want, b.champion) }
                for (choice, _) in &v.advice.choices {
                    add_champ(st, &mut want, choice.champion);
                    if let Some(b) = &choice.blind { for &f in &b.fears { add_champ(st, &mut want, f) } }
                }
            }
            Screen::Build => {
                add_champ(st, &mut want, v.pick.champion);
                if let Some(e) = &v.advice.versus { add_champ(st, &mut want, e.enemy.champion) }
                if let Some(x) = v.advice.late { add_champ(st, &mut want, x) }
                if let Some(b) = v.build.as_deref() { add_build_icons(st, &mut want, b) }
                if let Some(b) = v.shown() { add_build_icons(st, &mut want, &b) }
                if let Some(part) = v.shown().and_then(|b| first_part(st, &b)) { want.push(st.item_icon(part)) }
                for &c in &v.advice.enemies { add_champ(st, &mut want, c) }
                for &c in &v.advice.team.healers { add_champ(st, &mut want, c) }
                for &(c, _, _) in &v.advice.bench { add_champ(st, &mut want, c) }
                if let Some(e) = &v.advice.versus {
                    for cue in cards::card(e.enemy.champion) { if let Some(path) = st.ability(e.enemy.champion, cue.key) { want.push(path) } }
                }
                for p in &v.advice.pages { if let Some(&k) = p.primary.first() { if let Some(icon) = st.rune_icon(k) { want.push(icon) } } }
                for w in &v.advice.styles {
                    want.extend(w.page.as_ref().and_then(|p| st.rune_icon(*p.primary.first()?)));
                    want.extend(w.core.first().map(|&i| st.item_icon(i)));
                }
                for g in &v.advice.good { want.push(st.item_icon(g.item)) }
            }
        }
        want.retain(|p| !self.icons.contains_key(p));
        want.sort();
        want.dedup();
        if want.is_empty() { return }
        // Headless snapshots take one frame: cached icons are decoded before it, new ones stay placeholders.
        let headless = rune::is_headless();
        let mut later = Vec::new();
        for p in want {
            if headless {
                let file = statics::dir().join("icons").join(p.replace(['/', '\\', ':'], "_"));
                if let Ok(bytes) = std::fs::read(&file) {
                    if let Some(cache) = &self.cache {
                        let image = cache.load_scaled(bytes, 76.0, 2.0);
                        let _ = image.wait();
                        self.icons.insert(p, Some(image));
                        continue;
                    }
                }
            }
            self.icons.insert(p.clone(), None);
            later.push(p);
        }
        if later.is_empty() { return }
        let web = self.engine.as_ref().map_or_else(statics::web, |e| e.web().clone());
        for part in later.chunks(later.len().div_ceil(4)) {
            spawn_icons(part.to_vec(), web.clone(), self.tx.clone(), waker.clone());
        }
    }
}

fn spawn_icons(part: Vec<String>, web: ureq::Agent, tx: mpsc::Sender<(String, Option<Vec<u8>>)>, waker: Waker) {
    std::thread::spawn(move || {
        for p in part {
            let bytes = statics::icon(&web, &p);
            let _ = tx.send((p, bytes));
            waker();
        }
    });
}

/// Arm one wake for the next icon retry, or disarm it when none is waiting.
fn arm_icon_retry(retries: &HashMap<String, Retry>, tx: &mut Tx) {
    match retries.values().filter(|r| r.due.is_finite()).map(|r| r.due).min_by(f64::total_cmp) {
        Some(due) => tx.wake_at_key(RETRY_WAKE, due),
        None => tx.cancel_wake(RETRY_WAKE),
    }
}

fn add_champ(st: &Statics, want: &mut Vec<String>, id: i64) { if let Some(p) = st.champion_icon(id) { want.push(p) } }

fn add_build_icons(st: &Statics, want: &mut Vec<String>, b: &Build) {
    want.extend(b.primary.iter().chain(&b.secondary).filter_map(|&r| st.rune_icon(r)));
    want.extend(b.shards.iter().map(|&s| shard(s).0.to_string()));
    want.extend(b.spells.iter().filter_map(|&s| st.spell_icon(s)));
    want.extend(b.starter.iter().chain(&b.boots).chain(&b.core).chain(b.late.iter().flatten()).map(|&i| st.item_icon(i)));
}

/// The two ways to play, each with what choosing it sets: `None` for the one the popular build already is.
fn ways(v: &View) -> Vec<(Option<Style>, Style)> {
    let (Some(b), all) = (v.build.as_deref(), &v.advice.styles) else { return vec![] };
    let usual = styles::popular(all, b.primary.first().copied().unwrap_or(0), &b.core);
    all.iter().enumerate().map(|(i, s)| ((Some(i) != usual).then(|| s.clone()), s.clone())).collect()
}

fn alt_pages(v: &View) -> Vec<Page> {
    let Some(b) = v.build.as_deref() else { return vec![] };
    let mut seen = vec![(b.primary.first().copied().unwrap_or(0), b.sub_style)];
    let mut out = Vec::new();
    for p in &v.advice.pages {
        let k = (p.primary.first().copied().unwrap_or(0), p.sub_style);
        if seen.contains(&k) { continue }
        seen.push(k);
        out.push(p.clone());
        if out.len() == 2 { break }
    }
    out
}

fn setup(s: &mut State, waker: Waker) {
    s.cache = Some(ImageCache::new(waker.clone()));
    s.waker = Some(waker);
    s.load_icons();
}

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok((path, bytes)) = s.rx.try_recv() {
        match bytes {
            Some(bytes) => {
                if let Some(cache) = &s.cache {
                    s.icons.insert(path.clone(), Some(cache.load_scaled(bytes, 76.0, 2.0)));
                    changed = true;
                }
                s.retries.remove(&path);
            }
            None => {
                let done = s.retries.get(&path).map_or(0, |r| r.done);
                if (done as usize) < RETRY_SECS.len() {
                    s.retries.insert(path, Retry { done: done + 1, due: clock + RETRY_SECS[done as usize] });
                } else {
                    s.retries.remove(&path);
                }
            }
        }
    }
    let due: Vec<String> = s.retries.iter().filter(|(_, r)| r.due <= clock).map(|(p, _)| p.clone()).collect();
    if !due.is_empty() {
        for p in &due { if let Some(r) = s.retries.get_mut(p) { r.due = f64::INFINITY } }
        let web = s.engine.as_ref().map_or_else(statics::web, |e| e.web().clone());
        if let Some(waker) = s.waker.clone() {
            for p in due { spawn_icons(vec![p], web.clone(), s.tx.clone(), waker.clone()) }
        }
    }
    arm_icon_retry(&s.retries, tx);
    play(s, clock, tx) || changed
}

/// Moves the lane scenes for a few loops when a new enemy shows up, then leaves them still.
fn play(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let enemy = s.view.advice.versus.as_ref().map_or(0, |v| v.enemy.champion);
    if enemy != s.playing.0 { s.playing = (enemy, clock) }
    let since = clock - s.playing.1;
    let moving = enemy > 0 && s.screen() == Screen::Build && tx.window_visible() && since < PLAY_LOOPS * scene::SECONDS as f64;
    let next = moving.then(|| (since as f32 / scene::SECONDS).fract());
    if moving { tx.wake_after(std::time::Duration::from_millis(50)) }
    let changed = next != s.loop_at;
    s.loop_at = next;
    changed
}

fn key(s: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    if s.screen() != Screen::Build || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt { return false }
    let Key::Text(t) = &ev.key else { return false };
    let n = match t.as_str() { "1" => 1, "2" => 2, "3" => 3, _ => return false };
    s.choose_page_slot(n)
}

pub fn app() -> App<State> {
    App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(key),
        min_size: Some((420.0, 420.0)),
        #[cfg(feature = "dev")]
        scenes: &[
            ("ready", demo::ready),
            ("waiting", demo::waiting),
            ("settings", demo::settings),
            ("bans", demo::bans),
            ("pick-unknown", demo::pick_unknown),
            ("pick", demo::pick),
            ("pick-maybe", demo::pick_maybe),
            ("build", demo::build),
            ("build-late", demo::build_late),
            ("build-few-games", demo::build_few_games),
            ("build-loading", demo::build_loading),
            ("build-failed", demo::build_failed),
            ("build-old", demo::build_old),
            ("build-aram", demo::build_aram),
            ("build-styles", demo::build_styles),
            ("long-names", demo::long_names),
        ],
        ..AppSpec::new("hexlite", (440.0, 690.0), State::new, view)
    })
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

fn label(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { text(s.into()).font(TextStyle::new(size, weight)).color(color) }

fn pic(s: &State, path: Option<String>, size: f32, radius: f32) -> El {
    let e = el().size(size, size).radius(radius);
    match path.and_then(|p| s.icons.get(&p)).and_then(Option::as_ref) {
        Some(i) => e.pixels_fit(i.pixels(), SurfaceFit::Fill),
        None => e.fill(Color::WHITE.alpha(0.06)),
    }
}

fn icon(s: &State, path: Option<String>, name: &str, size: f32, radius: f32) -> El {
    pic(s, path, size, radius).role("img").label(name.to_string()).help(name.to_string())
}

fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

fn won_text(games: i64, wins: i64) -> String {
    format!("{:.1}% won, {} games", 100.0 * wins as f64 / games.max(1) as f64, thousands(games))
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    match s.screen() {
        Screen::Settings => settings_screen(s),
        Screen::Ready => ready(s),
        Screen::Pick => pick(s),
        Screen::Build => {
            let body = col().key("body").w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(build(s));
            col().w_full().h_full().fill(ground()).child(body)
        }
    }
}

fn topbar() -> El { row().w_full().items_center().justify_end().child(gear_button()) }

fn circle_path(cx: f32, cy: f32, r: f32) -> Path {
    let mut p = Path::new();
    for i in 0..24 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        let (sin, cos) = a.sin_cos();
        let pt = [cx + cos * r, cy + sin * r];
        p = if i == 0 { p.move_to(pt) } else { p.line_to(pt) };
    }
    p.close()
}

fn gear_shape() -> Shape {
    let c = dim();
    Shape::new()
        .line([4.0, 7.0], [13.0, 7.0], 2.0, LineCap::Round, c)
        .line([19.0, 7.0], [20.0, 7.0], 2.0, LineCap::Round, c)
        .line([4.0, 17.0], [5.0, 17.0], 2.0, LineCap::Round, c)
        .line([11.0, 17.0], [20.0, 17.0], 2.0, LineCap::Round, c)
        .stroke_path(&circle_path(16.0, 7.0, 3.0), 2.0, LineCap::Round, c)
        .stroke_path(&circle_path(8.0, 17.0, 3.0), 2.0, LineCap::Round, c)
}

fn gear_button() -> El {
    row().key("settings").role("button").label("Settings").help("Settings").focusable(true).focus_ring(2.0, 2.0, on_c()).size(28.0, 28.0).center().cursor(Cursor::Pointer).hover_brightness(1.3)
        .on_press(|s: &mut State| s.open_settings())
        .child(el().size(24.0, 24.0).shape(gear_shape()))
}

fn back_button() -> El {
    let c = dim();
    let shape = Shape::new().line([14.0, 5.0], [7.0, 12.0], 2.2, LineCap::Round, c).line([7.0, 12.0], [14.0, 19.0], 2.2, LineCap::Round, c);
    row().key("back").role("button").label("Back").help("Back to picks").focusable(true).focus_ring(2.0, 2.0, on_c()).size(28.0, 28.0).center().cursor(Cursor::Pointer).hover_brightness(1.3)
        .on_press(|s: &mut State| { s.back = true; s.load_icons(); })
        .child(el().size(24.0, 24.0).shape(shape))
}

fn pool_icon(s: &State, st: &Statics, champion: i64, blind: Option<&Blind>) -> El {
    let name = st.champion(champion);
    let late = blind.is_some_and(|b| b.spread >= LATE_SPREAD);
    let early = !late && blind.is_some_and(|b| b.chance < SAFE_CHANCE);
    let mut glyph = pic(s, st.champion_icon(champion), 52.0, 5.0).role("img").label(name.to_string()).help(name.to_string());
    if late { glyph = glyph.help_row("Better picked late") } else if early { glyph = glyph.help_row("Safe to pick early") }
    let mut b = el().size(52.0, 52.0).child(glyph);
    if late { b = b.child(el().size(10.0, 10.0).radius(5.0).fill(on_c()).border(2.0, ground()).absolute(40.0, 40.0)) }
    b
}

fn ready(s: &State) -> El {
    let v = &s.view;
    let title = match v.phase { Phase::NoClient => "Waiting for League", Phase::Game => "In game", _ => "Ready" };
    let mut content = col().w_full().grow(1.0).items_center().justify_center().gap(18.0).child(label(title, 21.0, 600.0, ink()));
    if v.phase == Phase::Idle && !v.ready.is_empty() {
        if let Some(st) = &v.statics {
            let icons = row().w_full().flex_wrap().justify_center().gaps(10.0, 8.0)
                .children(v.ready.iter().take(10).map(|(c, _, blind)| pool_icon(s, st, *c, blind.as_ref())).collect::<Vec<_>>());
            content = content.child(icons);
        }
    }
    if let Some((false, note)) = &v.note {
        content = content.child(label(no_source(note), 13.0, 500.0, bad()).wrap().w_full().align(Align::Center));
    }
    col().w_full().h_full().fill(ground()).px(20.0).py(18.0).gap(18.0).child(topbar()).child(content)
}

fn settings_screen(s: &State) -> El {
    let set = &s.settings;
    let done = row().key("done").role("button").label("Done").focusable(true).focus_ring(2.0, 2.0, on_c()).h(32.0).px(8.0).radius(5.0).items_center().cursor(Cursor::Pointer).hover_fill(raised())
        .on_press(|s: &mut State| s.done_settings()).child(label("Done", 15.0, 500.0, dim()));
    let head = row().w_full().items_center().child(label("Settings", 21.0, 600.0, ink())).child(el().grow(1.0)).child(done);
    let heading = |t: &'static str| label(t, 15.0, 500.0, dim());
    let body = col().w_full().px(20.0).pt(18.0).pb(10.0).gap(18.0)
        .child(head)
        .child(col().w_full().gap(2.0).child(heading("Put into League"))
            .child(switch_el("runes", "Runes", set.runes, |s| { s.settings.runes = !s.settings.runes; s.push_settings() }))
            .child(switch_el("items", "Items", set.items, |s| { s.settings.items = !s.settings.items; s.push_settings() }))
            .child(switch_el("spells", "Spells", set.spells, |s| { s.settings.spells = !s.settings.spells; s.push_settings() })))
        .child(col().w_full().gap(8.0).child(heading("Builds from"))
            .child(row().gap(6.0)
                .child(rank_button(s, Rank::Emerald, "Emerald+"))
                .child(rank_button(s, Rank::Mine, "My rank"))
                .child(rank_button(s, Rank::All, "All ranks"))))
        .child(col().w_full().gap(2.0)
            .child(switch_el("popup", "Open in champ select", set.popup, |s| { s.settings.popup = !s.settings.popup; s.push_settings() }))
            .child(switch_el("show", "Show in game", set.show, |s| { s.settings.show = !s.settings.show; s.push_settings() }))
            .child(switch_el("windows", "Start with Windows", s.boot, |s| { let want = !s.boot; if crate::win::start_with_windows(want) { s.boot = want } })))
        .child(delete_button(s));
    col().w_full().h_full().fill(ground())
        .child(col().key("body").w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(body))
        .child(col().w_full().px(20.0).pb(18.0).child(label(LEGAL, 14.0, 500.0, dim()).wrap().w_full()))
}

fn switch_el(key: &'static str, name: &'static str, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    let knob = el().size(14.0, 14.0).radius(7.0).fill(if on { on_ink() } else { dim() });
    let track = row().size(36.0, 20.0).px(3.0).py(3.0).radius(10.0).items_center().fill(if on { on_c() } else { raised() });
    let track = if on { track.justify_end().child(knob) } else { track.justify_start().child(knob) };
    row().key(key).role("switch").label(name).checked(on).focusable(true).focus_ring(2.0, 2.0, on_c()).w_full().h(36.0).items_center().gap(12.0).cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| press(s))
        .child(label(name, 15.0, 500.0, ink()).grow(1.0))
        .child(track)
}

fn rank_button(s: &State, rank: Rank, name: &'static str) -> El {
    let on = s.settings.rank == rank;
    let e = row().key(name).role("button").label(name).a11y_selected(on).focusable(true).focus_ring(2.0, 2.0, on_c()).h(32.0).px(12.0).radius(5.0).items_center().cursor(Cursor::Pointer)
        .fill(if on { on_c() } else { raised() })
        .on_press(move |s: &mut State| if s.settings.rank != rank { s.settings.rank = rank; s.push_settings() })
        .child(label(name, 15.0, 500.0, if on { on_ink() } else { dim() }));
    if on { e } else { e.hover_fill(raised().mix(slot(), 0.45)) }
}

fn delete_button(s: &State) -> El {
    let (text, colour) = match s.delete {
        Delete::Idle => ("Delete my history", dim()),
        Delete::Confirm => ("Really delete?", bad()),
        Delete::Done(true) => ("Deleted", good()),
        Delete::Done(false) => ("Couldn't delete", bad()),
    };
    row().key("delete-history").role("button").label(text).focusable(true).focus_ring(2.0, 2.0, on_c()).w_full().h(36.0).px(12.0).radius(5.0).items_center().cursor(Cursor::Pointer)
        .fill(raised()).hover_fill(raised().mix(slot(), 0.45))
        .on_press(|s: &mut State| {
            let next = match s.delete {
                Delete::Idle => Delete::Confirm,
                Delete::Confirm => Delete::Done(s.engine.as_ref().is_some_and(|e| e.forget())),
                Delete::Done(_) => Delete::Idle,
            };
            s.delete = next;
        })
        .child(label(text, 15.0, 500.0, colour))
}

fn lane_switch(s: &State) -> Option<El> {
    let v = &s.view;
    if v.mode != "ranked" || !v.pick.position.is_empty() { return None }
    let lane = if v.position.is_empty() { v.pick.position.as_str() } else { v.position.as_str() };
    Some(row().key("lanes").w_full().px(3.0).py(3.0).radius(8.0).fill(raised()).children(LANES.map(|(id, name)| {
        let on = lane == id;
        let e = row().key(id).role("button").label(name).a11y_selected(on).focusable(true).focus_ring(2.0, 2.0, on_c()).grow(1.0).flex_basis(0.0).h(28.0).radius(6.0).center().cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| { if let Some(e) = &s.engine { e.set_position(id) } else { s.view.position = id.into() } });
        let e = if on { e.fill(on_c()) } else { e.hover_fill(raised().mix(slot(), 0.45)) };
        e.child(label(name, 12.5, 500.0, if on { on_ink() } else { dim() }))
    })))
}

fn guess_button(s: &State, st: &Statics, versus: &Versus, size: f32) -> El {
    let enemy = &versus.enemy;
    let name = st.champion(enemy.champion);
    let mut inner = el().size(size, size).child(pic(s, st.champion_icon(enemy.champion), size, 5.0));
    if !enemy.likely {
        inner = inner.child(el().absolute(0.0, 0.0).size(size, size).radius(5.0).border(2.0, on_c()).border_dash(4.0, 3.0));
        inner = inner.child(row().absolute(size - 15.0, -7.0).size(22.0, 22.0).radius(11.0).center().fill(on_c()).child(label("?", 13.0, 600.0, on_ink())));
    }
    let b = row().key("enemy-guess").role("button").label("Change lane opponent").description(name.to_string()).focusable(true).focus_ring(2.0, 2.0, on_c()).size(size, size).cursor(Cursor::Pointer).hover_brightness(1.12)
        .on_press(|s: &mut State| s.ask_enemy = !s.ask_enemy)
        .child(inner);
    match versus.tip.as_deref().filter(|t| !t.is_empty()) {
        Some(tip) => b.help(tip.to_string()),
        None => b.help(name.to_string()).help_row("Not your lane? Click to change"),
    }
}

fn five_row(s: &State, st: &Statics, enemies: &[i64], current: Option<i64>) -> El {
    row().w_full().items_center().gap(10.0)
        .child(label("Your lane?", 15.0, 500.0, dim()))
        .children(enemies.iter().map(|&c| {
            let name = st.champion(c);
            let on = current == Some(c);
            let e = row().key(format!("enemy-{c}")).role("button").label(name.to_string()).help(name.to_string()).focusable(true).focus_ring(2.0, 2.0, on_c()).size(40.0, 40.0).radius(6.0).center().cursor(Cursor::Pointer)
                .opacity(if on { 1.0 } else { 0.55 }).hover_brightness(1.25)
                .on_press(move |s: &mut State| s.choose_enemy(c))
                .child(pic(s, st.champion_icon(c), 40.0, 5.0));
            if on { e.outline(2.0, 2.0, on_c()) } else { e }
        }).collect::<Vec<_>>())
}

fn one_decimal(x: f64) -> String {
    let s = format!("{x:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

fn ban_row(s: &State, st: &Statics) -> El {
    row().w_full().items_center().gap(10.0).child(label("Ban", 13.0, 500.0, dim()))
        .children(s.view.advice.bans.iter().take(3).map(|b| {
            let name = st.champion(b.champion);
            let e = icon(s, st.champion_icon(b.champion), name, 36.0, 5.0);
            match &b.why {
                Why::BeatYou { lost, games } => e.help(format!("Beat you {lost} of {games}")),
                Why::HardFor(c) => e.help(format!("Hard for {}, and common", st.champion(*c))),
                Why::KillsYou { deaths, usual } | Why::GanksYou { deaths, usual } => {
                    let title = if matches!(b.why, Why::KillsYou { .. }) { "Kills you early" } else { "Ganks you early" };
                    e.help(title).help_row(format!("{} early deaths a game, usually {}", one_decimal(*deaths), one_decimal(*usual)))
                }
            }
        }).collect::<Vec<_>>())
}

fn pick(s: &State) -> El {
    let v = &s.view;
    let advice = &v.advice;
    let Some(st) = v.statics.as_deref() else { return pick_empty(s) };
    if advice.choices.is_empty() { return pick_empty(s) }
    let enemy = advice.versus.as_ref();
    let mut content = col().w_full().px(20.0).py(18.0).gap(14.0).child(topbar());
    if let Some(ls) = lane_switch(s) { content = content.child(ls) }
    if advice.banning && !advice.bans.is_empty() { content = content.child(ban_row(s, st)) }
    let show_five = (s.ask_enemy || enemy.is_some_and(|e| !e.enemy.likely)) && !advice.enemies.is_empty();
    if show_five { content = content.child(five_row(s, st, &advice.enemies, enemy.map(|e| e.enemy.champion))) }
    content = content.child(pick_table(s, st));
    col().w_full().h_full().fill(ground()).child(col().key("body").w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(content))
}

fn pick_empty(_s: &State) -> El {
    col().w_full().h_full().fill(ground()).px(20.0).py(18.0).gap(18.0)
        .child(topbar())
        .child(col().w_full().grow(1.0).items_center().justify_center().child(label("Pick a champion", 21.0, 600.0, ink())))
}

fn pick_table(s: &State, st: &Statics) -> El {
    let v = &s.view;
    let advice = &v.advice;
    let enemy = advice.versus.as_ref();
    let enemy_now = enemy.map(|e| e.enemy.champion);
    let mut table = col().w_full().gap(14.0);
    let header = row().w_full().items_center().gap(12.0)
        .child(el().w(76.0))
        .child(row().grow(1.0).flex_basis(0.0).min_w(0.0).justify_center().items_center().child(label("You", 18.0, 600.0, ink())))
        .child(match enemy {
            Some(e) => row().grow(1.0).flex_basis(0.0).min_w(0.0).justify_center().items_center().child(guess_button(s, st, e, 52.0)),
            None => row().grow(1.0).flex_basis(0.0).min_w(0.0).justify_center().items_center().child(label("Avoid", 18.0, 600.0, bad())),
        });
    table = table.child(header);
    for (i, (choice, record)) in advice.choices.iter().take(3).enumerate() {
        let name = st.champion(choice.champion);
        let size = if i == 0 { 76.0 } else { 60.0 };
        let mut champ = icon(s, st.champion_icon(choice.champion), name, size, 5.0);
        if i == 0 { champ = champ.outline(3.0, 3.0, on_c()) }
        let you = if record.wins + record.losses > 0 {
            let total = record.wins + record.losses;
            let foe = enemy_now.map(|c| st.champion(c)).unwrap_or("");
            label(format!("{}–{}", record.wins, record.losses), 18.0, 600.0, ink()).help(format!("You won {} of {} against {}", record.wins, total, foe))
        } else { el() };
        let foe_cell = if enemy.is_some() {
            verdict_block(choice.matchup, 18.0, false)
        } else {
            let fears: Vec<El> = choice.blind.as_ref().map(|b| b.fears.iter().take(2).map(|&f| icon(s, st.champion_icon(f), st.champion(f), 34.0, 5.0)).collect()).unwrap_or_default();
            row().gap(5.0).items_center().children(fears)
        };
        table = table.child(row().w_full().items_center().gap(12.0)
            .child(row().w(76.0).items_center().justify_center().child(champ))
            .child(row().grow(1.0).flex_basis(0.0).min_w(0.0).items_center().justify_center().child(you))
            .child(row().grow(1.0).flex_basis(0.0).min_w(0.0).items_center().justify_center().child(foe_cell)));
    }
    table
}

fn verdict_block(m: Option<Matchup>, word_size: f32, left: bool) -> El {
    let c = || if left { col().items_start() } else { col().items_center() };
    let Some(m) = m else {
        return c().child(label("Too few games", 15.0, 500.0, dim()));
    };
    if m.games < TOO_FEW { return c().child(label("Too few games", 15.0, 500.0, dim())) }
    if m.games < FEW_GAMES {
        return c().gap(2.0).help(won_text(m.games, m.wins))
            .child(label("Few games", word_size.min(20.0), 600.0, dim()))
            .child(label(format!("{} games", thousands(m.games)), 14.0, 500.0, dim()));
    }
    let (word, colour) = match m.verdict {
        Some(Verdict::Good) => ("Good", good()),
        Some(Verdict::Hard) => ("Hard", bad()),
        _ => ("Even", ink()),
    };
    let mut block = c().gap(2.0).help(won_text(m.games, m.wins));
    if m.unsure() {
        block = block.help_row("Mostly from how strong the two champions are")
            .border(1.0, on_c()).border_dash(3.0, 2.0).radius(4.0).px(6.0).py(2.0);
    }
    block.child(label(word, word_size, 600.0, colour)).child(label(format!("{} games", thousands(m.games)), 14.0, 500.0, dim()))
}

fn counter_word(r: Reason) -> &'static str {
    match r { Reason::Armour => "Armour", Reason::MagicResist => "MR", Reason::AntiHeal => "Anti-heal" }
}

fn page_buttons(s: &State, st: &Statics) -> Option<El> {
    let v = &s.view;
    let b = v.build.as_deref()?;
    let ways = ways(v);
    if !ways.is_empty() {
        let key = |w: &Style| w.page.as_ref().and_then(|p| p.primary.first().copied()).unwrap_or(0);
        let same = key(&ways[0].1) == key(&ways[1].1);
        let list = ways.into_iter().enumerate().map(|(i, (set, way))| {
            let path = if same { way.core.first().map(|&i| st.item_icon(i)) } else { st.rune_icon(key(&way)) };
            choice_button(s, &format!("page-{i}"), path, way.name, v.style.as_ref().map(|x| x.name) == set.as_ref().map(|x| x.name), move |s| s.apply_style(set.clone()))
        }).collect::<Vec<_>>();
        return Some(row().gap(4.0).children(list))
    }
    let &own = b.primary.first()?;
    let own_name = st.runes.get(&own).map_or("", |r| r.0.as_str());
    let mut list = vec![page_button(s, st, "page-0", own, own_name, (b.rune_games, b.rune_wins), v.page.is_none(), None)];
    for (i, p) in alt_pages(v).into_iter().enumerate() {
        let key = p.primary.first().copied().unwrap_or(0);
        let name = st.runes.get(&key).map_or("", |r| r.0.as_str());
        let selected = v.page.as_ref().is_some_and(|cur| cur.primary.first() == p.primary.first() && cur.sub_style == p.sub_style);
        list.push(page_button(s, st, &format!("page-{}", i + 1), key, name, (p.games, p.wins), selected, Some(p)));
    }
    Some(row().gap(4.0).children(list))
}

fn page_button(s: &State, st: &Statics, key: &str, keystone: i64, name: &str, stats: (i64, i64), selected: bool, page: Option<Page>) -> El {
    let (games, wins) = stats;
    choice_button(s, key, st.rune_icon(keystone), name, selected, move |s| s.apply_page(page.clone()))
        .help_row(if games > 0 { won_text(games, wins) } else { "No games".into() })
}

fn choice_button(s: &State, key: &str, path: Option<String>, name: &str, selected: bool, press: impl Fn(&mut State) + 'static) -> El {
    let mut e = row().key(key.to_string()).role("button").label(name.to_string()).help(name.to_string()).focusable(true).focus_ring(2.0, 2.0, on_c()).size(30.0, 30.0).radius(15.0).center().cursor(Cursor::Pointer)
        .opacity(if selected { 1.0 } else { 0.45 }).hover_brightness(1.35)
        .on_press(move |s: &mut State| press(s))
        .child(pic(s, path, 24.0, 12.0));
    if selected { e = e.outline(2.0, 0.0, on_c()) }
    e
}

fn first_part(st: &Statics, b: &Build) -> Option<i64> {
    let core = *b.core.first()?;
    st.parts(core).iter().copied().reduce(|best, id| if st.gold(id).unwrap_or(0) > st.gold(best).unwrap_or(0) { id } else { best })
}

fn enemy_faces(s: &State, want: Damage) -> Vec<i64> {
    s.view.advice.enemies.iter().copied().filter(|&c| match (counter::damage(c), want) {
        (Some(Damage::Physical), Damage::Physical) | (Some(Damage::Mixed), Damage::Physical) => true,
        (Some(Damage::Magic), Damage::Magic) | (Some(Damage::Mixed), Damage::Magic) => true,
        _ => false,
    }).take(3).collect()
}

fn reason_faces(s: &State, reason: Reason) -> Vec<i64> {
    match reason {
        Reason::Armour => enemy_faces(s, Damage::Physical),
        Reason::MagicResist => enemy_faces(s, Damage::Magic),
        Reason::AntiHeal => s.view.advice.team.healers.iter().copied().take(3).collect(),
    }
}

fn shop_col(s: &State, st: &Statics, id: i64, word: String, hover: Option<String>, faces: Vec<i64>, face_size: f32) -> El {
    let mut img = icon(s, Some(st.item_icon(id)), st.item(id), 50.0, 5.0);
    if let Some(h) = hover { img = img.help_row(h) }
    let price = st.gold(id).map(thousands).unwrap_or_default();
    let faces = row().h(22.0).gap(3.0).children(faces.iter().map(|&c| icon(s, st.champion_icon(c), st.champion(c), face_size, face_size / 2.0)).collect::<Vec<_>>());
    let caption = row().h(18.0).items_center().justify_center().child(label(word, 14.0, 500.0, dim()).max_lines(1));
    col().grow(1.0).flex_basis(0.0).min_w(0.0).items_center().gap(3.0).child(img).child(label(price, 18.0, 600.0, ink())).child(caption).child(faces)
}

fn items_section(s: &State, st: &Statics, b: &Build, enemy: Option<&Versus>) -> Option<El> {
    let v = &s.view;
    let item = |id: i64, size: f32| icon(s, Some(st.item_icon(id)), st.item(id), size, size / 5.5);
    let part = first_part(st, b);
    let goods: Vec<_> = if enemy.is_some() { v.advice.good.iter().take(3).collect() } else { vec![] };
    let count = b.starter.first().is_some() as usize + part.is_some() as usize + b.boots.first().is_some() as usize + goods.len();
    let face_size = if count >= 6 { 16.0 } else { 20.0 };
    let mut cols: Vec<El> = Vec::new();
    if let Some(&id) = b.starter.first() { cols.push(shop_col(s, st, id, "Start".into(), None, vec![], face_size)) }
    if let Some(part) = part {
        let core = b.core[0];
        cols.push(shop_col(s, st, part, "First trip".into(), Some(format!("Turns into {}", st.item(core))), vec![], face_size));
    }
    if let Some(&id) = b.boots.first() {
        let (word, faces) = match id {
            3047 => ("Weakens", enemy_faces(s, Damage::Physical)),
            3111 => ("Weakens", enemy_faces(s, Damage::Magic)),
            _ => ("Boots", vec![]),
        };
        cols.push(shop_col(s, st, id, word.into(), None, faces, face_size));
    }
    if let Some(e) = enemy {
        let enemy_name = st.champion(e.enemy.champion);
        for g in goods {
            let word = g.reason.map(counter_word).map(str::to_string).unwrap_or_else(|| format!("Into {enemy_name}"));
            let extra = if v.advice.compared { format!("Bought more into {}: {} games", enemy_name, thousands(g.games)) } else { format!("Often bought into {}", enemy_name) };
            let faces = g.reason.map(|r| reason_faces(s, r)).unwrap_or_default();
            cols.push(shop_col(s, st, g.item, word, Some(extra), faces, face_size));
        }
    }
    let late = b.late.each_ref().map(|l| l.iter().copied().filter(|i| !b.core.contains(i) && !b.boots.contains(i)).take(2).collect::<Vec<_>>());
    if cols.is_empty() && b.core.is_empty() && late.iter().all(Vec::is_empty) { return None }
    let mut out = col().w_full().gap(12.0);
    if !cols.is_empty() { out = out.child(row().w_full().items_start().gap(6.0).children(cols)) }
    if !b.core.is_empty() || late.iter().any(|l| !l.is_empty()) {
        let mut r = row().w_full().items_start().justify_between();
        if !b.core.is_empty() {
            let icons = row().gap(5.0).children(b.core.iter().take(3).map(|&id| item(id, 36.0)).collect::<Vec<_>>());
            r = r.child(col().gap(6.0).child(label("Build", 12.0, 500.0, dim())).child(icons));
        }
        for (title, list) in ["Fourth", "Fifth", "Sixth"].into_iter().zip(&late).filter(|(_, l)| !l.is_empty()) {
            let icons = row().items_end().gap(5.0).children(list.iter().enumerate().map(|(i, &id)| item(id, if i == 0 { 36.0 } else { 26.0 })).collect::<Vec<_>>());
            r = r.child(col().gap(6.0).child(label(title, 12.0, 500.0, dim())).child(icons));
        }
        out = out.child(r);
    }
    Some(out)
}

fn bottom_row(s: &State, st: &Statics, b: Option<&Build>, back: bool) -> El {
    let mut r = row().w_full().items_center().gap(10.0);
    if let Some(b) = b {
        let order = if b.skills.is_empty() { String::new() } else { b.max_order() };
        let spells: Vec<El> = b.spells.iter().map(|&id| icon(s, st.spell_icon(id), st.spells.get(&id).map_or("", |x| &x.0), 34.0, 5.0)).collect();
        let letters: Vec<&str> = order.split(" > ").filter(|x| !x.is_empty()).collect();
        if !spells.is_empty() { r = r.child(row().gap(6.0).children(spells)) }
        r = r.child(el().grow(1.0));
        if !letters.is_empty() {
            let caps = row().gap(4.0).children(letters.iter().enumerate().map(|(i, k)| {
                row().size(24.0, 24.0).radius(4.0).center().fill(if i == 0 { on_c() } else { raised() }).child(label(*k, 13.0, 600.0, if i == 0 { on_ink() } else { dim() }))
            }).collect::<Vec<_>>());
            r = r.child(caps.help(format!("Max order: {}", order)));
        }
    } else {
        r = r.child(el().grow(1.0));
    }
    if back { r = r.child(back_button()) }
    r.child(gear_button())
}

fn bench_row(s: &State, st: &Statics, entries: &[(i64, i64, f64)], my: i64) -> Option<El> {
    if entries.len() < 2 { return None }
    let items = entries.iter().map(|&(c, games, share)| {
        let name = st.champion(c);
        let mut img = pic(s, st.champion_icon(c), 40.0, 5.0).role("img").label(name.to_string()).help(name.to_string()).help_row(format!("{} games", thousands(games)));
        if c == my { img = img.outline(2.0, 2.5, on_c()) }
        col().items_center().gap(6.0).child(img).child(label(format!("{:.0}%", share * 100.0), 13.0, 500.0, dim()))
    }).collect::<Vec<_>>();
    Some(row().w_full().items_start().flex_wrap().gaps(8.0, 10.0).children(items))
}

fn note_field(s: &State) -> El {
    let field = text_input(&s.note_edit, TextStyle::new(13.0, 500.0))
        .key("note").grow(1.0).min_w(0.0).single_line().max_len(140)
        .color(ink()).placeholder("Your note", dim()).caret(on_c(), on_c().alpha(0.25)).label("Your note")
        .on_edit(|s: &mut State| &mut s.note_edit)
        .on_submit(|s: &mut State, _tx: &mut Tx| { s.save_note(); s.editing_note = false })
        .on_focus_lost(|s: &mut State, _tx: &mut Tx| { s.save_note(); s.editing_note = false });
    row().w_full().h(32.0).px(8.0).radius(5.0).fill(raised()).items_center().child(field)
}

fn note_line(note: &str) -> El {
    row().w_full().px(8.0).py(6.0).radius(5.0).fill(raised()).child(label(note.to_string(), 13.0, 500.0, ink()).wrap().w_full().max_lines(2).help(note.to_string()))
}

fn pencil_button() -> El {
    let c = dim();
    let body = vec![[4.0, 18.0], [6.0, 14.5], [15.5, 5.0], [17.5, 7.0], [8.0, 16.5]];
    let shape = Shape::new()
        .stroke_with(body, true, 2.0, LineCap::Round, c)
        .line([12.5, 7.5], [14.5, 9.5], 2.0, LineCap::Round, c);
    row().key("edit-note").role("button").label("Edit note").help("Edit note").focusable(true).focus_ring(2.0, 2.0, on_c()).size(22.0, 22.0).center().cursor(Cursor::Pointer).hover_brightness(1.3)
        .on_press(|s: &mut State, tx: &mut Tx| { s.editing_note = true; tx.focus("note", false) })
        .child(el().size(22.0, 22.0).shape(shape))
}

/// What a cue looks like in the lane: the same drawing the game panel uses.
fn stage(s: &State, st: &Statics, enemy: i64, what: Scene) -> El {
    let token = |champion: i64, x: f32, y: f32, edge: Color, alpha: f32| {
        let z = scene::TOKEN;
        pic(s, st.champion_icon(champion), z, z / 2.0).outline(3.0, 0.0, edge).opacity(alpha).absolute(x - z / 2.0, y - z / 2.0)
    };
    let mut out = el().size(scene::WIDTH, scene::HEIGHT);
    for mark in scene::marks(what, s.loop_at.unwrap_or(scene::still(what))) {
        out = match mark {
            Mark::Foe { x, y, ring, alpha } => {
                if ring > 0.01 {
                    let z = scene::TOKEN + 6.0 + ring * 2.0;
                    out = out.child(el().absolute(x - z / 2.0, y - z / 2.0).size(z, z).radius(z / 2.0).fill(Color::srgb(0xf0c75e)));
                }
                out.child(token(enemy, x, y, bad(), alpha))
            }
            Mark::Me { x, y, act, glow } => out.child(token(s.view.pick.champion, x, y, if act == Act::In { good() } else { bad() }.alpha(glow), 1.0)),
            Mark::Hook { x, y, width, alpha } => {
                let (c, left) = (bad().alpha(alpha), x - width);
                let barb = vec![[left + 5.0, y - 5.0], [left, y - 4.0], [left - 2.0, y], [left, y + 4.0], [left + 5.0, y + 5.0]];
                let shape = Shape::new().line([left, y], [x, y], 4.0, LineCap::Round, c).stroke_with(barb, false, 3.5, LineCap::Round, c);
                out.child(el().absolute(0.0, 0.0).size(scene::WIDTH, scene::HEIGHT).shape(shape))
            }
            Mark::Dot { x, y, alpha } => out.child(el().absolute(x - 5.5, y - 5.5).size(11.0, 11.0).radius(5.5).fill(bad().alpha(alpha))),
            Mark::Meter { x, y, full } => out.child(el().absolute(x - 23.0, y - 4.0).size(46.0, 8.0).radius(4.0).fill(ground()))
                .child(el().absolute(x - 23.0, y - 4.0).size(46.0 * full, 8.0).radius(4.0).fill(bad())),
        };
    }
    out
}

/// The lane cues: one or two boxes, each with its scene.
fn lane_cues(s: &State, st: &Statics, champion: i64) -> Option<El> {
    let cues = cards::card(champion);
    if cues.is_empty() { return None }
    let boxes = cues.iter().map(|cue| {
        let path = st.ability(champion, cue.key);
        let loaded = path.as_ref().and_then(|p| s.icons.get(p)).and_then(Option::as_ref).is_some();
        let glyph = match path.filter(|_| loaded) {
            Some(path) => pic(s, Some(path), 24.0, 4.0).role("img").label(format!("{} {}", cue.key, cue.when)),
            None => row().size(24.0, 24.0).radius(4.0).center().fill(raised().mix(slot(), 0.35)).child(label(cue.key.to_string(), 13.0, 600.0, ink())),
        };
        let (act, colour) = match cue.act { Act::In => ("Go in", good()), Act::Out => ("Leave", bad()) };
        let say = row().w_full().items_center().gap(7.0).px(10.0).pt(7.0).pb(8.0)
            .child(glyph)
            .child(label(cue.when, 15.0, 500.0, ink()).grow(1.0).min_w(0.0))
            .child(label(act, 18.0, 600.0, colour));
        let b = col().grow(1.0).flex_basis(0.0).min_w(0.0).radius(6.0).fill(raised()).clip_rounded(6.0).items_center().child(stage(s, st, champion, cue.scene)).child(say);
        if cue.why.is_empty() { b } else { b.help(cue.why.to_string()) }
    }).collect::<Vec<_>>();
    Some(row().w_full().items_start().gap(12.0).children(boxes))
}

fn no_source(msg: &str) -> String { msg.replace("OP.GG", "the server") }

fn old_age(msg: &str) -> Option<String> {
    let start = msg.find("Build saved ")? + "Build saved ".len();
    let rest = &msg[start..];
    let end = rest.find(", patch").or_else(|| rest.find('.')).unwrap_or(rest.len());
    let ago = rest[..end].trim();
    Some(ago.strip_suffix(" ago").map_or_else(|| ago.to_string(), |s| format!("{s} old")))
}

/// Trouble in the header: a build's age when it couldn't be refreshed, else a failed import.
fn trouble(s: &State) -> Option<El> {
    let (fine, msg) = s.view.note.as_ref()?;
    if let Some(age) = old_age(msg) {
        return Some(label(age, 15.0, 500.0, dim()).help("Saved build").help_row(no_source(msg)));
    }
    if *fine { return None }
    let low = msg.to_ascii_lowercase();
    let full = (low.contains("rune page") || low.contains("page slot") || low.contains("pages are in use")) && (low.contains("in use") || low.contains("full"));
    Some(label(if full { "Rune pages full" } else { "Import failed" }, 15.0, 500.0, bad()).help(no_source(msg)))
}

#[derive(Clone)]
struct Slot { name: String, icon: Option<String> }

struct MapRow { slots: Vec<Slot>, at: Option<usize>, cy: f32, h: f32, z: f32, shard: bool }

/// Folder name in the icon path -> tree id. Three rune icons sit under another tree's folder in Riot's files.
fn rune_style(icon: &str, id: i64) -> Option<i64> {
    if let Some(s) = match id { 8410 => Some(8300), 8299 => Some(8000), 8242 => Some(8400), _ => None } { return Some(s) }
    let folder = icon.strip_prefix("perk-images/Styles/")?.split('/').next()?;
    match folder { "Precision" => Some(8000), "Domination" => Some(8100), "Sorcery" => Some(8200), "Inspiration" => Some(8300), "Resolve" => Some(8400), _ => None }
}

fn tree_ids(st: &Statics, style: i64, row: usize) -> Vec<i64> {
    let mut ids: Vec<i64> = st.runes.iter().filter(|(id, r)| r.2 == row && rune_style(&r.1, **id) == Some(style)).map(|(id, _)| *id).collect();
    ids.sort_unstable();
    ids
}

fn tree_slots(st: &Statics, style: i64, row: usize, chosen: &[i64]) -> (Vec<Slot>, Option<usize>) {
    let mut ids = tree_ids(st, style, row);
    let hit = chosen.iter().copied().find(|id| st.runes.get(id).is_some_and(|r| r.2 == row));
    if let Some(id) = hit && !ids.contains(&id) { ids.push(id); ids.sort_unstable() }
    let at = hit.and_then(|id| ids.iter().position(|&x| x == id));
    let slots = ids.into_iter().map(|id| {
        let (name, icon) = st.runes.get(&id).map_or((String::new(), None), |r| (r.0.clone(), st.rune_icon(id)));
        Slot { name, icon }
    }).collect();
    (slots, at)
}

fn shard_slots(row: usize, chosen: &[i64]) -> (Vec<Slot>, Option<usize>) {
    let mut ids = SHARDS[row].to_vec();
    let hit = chosen.get(row).copied();
    if let Some(id) = hit && !ids.contains(&id) { ids.push(id) }
    let at = hit.and_then(|id| ids.iter().position(|&x| x == id));
    let slots = ids.into_iter().map(|id| { let (path, name) = shard(id); Slot { name: name.into(), icon: Some(path.into()) } }).collect();
    (slots, at)
}

fn hex_points(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    (0..6).map(|i| { let a = i as f32 * std::f32::consts::PI / 3.0; [x + r * a.sin(), y - r * a.cos()] }).collect()
}

fn map_box(s: &State, rows: &[MapRow], width: f32, height: f32, line: Option<Color>) -> El {
    let mut shape = Shape::new();
    if let Some(colour) = line {
        let pts: Vec<[f32; 2]> = rows.iter().filter_map(|r| r.at.map(|i| {
            let n = r.slots.len().max(1) as f32;
            [(i as f32 + 0.5) * width / n, r.cy]
        })).collect();
        if pts.len() >= 2 { shape = shape.stroke(pts, 3.0, colour) }
    }
    for r in rows {
        let n = r.slots.len().max(1) as f32;
        for i in 0..r.slots.len() {
            if Some(i) == r.at { continue }
            let x = (i as f32 + 0.5) * width / n;
            shape = shape.stroke_with(hex_points(x, r.cy, if r.shard { 3.0 } else { 4.5 }), true, 1.5, LineCap::Round, slot());
        }
    }
    let mut map = el().size(width, height).child(el().absolute(0.0, 0.0).size(width, height).shape(shape));
    for r in rows {
        let n = r.slots.len().max(1) as f32;
        for (i, slot) in r.slots.iter().enumerate() {
            let x = (i as f32 + 0.5) * width / n;
            if Some(i) == r.at {
                map = map.child(icon(s, slot.icon.clone(), &slot.name, r.z, r.z / 2.0).absolute(x - r.z / 2.0, r.cy - r.z / 2.0));
            } else {
                map = map.child(el().absolute(x - 10.0, r.cy - 12.0).size(20.0, 24.0).help(slot.name.clone()));
            }
        }
    }
    map
}

fn board(s: &State, st: &Statics, b: &Build) -> El {
    let mut primary = Vec::new();
    let mut y = 0.0;
    for (i, &row) in [0usize, 1, 2, 3].iter().enumerate() {
        let (slots, at) = tree_slots(st, b.primary_style, row, &b.primary);
        let (h, z) = if i == 0 { (50.0, 42.0) } else { (38.0, 32.0) };
        primary.push(MapRow { slots, at, cy: y + h / 2.0, h, z, shard: false });
        y += h;
    }
    let primary_h = y;
    let mut secondary = Vec::new();
    let mut y2 = 0.0;
    for &row in &[1usize, 2, 3] {
        let (slots, at) = tree_slots(st, b.sub_style, row, &b.secondary);
        secondary.push(MapRow { slots, at, cy: y2 + 18.0, h: 36.0, z: 30.0, shard: false });
        y2 += 36.0;
    }
    let secondary_h = y2;
    let mut shards = Vec::new();
    let mut y3 = 0.0;
    for row in 0..3 {
        let (slots, at) = shard_slots(row, &b.shards);
        shards.push(MapRow { slots, at, cy: y3 + 9.0, h: 18.0, z: 17.0, shard: true });
        y3 += 18.0;
    }
    let names = primary.iter().map(|r| {
        let name = r.at.map(|i| r.slots[i].name.clone()).unwrap_or_default();
        if name.is_empty() { row().w_full().h(r.h) } else {
            let big = r.h > 40.0;
            row().w_full().h(r.h).items_center().child(label(name, if big { 18.0 } else { 15.0 }, if big { 600.0 } else { 500.0 }, ink()).wrap().w_full().max_lines(2))
        }
    }).collect::<Vec<_>>();
    let left = row().items_start().gap(10.0).grow(2.2).flex_basis(0.0).min_w(0.0)
        .child(map_box(s, &primary, 112.0, primary_h, Some(tree(b.primary_style))))
        .child(col().grow(1.0).min_w(0.0).children(names));
    let right = col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(6.0)
        .child(map_box(s, &secondary, 76.0, secondary_h, Some(tree(b.sub_style))))
        .child(map_box(s, &shards, 76.0, y3, None));
    row().w_full().items_start().gap(12.0).child(left).child(right)
}

fn build(s: &State) -> El {
    let v = &s.view;
    let Some(st) = v.statics.as_deref() else { return ready(s) };
    let my = v.pick.champion;
    let my_name = st.champion(my);
    let enemy = v.advice.versus.as_ref();
    let shown = v.shown();
    let mut info = col().items_start().gap(2.0);
    if enemy.is_none() { info = info.max_w(150.0); }
    if let Some(e) = enemy {
        info = info.child(verdict_block(e.matchup, 34.0, true));
        let rec = v.advice.record;
        if rec.wins + rec.losses > 0 {
            let foe = st.champion(e.enemy.champion);
            info = info.child(label(format!("You {}–{}", rec.wins, rec.losses), 14.0, 500.0, dim()).help(format!("You won {} of {} against {}", rec.wins, rec.wins + rec.losses, foe)));
        }
    } else {
        let lane = if v.position.is_empty() { v.pick.position.as_str() } else { v.position.as_str() };
        let text_now = if v.mode == "ranked" {
            LANES.iter().find(|l| l.0 == lane).map_or("Finding its main lane".to_string(), |l| l.1.to_string())
        } else {
            match v.mode.as_str() { "aram" => "ARAM".into(), "urf" => "URF".into(), "nexus_blitz" => "Nexus Blitz".into(), _ => "No builds for this game mode".into() }
        };
        let mut area = col().items_start().child(label(text_now, 24.0, 600.0, ink()).wrap().w_full().max_lines(2));
        if let Some(b) = shown.as_ref() {
            let games = format!("{} games", thousands(b.rune_games));
            area = area.help(if b.rank.is_empty() { games } else { format!("{games} · {}", b.rank) });
        }
        info = info.child(area);
    }
    let mut right = row().items_start().gap(4.0).child(info);
    if enemy.is_some() { right = right.child(pencil_button()) }
    let mut head = row().w_full().items_center().gap(4.0).child(icon(s, st.champion_icon(my), my_name, 58.0, 5.0));
    if let Some(e) = enemy { head = head.child(guess_button(s, st, e, 58.0)) }
    head = head.child(el().w(4.0)).child(right).child(el().grow(1.0));
    if let Some(t) = trouble(s) { head = head.child(t) } else if let Some(pages) = page_buttons(s, st) { head = head.child(pages) }
    let mut header = col().w_full().gap(10.0).child(head);
    let show_five = (s.ask_enemy || enemy.is_some_and(|e| !e.enemy.likely)) && !v.advice.enemies.is_empty();
    if show_five { header = header.child(five_row(s, st, &v.advice.enemies, enemy.map(|e| e.enemy.champion))) }
    if let Some(x) = v.advice.late {
        let x_name = st.champion(x);
        let line = format!("{my_name} depends on the matchup. {x_name} is safer to pick early");
        header = header.child(row().items_center().gap(8.0).help(line)
            .child(pic(s, st.champion_icon(x), 24.0, 5.0).role("img").label(x_name.to_string()))
            .child(label("Better late", 13.0, 500.0, dim())));
    }
    if let Some(ls) = lane_switch(s) { header = header.child(ls) }
    if enemy.is_some() {
        if s.editing_note { header = header.child(note_field(s)) }
        else if let Some(note) = v.advice.note.as_deref().filter(|n| !n.is_empty()) { header = header.child(note_line(note)) }
    }
    let can_back = v.mode == "ranked" && !v.pick.locked && v.pick.champion > 0;
    let mut content = col().w_full().px(20.0).py(14.0).gap(12.0).child(header);
    if let Some(bench) = bench_row(s, st, &v.advice.bench, my) { content = content.child(bench) }
    if let Some(e) = enemy { if let Some(cues) = lane_cues(s, st, e.enemy.champion) { content = content.child(cues) } }
    let Some(b) = shown.as_ref() else {
        if v.loading { for h in [168.0, 64.0, 34.0] { content = content.child(el().w_full().h(h).radius(8.0).fill(raised())) } }
        return content.child(bottom_row(s, st, None, can_back));
    };
    content = content.child(board(s, st, b));
    if let Some(items) = items_section(s, st, b, enemy) { content = content.child(items) }
    content.child(bottom_row(s, st, Some(b), can_back))
}

#[cfg(feature = "dev")]
mod demo {
    use super::*;
    use crate::counter::{Good, Page, Reason};
    use crate::draft::Laner;
    use crate::engine::Advice;
    use crate::history::Record;
    use crate::lcu::Pick;
    use crate::picks::{Ban, Blind, Choice};

    const AHRI: i64 = 103;
    const ZED: i64 = 238;
    const YASUO: i64 = 157;
    const SYNDRA: i64 = 134;
    const KATARINA: i64 = 55;
    const SORAKA: i64 = 16;
    const DARIUS: i64 = 122;

    fn defaults() -> Settings { Settings { runes: true, items: true, spells: true, popup: true, rank: Rank::Emerald, show: false, live: false } }
    fn statics() -> Arc<Statics> { let st = Statics::load(&statics::web()).unwrap(); st.load_items(&statics::web()); Arc::new(st) }
    fn p(champion: i64, locked: bool, position: &str) -> Pick { Pick { champion, locked, position: position.into(), spells: (4, 14) } }
    fn skills() -> Vec<String> { "QEWQQRQEQERWWEE".chars().map(String::from).collect() }

    fn ahri_build() -> Build {
        Build {
            position: "mid".into(), primary_style: 8200, sub_style: 8100, primary: vec![8229, 8226, 8210, 8237], secondary: vec![8139, 8106],
            shards: vec![5008, 5008, 5001], rune_games: 32980, rune_wins: 16124, spells: vec![4, 14], starter: vec![1056, 2003], boots: vec![3047],
            core: vec![6655, 4645, 3157], late: [vec![3089, 3135, 3111], vec![3047, 3156, 3065], vec![2503]], skills: skills(), rank: "Emerald+".into(),
            ..Default::default()
        }
    }

    fn yasuo_build() -> Build {
        Build {
            position: "mid".into(), primary_style: 8000, sub_style: 8400, primary: vec![8010, 9111, 9105, 8299], secondary: vec![8453, 8473],
            shards: vec![5008, 5008, 5001], rune_games: 18240, rune_wins: 9010, spells: vec![4, 14], starter: vec![1055, 2003], boots: vec![3047],
            core: vec![6692, 6610, 6333], late: [vec![6333, 3053, 3156], vec![3026, 2517, 3065], vec![3026]], skills: skills(), rank: "Emerald+".into(),
            ..Default::default()
        }
    }

    fn ahri_pages() -> Vec<Page> {
        vec![
            Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001], games: 1180, wins: 590 },
            Page { primary_style: 8300, sub_style: 8000, primary: vec![8351, 8304, 8352, 8347], secondary: vec![9111, 8014], shards: vec![5008, 5008, 5001], games: 420, wins: 210 },
        ]
    }

    fn ahri_advice() -> Advice {
        let enemies = vec![DARIUS, ZED, KATARINA];
        Advice {
            versus: Some(Versus {
                enemy: Laner { champion: DARIUS, likely: true }, partner: None,
                matchup: Some(Matchup::new(4119, 2104, Some(0.513), Some(0.490))),
                tip: Some("Save Charm until Darius uses his pull.".into()),
            }),
            team: counter::team(&enemies),
            enemies,
            pages: ahri_pages(),
            good: vec![
                Good { item: 3157, games: 5045, reason: Some(Reason::Armour) },
                Good { item: 3165, games: 2230, reason: Some(Reason::AntiHeal) },
            ],
            compared: true,
            record: Record { wins: 3, losses: 1 },
            note: Some("Respect level 6".into()),
            ..Advice::default()
        }
    }

    fn blind(chance: f64, spread: f64, fears: Vec<i64>) -> Option<Blind> { Some(Blind { chance, spread, fears }) }

    pub(super) fn ready(s: &mut State) {
        s.settings = defaults();
        let pool = vec![
            (AHRI, "mid".into(), blind(0.05, 1.2, vec![ZED])),
            (YASUO, "mid".into(), blind(0.42, 2.6, vec![SYNDRA, KATARINA])),
            (SYNDRA, "mid".into(), blind(0.18, 1.5, vec![YASUO])),
            (KATARINA, "mid".into(), blind(0.07, 1.3, vec![ZED])),
            (SORAKA, "support".into(), None),
            (ZED, "mid".into(), blind(0.11, 1.7, vec![AHRI])),
            (266, "top".into(), blind(0.04, 1.4, vec![122])),
        ];
        s.show(View { phase: Phase::Idle, statics: Some(statics()), ready: Arc::new(pool), ..View::default() });
    }

    pub(super) fn waiting(s: &mut State) {
        s.settings = defaults();
        s.show(View { phase: Phase::NoClient, ..View::default() });
    }

    pub(super) fn settings(s: &mut State) {
        s.settings = defaults();
        s.settings_open = true;
        s.boot = false;
        s.delete = Delete::Idle;
        s.show(View { phase: Phase::Idle, ..View::default() });
    }

    pub(super) fn bans(s: &mut State) {
        s.settings = defaults();
        let choices = vec![
            (Choice { champion: AHRI, matchup: None, blind: blind(0.05, 1.2, vec![ZED, KATARINA]) }, Record::default()),
            (Choice { champion: YASUO, matchup: None, blind: blind(0.42, 2.6, vec![SYNDRA]) }, Record::default()),
            (Choice { champion: SYNDRA, matchup: None, blind: blind(0.15, 1.5, vec![YASUO, ZED]) }, Record::default()),
        ];
        let advice = Advice {
            choices, banning: true,
            bans: vec![
                Ban { champion: KATARINA, why: Why::BeatYou { lost: 3, games: 4 } },
                Ban { champion: YASUO, why: Why::HardFor(YASUO) },
                Ban { champion: SYNDRA, why: Why::HardFor(AHRI) },
            ],
            ..Advice::default()
        };
        s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
    }

    pub(super) fn pick_unknown(s: &mut State) {
        s.settings = defaults();
        let choices = vec![
            (Choice { champion: AHRI, matchup: None, blind: blind(0.05, 1.2, vec![ZED, KATARINA]) }, Record::default()),
            (Choice { champion: YASUO, matchup: None, blind: blind(0.42, 2.6, vec![SYNDRA, ZED]) }, Record::default()),
            (Choice { champion: SYNDRA, matchup: None, blind: blind(0.15, 1.5, vec![YASUO]) }, Record::default()),
        ];
        let advice = Advice { choices, ..Advice::default() };
        s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, ""), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
    }

    pub(super) fn pick(s: &mut State) {
        s.settings = defaults();
        let choices = vec![
            (Choice { champion: AHRI, matchup: Some(Matchup::new(1089, 600, None, None)), blind: None }, Record { wins: 3, losses: 1 }),
            (Choice { champion: YASUO, matchup: Some(Matchup::new(612, 250, None, None)), blind: None }, Record::default()),
            (Choice { champion: SYNDRA, matchup: Some(Matchup::new(68, 36, None, None)), blind: None }, Record::default()),
        ];
        let advice = Advice {
            versus: Some(Versus {
                enemy: Laner { champion: ZED, likely: true }, partner: None,
                matchup: Some(Matchup::new(4119, 2104, Some(0.513), Some(0.490))),
                tip: Some("Save Charm until Zed uses Living Shadow.".into()),
            }),
            enemies: vec![ZED, KATARINA, SORAKA],
            choices,
            ..Advice::default()
        };
        s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
    }

    pub(super) fn pick_maybe(s: &mut State) {
        s.settings = defaults();
        let even = Matchup::new(176, 77, Some(0.5136), Some(0.5080));
        let choices = vec![
            (Choice { champion: AHRI, matchup: Some(even), blind: None }, Record { wins: 2, losses: 0 }),
            (Choice { champion: YASUO, matchup: Some(Matchup::new(1800, 1000, None, None)), blind: None }, Record::default()),
            (Choice { champion: SYNDRA, matchup: Some(Matchup::new(24, 12, None, None)), blind: None }, Record::default()),
        ];
        let advice = Advice {
            versus: Some(Versus { enemy: Laner { champion: SYNDRA, likely: false }, partner: None, matchup: Some(even), tip: None }),
            enemies: vec![SYNDRA, ZED, KATARINA],
            choices,
            ..Advice::default()
        };
        s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
    }

    pub(super) fn build(s: &mut State) {
        s.settings = defaults();
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
            build: Some(Arc::new(ahri_build())), advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_late(s: &mut State) {
        s.settings = defaults();
        let advice = Advice { late: Some(AHRI), ..Advice::default() };
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(YASUO, false, "mid"),
            build: Some(Arc::new(yasuo_build())), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
        });
    }

    /// Red Kayn chosen over the popular Blue.
    pub(super) fn build_styles(s: &mut State) {
        s.settings = defaults();
        let page = |primary_style, sub_style, primary: [i64; 4], secondary: [i64; 2]| Some(Page { primary_style, sub_style, primary: primary.into(), secondary: secondary.into(), shards: vec![5008, 5008, 5001], games: 900, wins: 450 });
        let blue = Style { name: "Blue", page: page(8100, 8300, [8128, 8143, 8140, 8105], [8304, 8347]), core: vec![6699, 6696, 3814], boots: vec![3158], late: [vec![6694, 6695], vec![3026], vec![3142]] };
        let red = Style { name: "Red", page: page(8000, 8200, [8010, 9111, 9105, 8299], [8234, 8236]), core: vec![6692, 3071, 6333], boots: vec![3047], late: [vec![3065, 2517], vec![3026], vec![3161]] };
        let build = Build { position: "jungle".into(), primary_style: 8100, sub_style: 8300, primary: vec![8128, 8143, 8140, 8105], core: vec![6699, 3071, 6696], boots: vec![3158], spells: vec![4, 11], starter: vec![1102], ..ahri_build() };
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "jungle".into(), pick: p(141, true, "jungle"),
            build: Some(Arc::new(build)), style: Some(red.clone()), advice: Arc::new(Advice { styles: vec![blue, red], ..Advice::default() }), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_few_games(s: &mut State) {
        s.settings = defaults();
        let mut b = ahri_build();
        b.rune_games = 41;
        b.rune_wins = 24;
        let mut advice = ahri_advice();
        advice.pages.clear();
        advice.good.clear();
        advice.note = None;
        advice.record = Record::default();
        if let Some(v) = advice.versus.as_mut() { v.matchup = Some(Matchup::new(61, 30, None, None)) }
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
            build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_loading(s: &mut State) {
        s.settings = defaults();
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, false, "mid"),
            loading: true, statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_failed(s: &mut State) {
        s.settings = defaults();
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
            build: Some(Arc::new(ahri_build())), note: Some((false, "All your rune pages are in use. Delete one and hexlite will use that slot from then on.".into())),
            advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_old(s: &mut State) {
        s.settings = defaults();
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
            build: Some(Arc::new(ahri_build())), note: Some((false, "Couldn't refresh the build. Build saved 2 days ago, patch 16.23".into())),
            advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn build_aram(s: &mut State) {
        s.settings = defaults();
        let mut b = ahri_build();
        b.rank.clear();
        b.rune_games = 18320;
        b.rune_wins = 9650;
        b.overall = Some((66384, 0.53));
        let advice = Advice { bench: vec![(SYNDRA, 66384, 0.53), (AHRI, 51200, 0.51), (SORAKA, 48210, 0.50), (KATARINA, 22100, 0.48)], ..Advice::default() };
        s.show(View {
            phase: Phase::Select, mode: "aram".into(), position: "mid".into(), pick: p(SYNDRA, true, ""),
            build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
        });
    }

    pub(super) fn long_names(s: &mut State) {
        s.settings = defaults();
        let b = Build {
            position: "mid".into(), primary_style: 8300, sub_style: 8400, primary: vec![8360, 8306, 8352, 8410], secondary: vec![8429, 8242],
            shards: vec![5008, 5008, 5001], rune_games: 123456, rune_wins: 60000, spells: vec![4, 14], starter: vec![1056, 2003], boots: vec![3047, 3111],
            core: vec![3157, 3165, 3089], late: [vec![3135, 3118, 3036], vec![3065, 3156], vec![]], skills: skills(), rank: "Emerald+".into(),
            ..Default::default()
        };
        let advice = Advice {
            versus: Some(Versus {
                enemy: Laner { champion: SORAKA, likely: true }, partner: None,
                matchup: Some(Matchup::new(312, 140, None, None)),
                tip: Some("Stand apart from your wave.".into()),
            }),
            team: counter::team(&[SORAKA]),
            enemies: vec![SORAKA],
            pages: vec![Page { primary_style: 8300, sub_style: 8400, primary: vec![8351, 8304, 8352, 8347], secondary: vec![8429, 8242], shards: vec![5008, 5008, 5001], games: 820, wins: 410 }],
            good: vec![
                Good { item: 3157, games: 5045, reason: Some(Reason::Armour) },
                Good { item: 3111, games: 890, reason: Some(Reason::MagicResist) },
                Good { item: 3165, games: 2230, reason: Some(Reason::AntiHeal) },
            ],
            compared: true,
            record: Record { wins: 12, losses: 3 },
            note: Some("Respect level 6 and her silence".into()),
            ..Advice::default()
        };
        s.show(View {
            phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
            build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_build_age_reads_short() {
        assert_eq!(old_age("Couldn't refresh. Build saved 2 days ago, patch 16.23").as_deref(), Some("2 days old"));
        assert_eq!(old_age("Build saved 1 hour ago, patch 16.24").as_deref(), Some("1 hour old"));
        assert_eq!(old_age("All your rune pages are in use. Delete one."), None);
    }

    #[test]
    fn ban_deaths_keep_a_decimal_only_when_needed() {
        assert_eq!(one_decimal(2.0), "2");
        assert_eq!(one_decimal(0.5), "0.5");
        assert_eq!(one_decimal(1.26), "1.3");
    }

    #[test]
    fn rune_tree_comes_from_the_icon_folder_with_riot_misfiles_fixed() {
        assert_eq!(rune_style("perk-images/Styles/Domination/Electrocute/Electrocute.png", 8112), Some(8100));
        assert_eq!(rune_style("perk-images/Styles/7201_Precision.png", 8000), None);
        assert_eq!(rune_style("perk-images/Styles/Sorcery/LastStand/LastStand.png", 8299), Some(8000));
        assert_eq!(rune_style("perk-images/Styles/Resolve/ApproachVelocity/ApproachVelocity.png", 8410), Some(8300));
        assert_eq!(rune_style("perk-images/Styles/Sorcery/Unflinching/Unflinching.png", 8242), Some(8400));
    }

    #[test]
    fn failed_icons_wait_five_then_fifteen_then_sixty_seconds() {
        assert_eq!(RETRY_SECS, [5.0, 15.0, 60.0]);
    }
}
