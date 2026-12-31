//! A small renderer without a graphics card: triangles with depth, one large soft light worked out for every pixel, the grain
//! of the clay, smooth edges, a shadow on the ground. The picture is what both systems take for a transparent window: BGRA,
//! colours times alpha. It draws for Windows, where it is cheaper than waking the graphics card, for Pi's page and for
//! pictures; the Mac draws the same with Metal (`system/macos/metal.rs`): whoever changes one changes the other.
//!
//! First it finds which triangle each sample shows, then it lights each pixel once for every triangle in it, which is one
//! almost everywhere: what is covered costs no light.

use crate::clay::{Clay, Corner};
use crate::form::CANVAS;
use crate::grain::{GRAIN, SPAN, grain};
use crate::space::{V3, cross, dot, mix, sub, times, unit};

/// Each pixel is this many samples wide and high.
const FINE: usize = 2;
const SAMPLES: usize = FINE * FINE;
const NOTHING: u32 = u32::MAX;

/// Towards the light, towards the viewer, and halfway between.
const LIGHT: V3 = crate::blocks::LIGHT;
const VIEW: V3 = [-0.015, 0.085, 0.996];
const HALFWAY: V3 = [-0.250, 0.405, 0.880];

pub struct Painter {
    grain: Vec<[f32; 2]>,
    /// Linear light, in 1023 steps, as a screen takes it.
    screen: Vec<u8>,
    /// Pixels each way.
    pub size: usize,
    /// The picture, from the top left.
    pub pixels: Vec<u32>,
    /// For each sample how near it is, and the triangle seen there.
    depth: Vec<f32>,
    seen: Vec<u32>,
    /// The rows of samples drawn on last time, to clear.
    used: (usize, usize),
    triangles: Vec<Triangle>,
}

/// A triangle on the canvas. `b` and `c` say how much of its second and third corner there is at a place: `x`, `y`, `1`.
#[derive(Clone, Copy)]
struct Triangle {
    corners: [u16; 3],
    b: V3,
    c: V3,
}

impl Painter {
    /// A painter for a canvas `scale` pixels to each of his own points.
    pub fn new(scale: f32) -> Painter {
        let size = (CANVAS * scale).ceil() as usize;
        let samples = size * size * SAMPLES;
        Painter {
            grain: grain(),
            screen: (0..1024).map(|i| ((i as f32 / 1023.0).powf(1.0 / 2.2) * 255.0).round() as u8).collect(),
            size,
            pixels: vec![0; size * size],
            depth: vec![f32::MIN; samples],
            seen: vec![NOTHING; samples],
            used: (0, 0),
            triangles: Vec::new(),
        }
    }

    pub fn paint(&mut self, clay: &Clay) {
        let fine = self.size * FINE;
        let scale = fine as f32 / CANVAS;
        let (from, to) = self.used;
        self.depth[from * fine..to * fine].fill(f32::MIN);
        self.seen[from * fine..to * fine].fill(NOTHING);
        self.pixels[from / FINE * self.size..to.div_ceil(FINE) * self.size].fill(0);
        self.used = (fine, 0);
        self.triangles.clear();
        for t in clay.order.chunks_exact(3) {
            let corners = [t[0], t[1], t[2]];
            let places = corners.map(|i| {
                let [x, y, z] = clay.corners[i as usize].at;
                [x * scale, y * scale, z]
            });
            if let Some(triangle) = Triangle::new(corners, places) {
                let id = self.triangles.len() as u32;
                self.triangles.push(triangle);
                find(&mut self.depth, &mut self.seen, fine, &mut self.used, id, &triangle, places);
            }
        }
        self.used = (self.used.0.min(self.used.1), self.used.1);
        self.light(clay);
        self.shadows(clay);
    }

    /// Makes pixels of the samples.
    fn light(&mut self, clay: &Clay) {
        let fine = self.size * FINE;
        for row in self.used.0 / FINE..self.used.1.div_ceil(FINE) {
            for column in 0..self.size {
                let first = row * FINE * fine + column * FINE;
                let seen = [self.seen[first], self.seen[first + 1], self.seen[first + fine], self.seen[first + fine + 1]];
                if seen == [NOTHING; SAMPLES] {
                    continue;
                }
                let middle = [(column * FINE + 1) as f32, (row * FINE + 1) as f32];
                let lit = |id: u32| {
                    let triangle = &self.triangles[id as usize];
                    let light = shade(triangle, triangle.corners.map(|i| &clay.corners[i as usize]), &self.grain, middle);
                    light.map(|v| u32::from(self.screen[(v.clamp(0.0, 1.0) * 1023.0) as usize]))
                };
                let (colour, hits) = if seen == [seen[0]; SAMPLES] {
                    (lit(seen[0]).map(|v| v * SAMPLES as u32), SAMPLES as u32)
                } else {
                    let mut sum = ([0; 3], 0);
                    let mut last = (NOTHING, [0; 3]);
                    for id in seen.into_iter().filter(|id| *id != NOTHING) {
                        if id != last.0 {
                            last = (id, lit(id));
                        }
                        sum = ([0, 1, 2].map(|i| sum.0[i] + last.1[i]), sum.1 + 1);
                    }
                    sum
                };
                let alpha = 255 * hits / SAMPLES as u32;
                let [red, green, blue] = colour.map(|v| (v / SAMPLES as u32).min(alpha));
                self.pixels[row * self.size + column] = alpha << 24 | red << 16 | green << 8 | blue;
            }
        }
    }

    /// Lays the shadows under what is there.
    fn shadows(&mut self, clay: &Clay) {
        let scale = self.size as f32 / CANVAS;
        for shadow in &clay.shadows {
            let ([x, y], [w, h]) = (shadow.at.map(|v| v * scale), shadow.size.map(|v| v * scale));
            let edge = |v: f32| (v.max(0.0) as usize).min(self.size);
            let rows = edge(y - h)..edge(y + h + 1.0);
            self.used = (self.used.0.min(rows.start * FINE), self.used.1.max(rows.end * FINE));
            for row in rows {
                for column in edge(x - w)..edge(x + w + 1.0) {
                    let (dx, dy) = ((column as f32 + 0.5 - x) / w, (row as f32 + 0.5 - y) / h);
                    let k = (1.0 - dx * dx - dy * dy).max(0.0);
                    let pixel = &mut self.pixels[row * self.size + column];
                    let under = 255 - (*pixel >> 24);
                    let dark = (shadow.dark * k * k * under as f32) as u32;
                    // Nearly black, a little warm.
                    *pixel += (dark << 24) | ((dark / 20) << 16) | ((dark / 33) << 8) | (dark / 25);
                }
            }
        }
    }
}

impl Triangle {
    fn new(corners: [u16; 3], [a, b, c]: [V3; 3]) -> Option<Triangle> {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-4 {
            return None;
        }
        let part_of = |x: f32, y: f32| [x, y, -(a[0] * x + a[1] * y)];
        let b_part = part_of((c[1] - a[1]) / area, -(c[0] - a[0]) / area);
        let c_part = part_of(-(b[1] - a[1]) / area, (b[0] - a[0]) / area);
        Some(Triangle { corners, b: b_part, c: c_part })
    }
}

/// Marks the samples where the triangle is nearest.
fn find(depth: &mut [f32], seen: &mut [u32], fine: usize, used: &mut (usize, usize), id: u32, t: &Triangle, [a, b, c]: [V3; 3]) {
    let edge = |low: f32| (low - 0.5).ceil().clamp(0.0, fine as f32) as usize;
    let (left, right) = (edge(a[0].min(b[0]).min(c[0])), edge(a[0].max(b[0]).max(c[0])));
    let (top, bottom) = (edge(a[1].min(b[1]).min(c[1])), edge(a[1].max(b[1]).max(c[1])));
    if left >= right || top >= bottom {
        return;
    }
    *used = (used.0.min(top), used.1.max(bottom));
    let (z, zb, zc) = (a[2], b[2] - a[2], c[2] - a[2]);
    for y in top..bottom {
        let (dx, dy) = (left as f32 + 0.5, y as f32 + 0.5);
        let mut wb = dx * t.b[0] + dy * t.b[1] + t.b[2];
        let mut wc = dx * t.c[0] + dy * t.c[1] + t.c[2];
        for i in y * fine + left..y * fine + right {
            // Neighbours share their edge: a hair of overlap leaves no gap.
            if wb >= -1e-3 && wc >= -1e-3 && wb + wc <= 1.001 {
                let near = z + zb * wb + zc * wc;
                if near > depth[i] {
                    depth[i] = near;
                    seen[i] = id;
                }
            }
            wb += t.b[0];
            wc += t.c[0];
        }
    }
}

/// The light that comes from the triangle at a place on the canvas.
fn shade(t: &Triangle, [a, b, c]: [&Corner; 3], grain: &[[f32; 2]], [x, y]: [f32; 2]) -> V3 {
    let wb = (x * t.b[0] + y * t.b[1] + t.b[2]).clamp(0.0, 1.0);
    let wc = (x * t.c[0] + y * t.c[1] + t.c[2]).clamp(0.0, 1.0 - wb);
    let wa = 1.0 - wb - wc;
    let of = |a: V3, b: V3, c: V3| [0, 1, 2].map(|i| a[i] * wa + b[i] * wb + c[i] * wc);
    let one = |a: f32, b: f32, c: f32| a * wa + b * wb + c * wc;
    let gloss = one(a.gloss, b.gloss, c.gloss);
    let mut n = unit(of(a.normal, b.normal, c.normal));
    // The grain is laid on from the side the piece of clay faces most.
    let on = of(a.on, b.on, c.on);
    let faces = cross(sub(b.on, a.on), sub(c.on, a.on)).map(f32::abs);
    let (u, v) = if faces[2] >= faces[0] && faces[2] >= faces[1] { (0, 1) } else if faces[1] >= faces[0] { (0, 2) } else { (2, 1) };
    let place = |v: f32| (v * (GRAIN as f32 / SPAN) + 65536.0) as usize % GRAIN;
    let [lean_u, lean_v] = grain[place(on[v]) * GRAIN + place(on[u])];
    n[u] -= lean_u * gloss;
    n[v] -= lean_v * gloss;
    n[2] = n[2].max(0.02);
    let n = unit(n);

    let (sky, key) = (one(a.sky, b.sky, c.sky), one(a.key, b.key, c.key));
    let colour = of(a.colour, b.colour, c.colour);
    // A window's light, which reaches a little around, and what the room gives back: warm from below, cool from above.
    let key = ((dot(n, LIGHT) + 0.22) / 1.22).max(0.0) * key;
    let high = n[1] * 0.5 + 0.5;
    let room = [mix(0.30, 0.52, high), mix(0.255, 0.535, high), mix(0.235, 0.56, high)];
    let light = [key * 0.92 + room[0] * sky, 0.955 * key * 0.92 + room[1] * sky, 0.89 * key * 0.92 + room[2] * sky];
    // In the shade clay has more colour, not less: the colour to the power of a little over 1.
    let deeper = 0.28 * (1.0 - light[1].min(1.0));
    let half = dot(n, HALFWAY).max(0.0).powi(16);
    let spot = (half * 0.075 + half.powi(5) * 0.13) * gloss * mix(0.3, 1.0, key) * sky;
    let rim = (1.0 - dot(n, VIEW).max(0.0)).powi(4) * 0.16 * sky * (n[1] * 0.5 + 0.7);
    let shine = times([1.0, 0.97, 0.93], spot + rim);
    [0, 1, 2].map(|i| {
        let missing = 1.0 - colour[i];
        colour[i] * (1.0 - deeper * missing * (1.0 + missing * 0.5)) * light[i] + shine[i]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clay::{Ball, colour};
    use crate::space::UPRIGHT;

    #[test]
    fn a_ball_is_there_with_smooth_edges_and_nothing_stays_behind() {
        let mut painter = Painter::new(2.0);
        let mut clay = Clay::default();
        clay.ball([0.0, 280.0, 0.0], [120.0; 3], &UPRIGHT, colour(0xee9088), Ball { fine: (24, 16), ..Ball::default() });
        clay.shadow(0.0, 0.0, (100.0, 100.0), 0.5);
        clay.finish(|p| p, &UPRIGHT, true, CANVAS, 150.0, 0.14);
        painter.paint(&clay);
        let full = painter.pixels.iter().filter(|p| **p >> 24 == 255).count() as f32;
        let round = std::f32::consts::PI * (120.0_f32 * 0.14 * 2.0).powi(2);
        assert!((full / round - 1.0).abs() < 0.12, "{full} pixels of {round}");
        assert!(painter.pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "a colour above its alpha");
        painter.paint(&Clay::default());
        assert!(painter.pixels.iter().all(|p| *p == 0));
    }
}
