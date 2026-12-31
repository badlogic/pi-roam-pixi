//! A small renderer without a graphics card: triangles with depth, one light, smooth edges. It draws a creature of a few
//! hundred pixels; the picture is what both systems take for a transparent window: BGRA, colours times alpha.

use crate::mesh::{Corner, Mesh};
use crate::pose::{CANVAS, Part};

/// Each pixel is this many samples wide and high.
const FINE: usize = 2;

/// Towards the light and towards halfway between it and the viewer, both of length 1.
const LIGHT: [f32; 3] = [-0.45, -0.66, 0.60];
const HALFWAY: [f32; 3] = [-0.252, -0.369, 0.895];

pub struct Painter {
    meshes: Vec<Mesh>,
    /// Pixels each way.
    pub size: usize,
    /// The picture, from the top left.
    pub pixels: Vec<u32>,
    /// Samples: how near, and the colour there as 0RGB.
    depth: Vec<f32>,
    colour: Vec<u32>,
    /// The rows of samples drawn on last time, to clear.
    used: (usize, usize),
    placed: Vec<Placed>,
}

/// A corner on the canvas, in samples, lit.
#[derive(Clone, Copy)]
struct Placed {
    x: f32,
    y: f32,
    z: f32,
    light: [f32; 3],
}

impl Painter {
    /// A painter for a canvas `scale` pixels to each of his own points.
    pub fn new(meshes: impl Into<Vec<Mesh>>, scale: f32) -> Painter {
        let size = (CANVAS * scale).ceil() as usize;
        let fine = size * FINE;
        Painter { meshes: meshes.into(), size, pixels: vec![0; size * size], depth: vec![f32::MIN; fine * fine], colour: vec![0; fine * fine], used: (0, 0), placed: Vec::new() }
    }

    pub fn paint(&mut self, parts: &[Part]) {
        let fine = self.size * FINE;
        let scale = fine as f32 / CANVAS;
        let (from, to) = self.used;
        self.depth[from * fine..to * fine].fill(f32::MIN);
        self.pixels[from / FINE * self.size..to.div_ceil(FINE) * self.size].fill(0);
        let mut used = (fine, 0);
        for part in parts {
            let mesh = &self.meshes[part.shape as usize];
            self.placed.clear();
            let normals = normals_of(part);
            self.placed.extend(mesh.corners.iter().map(|corner| place(corner, part, &normals, scale)));
            for t in mesh.order.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.placed[i as usize]);
                triangle(&mut self.depth, &mut self.colour, fine, &mut used, a, b, c);
            }
        }
        self.used = if used.0 < used.1 { used } else { (0, 0) };
        self.shrink();
    }

    /// Samples to pixels.
    fn shrink(&mut self) {
        let fine = self.size * FINE;
        let (from, to) = self.used;
        for row in from / FINE..to.div_ceil(FINE) {
            for column in 0..self.size {
                let (mut hits, mut sum_rb, mut sum_g) = (0, 0, 0);
                for y in 0..FINE {
                    let at = (row * FINE + y) * fine + column * FINE;
                    for i in at..at + FINE {
                        if self.depth[i] > f32::MIN {
                            hits += 1;
                            sum_rb += self.colour[i] & 0x00ff_00ff;
                            sum_g += self.colour[i] & 0x0000_ff00;
                        }
                    }
                }
                if hits > 0 {
                    const ALL: u32 = (FINE * FINE) as u32;
                    let alpha = 255 * hits / ALL;
                    let (red, blue, green) = ((sum_rb >> 16) / ALL, (sum_rb & 0xffff) / ALL, (sum_g >> 8) / ALL);
                    self.pixels[row * self.size + column] = alpha << 24 | red << 16 | green << 8 | blue;
                }
            }
        }
    }
}

/// How a part turns normals: its turning with each stretch undone.
fn normals_of(part: &Part) -> [[f32; 3]; 3] {
    let [x, y, z, _] = part.turn.0;
    // What is at right angles to the other two, which holds for any stretch and for the canvas's flipped y.
    let n = [cross(y, z), cross(z, x), cross(x, y)];
    let flipped = dot(x, n[0]) < 0.0;
    n.map(|v| if flipped { v.map(|c| -c) } else { v })
}

fn place(corner: &Corner, part: &Part, normals: &[[f32; 3]; 3], scale: f32) -> Placed {
    let [x, y, z] = part.turn.place(corner.at);
    let n = corner.normal;
    let turned = [0, 1, 2].map(|i| normals[0][i] * n[0] + normals[1][i] * n[1] + normals[2][i] * n[2]);
    let long = dot(turned, turned).sqrt().max(1e-9);
    let normal = turned.map(|c| c / long);
    let lit = dot(normal, LIGHT);
    // Never black in the shade, a little cooler there; a spot where the light comes back.
    let bright = 0.52 + 0.30 * lit + 0.24 * lit.max(0.0);
    let spot = dot(normal, HALFWAY).max(0.0).powi(28) * part.shine * 0.55;
    let shade = [1.0 - 0.05 * (1.0 - lit), 1.0 - 0.02 * (1.0 - lit), 1.0];
    let light = [0, 1, 2].map(|i| ((part.colour[i] * bright * shade[i] + spot) * 255.0).clamp(0.0, 255.0));
    Placed { x: x * scale, y: y * scale, z, light }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn triangle(depth: &mut [f32], colour: &mut [u32], fine: usize, used: &mut (usize, usize), a: Placed, b: Placed, c: Placed) {
    // On the canvas y goes down, so what faces the viewer goes clockwise there.
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area >= -1e-6 {
        return;
    }
    let edge = |low: f32| (low - 0.5).ceil().clamp(0.0, fine as f32) as usize;
    let (left, right) = (edge(a.x.min(b.x).min(c.x)), edge(a.x.max(b.x).max(c.x)));
    let (top, bottom) = (edge(a.y.min(b.y).min(c.y)), edge(a.y.max(b.y).max(c.y)));
    if left >= right || top >= bottom {
        return;
    }
    *used = (used.0.min(top), used.1.max(bottom));
    // How much of b and c there is at a sample, and how that changes from one to the next.
    let (bx, by) = ((c.y - a.y) / area, -(c.x - a.x) / area);
    let (cx, cy) = (-(b.y - a.y) / area, (b.x - a.x) / area);
    let mix = |from: f32, of_b: f32, of_c: f32| (from, of_b - from, of_c - from);
    let (z, zb, zc) = mix(a.z, b.z, c.z);
    let (dx, dy) = (left as f32 + 0.5 - a.x, top as f32 + 0.5 - a.y);
    let (mut row_b, mut row_c) = (dx * bx + dy * by, dx * cx + dy * cy);
    for y in top..bottom {
        let (mut wb, mut wc) = (row_b, row_c);
        for i in y * fine + left..y * fine + right {
            // Neighbours share their edge: a hair of overlap leaves no gap.
            if wb >= -1e-4 && wc >= -1e-4 && wb + wc <= 1.0001 {
                let near = z + zb * wb + zc * wc;
                if near > depth[i] {
                    depth[i] = near;
                    let of = |k: usize| (a.light[k] + (b.light[k] - a.light[k]) * wb + (c.light[k] - a.light[k]) * wc) as u32 & 0xff;
                    colour[i] = of(0) << 16 | of(1) << 8 | of(2);
                }
            }
            wb += bx;
            wc += cx;
        }
        row_b += by;
        row_c += cy;
    }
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
        painter.paint(&[]);
        assert!(painter.pixels.iter().all(|p| *p == 0));
    }
}
