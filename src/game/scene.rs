//! The little lane drawings: where everything stands at a moment of the loop. Both the game panel
//! (`panel.rs`) and the Build page (`ui/lane.rs`) draw from this, so they always tell the same story.
//! A stage is 194 wide and 62 high; one loop takes four seconds.

use crate::cards::{Act, Scene};

pub const WIDTH: f32 = 194.0;
pub const HEIGHT: f32 = 62.0;
pub const SECONDS: f32 = 4.0;
/// Token size, and the line both champions stand on.
pub const TOKEN: f32 = 38.0;
const FLOOR: f32 = 38.0;
const FOE: f32 = 150.0;
const TOP: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// A champion. `glow` is how far you follow the advice (0 to 1), `ring` how wide the gold ring is.
    Foe { x: f32, y: f32, ring: f32, alpha: f32 },
    Me { x: f32, y: f32, act: Act, glow: f32 },
    /// The skillshot: its right end, its length and how visible it is.
    Hook { x: f32, y: f32, width: f32, alpha: f32 },
    Dot { x: f32, y: f32, alpha: f32 },
    Meter { x: f32, y: f32, full: f32 },
}

/// CSS ease-in-out: cubic-bezier(0.42, 0, 0.58, 1), solved for t from x.
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let mut t = x;
    for _ in 0..6 {
        let u = 1.0 - t;
        let at = 3.0 * u * u * t * 0.42 + 3.0 * u * t * t * 0.58 + t * t * t;
        let slope = 3.0 * u * u * 0.42 + 6.0 * u * t * 0.16 + 3.0 * t * t * 0.42;
        if slope.abs() < 1e-5 { break }
        t = (t - (at - x) / slope).clamp(0.0, 1.0);
    }
    3.0 * (1.0 - t) * t * t + t * t * t
}

/// Keyframes, eased from each one to the next.
fn keys(p: f32, all: &[(f32, f32)]) -> f32 {
    if p <= all[0].0 { return all[0].1 }
    for w in all.windows(2) {
        let ((t0, a), (t1, b)) = (w[0], w[1]);
        if p <= t1 { return a + (b - a) * if t1 > t0 { ease((p - t0) / (t1 - t0)) } else { 1.0 } }
    }
    all[all.len() - 1].1
}

/// The moment that explains the scene best when nothing moves.
pub fn still(scene: Scene) -> f32 {
    match scene { Scene::Hook => 0.19, Scene::Rush => 0.30, Scene::Ghost => 0.50, _ => 0.75 }
}

fn leave(p: f32, x: f32) -> Mark {
    let at = [(0.0, 0.0), (0.46, 0.0), (0.64, 1.0), (0.90, 1.0), (1.0, 0.0)];
    let k = keys(p, &at);
    Mark::Me { x: x - 66.0 * k, y: FLOOR, act: Act::Out, glow: k }
}

fn go_in(p: f32) -> Mark {
    let k = keys(p, &[(0.0, 0.0), (0.46, 0.0), (0.60, 1.0), (0.88, 1.0), (1.0, 0.0)]);
    Mark::Me { x: 60.0 + 54.0 * k, y: FLOOR, act: Act::In, glow: k }
}

/// Everything on the stage, back to front. `p` is how far the loop is, 0 to 1.
pub fn marks(scene: Scene, p: f32) -> Vec<Mark> {
    let foe = |x: f32, ring: f32, alpha: f32| Mark::Foe { x, y: FLOOR, ring, alpha };
    match scene {
        Scene::Hook => {
            let alpha = keys(p, &[(0.0, 0.0), (0.14, 0.0), (0.15, 1.0), (0.38, 1.0), (0.39, 0.0), (1.0, 0.0)]);
            let width = keys(p, &[(0.0, 0.0), (0.14, 0.0), (0.28, 100.0), (0.38, 0.0), (1.0, 0.0)]);
            let k = keys(p, &[(0.0, 0.0), (0.44, 0.0), (0.58, 1.0), (0.88, 1.0), (1.0, 0.0)]);
            let y = FLOOR + keys(p, &[(0.0, 0.0), (0.12, 0.0), (0.24, -24.0), (0.44, -24.0), (0.58, 0.0), (1.0, 0.0)]);
            let mut all = vec![foe(FOE, 0.0, 1.0)];
            if alpha > 0.004 { all.push(Mark::Hook { x: 134.0, y: FLOOR, width, alpha }) }
            all.push(Mark::Me { x: 60.0 + 54.0 * k, y, act: Act::In, glow: k });
            all
        }
        Scene::Stack(n) => {
            let n = n.min(3);
            let mut all = vec![foe(FOE, 0.0, 1.0), leave(p, 104.0)];
            for i in 0..n {
                let start = 0.08 + 0.12 * i as f32;
                let alpha = keys(p, &[(start, 0.15), (start + 0.02, 1.0), (0.92, 1.0), (1.0, 0.15)]);
                all.push(Mark::Dot { x: 104.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 16.0, y: TOP, alpha });
            }
            all
        }
        Scene::Rush => {
            let x = FOE + keys(p, &[(0.0, 0.0), (0.08, 0.0), (0.22, -62.0), (0.38, 0.0), (1.0, 0.0)]);
            vec![go_in(p), foe(x, keys(p, &[(0.0, 5.0), (0.38, 5.0), (0.42, 0.0), (1.0, 0.0)]), 1.0)]
        }
        Scene::Ghost => {
            let x = FOE + keys(p, &[(0.0, 0.0), (0.12, 0.0), (0.28, -46.0), (0.90, -46.0), (1.0, 0.0)]);
            vec![foe(FOE, 0.0, 0.35), foe(x, 0.0, 1.0), leave(p, 60.0)]
        }
        Scene::Back => {
            let x = FOE + keys(p, &[(0.0, -46.0), (0.14, -46.0), (0.28, 0.0), (0.92, 0.0), (1.0, -46.0)]);
            vec![foe(FOE, 0.0, 0.35), foe(x, 0.0, 1.0), go_in(p)]
        }
        Scene::Stance => vec![foe(FOE, keys(p, &[(0.0, 6.0), (0.44, 6.0), (0.50, 0.0), (1.0, 0.0)]), 1.0), go_in(p)],
        Scene::Up => vec![foe(FOE, 6.0, 1.0), leave(p, 104.0)],
        Scene::Bar(n) => {
            let most = if n == 0 { 1.0 } else { (n as f32 / 100.0).min(1.0) };
            let full = keys(p, &[(0.0, 0.10), (0.42, most), (0.92, most), (1.0, 0.10)]);
            vec![foe(FOE, 0.0, 1.0), leave(p, 104.0), Mark::Meter { x: FOE, y: TOP, full }]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Scene; 8] = [Scene::Hook, Scene::Stack(3), Scene::Rush, Scene::Ghost, Scene::Back, Scene::Stance, Scene::Up, Scene::Bar(50)];

    #[test]
    fn nobody_jumps_when_the_loop_starts_over() {
        let at = |s, p| marks(s, p).iter().filter_map(|m| if let Mark::Foe { x, y, .. } | Mark::Me { x, y, .. } = m { Some((x.round(), y.round())) } else { None }).collect::<Vec<_>>();
        for s in ALL { assert_eq!(at(s, 0.0), at(s, 1.0), "{s:?}") }
    }

    #[test]
    fn the_enemy_stays_on_the_stage() {
        for s in ALL { for i in 0..=100 { for m in marks(s, i as f32 / 100.0) {
            if let Mark::Foe { x, .. } = m { assert!((TOKEN / 2.0..=WIDTH - TOKEN / 2.0).contains(&x), "{s:?} at {i}: {x}") }
        } } }
    }

    #[test]
    fn you_move_the_way_the_words_say() {
        let me = |s, p| marks(s, p).into_iter().find_map(|m| if let Mark::Me { x, act, glow, .. } = m { Some((x, act, glow)) } else { None }).unwrap();
        for s in ALL {
            let ((from, act, _), (to, _, glow)) = (me(s, 0.0), me(s, 0.75));
            assert_eq!(glow, 1.0, "{s:?}");
            assert_eq!(to > from, act == Act::In, "{s:?}");
        }
    }
}
