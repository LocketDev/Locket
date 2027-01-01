//! Pictures made ready for the top of the window: champions that run out into the page, and abilities without a frame.
//! Rune copies a solid picture that's drawn pixel for pixel about a hundred times faster than any other, so a portrait
//! is made for the size it's drawn at, on the page and the light on it, and everything that happens to it is painted into it.

use rune::Pixels;
use std::arch::x86_64::*;

/// How much more art there is outside a portrait's place, for when somebody leans in.
pub const OVER: f32 = 0.30;
/// And how much more towards the middle, where it runs out softly.
pub const REACH: f32 = 0.25;
/// All of such a portrait, in widths of its place.
pub const ALL: f32 = 1.0 + OVER + REACH;

/// How far a stunned champion hangs over.
const TILT: f32 = 0.035;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mood { /** They can't do anything. */ pub stunned: bool, /** They wait, or can't be hit. */ pub dim: bool, /** How bright a hit lights them up, from 0 to 2. */ pub hit: u8 }
pub const PLAIN: Mood = Mood { stunned: false, dim: false, hit: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Left, Middle, Right }

/// The page behind a picture, and the light the champions throw on it. All of it in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground { pub page: [u8; 3], /** How wide the window is, and how far down the light reaches. */ pub w: u32, pub h: u32, /** Where the picture starts in the window. */ pub x: i32, /** Whose light comes from the left and from the right; 0 is nobody's. */ pub lit: [i64; 2] }

/// Part of a champion's art as a small picture on a card: over all of a tile, over a low one, at the end of a row, or at the top right of a very small page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut { Tile, Low, Strip, Mini }

/// Colour on a card, strongest at a place and gone where it no longer reaches. In pixels, and how strong in thousandths.
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp { pub at: (i32, i32), pub reach: (i32, i32), pub colour: [u8; 3], pub seep: u32 }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// `w` and `h` are in pixels, with the art outside its place where there is any (`over`).
    Portrait { skin: i64, left: bool, over: bool, w: u32, h: u32, mood: Mood, ground: Ground },
    /// The page itself with the light on it.
    Glow(Ground),
    Poster { skin: i64, cut: Cut, w: u32, h: u32, card: [u8; 3], lamps: Vec<Lamp> },
    /// The left `w` pixels of a card that's `all` wide, as far as the light on it reaches. What's chosen has an `edge`, `line` wide.
    Card { w: u32, h: u32, all: u32, round: u32, line: u32, card: [u8; 3], lamps: Vec<Lamp>, edge: Option<[u8; 3]> },
    /// The keystone's own ground, shining `rim` pixels around it.
    Halo { size: u32, rim: u32, colour: [u8; 3] },
    /// Light around a picture with round corners.
    Around { size: u32, round: u32, rim: u32, colour: [u8; 3] },
    /// An ability with a soft rim. Its two halves are for when it's stopped.
    Soft(String, crate::play::Part),
    /// That wide, in pixels.
    Used(String, u32),
    /// White light, brightest in the middle.
    Bloom,
    /// A shot: a streak that ends in a point.
    Streak,
    /// Ground to stay off, or with `bad` off to keep them off. It starts at a side of the lane or lies in the middle.
    Ground { side: Side, bad: bool },
    /// Who's ahead over the levels. `fade` lets its ends run out into the portraits. `line` is in thousandths of a pixel.
    Light { curve: Vec<u32>, w: u32, h: u32, line: u32, fade: bool },
    /// Behind the window's own buttons, so they can be read on any art.
    Corner { w: u32, h: u32, page: [u8; 3] },
    /// Your game over another page: you and the enemy by skin, 0 for nobody, in a window this wide whose buttons take `buttons`.
    Strip { skins: [i64; 2], w: u32, px: u32, buttons: u32, page: [u8; 3] },
}

/// The last ones made, the longest unused first. Portraits are large, so together they have a limit.
#[derive(Default)]
pub struct Looks(Vec<(Look, Pixels)>);

/// In pixels: 3.6 MB, and Rune has a copy of each. More only saves making one again after a hit, and took 19 MB in a large window.
const MOST: u32 = 900_000;

impl Looks {
    pub fn has(&self, look: &Look) -> bool { self.0.iter().any(|l| l.0 == *look) }

    pub fn get(&mut self, look: Look, make: impl FnOnce() -> Option<Picture>) -> Option<Pixels> {
        if let Some(i) = self.0.iter().position(|l| l.0 == look) {
            let l = self.0.remove(i);
            self.0.push(l);
            return self.0.last().map(|l| l.1.clone());
        }
        let p = make()?;
        let p = Pixels::from_rgba(p.w, p.h, p.rgba);
        let size = |l: &Look| match l { Look::Portrait { w, h, .. } | Look::Poster { w, h, .. } => w * h, _ => 0 };
        // As large as the window, and there's one at a time.
        if matches!(look, Look::Glow(_)) { self.0.retain(|l| !matches!(l.0, Look::Glow(_))) }
        while size(&look) > 0 && self.0.iter().map(|l| size(&l.0)).sum::<u32>() + size(&look) > MOST {
            let Some(i) = self.0.iter().position(|l| size(&l.0) > 0) else { break };
            self.0.remove(i);
        }
        if self.0.len() >= 60 { self.0.remove(0); }
        self.0.push((look, p.clone()));
        Some(p)
    }
}

/// The pictures `sized` made for this drawing of the lane and the one before, by which it was, how large and how strong.
/// Many stay the same from one to the next. The others go at once: Rune has a copy of each for as long as it's kept here.
#[derive(Default)]
pub struct Laid { now: Vec<(Made, Pixels)>, before: Vec<(Made, Pixels)> }
type Made = (u64, u32, u32, u32);

impl Laid {
    /// A new drawing begins.
    pub fn turn(&mut self) { self.before = std::mem::take(&mut self.now) }

    pub fn get(&mut self, key: Made, make: impl FnOnce() -> Option<Picture>) -> Option<Pixels> {
        if let Some(l) = self.now.iter().find(|l| l.0 == key) { return Some(l.1.clone()) }
        let p = match self.before.iter().position(|l| l.0 == key) { Some(i) => self.before.swap_remove(i).1, None => { let p = make()?; Pixels::from_rgba(p.w, p.h, p.rgba) } };
        self.now.push((key, p.clone()));
        Some(p)
    }
}

pub struct Picture { pub w: u32, pub h: u32, pub rgba: Vec<u8> }

/// Each pixel from where it is, `0.5, 0.5` being the middle of the first.
fn paint(w: u32, h: u32, mut at: impl FnMut(f32, f32) -> [f32; 4]) -> Picture {
    let mut rgba = vec![0; (w * h * 4) as usize];
    for (y, line) in rgba.chunks_exact_mut((w * 4).max(4) as usize).enumerate() {
        for (x, p) in line.chunks_exact_mut(4).enumerate() { p.copy_from_slice(&at(x as f32 + 0.5, y as f32 + 0.5).map(|v| (v + 0.5) as u8)) }
    }
    Picture { w, h, rgba }
}

/// The value at `t` between `(place, value)` stops.
fn stops(t: f32, all: &[(f32, f32)]) -> f32 {
    if t <= all[0].0 { return all[0].1 }
    all.windows(2).find(|w| t <= w[1].0).map_or(all[all.len() - 1].1, |w| w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0))
}

fn grey(c: [f32; 3], light: f32) -> [f32; 3] { [(c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722) * light; 3] }

/// The colour at a point of a picture, between its four nearest pixels.
fn sample((w, h, rgba): (u32, u32, &[u8]), x: f32, y: f32) -> [f32; 3] {
    let (x, y) = ((x - 0.5).clamp(0.0, w as f32 - 1.0), (y - 0.5).clamp(0.0, h as f32 - 1.0));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1, fx, fy) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1), x.fract(), y.fract());
    let at = |x: u32, y: u32, c: usize| rgba[((y * w + x) * 4) as usize + c] as f32;
    std::array::from_fn(|c| {
        let (top, low) = (at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx, at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx);
        top * (1.0 - fy) + low * fy
    })
}

/// The colours of an art from top to bottom, stronger than they are: what's left of it as light.
pub type Tones = [[f32; 3]; 6];

pub fn tones((w, h, rgba): (u32, u32, &[u8])) -> Tones {
    std::array::from_fn(|band| {
        let (from, to) = (h as usize * band / 6, (h as usize * (band + 1) / 6).max(h as usize * band / 6 + 1));
        let (mut sum, mut n) = ([0.0; 3], 0.0);
        for y in (from..to).step_by(8) { for x in (0..w as usize).step_by(8) { let p = &rgba[(y * w as usize + x) * 4..]; for c in 0..3 { sum[c] += p[c] as f32 } n += 1.0 } }
        let c = sum.map(|v| v / n);
        let g = grey(c, 1.0)[0];
        c.map(|v| (g + (v - g) * 1.5).clamp(0.0, 255.0))
    })
}

/// How strong the light is where it's strongest.
const LIGHT: f32 = 0.42;

/// Small differences are spread over a few pixels, or the light would come in stripes.
const SPREAD: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// A `Ground` worked out for `w` by `h` pixels: what each side adds, by row, and how much of that each column gets. In 256ths.
struct Field { page: [i32; 3], rows: Vec<[[i32; 3]; 2]>, columns: Vec<[i32; 2]> }

impl Field {
    fn new(g: &Ground, tones: [Option<Tones>; 2], w: u32, h: u32) -> Field {
        let rows = (0..h).map(|y| {
            let t = ((y as f32 + 0.5) / g.h.max(1) as f32).min(1.0);
            let down = stops(t, &[(0.0, 1.0), (0.4, 1.0), (1.0, 0.0)]) * LIGHT * 256.0;
            let (band, part) = ((t * 6.0 - 0.5).clamp(0.0, 5.0), (t * 6.0 - 0.5).clamp(0.0, 5.0).fract());
            tones.map(|all| all.map_or([0; 3], |all| std::array::from_fn(|c| { let (a, b) = (all[band as usize][c], all[(band as usize + 1).min(5)][c]); ((a + (b - a) * part - g.page[c] as f32) * down) as i32 })))
        }).collect();
        let columns = (0..w).map(|x| {
            let t = (g.x as f32 + x as f32 + 0.5) / g.w.max(1) as f32;
            let far = [(0.0, 1.0), (0.15, 1.0), (0.88, 0.0)];
            // With one on each side they meet in the middle, and under each of them it's even: they lean about on it.
            let both = { let t = ((t - 0.38) / 0.24).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            let part = if tones.iter().all(Option::is_some) { [1.0 - both, both] } else { [stops(t, &far), stops(1.0 - t, &far)] };
            part.map(|v| (v * 256.0) as i32)
        }).collect();
        Field { page: g.page.map(i32::from), rows, columns }
    }
    fn at(&self, x: usize, y: usize, c: usize) -> i32 {
        let (row, part) = (&self.rows[y], self.columns[x]);
        ((self.page[c] << 16) + row[0][c] * part[0] + row[1][c] * part[1] + (SPREAD[y & 3][x & 3] << 12) >> 16).clamp(0, 255)
    }
    /// The same for a row, its three colours together: this is made as large as the window.
    fn row(&self, y: usize) -> impl Fn(usize) -> __m128i + '_ {
        let r = &self.rows[y];
        // What each side adds fits 16 bits: 255 times 0.42 times 256 at most.
        // SAFETY: every 64-bit processor has SSE2, and none of these touch memory.
        let adds = unsafe { _mm_set_epi16(0, 0, r[1][2] as i16, r[0][2] as i16, r[1][1] as i16, r[0][1] as i16, r[1][0] as i16, r[0][0] as i16) };
        let page: [__m128i; 4] = std::array::from_fn(|x| { let s = SPREAD[y & 3][x] << 12; unsafe { _mm_set_epi32(0, (self.page[2] << 16) + s, (self.page[1] << 16) + s, (self.page[0] << 16) + s) } });
        move |x| { let p = self.columns[x]; unsafe { _mm_srai_epi32::<16>(_mm_add_epi32(page[x & 3], _mm_madd_epi16(adds, _mm_set1_epi32(p[0] | p[1] << 16)))) } }
    }
}

/// Four numbers as the colours of a pixel, none under 0 or over 255.
// SAFETY: as in `Field::row`.
fn four(v: __m128i) -> [u8; 4] { unsafe { let v = _mm_packs_epi32(v, v); _mm_cvtsi128_si32(_mm_packus_epi16(v, v)).to_le_bytes() } }

pub fn glow(g: &Ground, tones: [Option<Tones>; 2]) -> Picture {
    let field = Field::new(g, tones, g.w, g.h);
    let mut rgba = vec![255; (g.w * g.h * 4) as usize];
    for (y, line) in rgba.chunks_exact_mut((g.w * 4).max(4) as usize).enumerate() {
        let row = field.row(y);
        for (x, p) in line.chunks_exact_mut(4).enumerate() { p[..3].copy_from_slice(&four(row(x))[..3]) }
    }
    Picture { w: g.w, h: g.h, rgba }
}

/// The hue that's strongest in an art, with how much of it there is: `None` for one that's all grey.
/// Skin counts for little, or half of them would be the same orange.
pub fn accent((w, h, rgba): (u32, u32, &[u8])) -> Option<(f32, f32)> {
    let mut bins = [[0.0f32; 4]; 12];
    let (dx, dy) = ((w as usize / 80).max(1), (h as usize / 80).max(1));
    for y in (0..h as usize).step_by(dy) { for x in (0..w as usize).step_by(dx) {
        let p = &rgba[(y * w as usize + x) * 4..][..3];
        let [r, g, b] = [p[0], p[1], p[2]].map(f32::from);
        let hi = r.max(g).max(b);
        let much = hi - r.min(g).min(b);
        if much < 24.0 { continue }
        let hue = if hi == r { ((g - b) / much).rem_euclid(6.0) } else if hi == g { (b - r) / much + 2.0 } else { (r - g) / much + 4.0 };
        let weight = much * much * if hue > 0.15 && hue < 0.75 && much < hi * 0.68 { 0.15 } else { 1.0 };
        let bin = &mut bins[(hue * 2.0) as usize % 12];
        for (sum, v) in bin.iter_mut().zip([r, g, b, 1.0]) { *sum += v * weight }
    } }
    let most = bins.into_iter().max_by(|a, b| a[3].total_cmp(&b[3])).filter(|b| b[3] > 0.0)?;
    let [r, g, b] = [0, 1, 2].map(|i| (most[i] / most[3]).round() as u8);
    let [_, x, y, _] = rune::Color::srgb_u8(r, g, b).to_oklab();
    Some((x.hypot(y).clamp(0.07, 0.125), steer(y.atan2(x).to_degrees().rem_euclid(360.0))))
}

/// Hues near the red and green that mean bad and good move to the nearest one that can't be taken for them.
fn steer(hue: f32) -> f32 { [(2.0, 54.0), (126.0, 178.0)].into_iter().find(|r| hue > r.0 && hue < r.1).map_or(hue, |(a, b)| if hue - a < b - hue { a } else { b }) }

/// A colour with the lamps on it, worked out a pixel at a time: what the test of the quick way goes by.
#[cfg(test)]
fn lit(mut c: [f32; 3], lamps: &[Lamp], x: f32, y: f32) -> [f32; 3] {
    for l in lamps {
        let far = ((x - l.at.0 as f32) / l.reach.0 as f32).powi(2) + ((y - l.at.1 as f32) / l.reach.1 as f32).powi(2);
        if far >= 1.0 { continue }
        let a = l.seep as f32 / 1000.0 * (1.0 - far.sqrt());
        for (c, to) in c.iter_mut().zip(l.colour) { *c += (to as f32 - *c) * a }
    }
    c
}

/// Spread like the light on the page, so it doesn't come in stripes.
fn spread(c: [f32; 3], x: usize, y: usize) -> [u8; 3] { c.map(|v| (v + (SPREAD[y & 3][x & 3] as f32 + 0.5) / 16.0) as u8) }

/// Its corners are left square: they're cut when it's drawn.
#[allow(clippy::too_many_arguments)]
pub fn card(w: u32, h: u32, all: u32, round: u32, line: u32, card: [u8; 3], lamps: &[Lamp], edge: Option<[u8; 3]>) -> Picture {
    let (ground, round, line, half) = (card.map(f32::from), round as f32, line as f32, (all as f32 / 2.0, h as f32 / 2.0));
    let each: Vec<_> = lamps.iter().map(|l| (l.at.0 as f32, l.at.1 as f32, 1.0 / l.reach.0 as f32, 1.0 / l.reach.1 as f32, l.seep as f32 / 1000.0, l.colour.map(f32::from))).collect();
    let mut rgba = vec![0; (w * h * 4) as usize];
    let mut row = Vec::with_capacity(each.len());
    let stride = (w * 4) as usize;
    for y in 0..h {
        let down = y as f32 + 0.5;
        // What's left of each lamp down this row; those that don't reach it at all go.
        row.clear();
        row.extend(each.iter().filter_map(|&(ax, ay, rx, ry, seep, to)| { let dy = ((down - ay) * ry).powi(2); (dy < 1.0).then_some((ax, rx, dy, seep, to)) }));
        for x in 0..w {
            let across = x as f32 + 0.5;
            let mut c = ground;
            let mut on = false;
            for &(ax, rx, dy, seep, to) in &row {
                let far = ((across - ax) * rx).powi(2) + dy;
                if far >= 1.0 { continue }
                on = true;
                let a = seep * (1.0 - far.sqrt());
                for (c, to) in c.iter_mut().zip(to) { *c += (to - *c) * a }
            }
            let at = y as usize * stride + x as usize * 4;
            // Out of reach of every lamp it's the card's own colour, which the spread rounds back to itself.
            if !on && edge.is_none() { rgba[at..][..4].copy_from_slice(&[card[0], card[1], card[2], 255]); continue }
            if let Some(e) = edge {
                let (dx, dy) = ((across - half.0).abs() - half.0 + round, (down - half.1).abs() - half.1 + round);
                let deep = round - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0);
                let stroke = (line - deep + 0.5).clamp(0.0, 1.0);
                if stroke > 0.0 {
                    // Strongest at the top left, over the same thin line all around.
                    let near = 0.72 * (1.0 - ((across - 33.0 * line) / (260.0 * line)).hypot(down / (130.0 * line))).max(0.0);
                    let a = stroke * (1.0 - (1.0 - near) * (1.0 - EDGE));
                    for (c, to) in c.iter_mut().zip(e) { *c += (to as f32 - *c) * a }
                }
            }
            rgba[at..][..3].copy_from_slice(&spread(c, x as usize, y as usize));
            rgba[at + 3] = 255;
        }
    }
    Picture { w, h, rgba }
}
/// How strong the edge is where the light doesn't reach.
pub const EDGE: f32 = 0.17;

pub fn around(size: u32, round: u32, rim: u32, colour: [u8; 3]) -> Picture {
    let (all, half, round, rim) = (size + 2 * rim, size as f32 / 2.0, round as f32, rim as f32);
    // Nobody's light reaches further out than the rim does, and what's left of it there is nothing.
    let reach = rim + round;
    let far = |v: f32| (v - all as f32 / 2.0).abs() - half + round;
    let mut rgba = vec![0; (all * all * 4) as usize];
    let stride = (all * 4) as usize;
    for y in 0..all {
        let down = far(y as f32 + 0.5);
        if down >= reach { continue }
        for x in 0..all {
            let across = far(x as f32 + 0.5);
            if across >= reach { continue }
            let d = across.max(0.0).hypot(down.max(0.0)) + across.max(down).min(0.0) - round;
            if d < -2.0 { continue }
            let a = 255.0 * 0.2 * (1.0 - d.max(0.0) / rim).max(0.0).powi(2);
            rgba[y as usize * stride + x as usize * 4..][..4].copy_from_slice(&[colour[0], colour[1], colour[2], (a + 0.5) as u8]);
        }
    }
    Picture { w: all, h: all, rgba }
}

pub fn poster(art: (u32, u32, &[u8]), w: u32, h: u32, cut: Cut, card: [u8; 3], lamps: &[Lamp]) -> Picture {
    let (wide, high) = (w as f32, h as f32);
    // The tiles' art starts a little above them and ends below: 144 points of it from 6 above in a tile of 136, 130 in one of 104.
    let (tall, top) = match cut { Cut::Tile => (high * 144.0 / 136.0, high * -6.0 / 136.0), Cut::Low => (high * 130.0 / 104.0, high * -6.0 / 104.0), Cut::Strip | Cut::Mini => (high, 0.0) };
    let k = (wide / art.0 as f32).max(tall / art.1 as f32);
    let y0 = top + if cut == Cut::Strip { (tall - art.1 as f32 * k) * 0.18 } else { 0.0 };
    let across = |x: u32| (x as f32 + 0.5) / wide;
    // On a page the champion stands to the right, as on the real one.
    if cut == Cut::Mini {
        let (side, down): (Vec<f32>, Vec<f32>) = ((0..w).map(|x| stops(across(x), &[(0.0, 0.0), (0.22, 0.0), (0.6, 1.0)])).collect(), (0..h).map(|y| stops((y as f32 + 0.5) / high, &[(0.0, 1.0), (0.45, 1.0), (1.0, 0.0)])).collect());
        let k = (wide * 0.78 / art.0 as f32).max(high / art.1 as f32);
        let field = Field::new(&Ground { page: card, w, h, x: 0, lit: [0; 2] }, [None; 2], w, h);
        return upright(art, w, h, (wide * 0.61 - art.0 as f32 * k / 2.0, (high - art.1 as f32 * k) * 0.2, k), (&side, &down), 1.0, 1.0, &field)
    }
    let (side, down): (Vec<f32>, Vec<f32>) = if cut == Cut::Strip { ((0..w).map(|x| 0.55 * across(x)).collect(), vec![1.0; h as usize]) }
        else { (vec![1.0; w as usize], (0..h).map(|y| stops((y as f32 + 0.5 - top) / tall, &[(0.0, 1.0), (0.38, 1.0), (1.0, 0.0)])).collect()) };
    let field = Field::new(&Ground { page: card, w, h, x: 0, lit: [0; 2] }, [None; 2], w, h);
    let mut p = upright(art, w, h, ((wide - art.0 as f32 * k) / 2.0, y0, k), (&side, &down), 1.0, 1.0, &field);
    if lamps.is_empty() { return p }
    // The card's own light, as far as it's seen behind the art.
    let ground = card.map(f32::from);
    let each: Vec<_> = lamps.iter().map(|l| (l.at.0 as f32, l.at.1 as f32, 1.0 / l.reach.0 as f32, 1.0 / l.reach.1 as f32, l.seep as f32 / 1000.0, l.colour.map(f32::from))).collect();
    // Across the rows the art covers from edge to edge nothing of the card shows, so they're left as they are.
    let flat = side.iter().all(|&s| s == 1.0);
    let mut on = Vec::with_capacity(each.len());
    for (y, row) in p.rgba.chunks_exact_mut((w * 4).max(4) as usize).enumerate() {
        if flat && down[y] == 1.0 { continue }
        let py = y as f32 + 0.5;
        on.clear();
        on.extend(each.iter().filter_map(|&(ax, ay, rx, ry, seep, to)| { let dy = ((py - ay) * ry).powi(2); (dy < 1.0).then_some((ax, rx, dy, seep, to)) }));
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let seen = 1.0 - side[x] * down[y];
            if seen <= 0.0 { continue }
            if p[3] == 0 { p.copy_from_slice(&[card[0], card[1], card[2], 255]) }
            let mut now = ground;
            let across = x as f32 + 0.5;
            for &(ax, rx, dy, seep, to) in &on {
                let far = ((across - ax) * rx).powi(2) + dy;
                if far >= 1.0 { continue }
                let a = seep * (1.0 - far.sqrt());
                for (c, to) in now.iter_mut().zip(to) { *c += (to - *c) * a }
            }
            let c = spread(std::array::from_fn(|i| (p[i] as f32 + (now[i] - ground[i]) * seen).clamp(0.0, 254.9)), x, y);
            p[..3].copy_from_slice(&c);
        }
    }
    p
}

pub fn halo(size: u32, rim: u32, colour: [u8; 3]) -> Picture {
    let (all, r, rim) = (size + 2 * rim, size as f32 / 2.0, rim as f32);
    let middle = all as f32 / 2.0;
    // Its corners reach nowhere: nothing is lit out there.
    let edge = (r + rim) * (r + rim);
    let mut rgba = vec![0; (all * all * 4) as usize];
    let stride = (all * 4) as usize;
    for y in 0..all {
        let down = y as f32 + 0.5 - middle;
        let dy = down * down;
        for x in 0..all {
            let across = x as f32 + 0.5 - middle;
            if across * across + dy >= edge { continue }
            let d = across.hypot(down);
            let inside = (r - d + 0.5).clamp(0.0, 1.0);
            let shine = 0.38 * (1.0 - d / (0.72 * r)).clamp(0.0, 1.0);
            let ring = 0.55 * (1.0 - (d - r) / rim).clamp(0.0, 1.0).powi(2);
            let a = 255.0 * (shine * inside + ring * (1.0 - inside));
            rgba[y as usize * stride + x as usize * 4..][..4].copy_from_slice(&[colour[0], colour[1], colour[2], (a + 0.5) as u8]);
        }
    }
    Picture { w: all, h: all, rgba }
}

/// Where a portrait shrinks and tilts about, as parts of its size. `left` is the side it stands on.
pub fn anchor(left: bool) -> (f32, f32) { (if left { 0.4 + OVER } else { 0.6 + REACH } / ALL, 0.42) }

/// Riot's splash, running out into the page towards the middle and the bottom.
#[allow(clippy::too_many_arguments)]
pub fn portrait(art: (u32, u32, &[u8]), w: u32, h: u32, left: bool, over: bool, mood: Mood, ground: &Ground, tones: [Option<Tones>; 2]) -> Picture {
    let (wide, high) = (w as f32, h as f32);
    let (outer, inner) = if over { (OVER, REACH) } else { (0.0, 0.0) };
    let own = wide / (1.0 + outer + inner);
    let k = (wide / art.0 as f32).max(high / art.1 as f32);
    let (iw, ih) = (art.0 as f32 * k, art.1 as f32 * k);
    // The champion stands in the middle of the art, so that goes in the middle of what's seen at rest.
    let middle = own * (0.5 + if left { outer } else { inner });
    let (x0, y0) = ((middle - iw / 2.0).max(wide - iw).min(0.0), (high - ih) * 0.3);
    let side: Vec<f32> = (0..w).map(|x| {
        let x = x as f32 + 0.5;
        let t = if left { x } else { wide - x } / own - outer;
        if over { let t = ((t - 0.3) / (0.7 + REACH)).clamp(0.0, 1.0); 1.0 - t * t * (3.0 - 2.0 * t) } else { stops(t, &[(0.0, 1.0), (0.42, 1.0), (0.72, 0.5), (1.0, 0.0)]) }
    }).collect();
    let down: Vec<f32> = (0..h).map(|y| stops((y as f32 + 0.5) / high, &[(0.0, 1.0), (0.45, 1.0), (0.80, 0.28), (1.0, 0.0)])).collect();
    let light = [1.0, 1.4, 1.8][mood.hit.min(2) as usize];
    let seen = if mood.dim { 0.55 } else { 1.0 };
    let field = Field::new(ground, tones, w, h);
    if !mood.stunned { return upright(art, w, h, (x0, y0, k), (&side, &down), light, seen, &field) }
    let (sin, cos) = (TILT * if left { -1.0 } else { 1.0 }).sin_cos();
    let (ax, ay) = (anchor(left).0 * wide, anchor(left).1 * high);
    paint(w, h, |x, y| {
        let a = side[x as usize] * down[y as usize];
        if a < 0.002 { return [0.0; 4] }
        let (dx, dy) = (x - ax, y - ay);
        let c = sample(art, (ax + dx * cos + dy * sin - x0) / k, (ay + dy * cos - dx * sin - y0) / k);
        let c = grey(c, 0.75);
        let c: [f32; 3] = std::array::from_fn(|i| { let page = field.at(x as usize, y as usize, i) as f32; page + ((c[i] * light).min(255.0) - page) * a * seen });
        [c[0], c[1], c[2], 255.0]
    })
}

/// The two nearest pixels to a place, and how far it is to the second, out of 256.
fn near(at: f32, most: u32) -> (usize, usize, u32) { let at = (at - 0.5).clamp(0.0, most as f32 - 1.0); (at as usize, (at as usize + 1).min(most as usize - 1), (at.fract() * 256.0) as u32) }

/// Two weights that make 256 together, for each of the four pairs of a multiplication.
// SAFETY: as in `Field::row`.
fn pair(second: u32) -> __m128i { unsafe { _mm_set1_epi32((256 - second | second << 16) as i32) } }

/// The colour between four pixels, two above and two below: all of its parts together.
// SAFETY: as in `Field::row`.
#[inline(always)]
fn between(p: [[u8; 4]; 4], fx: __m128i, fy: __m128i) -> __m128i {
    unsafe {
        let mix = |l: [u8; 4], r: [u8; 4]| {
            let both = _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(l)), _mm_cvtsi32_si128(i32::from_le_bytes(r)));
            // Up to 65280, so half of the range comes off to fit 16 bits with a sign. It's added again below.
            _mm_sub_epi32(_mm_madd_epi16(_mm_unpacklo_epi8(both, _mm_setzero_si128()), fx), _mm_set1_epi32(0x8000))
        };
        let both = _mm_or_si128(_mm_and_si128(mix(p[0], p[1]), _mm_set1_epi32(0xffff)), _mm_slli_epi32::<16>(mix(p[2], p[3])));
        _mm_srli_epi32::<16>(_mm_add_epi32(_mm_madd_epi16(both, fy), _mm_set1_epi32(0x80_8000)))
    }
}

/// A picture in another size and as strong as `seen`, out of 256, the way Rune would draw it. Rune only copies one that has the size it's drawn at.
pub fn sized((w, h, rgba): (u32, u32, &[u8]), pw: u32, ph: u32, seen: u32) -> Picture {
    let across: Vec<_> = (0..pw).map(|x| { let (l, r, f) = near((x as f32 + 0.5) * w as f32 / pw as f32, w); (l, r, f, pair(f)) }).collect();
    let line = w as usize * 4;
    let mut out = vec![0; (pw * ph * 4) as usize];
    for (y, to) in out.chunks_exact_mut((pw * 4).max(4) as usize).enumerate() {
        let (top, low, down) = near((y as f32 + 0.5) * h as f32 / ph as f32, h);
        let (top, low, fy) = (rgba[top * line..][..line].as_chunks::<4>().0, rgba[low * line..][..line].as_chunks::<4>().0, pair(down));
        for (p, &(l, r, across, fx)) in to.as_chunks_mut::<4>().0.iter_mut().zip(&across) {
            let [a, b, c, d] = [u32::from_le_bytes(top[l]), u32::from_le_bytes(top[r]), u32::from_le_bytes(low[l]), u32::from_le_bytes(low[r])];
            if (a | b | c | d) >> 24 == 0 { continue }
            let differ = (a ^ b) | (a ^ c) | (a ^ d);
            // Light has one colour everywhere, and four of the same have nothing between them.
            let v = if differ == 0 { a } else if differ & 0xff_ffff == 0 {
                let mix = |l: u32, r: u32| (l >> 24) * (256 - across) + (r >> 24) * across;
                a & 0xff_ffff | (mix(a, b) * (256 - down) + mix(c, d) * down + 0x8000 >> 16) << 24
            } else {
                let mut v = four(between([top[l], top[r], low[l], low[r]], fx, fy));
                // What can be seen through counts for less.
                if differ >> 24 != 0 {
                    let part = |across: u32, down: u32, p: u32| (across * down >> 4) * (p >> 24);
                    let (pa, pb, pc, pd) = (part(256 - across, 256 - down, a), part(across, 256 - down, b), part(256 - across, down, c), part(across, down, d));
                    let sum = (pa + pb + pc + pd).max(1);
                    let of = |by: u32| ((pa * (a >> by & 255) + pb * (b >> by & 255) + pc * (c >> by & 255) + pd * (d >> by & 255) + sum / 2) / sum) as u8;
                    (v[0], v[1], v[2]) = (of(0), of(8), of(16));
                }
                u32::from_le_bytes(v)
            };
            *p = (v & 0xff_ffff | ((v >> 24) * seen + 128 >> 8) << 24).to_le_bytes();
        }
    }
    Picture { w: pw, h: ph, rgba: out }
}

/// The same for one that doesn't tilt, which is nearly every one: in whole numbers, as it's made while the lane plays.
/// `place` is where the art starts and how much larger it's drawn; `ends` how much of it is seen across and down.
#[allow(clippy::too_many_arguments)]
fn upright(art: (u32, u32, &[u8]), w: u32, h: u32, place: (f32, f32, f32), ends: (&[f32], &[f32]), light: f32, seen: f32, field: &Field) -> Picture {
    let (x0, y0, k) = place;
    let across: Vec<_> = (0..w).map(|x| { let (a, b, f) = near((x as f32 + 0.5 - x0) / k, art.0); (a, b, pair(f)) }).collect();
    let line = art.0 as usize * 4;
    // SAFETY: as in `Field::row`, here and below.
    let (light, zero) = unsafe { (_mm_set1_epi32((light * 256.0) as i32), _mm_setzero_si128()) };
    let mut rgba = vec![0; (w * h * 4) as usize];
    for (y, out) in rgba.chunks_exact_mut((w * 4).max(4) as usize).enumerate() {
        let (top, low, fy) = near((y as f32 + 0.5 - y0) / k, art.1);
        let (top, low) = (art.2[top * line..][..line].as_chunks::<4>().0, art.2[low * line..][..line].as_chunks::<4>().0);
        let (fy, page) = (pair(fy), field.row(y));
        for (x, ((p, &(l, r, fx)), side)) in out.chunks_exact_mut(4).zip(&across).zip(ends.0).enumerate() {
            let a = side * ends.1[y];
            if a < 0.002 { continue }
            let a = (a * seen * 256.0) as i32;
            let v = between([top[l], top[r], low[l], low[r]], fx, fy);
            let mixed = unsafe {
                let v = _mm_srli_epi32::<8>(_mm_madd_epi16(v, light));
                let v = _mm_unpacklo_epi16(_mm_min_epi16(_mm_packs_epi32(v, v), _mm_set1_epi16(255)), zero);
                if a == 256 { v } else {
                    let page = _mm_min_epi16(_mm_max_epi16(page(x), zero), _mm_set1_epi32(255));
                    _mm_add_epi32(page, _mm_srai_epi32::<8>(_mm_add_epi32(_mm_madd_epi16(_mm_sub_epi16(v, page), _mm_set1_epi32(a)), _mm_set1_epi32(128))))
                }
            };
            let [r, g, b, _] = four(mixed);
            p.copy_from_slice(&[r, g, b, 255]);
        }
    }
    Picture { w, h, rgba }
}

/// A light between the two champions: high where you're ahead, low where they are, and brighter the further it is from even.
/// `colours` are yours, theirs and even.
pub fn light(l: &crate::power::Light, w: u32, h: u32, line: f32, fade: bool, colours: [[u8; 3]; 3]) -> Picture {
    let mut rgba = vec![0; (w * h * 4) as usize];
    if h == 0 || w == 0 { return Picture { w, h, rgba } }
    let (wide, high, half) = (w as f32, h as f32, line / 2.0);
    let place = |x: f32| half + 0.5 + crate::power::smooth(&l.y, 1.0 + x / wide * 17.0) * (high - line - 1.0);
    let across: Vec<(f32, f32, [f32; 3], f32)> = (0..w).map(|x| {
        let x = x as f32 + 0.5;
        let whose = crate::power::at(&l.whose, 1.0 + x / wide * 17.0);
        let side = colours[(whose < 0.0) as usize];
        let slope = (place(x + 1.0) - place(x - 1.0)) / 2.0;
        let end = if fade { (x.min(wide - x) / wide / 0.13).min(1.0) } else { 1.0 };
        (place(x), slope.hypot(1.0), std::array::from_fn(|i| colours[2][i] as f32 + (side[i] as f32 - colours[2][i] as f32) * whose.abs().min(1.0)), end)
    }).collect();
    let (mid, least) = (high / 2.0, line * 0.27 + 0.5);
    let stride = (w * 4) as usize;
    for (x, &(at, slope, c, end)) in across.iter().enumerate() {
        // Most of a column is empty: everything there is lies between the line and the middle, or on one of them.
        let reach = ((half + 0.5) * slope).max(least) + 0.5;
        let (top, bottom) = (at.min(mid) - reach, at.max(mid) + reach);
        let from = (top - 1.0).max(0.0) as u32;
        for row in from..=((bottom + 1.0).max(0.0) as u32).min(h - 1) {
            let y = row as f32 + 0.5;
            if y < top || y > bottom { continue }
            let stroke = (half + 0.5 - (y - at).abs() / slope).clamp(0.0, 1.0);
            // Its edge at the middle and at the line is soft too.
            let inside = ((y - at.min(mid) + 0.5).clamp(0.0, 1.0) * (at.max(mid) - y + 0.5).clamp(0.0, 1.0)).min(1.0);
            let fill = inside * (0.1 + 0.75 * ((y - mid).abs() / mid));
            let under = stroke + fill * (1.0 - stroke);
            // A dotted line where nobody is ahead, behind the curve. The small curves in lists go without.
            let dot = if fade { (least - ((x as f32 + 0.5).rem_euclid(line * 1.7) - line * 0.85).hypot(y - mid)).clamp(0.0, 1.0) * 0.8 * (1.0 - stroke) } else { 0.0 };
            let all = dot + under * (1.0 - dot);
            let mix = |i: usize| c[i] + (colours[2][i] as f32 - c[i]) * dot / all.max(0.001);
            rgba[row as usize * stride + x * 4..][..4].copy_from_slice(&[mix(0), mix(1), mix(2), 255.0 * end * all].map(|v| (v + 0.5) as u8));
        }
    }
    Picture { w, h, rgba }
}

/// The page's colour in the top right corner, running out to the left and at the bottom.
pub fn corner(w: u32, h: u32, page: [u8; 3]) -> Picture {
    let [r, g, b] = page.map(f32::from);
    paint(w, h, |x, y| { let (x, y) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32); [r, g, b, 217.0 * x * ((1.0 - y) / 0.6).min(1.0)] })
}

/// How high the strip of your game over another page is, in points. Its picture starts `ABOVE` it, to have more of the art when it moves down,
/// and ends `BELOW` it, behind the round corners of the page.
pub const STRIP: f32 = 52.0;
pub const ABOVE: f32 = 9.0;
pub const BELOW: f32 = 28.0;
/// How far down in the strip the eyes are.
const EYES: f32 = 30.0;

/// Where a skin's face is in its art and how wide: parts of the art's own size. The places are of the champions as they come (tools/faces.js).
/// Riot centres the art on the champion, so in any other skin it's about where it usually is.
pub fn face_in(skin: i64) -> [f32; 3] {
    static ALL: std::sync::OnceLock<std::collections::HashMap<i64, [f32; 3]>> = std::sync::OnceLock::new();
    const USUAL: [f32; 3] = [0.5, 0.3, 0.17];
    if skin % 1000 != 0 { return USUAL }
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../assets/faces.json")).unwrap_or_default()).get(&(skin / 1000)).copied().unwrap_or(USUAL)
}

/// Where somebody is in a strip `w` wide: how far their face is from their side of the window, and how wide the whole art is drawn, all in points.
/// Every face is about as large, however large the art has it, and the art always reaches the side of the window.
pub fn seat(face: [f32; 3], left: bool, w: f32, buttons: f32) -> (f32, f32) {
    let (art, k) = (w * if w > 1000.0 { 0.34 } else { 0.37 }, 562.0 * (w / 1060.0).max(1.0));
    // On the right clear of the window's own buttons.
    let x = if left { art * 0.5 } else { (art * 0.61).max(buttons + w * 0.13) };
    let out = if left { face[0] } else { 1.0 - face[0] };
    let wide = (k * 0.17 / face[2]).clamp(k * 0.8, k * 1.35).max(x / out).min(k * 1.5);
    (x.min(wide * out), wide)
}

/// How much of each art is seen across the strip, `x` from its side. They run out towards the words, and the right one under the buttons too.
fn seen(x: f32, left: bool, at: f32, w: f32, buttons: f32) -> f32 {
    let art = w * if w > 1000.0 { 0.34 } else { 0.37 };
    if left { stops(x, &[(art * 0.44, 1.0), (art * 0.72, 0.6), (art, 0.2), (art * 1.25, 0.0)]) }
    else { stops(x, &[(buttons * 0.15, 0.0), (buttons * 0.85, 1.0), (at, 1.0), (at + art * 0.28, 0.6), (at + art * 0.56, 0.2), (at + art * 0.81, 0.0)]) }
}

/// Both of you from your game's own art, edge to edge, with their eyes in the strip. `px` are the pixels to a point.
pub fn strip(arts: [Option<(u32, u32, &[u8])>; 2], faces: [[f32; 3]; 2], w: u32, px: f32, buttons: f32, page: [u8; 3]) -> Picture {
    let (wide, h) = (w as f32 / px, ((ABOVE + STRIP + BELOW) * px).round() as u32);
    let ground = page.map(f32::from);
    let mut line = vec![ground; w as usize];
    let each: Vec<_> = [true, false].into_iter().zip(arts).zip(faces).filter_map(|((left, art), face)| {
        let (art, (x, all)) = (art?, seat(face, left, wide, buttons));
        let k = all * px / art.0 as f32;
        let middle = if left { x } else { wide - x };
        let x0 = middle * px - face[0] * art.0 as f32 * k;
        let y0 = ((ABOVE + EYES) * px - face[1] * art.1 as f32 * k).min(0.0);
        let part: Vec<f32> = (0..w).map(|i| { let at = (i as f32 + 0.5) / px; seen(if left { at } else { wide - at }, left, x, wide, buttons) }).collect();
        Some((art, k, x0, y0, part))
    }).collect();
    let mut rgba = vec![255; (w * h * 4) as usize];
    for (y, out) in rgba.chunks_exact_mut((w * 4).max(4) as usize).enumerate() {
        line.fill(ground);
        for (art, k, x0, y0, part) in &each {
            for (x, (c, &a)) in line.iter_mut().zip(part).enumerate().filter(|(_, (_, a))| **a > 0.0) {
                let p = sample(*art, (x as f32 + 0.5 - x0) / k, (y as f32 + 0.5 - y0) / k);
                for (c, p) in c.iter_mut().zip(p) { *c += (p - *c) * a }
            }
        }
        for (x, (p, c)) in out.chunks_exact_mut(4).zip(&line).enumerate() { p[..3].copy_from_slice(&spread(c.map(|v| v.min(254.9)), x, y)) }
    }
    Picture { w, h, rgba }
}

/// An ability's picture fading out at the rim, a little brighter than it is: light, not a button.
pub fn soft(icon: (u32, u32, &[u8]), part: crate::play::Part) -> Picture {
    let z = icon.0;
    let size = z as f32;
    // A stopped one keeps only its own half (with the middle column on both sides for an odd width).
    let (from, to) = match part { crate::play::Part::Left => (0, z.div_ceil(2)), crate::play::Part::Right => (z / 2, z), _ => (0, z) };
    let edge = 0.51 * 0.51;
    let stride = (z * 4) as usize;
    let mut rgba = vec![0; (z * z * 4) as usize];
    for y in 0..z {
        let dy = (y as f32 + 0.5) / size - 0.5;
        let dy2 = dy * dy;
        for x in from..to {
            let dx = (x as f32 + 0.5) / size - 0.5;
            // Past where it fades it's empty: the corners are never looked at.
            if dx * dx + dy2 >= edge { continue }
            let a = 1.0 - ((dx.hypot(dy) - 0.33) / 0.18).clamp(0.0, 1.0);
            let c = sample(icon, (0.5 + dx * 0.9) * size, (0.5 + dy * 0.9) * icon.1 as f32).map(|v| (v * 1.35).min(255.0));
            rgba[y as usize * stride + x as usize * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], a * 255.0].map(|v| (v + 0.5) as u8));
        }
    }
    Picture { w: z, h: z, rgba }
}

pub fn used(icon: (u32, u32, &[u8])) -> Picture {
    paint(icon.0, icon.1, |x, y| { let c = grey(sample(icon, x, y), 0.85); [c[0], c[1], c[2], 255.0] })
}

pub fn bloom() -> Picture {
    paint(96, 96, |x, y| [255.0, 255.0, 255.0, 255.0 * stops((x - 48.0).hypot(y - 48.0) / 48.0, &[(0.0, 1.0), (0.35, 0.35), (1.0, 0.0)])])
}

/// 60 by 8, with its point at the right.
pub fn streak() -> Picture {
    paint(120, 16, |x, y| {
        let t = x / 120.0;
        let thick = (1.0 - (2.0 * t - 1.0).powi(2)) * 4.0;
        [255.0, 255.0, 255.0, 255.0 * t * (thick - (y - 8.0).abs() + 0.5).clamp(0.0, 1.0)]
    })
}

pub fn ground(side: Side, bad: bool) -> Picture {
    let (c, most) = if bad { ([255.0, 96.0, 80.0], 0.42) } else { ([236.0, 238.0, 240.0], 0.26) };
    paint(128, 64, |x, y| {
        let t = x / 128.0;
        let across = match side {
            Side::Left => stops(t, &[(0.0, 0.1), (0.45, 0.45), (0.66, 0.8), (0.80, 0.45), (0.90, 0.12), (1.0, 0.0)]),
            Side::Right => stops(t, &[(0.0, 0.0), (0.10, 0.12), (0.20, 0.45), (0.34, 0.8), (0.55, 0.45), (1.0, 0.1)]),
            Side::Middle => stops(t, &[(0.0, 0.0), (0.08, 0.12), (0.16, 0.45), (0.28, 0.8), (0.5, 0.5), (0.72, 0.8), (0.84, 0.45), (0.92, 0.12), (1.0, 0.0)]),
        };
        let down = stops(y / 64.0, &[(0.0, 0.0), (0.2, 0.12), (0.5, 1.0), (0.62, 0.9), (0.85, 0.12), (1.0, 0.0)]);
        [c[0], c[1], c[2], 255.0 * most * across * down]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(page: u8, w: u32, h: u32) -> Ground { Ground { page: [page, 18, 20], w, h, x: 0, lit: [0; 2] } }

    fn alpha(p: &Picture, x: u32, y: u32) -> u8 { p.rgba[((y * p.w + x) * 4 + 3) as usize] }

    #[test]
    fn a_portrait_runs_out_towards_the_other_one_and_has_no_edge() {
        let art = vec![200u8; 64 * 36 * 4];
        for left in [true, false] {
            let p = portrait((64, 36, &art), 130, 90, left, true, PLAIN, &on(16, 130, 90), [None; 2]);
            let (outer, body, inner) = if left { (0, 40, 128) } else { (129, 89, 1) };
            let red = |x: usize, y: usize| p.rgba[(y * 130 + x) * 4];
            assert_eq!((red(outer, 5), red(body, 5)), (200, 200));
            assert!(red(inner, 5) < 22 && red(outer, 89) < 32, "it ends in the page's own colour");
            assert!(p.rgba.chunks(4).all(|c| c[3] == 255 || c[3] == 0), "solid, or it's slow to draw");
            let hit = portrait((64, 36, &art), 130, 90, left, true, Mood { stunned: true, dim: false, hit: 1 }, &on(16, 130, 90), [None; 2]);
            assert_eq!(hit.rgba[(5 * 130 + body) * 4], 210);
        }
    }

    #[test]
    fn an_upright_portrait_is_the_art_itself_between_its_pixels() {
        // Every pixel its own colour, so a wrong place or a wrong mix shows.
        let art: Vec<u8> = (0..64 * 36).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 7) as u8, (i % 7 * 30) as u8, 255]).collect();
        let (w, h, k, x0, y0) = (100, 80, 2.3, -11.0, -1.7);
        let (side, down) = (vec![0.7; w as usize], vec![0.9; h as usize]);
        let p = upright((64, 36, &art), w, h, (x0, y0, k), (&side, &down), 1.4, 0.55, &Field::new(&on(16, w, h), [None; 2], w, h));
        for (i, got) in p.rgba.chunks(4).enumerate() {
            let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
            let c = sample((64, 36, &art), (x - x0) / k, (y - y0) / k);
            for n in 0..3 {
                let page = [16.0, 18.0, 20.0][n];
                let want = page + ((c[n] * 1.4).min(255.0) - page) * 0.63 * 0.55;
                assert!((got[n] as f32 - want).abs() <= 2.5, "{x} {y}: {} for {want}", got[n]);
            }
        }
    }

    #[test]
    fn a_picture_in_another_size_looks_like_it_would_drawn_that_large() {
        // Half of it can't be seen, and what that has for a colour mustn't show at the edge.
        let art: Vec<u8> = (0..20 * 14).flat_map(|i| if i % 20 < 10 { [(i % 20 * 20) as u8, (i / 20 * 15) as u8, 200, 255] } else { [255, 0, 0, (i % 3 * 60) as u8] }).collect();
        for (w, h, a) in [(11, 9, 1.0), (47, 31, 0.5), (20, 14, 1.0)] {
            let p = sized((20, 14, &art), w, h, (a * 256.0) as u32);
            for (i, got) in p.rgba.chunks(4).enumerate() {
                let (x, y) = (((i as u32 % w) as f32 + 0.5) * 20.0 / w as f32 - 0.5, ((i as u32 / w) as f32 + 0.5) * 14.0 / h as f32 - 0.5);
                let (x, y) = (x.clamp(0.0, 19.0), y.clamp(0.0, 13.0));
                let mut want = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let part = if dx == 1 { x.fract() } else { 1.0 - x.fract() } * if dy == 1 { y.fract() } else { 1.0 - y.fract() };
                    let from = &art[((y as usize + dy).min(13) * 20 + (x as usize + dx).min(19)) * 4..][..4];
                    for c in 0..4 { want[c] += part * from[3] as f32 / 255.0 * if c < 3 { from[c] as f32 } else { 255.0 } }
                }
                // As it's seen: each colour as strong as its alpha.
                for c in 0..3 { assert!((got[c] as f32 * got[3] as f32 / 255.0 - want[c] * a).abs() < 3.0, "{w} {i} {c}: {got:?} for {want:?}") }
                assert!((got[3] as f32 - want[3] * a).abs() < 2.0, "{w} {i}: {got:?} for {want:?}");
            }
        }
        assert_eq!(sized((20, 14, &art), 20, 14, 256).rgba.chunks(4).filter(|p| p[3] > 0).collect::<Vec<_>>(), art.chunks(4).filter(|p| p[3] > 0).collect::<Vec<_>>());
        // Light keeps its colour, and only how strong it is lies in between.
        let light = [[255, 96, 80, 0], [255, 96, 80, 200], [255, 96, 80, 100], [255, 96, 80, 100]].concat();
        assert_eq!(sized((2, 2, &light), 1, 1, 128).rgba, [255, 96, 80, 50]);
    }

    #[test]
    fn a_picture_that_stays_as_it_is_is_made_once() {
        let (mut all, mut made) = (Laid::default(), 0);
        let mut draw = |keys: &[u64]| { all.turn(); for &key in keys { all.get((key, 1, 1, 256), || { made += 1; Some(Picture { w: 1, h: 1, rgba: vec![0; 4] }) }); } (made, all.now.len()) };
        assert_eq!(draw(&[1, 2, 1]), (2, 2));
        assert_eq!(draw(&[2, 3]), (3, 2), "2 is still there");
        assert_eq!(draw(&[1]), (4, 1), "1 went with the drawing it wasn't in");
    }

    #[test]
    fn an_ability_has_no_corners_and_breaks_in_two() {
        use crate::play::Part;
        let icon = vec![100u8; 40 * 40 * 4];
        let whole = soft((40, 40, &icon), Part::Whole);
        assert_eq!((alpha(&whole, 0, 0), alpha(&whole, 20, 20)), (0, 255));
        assert_eq!(whole.rgba[(20 * 40 + 20) * 4], 135);
        let (l, r) = (soft((40, 40, &icon), Part::Left), soft((40, 40, &icon), Part::Right));
        assert_eq!((alpha(&l, 10, 20), alpha(&l, 30, 20), alpha(&r, 10, 20), alpha(&r, 30, 20)), (255, 0, 0, 255));
    }

    #[test]
    fn portraits_stay_under_their_limit_and_the_longest_unused_goes_first() {
        let mut all = Looks::default();
        let look = |champion| Look::Portrait { skin: champion, left: true, over: true, w: MOST / 4000, h: 1000, mood: PLAIN, ground: on(0, 1, 1) };
        let mut made = 0;
        let mut get = |c| { all.get(look(c), || { made += 1; Some(Picture { w: 1, h: 1, rgba: vec![0; 4] }) }); };
        for c in [1, 2, 3, 4, 1, 5, 1, 2] { get(c) }
        assert_eq!(made, 6, "1 was still in use when 5 came, and 2 had gone");
    }

    #[test]
    fn a_portrait_ends_in_the_light_it_throws() {
        let art = vec![200u8; 64 * 36 * 4];
        let red: Tones = [[220.0, 40.0, 40.0]; 6];
        for tones in [[Some(red), None], [Some(red), Some([[40.0, 40.0, 220.0]; 6])]] {
            let g = Ground { lit: tones.map(|t| t.is_some() as i64), ..on(16, 1000, 430) };
            let page = glow(&g, tones);
            let p = portrait((64, 36, &art), 370, 300, true, false, PLAIN, &g, tones);
            let (at, under) = (|x: u32, y: u32, c: u32| (p.rgba[((y * 370 + x) * 4 + c) as usize] as i32, alpha(&p, x, y)), |x: u32, y: u32, c: u32| page.rgba[((y * 1000 + x) * 4 + c) as usize] as i32);
            for y in [0, 150, 299] { for c in 0..3 { let (got, a) = at(366, y, c); assert!(a == 0 || (got - under(366, y, c)).abs() <= 3, "{y} {c}: {got} on {}", under(366, y, c)) } }
            assert!(under(10, 10, 0) > 90 && under(10, 10, 0) < 110 && under(10, 429, 0) <= 18, "it starts strong and is gone at the bottom");
            assert!(page.rgba.chunks(4).all(|c| c[3] == 255), "solid, or it's slow to draw");
        }
    }

    #[test]
    fn a_row_of_the_light_is_the_same_as_each_of_its_pixels() {
        let tones = [Some([[255.0, 0.0, 90.0]; 6]), Some([[0.0, 255.0, 30.0], [9.0; 3], [255.0; 3], [0.0; 3], [80.0, 200.0, 10.0], [70.0; 3]])];
        for page in [0, 16, 255] {
            for tones in [tones, [tones[0], None]] {
                let f = Field::new(&on(page, 97, 61), tones, 97, 61);
                for y in 0..61 { let row = f.row(y); for x in 0..97 { assert_eq!(four(row(x))[..3], std::array::from_fn::<u8, 3, _>(|c| f.at(x, y, c) as u8), "{x} {y}") } }
            }
        }
    }

    #[test]
    fn the_light_has_the_arts_colours() {
        let art: Vec<u8> = (0..60 * 60).flat_map(|i| if i < 60 * 30 { [150, 90, 60, 255] } else { [30, 60, 120, 255] }).collect();
        let t = tones((60, 60, &art));
        assert!(t[0][0] > 150.0 && t[0][2] < 60.0, "stronger than it is: {:?}", t[0]);
        assert!(t[5][2] > t[5][0] * 4.0);
    }

    #[test]
    fn a_poster_runs_out_into_its_card() {
        let art = vec![200u8; 64 * 36 * 4];
        for cut in [Cut::Tile, Cut::Low, Cut::Strip] {
            let p = poster((64, 36, &art), 200, 136, cut, [27, 29, 33], &[]);
            let at = |x: u32, y: u32| (p.rgba[((y * 200 + x) * 4) as usize], alpha(&p, x, y));
            if cut == Cut::Strip { assert!(at(1, 60).0 < 32 && at(198, 60).0 > 110) } else { assert!(at(100, 5) == (200, 255) && at(100, 134).0 < if cut == Cut::Low { 80 } else { 40 }) }
        }
    }

    #[test]
    fn a_posters_foot_has_its_own_light_and_the_art_doesnt() {
        let red = Lamp { at: (100, 136), reach: (200, 95), colour: [255, 40, 40], seep: 200 };
        let [plain, lit] = [&[][..], &[red]].map(|l| poster((64, 36, &vec![200u8; 64 * 36 * 4]), 200, 136, Cut::Tile, [27, 29, 33], l));
        let red = |p: &Picture, y: usize| p.rgba[(y * 200 + 100) * 4] as i32;
        assert!(red(&lit, 134) > red(&plain, 134) + 30 && red(&lit, 5) == red(&plain, 5));
        assert!(lit.rgba.chunks(4).all(|c| c[3] == 255), "solid, or it's slow to draw");
    }

    #[test]
    fn a_card_is_lit_from_the_left_and_only_what_is_chosen_has_an_edge() {
        let lamp = Lamp { at: (26, 31), reach: (300, 170), colour: [60, 200, 220], seep: 240 };
        let blue = |p: &Picture, x: u32, y: u32| p.rgba[((y * 326 + x) * 4 + 2) as usize];
        let [plain, on] = [None, Some([60, 200, 220])].map(|e| card(326, 62, 430, 14, 1, [27, 29, 33], std::slice::from_ref(&lamp), e));
        assert!(blue(&plain, 26, 31) > 70 && blue(&plain, 325, 31) <= 34, "it ends in the card's own colour");
        assert!(blue(&on, 40, 0) > blue(&plain, 40, 0) + 60 && blue(&on, 40, 3) == blue(&plain, 40, 3));
        assert!(blue(&on, 325, 0) > 55 && blue(&on, 325, 30) <= 34, "the card goes on to the right");
        assert!(on.rgba.chunks(4).all(|c| c[3] == 255), "solid, or it's slow to draw");
    }

    #[test]
    fn a_champions_colour_is_the_strongest_in_the_art_and_never_reads_as_good_or_bad() {
        let of = |parts: &[([u8; 3], usize)]| accent((40, 40, &parts.iter().flat_map(|&(c, n)| [c[0], c[1], c[2], 255].repeat(n * 40)).collect::<Vec<_>>()));
        assert_eq!(of(&[([90, 95, 92], 40)]), None, "all grey");
        let (chroma, hue) = of(&[([60, 60, 64], 30), ([40, 90, 230], 10)]).unwrap();
        assert!((250.0..280.0).contains(&hue) && chroma <= 0.125, "{hue}");
        assert!((250.0..280.0).contains(&of(&[([220, 170, 140], 30), ([40, 90, 230], 10)]).unwrap().1), "skin counts for little");
        assert_eq!((steer(10.0), steer(50.0), steer(150.0), steer(177.0), steer(300.0)), (2.0, 54.0, 126.0, 178.0, 300.0));
    }

    #[test]
    fn every_face_is_in_the_strip_clear_of_the_words_and_the_windows_buttons() {
        let all: std::collections::HashMap<i64, [f32; 3]> = serde_json::from_str(include_str!("../../assets/faces.json")).unwrap();
        assert!(all.len() > 170);
        // As wide as a page is, its buttons and the middle of its words, in points.
        for (w, buttons, words) in [(600.0, 138.0, 0.44), (640.0, 138.0, 0.44), (800.0, 115.0, 0.45), (1000.0, 138.0, 0.45), (1600.0, 115.0, 0.5), (2100.0, 100.0, 0.5)] {
            for (c, face) in all.iter().map(|(c, f)| (*c, *f)).chain([(0, face_in(1))]) {
                for left in [true, false] {
                    let (x, wide) = seat(face, left, w, buttons);
                    // Large ones are cut off by their hair, so it's what's around the eyes that counts.
                    let (half, high) = ((face[2] * wide / 2.0).min(38.0), wide * 9.0 / 16.0);
                    let (from, to) = if left { (x - half, x + half) } else { (w - x - half, w - x + half) };
                    let middle = w * words;
                    assert!(if left { from > 0.0 && to < middle - 60.0 } else { to < w - buttons && from > middle + 62.0 }, "{c} at {w}, left {left}: {from} to {to}");
                    assert!(seen(x, left, x, w, buttons) > 0.85, "{c} at {w}");
                    let (edge, top) = (if left { x - face[0] * wide } else { x - (1.0 - face[0]) * wide }, ABOVE + EYES - face[1] * high);
                    assert!(edge <= 0.01 && top <= 0.01 && top + high > ABOVE + STRIP + BELOW, "{c} at {w}: the art reaches every side, {edge} {top}");
                }
            }
        }
    }

    #[test]
    fn a_strip_has_you_left_and_them_right_on_the_page() {
        let (red, blue) = ([200u8, 0, 0, 255].repeat(64 * 36), [0u8, 0, 200, 255].repeat(64 * 36));
        let (on, off) = (Some((64, 36, &red[..])), Some((64, 36, &blue[..])));
        let p = strip([on, off], [face_in(1), face_in(1)], 800, 1.0, 115.0, [16, 18, 20]);
        let at = |p: &Picture, x: usize| [p.rgba[(30 * 800 + x) * 4], p.rgba[(30 * 800 + x) * 4 + 2]];
        assert_eq!((p.h, at(&p, 2), at(&p, 590)), (89, [200, 0], [0, 200]));
        assert!(at(&p, 798)[1] < 30 && p.rgba.chunks(4).all(|c| c[3] == 255), "dark under the window's buttons, and solid");
        let alone = strip([on, None], [face_in(1); 2], 800, 1.0, 115.0, [16, 18, 20]);
        assert_eq!(at(&alone, 590), [16, 20]);
    }

    #[test]
    fn a_very_small_page_has_its_champion_on_the_right() {
        let p = poster((64, 36, &vec![200u8; 64 * 36 * 4]), 200, 72, Cut::Mini, [27, 29, 33], &[]);
        assert_eq!((alpha(&p, 10, 5), p.rgba[(5 * 200 + 160) * 4], alpha(&p, 160, 71) < 255 || p.rgba[(71 * 200 + 160) * 4] < 32), (0, 200, true));
    }

    #[test]
    fn there_is_one_light_at_a_time() {
        let mut all = Looks::default();
        for w in 1..5 { all.get(Look::Glow(on(0, w, 1)), || Some(Picture { w: 1, h: 1, rgba: vec![0; 4] })); }
        assert_eq!(all.0.len(), 1);
    }

    #[test]
    fn the_light_is_yours_above_and_theirs_below() {
        let l = crate::power::Light { y: std::array::from_fn(|i| if i < 17 { 0.0 } else { 1.0 }), whose: std::array::from_fn(|i| if i < 17 { 1.0 } else { -1.0 }), turns: vec![] };
        let p = light(&l, 170, 40, 2.0, true, [[0, 200, 0], [200, 0, 0], [90; 3]]);
        let at = |x: u32, y: u32| &p.rgba[((y * 170 + x) * 4) as usize..][..4];
        assert_eq!((at(50, 1), at(120, 38)), (&[0, 200, 0, 255][..], &[200, 0, 0, 255][..]));
        assert!(alpha(&p, 50, 30) == 0 && alpha(&p, 120, 8) == 0 && alpha(&p, 50, 5) > alpha(&p, 50, 17));
        assert!(alpha(&p, 0, 1) < 20 && alpha(&p, 169, 38) < 20, "its ends run out");
    }

    /// What the quick way leaves out is empty indeed, and the rest is what making every pixel gave.
    fn same(got: &Picture, want: &Picture) {
        assert_eq!((got.w, got.h), (want.w, want.h));
        for (i, (got, want)) in got.rgba.chunks(4).zip(want.rgba.chunks(4)).enumerate() {
            if got[..3] == [0; 3] && got[3] == 0 { assert_eq!(want[3], 0, "{i} left empty"); continue }
            assert_eq!(got[3], want[3], "{i}: alpha");
            assert!((0..3).all(|c| got[c].abs_diff(want[c]) <= 1), "{i}: {got:?} for {want:?}");
        }
    }

    #[test]
    fn what_is_out_of_reach_is_skipped_and_the_rest_is_what_making_every_pixel_gave() {
        let (w, h, line, half) = (120u32, 48u32, 2.0, 1.0);
        let l = crate::power::Light { y: std::array::from_fn(|i| 0.2 + 0.02 * i as f32), whose: std::array::from_fn(|i| 1.0 - 0.13 * i as f32), turns: vec![] };
        let colours = [[0, 200, 0], [200, 0, 0], [90, 90, 90]];
        let (wide, high) = (w as f32, h as f32);
        let place = |x: f32| half + 0.5 + crate::power::smooth(&l.y, 1.0 + x / wide * 17.0) * (high - line - 1.0);
        let across: Vec<(f32, f32, [f32; 3], f32)> = (0..w).map(|x| {
            let x = x as f32 + 0.5;
            let whose = crate::power::at(&l.whose, 1.0 + x / wide * 17.0);
            let side = colours[(whose < 0.0) as usize];
            (place(x), ((place(x + 1.0) - place(x - 1.0)) / 2.0).hypot(1.0), std::array::from_fn(|i| colours[2][i] as f32 + (side[i] as f32 - colours[2][i] as f32) * whose.abs().min(1.0)), (x.min(wide - x) / wide / 0.13).min(1.0))
        }).collect();
        let mid = high / 2.0;
        let every = paint(w, h, |x, y| {
            let (at, slope, c, end) = across[x as usize];
            let stroke = (half + 0.5 - (y - at).abs() / slope).clamp(0.0, 1.0);
            let inside = ((y - at.min(mid) + 0.5).clamp(0.0, 1.0) * (at.max(mid) - y + 0.5).clamp(0.0, 1.0)).min(1.0);
            let under = stroke + inside * (0.1 + 0.75 * ((y - mid).abs() / mid)) * (1.0 - stroke);
            let dot = (line * 0.27 + 0.5 - (x.rem_euclid(line * 1.7) - line * 0.85).hypot(y - mid)).clamp(0.0, 1.0) * 0.8 * (1.0 - stroke);
            let all = dot + under * (1.0 - dot);
            let mix = |i: usize| c[i] + (colours[2][i] as f32 - c[i]) * dot / all.max(0.001);
            [mix(0), mix(1), mix(2), 255.0 * end * all]
        });
        same(&light(&l, w, h, line, true, colours), &every);

        let (cw, ch, own) = (200u32, 60u32, [27, 29, 33]);
        let lamps = [Lamp { at: (26, 31), reach: (300, 170), colour: [60, 200, 220], seep: 240 }, Lamp { at: (150, 60), reach: (60, 40), colour: [255, 40, 40], seep: 400 }];
        let ground = own.map(f32::from);
        let every = (0..cw * ch).flat_map(|i| {
            let (x, y) = (i % cw, i / cw);
            let mut p = [0, 0, 0, 255];
            p[..3].copy_from_slice(&spread(lit(ground, &lamps, x as f32 + 0.5, y as f32 + 0.5), x as usize, y as usize));
            p
        }).collect();
        same(&card(cw, ch, 430, 14, 1, own, &lamps, None), &Picture { w: cw, h: ch, rgba: every });
        assert!(card(cw, ch, 430, 14, 1, own, &[], None).rgba.chunks(4).all(|p| p[3] == 255 && p[..3] == own), "a card no light reaches is its own colour");

        let (size, rim) = (40u32, 9u32);
        let r = size as f32 / 2.0;
        let all = size + 2 * rim;
        let every = paint(all, all, |x, y| {
            let d = (x - all as f32 / 2.0).hypot(y - all as f32 / 2.0);
            let inside = (r - d + 0.5).clamp(0.0, 1.0);
            let shine = 0.38 * (1.0 - d / (0.72 * r)).clamp(0.0, 1.0);
            let around = 0.55 * (1.0 - (d - r) / rim as f32).clamp(0.0, 1.0).powi(2);
            [255.0, 96.0, 80.0, 255.0 * (shine * inside + around * (1.0 - inside))]
        });
        same(&halo(size, rim, [255, 96, 80]), &every);

        let (size, round, rim) = (36u32, 8u32, 6u32);
        let all = size + 2 * rim;
        let every = paint(all, all, |x, y| {
            let far = |v: f32| (v - all as f32 / 2.0).abs() - size as f32 / 2.0 + round as f32;
            let d = far(x).max(0.0).hypot(far(y).max(0.0)) + far(x).max(far(y)).min(0.0) - round as f32;
            [200.0, 200.0, 200.0, if d < -2.0 { 0.0 } else { 255.0 * 0.2 * (1.0 - d.max(0.0) / rim as f32).max(0.0).powi(2) }]
        });
        same(&around(size, round, rim, [200, 200, 200]), &every);

        for z in [40u32, 41u32] {
            let art = vec![200u8; (z * z * 4) as usize];
            let icon = (z, z, &art[..]);
            for part in [crate::play::Part::Whole, crate::play::Part::Left, crate::play::Part::Right] {
                let every = paint(z, z, |x, y| {
                    let (dx, dy) = (x / z as f32 - 0.5, y / z as f32 - 0.5);
                    if match part { crate::play::Part::Left => dx > 0.0, crate::play::Part::Right => dx < 0.0, _ => false } { return [0.0; 4] }
                    let a = 1.0 - ((dx.hypot(dy) - 0.33) / 0.18).clamp(0.0, 1.0);
                    let c = sample(icon, (0.5 + dx * 0.9) * z as f32, (0.5 + dy * 0.9) * z as f32).map(|v| (v * 1.35).min(255.0));
                    [c[0], c[1], c[2], a * 255.0]
                });
                same(&soft(icon, part), &every);
            }
        }
    }
}
