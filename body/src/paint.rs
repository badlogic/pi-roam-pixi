//! A small renderer without a graphics card: triangles with depth, one soft light worked out for every pixel, a grain on the
//! clay, smooth edges. It draws a creature of a few hundred pixels; the picture is what both systems take for a transparent
//! window: BGRA, colours times alpha. A graphics card does the same for far less of the processor (`system/macos/metal.rs`,
//! measured there); this one is for the sheet of poses, for tests, and where there is no card to use.
//!
//! First it finds which triangle each sample shows, then it lights each pixel once for every triangle in it, which is one
//! almost everywhere: what is covered costs no light.

use crate::mesh::{GRAIN, GRAIN_SPAN, Mesh, grain};
use crate::pose::{CANVAS, Part};

/// Each pixel is this many samples wide and high.
const FINE: usize = 2;
const SAMPLES: usize = FINE * FINE;
const NOTHING: u32 = u32::MAX;

/// Towards the light and towards halfway between it and the viewer, both of length 1.
const LIGHT: [f32; 3] = [-0.42, -0.68, 0.60];
const HALFWAY: [f32; 3] = [-0.235, -0.380, 0.895];

pub struct Painter {
    meshes: Vec<Mesh>,
    grain: Vec<[f32; 2]>,
    /// Pixels each way.
    pub size: usize,
    /// The picture, from the top left.
    pub pixels: Vec<u32>,
    /// For each sample how near it is, and the triangle seen there.
    depth: Vec<f32>,
    seen: Vec<u32>,
    /// The rows of samples drawn on last time, to clear.
    used: (usize, usize),
    placed: Vec<[f32; 3]>,
    triangles: Vec<Triangle>,
}

/// A triangle on the canvas. `b` and `c` say how much of its second and third corner there is at a place: `x`, `y`, `1`.
#[derive(Clone, Copy)]
struct Triangle {
    part: u32,
    corners: [u16; 3],
    b: [f32; 3],
    c: [f32; 3],
}

impl Painter {
    /// A painter for a canvas `scale` pixels to each of his own points.
    pub fn new(meshes: impl Into<Vec<Mesh>>, scale: f32) -> Painter {
        let size = (CANVAS * scale).ceil() as usize;
        let samples = size * size * SAMPLES;
        Painter {
            meshes: meshes.into(),
            grain: grain(),
            size,
            pixels: vec![0; size * size],
            depth: vec![f32::MIN; samples],
            seen: vec![NOTHING; samples],
            used: (0, 0),
            placed: Vec::new(),
            triangles: Vec::new(),
        }
    }

    pub fn paint(&mut self, parts: &[Part]) {
        let fine = self.size * FINE;
        let scale = fine as f32 / CANVAS;
        let (from, to) = self.used;
        self.depth[from * fine..to * fine].fill(f32::MIN);
        self.seen[from * fine..to * fine].fill(NOTHING);
        self.pixels[from / FINE * self.size..to.div_ceil(FINE) * self.size].fill(0);
        self.used = (fine, 0);
        self.triangles.clear();
        for (at, part) in parts.iter().enumerate() {
            let mesh = &self.meshes[part.shape as usize];
            self.placed.clear();
            self.placed.extend(mesh.corners.iter().map(|corner| {
                let [x, y, z] = part.turn.place(corner.at);
                [x * scale, y * scale, z]
            }));
            for t in mesh.order.chunks_exact(3) {
                let corners = [t[0], t[1], t[2]];
                let [a, b, c] = corners.map(|i| self.placed[i as usize]);
                if let Some(triangle) = Triangle::new(at as u32, corners, a, b, c) {
                    let id = self.triangles.len() as u32;
                    self.triangles.push(triangle);
                    find(&mut self.depth, &mut self.seen, fine, &mut self.used, id, &triangle, [a, b, c]);
                }
            }
        }
        if self.used.0 >= self.used.1 {
            self.used = (0, 0);
        }
        self.light(parts);
    }

    /// Makes pixels of the samples.
    fn light(&mut self, parts: &[Part]) {
        let fine = self.size * FINE;
        let normals: Vec<_> = parts.iter().map(normals_of).collect();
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
                    let at = triangle.part as usize;
                    shade(triangle, &self.meshes[parts[at].shape as usize], &self.grain, &parts[at], &normals[at], middle)
                };
                let (colour, hits) = if seen == [seen[0]; SAMPLES] {
                    (lit(seen[0]).map(|v| v * SAMPLES as f32), SAMPLES)
                } else {
                    let mut sum = ([0.0; 3], 0);
                    let mut last = (NOTHING, [0.0; 3]);
                    for id in seen.into_iter().filter(|id| *id != NOTHING) {
                        if id != last.0 {
                            last = (id, lit(id));
                        }
                        sum = ([0, 1, 2].map(|i| sum.0[i] + last.1[i]), sum.1 + 1);
                    }
                    sum
                };
                let alpha = (255 * hits / SAMPLES) as u32;
                let [red, green, blue] = colour.map(|v| (v / SAMPLES as f32) as u32);
                self.pixels[row * self.size + column] = alpha << 24 | red.min(alpha) << 16 | green.min(alpha) << 8 | blue.min(alpha);
            }
        }
    }
}

impl Triangle {
    fn new(part: u32, corners: [u16; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<Triangle> {
        // On the canvas y goes down, so what faces the viewer goes clockwise there.
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area >= -1e-6 {
            return None;
        }
        let part_of = |x: f32, y: f32| [x, y, -(a[0] * x + a[1] * y)];
        let b_part = part_of((c[1] - a[1]) / area, -(c[0] - a[0]) / area);
        let c_part = part_of(-(b[1] - a[1]) / area, (b[0] - a[0]) / area);
        Some(Triangle { part, corners, b: b_part, c: c_part })
    }
}

/// Marks the samples where the triangle is nearest.
fn find(depth: &mut [f32], seen: &mut [u32], fine: usize, used: &mut (usize, usize), id: u32, t: &Triangle, [a, b, c]: [[f32; 3]; 3]) {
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

/// The colour of the triangle at a place on the canvas, each part 0 to 255.
fn shade(t: &Triangle, mesh: &Mesh, grain: &[[f32; 2]], part: &Part, normals: &[[f32; 3]; 3], [x, y]: [f32; 2]) -> [f32; 3] {
    let wb = (x * t.b[0] + y * t.b[1] + t.b[2]).clamp(0.0, 1.0);
    let wc = (x * t.c[0] + y * t.c[1] + t.c[2]).clamp(0.0, 1.0);
    let wa = 1.0 - wb - wc;
    let [a, b, c] = t.corners.map(|i| &mesh.corners[i as usize]);
    let mut n = [0, 1, 2].map(|i| a.normal[i] * wa + b.normal[i] * wb + c.normal[i] * wc);
    if part.grain > 0.0 {
        let at = [0, 1, 2].map(|i| a.at[i] * wa + b.at[i] * wb + c.at[i] * wc);
        // Laid on from the side the surface faces most.
        let size = n.map(f32::abs);
        let (u, v) = if size[2] >= size[0] && size[2] >= size[1] { (0, 1) } else if size[1] >= size[0] { (0, 2) } else { (2, 1) };
        let place = |v: f32| (v * (GRAIN as f32 / GRAIN_SPAN) + 4096.0) as usize % GRAIN;
        let [lean_u, lean_v] = grain[place(at[v]) * GRAIN + place(at[u])];
        n[u] -= lean_u * part.grain * 0.16;
        n[v] -= lean_v * part.grain * 0.16;
    }
    let turned = [0, 1, 2].map(|i| normals[0][i] * n[0] + normals[1][i] * n[1] + normals[2][i] * n[2]);
    let long = dot(turned, turned).sqrt().max(1e-9);
    let normal = turned.map(|c| c / long);
    // A large soft light: it reaches around, and the shade keeps its colour.
    let lit = dot(normal, LIGHT);
    let soft = (lit * 0.6 + 0.4).max(0.0);
    let bright = 0.50 + 0.10 * (1.0 - normal[1]) * 0.5 + 0.50 * soft;
    let spot = dot(normal, HALFWAY).max(0.0).powi(16) * part.shine * 0.5;
    let shadow = 1.0 - soft.min(1.0);
    let tint = [1.0 - 0.03 * shadow, 1.0 - 0.07 * shadow, 1.0 - 0.05 * shadow];
    [0, 1, 2].map(|i| ((part.colour[i] * bright * tint[i] + spot) * 255.0).clamp(0.0, 255.0))
}

/// How a part turns normals: its turning with each stretch undone.
pub fn normals_of(part: &Part) -> [[f32; 3]; 3] {
    let [x, y, z, _] = part.turn.0;
    // What is at right angles to the other two, which holds for any stretch and for the canvas's flipped y.
    let n = [cross(y, z), cross(z, x), cross(x, y)];
    let long = dot(n[2], n[2]).sqrt().max(1e-9) * if dot(x, n[0]) < 0.0 { -1.0 } else { 1.0 };
    n.map(|v| v.map(|c| c / long))
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::Life;
    use crate::pose::{meshes, parts};

    #[test]
    fn he_is_there_with_smooth_edges_and_nothing_stays_behind() {
        let mut painter = Painter::new(meshes(), 2.0);
        painter.paint(&parts(&Life::new(1)));
        let full = painter.pixels.iter().filter(|p| **p >> 24 == 255).count();
        let edge = painter.pixels.iter().filter(|p| (1..255).contains(&(**p >> 24))).count();
        assert!(full > 8000 && edge > 300, "{full} full, {edge} at the edge");
        assert!(painter.pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "a colour above its alpha");
        painter.paint(&[]);
        assert!(painter.pixels.iter().all(|p| *p == 0));
    }
}
