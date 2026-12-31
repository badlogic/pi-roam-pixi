//! The Pi logo's three blocks as pieces of clay: cut from its cells, edges rounded, pushed about by hand. Made once for a
//! look; how much light reaches each place of them, and what colour their neighbours throw at it, is worked out then too.

use std::collections::HashMap;

use crate::space::{V3, add, between, cross, dot, hills, long, sub, times, unit};

/// A block's cells, columns and rows of 140 units from the logo's top left: the red one, the blue one, the yellow one.
const CELLS: [&[(i32, i32)]; 3] = [&[(0, 0), (1, 0), (2, 0), (2, 1)], &[(0, 1), (0, 2), (0, 3), (1, 2)], &[(3, 2), (3, 3)]];
const CELL: f32 = 140.0;
/// Where a cell's face is cut across: closer at its edges, which are round.
const CUTS: [f32; 6] = [0.0, 0.1, 0.32, 0.68, 0.9, 1.0];
/// Towards the light.
pub const LIGHT: V3 = [-0.436, 0.645, 0.627];

/// How a look's blocks are made.
pub struct Blocks {
    /// How round their edges are, and how deep they are.
    pub round: f32,
    pub depth: f32,
    /// How far out of true their surface is.
    pub lump: f32,
    pub seed: f32,
    /// Thumb marks: which block, x, y, z, how wide and how deep.
    pub dents: Vec<[f32; 6]>,
}

/// One block, ready to be held and bent.
pub struct Block {
    pub seed: f32,
    /// Where its corners are untouched: the grain is laid on by these.
    pub rest: Vec<V3>,
    /// The same three times as hands left it, a little different each time: moving clay is never twice the same.
    pub kneaded: [Vec<V3>; 3],
    pub order: Vec<u16>,
    pub light: Vec<Light>,
}

/// What reaches a corner: how much of the sky, how much of the light, and which colour from the other blocks.
#[derive(Clone, Copy)]
pub struct Light {
    pub sky: f32,
    pub key: f32,
    pub bounce: V3,
}

type Slab = (V3, V3);

/// Makes the blocks in `colours` (linear), each corner around x = 0, from y = 0 up.
pub fn blocks(how: &Blocks, colours: [V3; 3]) -> [Block; 3] {
    let slabs = CELLS.map(slabs_of).map(|all| all.into_iter().map(|(a, b)| ([a[0], a[1], -how.depth / 2.0], [b[0], b[1], how.depth / 2.0])).collect::<Vec<_>>());
    [0, 1, 2].map(|which| one(which, how, &slabs, colours))
}

fn one(which: usize, how: &Blocks, slabs: &[Vec<Slab>; 3], colours: [V3; 3]) -> Block {
    let (corners, order) = surface(CELLS[which], how.depth);
    // Rounded: each corner as far from the core of its block as the edge is round.
    let mut rest: Vec<V3> = corners
        .iter()
        .map(|&p| {
            let core = |(a, b): &Slab| [0, 1, 2].map(|i| p[i].clamp(a[i] + how.round, b[i] - how.round));
            let near = slabs[which].iter().map(core).min_by(|a, b| long(sub(p, *a)).total_cmp(&long(sub(p, *b)))).expect("a block has cells");
            add(near, times(unit(sub(p, near)), how.round))
        })
        .collect();
    let mut near: Vec<Vec<u16>> = vec![Vec::new(); rest.len()];
    for t in order.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            for (a, b) in [(a, b), (b, a)] {
                if !near[a as usize].contains(&b) {
                    near[a as usize].push(b);
                }
            }
        }
    }
    for _ in 0..2 {
        let middle = |of: &Vec<u16>| times(of.iter().fold([0.0; 3], |sum, i| add(sum, rest[*i as usize])), 1.0 / of.len() as f32);
        rest = rest.iter().zip(&near).map(|(p, of)| between(*p, middle(of), 0.22)).collect();
    }
    let normals = normals(&rest, &order);
    let shift = how.seed * 17.3 + which as f32 * 9.1;
    let kneaded = [0.0, 1.0, 2.0].map(|time| {
        let push = |(p, n): (&V3, &V3)| {
            let wide = hills([p[0] / 92.0 + shift, p[1] / 92.0, p[2] / 92.0 + 3.0], 0);
            let small = hills([p[0] / 41.0 + shift, p[1] / 41.0 + 7.0, p[2] / 41.0], 0);
            let restless = hills([p[0] / 58.0 + shift + time * 5.3, p[1] / 58.0, p[2] / 58.0 + time * 2.1], 0);
            let mut out = how.lump * (0.75 * wide + 0.35 * small + 0.2 * restless);
            for [_, x, y, z, wide, deep] in how.dents.iter().filter(|d| d[0] as usize == which) {
                // A thumb leaves a hollow with a rim around it.
                let q = long(sub(*p, [*x, *y, *z])) / wide;
                out -= deep * (-q * q).exp() - deep * 0.28 * (-(q - 1.5).powi(2) * 5.0).exp();
            }
            add(*p, times(*n, out))
        };
        rest.iter().zip(&normals).map(push).collect()
    });
    let light = bake(&rest, &normals, how, slabs, colours);
    Block { seed: how.seed + which as f32 * 0.37, rest, kneaded, order, light }
}

/// The largest boxes of whole cells inside a block, as x and y from and to.
fn slabs_of(cells: &[(i32, i32)]) -> Vec<([f32; 2], [f32; 2])> {
    let mut all = Vec::new();
    for x in 0..4 {
        for y in 0..4 {
            for w in 1..=4 - x {
                for h in 1..=4 - y {
                    if (x..x + w).all(|i| (y..y + h).all(|j| cells.contains(&(i, j)))) {
                        let at = |x: i32, y: i32| [x as f32 * CELL - 280.0, 560.0 - y as f32 * CELL];
                        let (a, b) = (at(x, y + h), at(x + w, y));
                        all.push((a, b));
                    }
                }
            }
        }
    }
    all
}

/// The outer faces of `cells`, `depth` deep, cut across by `CUTS`: corners shared, front sides out.
fn surface(cells: &[(i32, i32)], depth: f32) -> (Vec<V3>, Vec<u16>) {
    let (mut corners, mut order) = (Vec::<V3>::new(), Vec::new());
    let mut known = HashMap::new();
    let z = depth / 2.0;
    let mut face = |from: V3, a: V3, b: V3, out: V3| {
        let mut at = [[0_u16; CUTS.len()]; CUTS.len()];
        for (i, u) in CUTS.iter().enumerate() {
            for (j, v) in CUTS.iter().enumerate() {
                let p = add(from, add(times(a, *u), times(b, *v)));
                at[i][j] = *known.entry(p.map(|v| (v * 4.0).round() as i32)).or_insert_with(|| {
                    corners.push(p);
                    corners.len() as u16 - 1
                });
            }
        }
        let flip = dot(cross(a, b), out) < 0.0;
        for i in 0..CUTS.len() - 1 {
            for j in 0..CUTS.len() - 1 {
                let [a, b, c, d] = [at[i][j], at[i + 1][j], at[i + 1][j + 1], at[i][j + 1]];
                order.extend(if flip { [d, c, b, d, b, a] } else { [a, b, c, a, c, d] });
            }
        }
    };
    let has = |x: i32, y: i32| cells.contains(&(x, y));
    for &(i, j) in cells {
        let (x, y) = (i as f32 * CELL - 280.0, 420.0 - j as f32 * CELL);
        let (right, up, back) = ([CELL, 0.0, 0.0], [0.0, CELL, 0.0], [0.0, 0.0, depth]);
        face([x, y, z], right, up, [0.0, 0.0, 1.0]);
        face([x, y, -z], right, up, [0.0, 0.0, -1.0]);
        if !has(i - 1, j) {
            face([x, y, -z], up, back, [-1.0, 0.0, 0.0]);
        }
        if !has(i + 1, j) {
            face([x + CELL, y, -z], up, back, [1.0, 0.0, 0.0]);
        }
        if !has(i, j - 1) {
            face([x, y + CELL, -z], right, back, [0.0, 1.0, 0.0]);
        }
        if !has(i, j + 1) {
            face([x, y, -z], right, back, [0.0, -1.0, 0.0]);
        }
    }
    (corners, order)
}

/// The way out of a surface at each of its corners.
pub fn normals(corners: &[V3], order: &[u16]) -> Vec<V3> {
    let mut sums = vec![[0.0; 3]; corners.len()];
    for t in order.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| corners[i as usize]);
        let out = cross(sub(b, a), sub(c, a));
        for i in t {
            sums[*i as usize] = add(sums[*i as usize], out);
        }
    }
    sums.into_iter().map(unit).collect()
}

/// Looks from every corner in all directions for what is in the way.
fn bake(rest: &[V3], normals: &[V3], how: &Blocks, slabs: &[Vec<Slab>; 3], colours: [V3; 3]) -> Vec<Light> {
    let shy = how.round * 0.42 + 3.0;
    let hit = |from: V3, to: V3| {
        let mut first = (f32::MAX, None);
        for (which, all) in slabs.iter().enumerate() {
            for (a, b) in all {
                let (mut near, mut far) = (0.0_f32, f32::MAX);
                for i in 0..3 {
                    let one = 1.0 / if to[i] == 0.0 { 1e-9 } else { to[i] };
                    let (u, v) = ((a[i] + shy - from[i]) * one, (b[i] - shy - from[i]) * one);
                    near = near.max(u.min(v));
                    far = far.min(u.max(v));
                }
                if near < far && far > 1.0 && near < first.0 {
                    first = (near, Some(which));
                }
            }
        }
        first
    };
    const LOOKS: usize = 44;
    let ways: Vec<V3> = (0..LOOKS)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / LOOKS as f32;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            [flat * c, y, flat * s]
        })
        .collect();
    let one = |(p, n): (&V3, &V3)| {
        let from = add(*p, times(*n, 9.0));
        let (mut all, mut sky, mut bounce) = (0.0, 0.0, [0.0; 3]);
        for way in &ways {
            let k = dot(*n, *way);
            if k <= 0.02 {
                continue;
            }
            all += k;
            match hit(from, *way) {
                (_, None) => sky += k,
                (far, Some(which)) => {
                    sky += k * (far / 260.0).min(1.0) * 0.5;
                    bounce = add(bounce, times(colours[which], k * (1.0 - (far / 420.0).min(1.0))));
                }
            }
        }
        // A light as large as a window has a soft shadow.
        let sees = |j: &i32| {
            let a = *j as f32 * 2.4;
            hit(from, unit(add(LIGHT, [a.cos() * 0.22, a.sin() * 0.22, (a * 1.7).sin() * 0.2]))).1.is_none()
        };
        let key = (0..8).filter(sees).count() as f32 / 8.0;
        let all = all.max(1e-6);
        Light { sky: sky / all, key, bounce: times(bounce, 1.0 / all) }
    };
    rest.iter().zip(normals).map(one).collect()
}
