//! The surface of the clay: dents, thumb marks and the rings of fingerprints, as one small tile that repeats. It holds how
//! the surface leans, not how high it is, so a renderer only has to look once.

use crate::space::hills;

/// Places each way, and how many of the logo's units they cover.
pub const GRAIN: usize = 128;
pub const SPAN: f32 = 380.0;

/// How the surface rises at each place, along x and along y.
pub fn grain() -> Vec<[f32; 2]> {
    let step = SPAN / GRAIN as f32;
    let heights = heights(step);
    let at = |x: usize, y: usize| heights[y % GRAIN * GRAIN + x % GRAIN];
    let last = GRAIN - 1;
    let lean = |i: usize| {
        let (x, y) = (i % GRAIN, i / GRAIN);
        [(at(x + 1, y) - at(x + last, y)) / (2.0 * step), (at(x, y + 1) - at(x, y + last)) / (2.0 * step)]
    };
    (0..GRAIN * GRAIN).map(lean).collect()
}

fn heights(step: f32) -> Vec<f32> {
    let wave = |x: f32, y: f32, every: i32, z: f32| hills([x / SPAN * every as f32, y / SPAN * every as f32, z], every);
    let mut dice = 77_u32;
    let mut roll = move || {
        dice = (dice ^ dice >> 15).wrapping_mul(2_246_822_519).wrapping_add(0x9e37_79b9);
        (dice ^ dice >> 13) as f32 / 4_294_967_296.0
    };
    /// Where a finger pressed: its middle, how it was turned, how narrow, how wide, how deep its rings.
    struct Print([f32; 7]);
    let prints: Vec<Print> = (0..7).map(|_| Print([roll() * SPAN, roll() * SPAN, roll() * std::f32::consts::PI, 0.62 + roll() * 0.3, 26.0 + roll() * 20.0, 0.13 + roll() * 0.08, roll() * 9.0])).collect();
    let mut all = Vec::with_capacity(GRAIN * GRAIN);
    for row in 0..GRAIN {
        for column in 0..GRAIN {
            let (x, y) = (column as f32 * step, row as f32 * step);
            let mut high = 2.5 * wave(x, y, 6, 0.3) + 0.95 * wave(x, y, 14, 4.3) + 0.2 * wave(x, y, 34, 8.3);
            for Print([px, py, lean, narrow, wide, deep, seed]) in &prints {
                let near = |d: f32| d - SPAN * (d / SPAN).round();
                let (dx, dy) = (near(x - px), near(y - py));
                let (s, c) = lean.sin_cos();
                let far = (dx * c + dy * s).hypot((dy * c - dx * s) / narrow) + 3.2 * wave(x, y, 12, seed + 0.5);
                let fade = (-(far / wide).powi(2) * 1.1).exp() * (0.55 + 1.5 * wave(x, y, 9, seed + 3.5)).clamp(0.0, 1.0);
                // Wider apart than on a finger: at his size true ones would be finer than a pixel.
                high += deep * fade * (far * std::f32::consts::TAU / 11.0).sin() * 2.0 - 1.7 * (-(far / wide).powi(2) * 1.8).exp();
            }
            all.push(high);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_has_no_seam() {
        let grain = grain();
        let jump = |a: usize, b: usize| (grain[a][0] - grain[b][0]).abs().max((grain[a][1] - grain[b][1]).abs());
        let inside = (0..GRAIN * GRAIN).filter(|i| i % GRAIN + 1 < GRAIN).map(|i| jump(i, i + 1)).fold(0.0, f32::max);
        let seam = (0..GRAIN).map(|y| jump(y * GRAIN + GRAIN - 1, y * GRAIN)).fold(0.0, f32::max);
        assert!(seam <= inside, "{seam} at the seam, {inside} inside");
    }
}
