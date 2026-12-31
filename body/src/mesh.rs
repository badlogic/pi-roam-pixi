//! The solid shapes he is made of, each made once. A shape is triangles with a normal at every corner, front side
//! counter-clockwise as seen from outside, x right, y up, z towards the viewer.

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    /// Three for each triangle.
    pub order: Vec<u16>,
}

impl Mesh {
    fn quad(&mut self, corners: [Corner; 4]) {
        let first = self.corners.len() as u16;
        self.corners.extend(corners);
        self.order.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}

/// A ball of radius 1; stretched, it is an eye, a hand or a foot.
pub fn ball(around: u16, down: u16) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..=down {
        let (y, r) = {
            let a = std::f32::consts::PI * i as f32 / down as f32;
            (a.cos(), a.sin())
        };
        for j in 0..=around {
            let b = std::f32::consts::TAU * j as f32 / around as f32;
            let at = [r * b.sin(), y, r * b.cos()];
            mesh.corners.push(Corner { at, normal: at });
        }
    }
    let row = around + 1;
    for i in 0..down {
        for j in 0..around {
            let (a, b) = (i * row + j, (i + 1) * row + j);
            if i > 0 {
                mesh.order.extend([a, b, a + 1]);
            }
            if i + 1 < down {
                mesh.order.extend([a + 1, b, b + 1]);
            }
        }
    }
    mesh
}

/// The cells of a grid, each 1 wide, as one solid body `deep` thick around z = 0, its edges rounded by `round`.
/// `cells` are columns and rows from the top left; its place is as in the grid, y going down below 0.
pub fn block(cells: &[(i32, i32)], deep: f32, round: f32) -> Mesh {
    /// How many flat strips make a rounded edge.
    const STRIPS: usize = 3;
    let mut mesh = Mesh::default();
    let has = |x: i32, y: i32| cells.contains(&(x, y));
    let half = deep / 2.0;
    // From the side (0) round to the face (STRIPS): how far in it is, how deep, and the parts of its normal.
    let bend = |k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / STRIPS as f32;
        (round * (1.0 - a.cos()), half - round * (1.0 - a.sin()), a.cos(), a.sin())
    };
    for &(x, y) in cells {
        let (left, top) = (x as f32, -(y as f32));
        // The flat of a cell reaches to its neighbours, and stops short where there is none.
        let end = |free: bool| if free { round } else { 0.0 };
        let (l, r) = (left + end(!has(x - 1, y)), left + 1.0 - end(!has(x + 1, y)));
        let (t, b) = (top - end(!has(x, y - 1)), top - 1.0 + end(!has(x, y + 1)));
        for z in [1.0, -1.0] {
            let c = |x: f32, y: f32| Corner { at: [x, y, half * z], normal: [0.0, 0.0, z] };
            let flat = [c(l, b), c(r, b), c(r, t), c(l, t)];
            mesh.quad(if z > 0.0 { flat } else { [flat[1], flat[0], flat[3], flat[2]] });
        }
        // Along each open side, as x and y of the side's outward way and of the way along it.
        for (ox, oy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            if has(x + ox, y + oy) {
                continue;
            }
            // Outward in y-up space, and along it so that the body is on the left.
            let (nx, ny) = (ox as f32, -(oy as f32));
            let (ax, ay) = (-ny, nx);
            let (alongx, alongy) = (ax as i32, -(ay as i32));
            let (cx, cy) = (left + 0.5, top - 0.5);
            // Each end: straight on, rounded around an outer corner, or into an inner one.
            let reach = |way: i32| {
                let (sx, sy) = (x + alongx * way, y + alongy * way);
                if !has(sx, sy) {
                    Ends::Outer
                } else if has(sx + ox, sy + oy) {
                    Ends::Inner
                } else {
                    Ends::On
                }
            };
            let (back, ahead) = (reach(-1), reach(1));
            for z in [1.0_f32, -1.0] {
                for k in 0..STRIPS {
                    let ring = |k: usize| {
                        let (inward, depth, side, face) = bend(k);
                        let shift = |end: &Ends| match end {
                            Ends::Outer => 0.5 - inward,
                            Ends::On => 0.5,
                            Ends::Inner => 0.5 + inward,
                        };
                        let c = |along: f32| Corner {
                            at: [cx + nx * (0.5 - inward) + ax * along, cy + ny * (0.5 - inward) + ay * along, depth * z],
                            normal: [nx * side, ny * side, face * z],
                        };
                        (c(-shift(&back)), c(shift(&ahead)))
                    };
                    let ((a0, a1), (b0, b1)) = (ring(k), ring(k + 1));
                    mesh.quad(if z > 0.0 { [a0, a1, b1, b0] } else { [a1, a0, b0, b1] });
                }
            }
            let (_, depth, _, _) = bend(0);
            let c = |along: f32, z: f32| Corner { at: [cx + nx * 0.5 + ax * along, cy + ny * 0.5 + ay * along, z], normal: [nx, ny, 0.0] };
            mesh.quad([c(-0.5, -depth), c(0.5, -depth), c(0.5, depth), c(-0.5, depth)]);
        }
    }
    mesh
}

enum Ends {
    Outer,
    On,
    Inner,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward(mesh: &Mesh) {
        for t in mesh.order.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize]);
            let (u, v) = (minus(b.at, a.at), minus(c.at, a.at));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let said = [0, 1, 2].map(|i| a.normal[i] + b.normal[i] + c.normal[i]);
            let same = n[0] * said[0] + n[1] * said[1] + n[2] * said[2];
            assert!(same >= -1e-6, "a triangle faces in: {a:?} {b:?} {c:?}");
        }
    }

    fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    /// Six times the volume: right only when the surface is closed and faces out.
    fn volume(mesh: &Mesh) -> f32 {
        let six: f32 = mesh
            .order
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize].at);
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum();
        six / 6.0
    }

    #[test]
    fn shapes_face_outwards() {
        outward(&ball(16, 10));
        outward(&block(&[(0, 0), (1, 0), (2, 0), (2, 1)], 1.0, 0.15));
    }

    #[test]
    fn shapes_have_the_volume_of_what_they_are() {
        let sphere = 4.0 / 3.0 * std::f32::consts::PI;
        assert!((volume(&ball(48, 32)) - sphere).abs() < 0.05);
        // A little less than its cells: the edges are rounded off.
        for cells in [&[(0, 0)][..], &[(0, 0), (1, 0), (2, 0), (2, 1)], &[(0, 1), (0, 2), (0, 3), (1, 2)]] {
            let body = volume(&block(cells, 1.0, 0.12));
            let whole = cells.len() as f32;
            assert!(body < whole && body > whole * 0.94, "{cells:?}: {body}");
        }
    }
}
