//! The solid shapes he is made of, each made once at the start: a field says how far a place is from the clay's surface,
//! `solid` finds the surface and lays triangles on it. Front sides go counter-clockwise as seen from outside, x right, y up,
//! z towards the viewer.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

type V3 = [f32; 3];

/// The surface where `field` is 0 (below: inside), looked for in the box `from` to `to` in cubes of `step`. The surface may
/// not reach the box's sides. "Surface nets": each cube the surface goes through gets one corner, in the middle of where it
/// crosses the cube's edges; each crossed edge gets a square of the four cubes around it.
pub fn solid(field: impl Fn(V3) -> f32, from: V3, to: V3, step: f32) -> Mesh {
    let count = [0, 1, 2].map(|i| ((to[i] - from[i]) / step).ceil() as usize + 1);
    let index = |x: usize, y: usize, z: usize| (z * count[1] + y) * count[0] + x;
    let place = |x: usize, y: usize, z: usize| [from[0] + x as f32 * step, from[1] + y as f32 * step, from[2] + z as f32 * step];
    let mut far = Vec::with_capacity(count.iter().product());
    for z in 0..count[2] {
        for y in 0..count[1] {
            far.extend((0..count[0]).map(|x| field(place(x, y, z))));
        }
    }
    let mut mesh = Mesh::default();
    let mut corner_of = vec![u16::MAX; far.len()];
    for z in 0..count[2] - 1 {
        for y in 0..count[1] - 1 {
            for x in 0..count[0] - 1 {
                let (mut sum, mut crossed) = ([0.0; 3], 0.0);
                for axis in 0..3 {
                    for side in 0..4 {
                        let mut a = [x, y, z];
                        a[(axis + 1) % 3] += side & 1;
                        a[(axis + 2) % 3] += side >> 1;
                        let mut b = a;
                        b[axis] += 1;
                        let (fa, fb) = (far[index(a[0], a[1], a[2])], far[index(b[0], b[1], b[2])]);
                        if (fa < 0.0) != (fb < 0.0) {
                            let mut at = place(a[0], a[1], a[2]);
                            at[axis] += step * fa / (fa - fb);
                            sum = [0, 1, 2].map(|i| sum[i] + at[i]);
                            crossed += 1.0;
                        }
                    }
                }
                if crossed > 0.0 {
                    let at = sum.map(|v| v / crossed);
                    corner_of[index(x, y, z)] = u16::try_from(mesh.corners.len()).expect("a shape of at most 65,535 corners");
                    mesh.corners.push(Corner { at, normal: slope(&field, at, step * 0.5) });
                }
            }
        }
    }
    for z in 1..count[2] - 1 {
        for y in 1..count[1] - 1 {
            for x in 1..count[0] - 1 {
                let here = far[index(x, y, z)] < 0.0;
                for axis in 0..3 {
                    let mut next = [x, y, z];
                    next[axis] += 1;
                    if here == (far[index(next[0], next[1], next[2])] < 0.0) {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let cube = |du: usize, dv: usize| {
                        let mut c = [x, y, z];
                        c[u] -= du;
                        c[v] -= dv;
                        corner_of[index(c[0], c[1], c[2])]
                    };
                    let (a, b, c, d) = (cube(1, 1), cube(0, 1), cube(0, 0), cube(1, 0));
                    mesh.order.extend(if here { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
                }
            }
        }
    }
    mesh
}

/// Which way `field` grows at `at`: out of the clay.
fn slope(field: &impl Fn(V3) -> f32, at: V3, reach: f32) -> V3 {
    let along = |i: usize| {
        let (mut a, mut b) = (at, at);
        a[i] -= reach;
        b[i] += reach;
        field(b) - field(a)
    };
    let n = [along(0), along(1), along(2)];
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    n.map(|v| v / long)
}

// ---- fields

/// A ball of radius 1; stretched, it is an eye, a hand or a foot.
pub fn ball(at: V3) -> f32 {
    (at[0] * at[0] + at[1] * at[1] + at[2] * at[2]).sqrt() - 1.0
}

/// A box around `middle`, `half` as wide, high and deep each way, its edges rounded by `round`.
pub fn bar(at: V3, middle: V3, half: V3, round: f32) -> f32 {
    let q = [0, 1, 2].map(|i| (at[i] - middle[i]).abs() - half[i] + round);
    let out = q.map(|v| v.max(0.0));
    (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - round
}

/// Two pieces pressed together, the seam smoothed over `soft`.
pub fn joined(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - h * h * soft * 0.25
}

/// Smooth hills and hollows between -1 and 1, about one to a unit; `seed` picks others.
pub fn hills(at: V3, seed: u32) -> f32 {
    let cell = at.map(f32::floor);
    let part = [0, 1, 2].map(|i| {
        let t = at[i] - cell[i];
        t * t * (3.0 - 2.0 * t)
    });
    let height = |dx: i32, dy: i32, dz: i32| {
        let mut h = seed;
        for v in [cell[0] as i32 + dx, cell[1] as i32 + dy, cell[2] as i32 + dz] {
            h = (h ^ v as u32).wrapping_mul(0x9E37_79B1);
            h ^= h >> 15;
        }
        (h & 0xffff) as f32 / 32767.5 - 1.0
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |dy: i32, dz: i32| mix(height(0, dy, dz), height(1, dy, dz), part[0]);
    let flat = |dz: i32| mix(row(0, dz), row(1, dz), part[1]);
    mix(flat(0), flat(1), part[2])
}

/// `far` as fingers leave it: uneven, with shallow dents. `rough` is how far out of true the surface is.
pub fn kneaded(far: f32, at: V3, rough: f32, seed: u32) -> f32 {
    let wide = hills(at.map(|v| v * 1.3), seed);
    let small = hills(at.map(|v| v * 3.1), seed ^ 0x55);
    far + rough * (wide * 0.7 + small * 0.4)
}

// ---- the surface's grain

/// The grain's texture: this many places each way, `GRAIN_SPAN` of a shape's units wide, then it repeats.
pub const GRAIN: usize = 64;
pub const GRAIN_SPAN: f32 = 3.0;

/// How the surface leans at each place of the grain, along x and y: fine unevenness, and two fingerprints.
pub fn grain() -> Vec<[f32; 2]> {
    let turn = std::f32::consts::TAU / GRAIN as f32;
    let height = |x: i32, y: i32| {
        let (x, y) = (x.rem_euclid(GRAIN as i32) as f32, y.rem_euclid(GRAIN as i32) as f32);
        // On a ring in both directions, so the ends meet.
        let round = [(x * turn).sin() * 3.2, (x * turn).cos() * 3.2 + (y * turn).sin() * 3.2, (y * turn).cos() * 3.2 + 9.0];
        let mut h = hills(round, 7) * 0.5 + hills(round.map(|v| v * 2.7), 21) * 0.3;
        for (cx, cy, lean) in [(17.0, 20.0, 0.5_f32), (46.0, 43.0, -0.7)] {
            let (dx, dy) = (x - cx, y - cy);
            let (along, across) = (dx * lean.cos() + dy * lean.sin(), (dy * lean.cos() - dx * lean.sin()) * 1.45);
            let r = along.hypot(across);
            h += (r * 1.75).sin() * 0.55 * (-(r / 7.5).powi(2)).exp();
        }
        h
    };
    let size = GRAIN as i32;
    (0..size * size).map(|i| (i % size, i / size)).map(|(x, y)| [height(x + 1, y) - height(x - 1, y), height(x, y + 1) - height(x, y - 1)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minus(a: V3, b: V3) -> V3 {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    /// Right only when the surface is closed and faces out.
    fn volume(mesh: &Mesh) -> f32 {
        let of = |t: &[u16]| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize].at);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        mesh.order.chunks(3).map(of).sum::<f32>() / 6.0
    }

    #[test]
    fn a_solid_is_closed_and_has_the_volume_of_its_field() {
        let sphere = solid(ball, [-1.2; 3], [1.2; 3], 0.1);
        assert!((volume(&sphere) - 4.19).abs() < 0.1, "{}", volume(&sphere));
        let block = solid(|at| bar(at, [0.0; 3], [1.0, 0.5, 0.5], 0.1), [-1.2, -0.8, -0.8], [1.2, 0.8, 0.8], 0.08);
        assert!((volume(&block) - 2.0).abs() < 0.08, "{}", volume(&block));
        // Every edge is walked once each way: no hole, no triangle too many.
        let mut edges = std::collections::HashMap::new();
        for t in block.order.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|n| *n == 0));
    }

    #[test]
    fn normals_point_out_of_the_clay() {
        let mesh = solid(|at| kneaded(joined(bar(at, [0.0; 3], [1.0, 0.4, 0.4], 0.12), bar(at, [0.6, -0.6, 0.0], [0.4, 0.8, 0.4], 0.12), 0.1), at, 0.04, 1), [-1.3; 3], [1.4; 3], 0.1);
        let mut wrong = 0;
        for t in mesh.order.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize]);
            let (u, v) = (minus(b.at, a.at), minus(c.at, a.at));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            wrong += usize::from(n[0] * a.normal[0] + n[1] * a.normal[1] + n[2] * a.normal[2] < 0.0);
        }
        assert_eq!(wrong, 0);
    }

    #[test]
    fn the_grain_has_no_seam() {
        let grain = grain();
        let jump = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        let inside = (0..GRAIN * GRAIN).filter(|i| i % GRAIN + 1 < GRAIN).map(|i| jump(grain[i], grain[i + 1])).fold(0.0, f32::max);
        let seam = (0..GRAIN).map(|y| jump(grain[y * GRAIN + GRAIN - 1], grain[y * GRAIN])).fold(0.0, f32::max);
        assert!(seam <= inside, "{seam} at the seam, {inside} inside");
    }
}
