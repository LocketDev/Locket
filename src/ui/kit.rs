//! What every screen is made of: colours, text, icons and buttons.

use super::State;
use rune::tok::{self, TextStyle, Theme};
use rune::{Color, Cursor, El, Shape, SurfaceFit, LineCap, Path, col, el, row, text};

pub const LANES: [(&str, &str); 5] = [("top", "Top"), ("jungle", "Jungle"), ("mid", "Mid"), ("adc", "Bot"), ("support", "Support")];
pub fn lane_name(lane: &str) -> &'static str { LANES.iter().find(|l| l.0 == lane).map_or("", |l| l.1) }

/// How much room there is. A small window is one column, half a screen two, a full one three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Room { Small, Half, Full }

impl Room {
    pub fn of(width: f32) -> Room { if width < 760.0 { Room::Small } else if width < 1180.0 { Room::Half } else { Room::Full } }

    /// Bigger windows are for looking from further away, so everything grows until the screen fills them.
    /// A `light` screen has less on it than the build, so it can grow more.
    pub fn zoom(self, w: f32, h: f32, light: bool) -> f32 {
        let (fits_w, fits_h) = match (self, light) { (Room::Small, _) => return 1.0, (Room::Half, false) => (780.0, 780.0), (Room::Full, false) => (1240.0, 640.0), (Room::Half, true) => (780.0, 680.0), (Room::Full, true) => (1060.0, 620.0) };
        ((w / fits_w).min(h / fits_h).clamp(1.0, 1.8) * 20.0 + 0.01).floor() / 20.0 // A hair more, so 1.19999 stays 1.2.
    }
}

pub fn theme() -> Theme { tok::theme(true) }
pub fn ink() -> Color { theme().text }
pub fn dim() -> Color { theme().text_secondary }
pub fn card() -> Color { theme().card }
pub fn track() -> Color { theme().control_track }
pub fn good() -> Color { rune::oklch(0.78, 0.13, 152.0) }
pub fn bad() -> Color { rune::oklch(0.74, 0.15, 32.0) }
/// The light fill of whatever is chosen.
pub fn light() -> Color { rune::oklch(0.90, 0.005, 265.0) }

/// A rune tree's own colour, as in the League client. Nothing else in the window uses these.
pub fn tree(style: i64) -> Color {
    match style {
        8100 => rune::oklch(0.72, 0.15, 22.0),
        8200 => rune::oklch(0.76, 0.11, 285.0),
        8300 => rune::oklch(0.79, 0.09, 205.0),
        8400 => rune::oklch(0.79, 0.12, 145.0),
        _ => rune::oklch(0.82, 0.10, 85.0),
    }
}

pub fn label(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { text(s.into()).font(TextStyle::new(size, weight)).color(color) }
pub fn title(s: impl Into<String>) -> El { label(s, 13.0, 500.0, dim()) }
/// Text that takes the room left in a row and ends in "…" when that's too little.
pub fn fill_line(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El { label(s, size, weight, color).grow(1.0).min_w(0.0).max_lines(1) }

pub fn section(name: impl Into<String>, body: El) -> El { col().gap(6.0).child(title(name)).child(body) }

pub fn pic(s: &State, path: Option<String>, size: f32, radius: f32) -> El {
    let e = el().size(size, size).radius(radius);
    match path.and_then(|p| s.image(p)) {
        Some(i) => e.pixels_fit(i.pixels(), SurfaceFit::Fill),
        None => e.fill(Color::WHITE.alpha(0.06)),
    }
}

pub fn icon(s: &State, path: Option<String>, name: &str, size: f32, radius: f32) -> El {
    pic(s, path, size, radius).role("img").label(name.to_string()).help(name.to_string())
}

/// A champion's face.
pub fn face(s: &State, champion: i64, size: f32) -> El {
    let Some(st) = &s.view.statics else { return el().size(size, size) };
    icon(s, st.champion_icon(champion), st.champion(champion), size, size / 5.5)
}

pub fn thousands(n: i64) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

/// Something to press: the hand, the focus ring and its name for screen readers.
pub fn button(e: El, key: impl Into<String>, name: impl Into<String>) -> El {
    e.key(key.into()).role("button").label(name.into()).focusable(true).focus_ring(2.0, 2.0, light()).cursor(Cursor::Pointer)
}

/// A few choices side by side, one of them on.
pub fn tabs(key: &'static str, items: &[(&'static str, &'static str)], on: &str, press: fn(&mut State, &'static str)) -> El {
    let t = theme();
    row().key(key).w_full().px(3.0).py(3.0).radius(8.0).fill(t.control_track).children(items.iter().map(|&(id, name)| {
        let e = button(row(), id, name).a11y_selected(on == id).grow(1.0).flex_basis(0.0).h(28.0).radius(6.0).center().on_press(move |s: &mut State| press(s, id));
        let e = if on == id { e.fill(t.indicator) } else { e.hover_fill(t.control_off) };
        e.child(label(name, 14.0, 500.0, if on == id { t.text } else { t.text_secondary }))
    }).collect::<Vec<_>>())
}

pub fn text_button(key: &'static str, name: &'static str, press: impl Fn(&mut State) + 'static) -> El {
    let t = theme();
    button(row(), key, name).h(30.0).px(12.0).radius(7.0).items_center().fill(t.control_off).hover_fill(t.indicator).on_press(move |s: &mut State| press(s)).child(label(name, 13.5, 600.0, t.text))
}

fn circle(cx: f32, cy: f32, r: f32) -> Path {
    let mut p = Path::new();
    for i in 0..24 {
        let (sin, cos) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
        let at = [cx + cos * r, cy + sin * r];
        p = if i == 0 { p.move_to(at) } else { p.line_to(at) };
    }
    p.close()
}

pub fn gear() -> El {
    let c = dim();
    let sliders = Shape::new()
        .line([3.0, 6.0], [10.0, 6.0], 1.8, LineCap::Round, c).line([16.0, 6.0], [17.0, 6.0], 1.8, LineCap::Round, c).stroke_path(&circle(13.0, 6.0, 2.6), 1.8, LineCap::Round, c)
        .line([3.0, 14.0], [4.0, 14.0], 1.8, LineCap::Round, c).line([10.0, 14.0], [17.0, 14.0], 1.8, LineCap::Round, c).stroke_path(&circle(7.0, 14.0, 2.6), 1.8, LineCap::Round, c);
    button(row(), "settings", "Settings").help("Settings").size(28.0, 28.0).radius(6.0).center().hover_fill(theme().control_off).on_press(|s: &mut State| s.open_settings()).child(el().size(20.0, 20.0).shape(sliders))
}

pub fn back_button(press: impl Fn(&mut State) + 'static) -> El {
    let c = dim();
    let arrow = Shape::new().line([12.0, 4.0], [6.0, 10.0], 2.0, LineCap::Round, c).line([6.0, 10.0], [12.0, 16.0], 2.0, LineCap::Round, c);
    button(row(), "back", "Back").help("Back").size(28.0, 28.0).radius(6.0).center().hover_fill(theme().control_off).on_press(move |s: &mut State| press(s)).child(el().size(20.0, 20.0).shape(arrow))
}

pub fn shield(size: f32) -> El {
    let p = Path::from_svg("M10 1 18 4v6.5c0 5-3.6 7.8-8 9.5C5.6 18.3 2 15.500 2 10.500V4z");
    el().size(20.0, 20.0).shape(Shape::new().fill_path(&p, good())).ml((size - 20.0) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_window_size_gets_its_columns_and_keeps_them_when_zoomed() {
        for (w, h, room) in [(420.0, 420.0, Room::Small), (759.0, 1000.0, Room::Small), (960.0, 1040.0, Room::Half), (1179.0, 700.0, Room::Half), (1366.0, 728.0, Room::Full), (1920.0, 1040.0, Room::Full), (3840.0, 2100.0, Room::Full)] {
            assert_eq!(Room::of(w), room, "{w}");
            for light in [false, true] { let k = room.zoom(w, h, light); assert!((1.0..=1.8).contains(&k), "{w}: {k}") }
        }
        assert!(Room::Full.zoom(1920.0, 1040.0, false) > 1.3);
    }

    #[test]
    fn the_zoom_never_wobbles_between_two_values() {
        for w in (420..3840).step_by(4) { for h in (420..2160).step_by(20) {
            let (w, h) = (w as f32, h as f32);
            let k = Room::of(w).zoom(w, h, false);
            // As the view reads it back: divided by the zoom, then multiplied again.
            let (again_w, again_h) = (w / k * k, h / k * k);
            assert_eq!(Room::of(again_w).zoom(again_w, again_h, false), k, "{w} x {h}");
        } }
    }
}
