//! Pictures made ready for the top of the window: champions that run out into the page, and abilities without a frame.
//! Rune copies a solid picture that's drawn pixel for pixel about a hundred times faster than any other, so a portrait
//! is made for the size it's drawn at, on the colour of the page, and everything that happens to it is painted into it.

use rune::Pixels;

/// How much more art there is outside a portrait's place, for when somebody leans in.
pub const OVER: f32 = 0.30;

/// How far a stunned champion hangs over.
const TILT: f32 = 0.035;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mood { /** They can't do anything. */ pub stunned: bool, /** They wait, or can't be hit. */ pub dim: bool, /** How bright a hit lights them up, from 0 to 2. */ pub hit: u8 }
pub const PLAIN: Mood = Mood { stunned: false, dim: false, hit: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Left, Middle, Right }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// `w` and `h` are in pixels, with the art outside its place. `page` is the colour behind it.
    Portrait { champion: i64, left: bool, w: u32, h: u32, mood: Mood, page: [u8; 3] },
    /// An ability with a soft rim. Its two halves are for when it's stopped.
    Soft(String, crate::play::Part),
    Used(String),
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
}

/// The last ones made, the longest unused first. Portraits are large, so together they have a limit.
#[derive(Default)]
pub struct Looks(Vec<(Look, Pixels)>);

/// In pixels: 10 MB, what one lane needs in a large window.
const MOST: u32 = 2_500_000;

impl Looks {
    pub fn get(&mut self, look: Look, make: impl FnOnce() -> Option<Picture>) -> Option<Pixels> {
        if let Some(i) = self.0.iter().position(|l| l.0 == look) {
            let l = self.0.remove(i);
            self.0.push(l);
            return self.0.last().map(|l| l.1.clone());
        }
        let p = make()?;
        let p = Pixels::from_rgba(p.w, p.h, p.rgba);
        let size = |l: &Look| match l { Look::Portrait { w, h, .. } => w * h, _ => 0 };
        while size(&look) > 0 && self.0.iter().map(|l| size(&l.0)).sum::<u32>() + size(&look) > MOST {
            let Some(i) = self.0.iter().position(|l| size(&l.0) > 0) else { break };
            self.0.remove(i);
        }
        if self.0.len() >= 40 { self.0.remove(0); }
        self.0.push((look, p.clone()));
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

/// Where a portrait shrinks and tilts about, as parts of its size. `left` is the side it stands on.
pub fn anchor(left: bool) -> (f32, f32) { (if left { 0.4 + OVER } else { 0.6 } / (1.0 + OVER), 0.42) }

/// Riot's splash, running out into the page towards the middle and the bottom.
pub fn portrait(art: (u32, u32, &[u8]), w: u32, h: u32, left: bool, mood: Mood, page: [u8; 3]) -> Picture {
    let (wide, high) = (w as f32, h as f32);
    let own = wide / (1.0 + OVER);
    let k = (wide / art.0 as f32).max(high / art.1 as f32);
    let (iw, ih) = (art.0 as f32 * k, art.1 as f32 * k);
    // The champion stands in the middle of the art, so that goes in the middle of what's seen at rest.
    let middle = if left { wide - own / 2.0 } else { own / 2.0 };
    let (x0, y0) = ((middle - iw / 2.0).max(wide - iw).min(0.0), (high - ih) * 0.3);
    let side: Vec<f32> = (0..w).map(|x| {
        let x = x as f32 + 0.5;
        stops(if left { x - (wide - own) } else { own - x } / own, &[(0.0, 1.0), (0.42, 1.0), (0.72, 0.5), (1.0, 0.0)])
    }).collect();
    let down: Vec<f32> = (0..h).map(|y| stops((y as f32 + 0.5) / high, &[(0.0, 1.0), (0.45, 1.0), (0.80, 0.28), (1.0, 0.06)])).collect();
    let light = [1.0, 1.4, 1.8][mood.hit.min(2) as usize];
    let seen = if mood.dim { 0.55 } else { 1.0 };
    if !mood.stunned { return upright(art, w, h, (x0, y0, k), (&side, &down), light, seen, page) }
    let (sin, cos) = (TILT * if left { -1.0 } else { 1.0 }).sin_cos();
    let (ax, ay) = (anchor(left).0 * wide, anchor(left).1 * high);
    let page = page.map(f32::from);
    paint(w, h, |x, y| {
        let a = side[x as usize] * down[y as usize];
        if a < 0.002 { return [0.0; 4] }
        let (dx, dy) = (x - ax, y - ay);
        let c = sample(art, (ax + dx * cos + dy * sin - x0) / k, (ay + dy * cos - dx * sin - y0) / k);
        let c = grey(c, 0.75);
        let c: [f32; 3] = std::array::from_fn(|i| page[i] + ((c[i] * light).min(255.0) - page[i]) * a * seen);
        [c[0], c[1], c[2], 255.0]
    })
}

/// The same for one that doesn't tilt, which is nearly every one: in whole numbers, as it's made while the lane plays.
/// `place` is where the art starts and how much larger it's drawn; `ends` how much of it is seen across and down.
fn upright(art: (u32, u32, &[u8]), w: u32, h: u32, place: (f32, f32, f32), ends: (&[f32], &[f32]), light: f32, seen: f32, page: [u8; 3]) -> Picture {
    let (x0, y0, k) = place;
    // The two nearest pixels and how far it is to the second, out of 256.
    let near = |at: f32, most: u32| { let at = (at - 0.5).clamp(0.0, most as f32 - 1.0); (at as usize, (at as usize + 1).min(most as usize - 1), (at.fract() * 256.0) as u32) };
    let across: Vec<_> = (0..w).map(|x| { let (a, b, f) = near((x as f32 + 0.5 - x0) / k, art.0); (a * 4, b * 4, f) }).collect();
    let (light, line) = ((light * 256.0) as u32, art.0 as usize * 4);
    let mut rgba = vec![0; (w * h * 4) as usize];
    for (y, out) in rgba.chunks_exact_mut((w * 4).max(4) as usize).enumerate() {
        let (top, low, fy) = near((y as f32 + 0.5 - y0) / k, art.1);
        let (top, low) = (&art.2[top * line..][..line], &art.2[low * line..][..line]);
        for ((p, &(l, r, fx)), side) in out.chunks_exact_mut(4).zip(&across).zip(ends.0) {
            let a = side * ends.1[y];
            if a < 0.002 { continue }
            let a = (a * seen * 256.0) as i32;
            for c in 0..3 {
                let mix = |line: &[u8]| line[l + c] as u32 * (256 - fx) + line[r + c] as u32 * fx;
                let v = (mix(top) * (256 - fy) + mix(low) * fy + 0x8000) >> 16;
                let (v, page) = ((v * light >> 8).min(255) as i32, page[c] as i32);
                p[c] = (page + ((v - page) * a + 128 >> 8)) as u8;
            }
            p[3] = 255;
        }
    }
    Picture { w, h, rgba }
}

/// A light between the two champions: high where you're ahead, low where they are, and brighter the further it is from even.
/// `colours` are yours, theirs and even.
pub fn light(l: &crate::power::Light, w: u32, h: u32, line: f32, fade: bool, colours: [[u8; 3]; 3]) -> Picture {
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
    let mid = high / 2.0;
    paint(w, h, |x, y| {
        let (at, slope, c, end) = across[x as usize];
        let stroke = (half + 0.5 - (y - at).abs() / slope).clamp(0.0, 1.0);
        // Its edge at the middle and at the line is soft too.
        let inside = ((y - at.min(mid) + 0.5).clamp(0.0, 1.0) * (at.max(mid) - y + 0.5).clamp(0.0, 1.0)).min(1.0);
        let fill = inside * (0.1 + 0.75 * ((y - mid).abs() / mid));
        let under = stroke + fill * (1.0 - stroke);
        // A dotted line where nobody is ahead, behind the curve. The small curves in lists go without.
        let dot = if fade { (line * 0.27 + 0.5 - (x.rem_euclid(line * 1.7) - line * 0.85).hypot(y - mid)).clamp(0.0, 1.0) * 0.8 * (1.0 - stroke) } else { 0.0 };
        let all = dot + under * (1.0 - dot);
        let mix = |i: usize| c[i] + (colours[2][i] as f32 - c[i]) * dot / all.max(0.001);
        [mix(0), mix(1), mix(2), 255.0 * end * all]
    })
}

/// The page's colour in the top right corner, running out to the left and at the bottom.
pub fn corner(w: u32, h: u32, page: [u8; 3]) -> Picture {
    let [r, g, b] = page.map(f32::from);
    paint(w, h, |x, y| { let (x, y) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32); [r, g, b, 217.0 * x * ((1.0 - y) / 0.6).min(1.0)] })
}

/// An ability's picture fading out at the rim, a little brighter than it is: light, not a button.
pub fn soft(icon: (u32, u32, &[u8]), part: crate::play::Part) -> Picture {
    let z = icon.0;
    let size = z as f32;
    paint(z, z, |x, y| {
        let (dx, dy) = (x / size - 0.5, y / size - 0.5);
        if match part { crate::play::Part::Left => dx > 0.0, crate::play::Part::Right => dx < 0.0, _ => false } { return [0.0; 4] }
        let a = 1.0 - ((dx.hypot(dy) - 0.33) / 0.18).clamp(0.0, 1.0);
        let c = sample(icon, (0.5 + dx * 0.9) * size, (0.5 + dy * 0.9) * icon.1 as f32).map(|v| (v * 1.35).min(255.0));
        [c[0], c[1], c[2], a * 255.0]
    })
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
    const RIM: f32 = 0.13;
    let (c, most) = if bad { ([255.0, 96.0, 80.0], 0.42) } else { ([236.0, 238.0, 240.0], 0.26) };
    paint(128, 64, |x, y| {
        let t = x / 128.0;
        let across = match side {
            Side::Left => stops(t, &[(0.0, 0.1), (0.6, 0.35), (1.0 - RIM, 1.0), (1.0, 0.0)]),
            Side::Right => stops(t, &[(0.0, 0.0), (RIM, 1.0), (0.4, 0.35), (1.0, 0.1)]),
            Side::Middle => stops(t, &[(0.0, 0.0), (RIM, 1.0), (0.5, 0.45), (1.0 - RIM, 1.0), (1.0, 0.0)]),
        };
        let down = stops(y / 64.0, &[(0.0, 0.0), (0.2, 0.12), (0.5, 1.0), (0.62, 0.9), (0.85, 0.12), (1.0, 0.0)]);
        [c[0], c[1], c[2], 255.0 * most * across * down]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(p: &Picture, x: u32, y: u32) -> u8 { p.rgba[((y * p.w + x) * 4 + 3) as usize] }

    #[test]
    fn a_portrait_runs_out_towards_the_other_one_and_has_no_edge() {
        let art = vec![200u8; 64 * 36 * 4];
        for left in [true, false] {
            let p = portrait((64, 36, &art), 130, 90, left, PLAIN, [16, 18, 20]);
            let (outer, inner) = if left { (0, 128) } else { (129, 1) };
            let red = |x: usize, y: usize| p.rgba[(y * 130 + x) * 4];
            assert_eq!((red(outer, 5), red(65, 5)), (200, 200));
            assert!(red(inner, 5) < 22 && red(outer, 89) < 32, "it ends in the page's own colour");
            assert!(p.rgba.chunks(4).all(|c| c[3] == 255 || c[3] == 0), "solid, or it's slow to draw");
            let hit = portrait((64, 36, &art), 130, 90, left, Mood { stunned: true, dim: false, hit: 1 }, [16, 18, 20]);
            assert_eq!(hit.rgba[(5 * 130 + 65) * 4], 210);
        }
    }

    #[test]
    fn an_upright_portrait_is_the_art_itself_between_its_pixels() {
        // Every pixel its own colour, so a wrong place or a wrong mix shows.
        let art: Vec<u8> = (0..64 * 36).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 7) as u8, (i % 7 * 30) as u8, 255]).collect();
        let (w, h, k, x0, y0) = (100, 80, 2.3, -11.0, -1.7);
        let (side, down) = (vec![0.7; w as usize], vec![0.9; h as usize]);
        let p = upright((64, 36, &art), w, h, (x0, y0, k), (&side, &down), 1.4, 0.55, [16, 18, 20]);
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
        let look = |champion| Look::Portrait { champion, left: true, w: MOST / 4000, h: 1000, mood: PLAIN, page: [0; 3] };
        let mut made = 0;
        let mut get = |c| { all.get(look(c), || { made += 1; Some(Picture { w: 1, h: 1, rgba: vec![0; 4] }) }); };
        for c in [1, 2, 3, 4, 1, 5, 1, 2] { get(c) }
        assert_eq!(made, 6, "1 was still in use when 5 came, and 2 had gone");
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
}
