//! The modelling kit: a look forms him anew for each pose from balls, rolls, lids and the logo's blocks, all in one mesh with
//! its light worked out as far as it doesn't need every pixel. Every system draws the same `Clay` the same way.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::blocks::{Block, normals};
use crate::space::{Turn, UPRIGHT, V3, add, between, cross, dot, hills, long, mix, sub, times, turned, unit};

/// One corner of the mesh, as the renderers take it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Corner {
    /// On the canvas: x right and y down in his own points, z nearer when larger.
    pub at: V3,
    /// The way out of the clay, x right, y up, z towards the viewer.
    pub normal: V3,
    /// Where it is on its piece of clay, for the grain.
    pub on: V3,
    /// Its colour, linear.
    pub colour: V3,
    /// How much of the sky reaches it, how much of the light, and how much it shines.
    pub sky: f32,
    pub key: f32,
    pub gloss: f32,
}

/// A soft shadow on the ground: an ellipse on the canvas, dark in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Shadow {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub dark: f32,
}

#[derive(Debug, Default)]
pub struct Clay {
    pub corners: Vec<Corner>,
    /// Three for each triangle, in no order of sides: pieces are open in places, both sides are seen.
    pub order: Vec<u16>,
    pub shadows: Vec<Shadow>,
    /// Which of the ways hands left it: moving, it changes every few poses.
    pub boil: u32,
    /// How uneven rolled and pressed pieces are.
    pub lump: f32,
    /// Nothing goes below this.
    pub ground: Option<f32>,
    /// Balls that keep light off what is near them.
    near: Vec<(V3, f32)>,
}

/// How a ball is pressed.
#[derive(Clone, Copy)]
pub struct Ball {
    pub seed: f32,
    /// Corners around and down.
    pub fine: (u16, u16),
    pub gloss: f32,
    /// Another unevenness than the kit's.
    pub lump: Option<f32>,
    /// It keeps light off what is near, as far as this part of its size; 0: it doesn't.
    pub shades: f32,
}

impl Default for Ball {
    fn default() -> Ball {
        Ball { seed: 1.0, fine: (9, 6), gloss: 1.0, lump: None, shades: 0.0 }
    }
}

/// How a roll is made.
#[derive(Clone, Copy)]
pub struct Roll {
    pub seed: f32,
    /// Pieces along it, and corners around.
    pub fine: (u16, u16),
    /// How thick it is in the middle; none: between its ends'.
    pub middle: Option<f32>,
    /// Flattened towards the viewer when below 1.
    pub flat: f32,
}

impl Default for Roll {
    fn default() -> Roll {
        Roll { seed: 1.0, fine: (4, 7), middle: None, flat: 1.0 }
    }
}

/// How the blocks are held: where, how squashed, bent, twisted and pulled.
#[derive(Clone, Copy)]
pub struct Hold {
    pub at: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// His height, 1 as he is; what goes in height comes out in width.
    pub squash: f32,
    pub bend: f32,
    pub twist: f32,
    /// How restless the blocks are while he moves.
    pub jitter: f32,
    /// Holds this place of him at that one, whatever else he does.
    pub pin: Option<(V3, V3)>,
    /// Pulls the clay around a place, so far, that wide.
    pub pull: Option<([f32; 2], [f32; 2], f32)>,
    /// What each block does by itself: turned around a place, then moved.
    pub blocks: [Apart; 3],
}

#[derive(Clone, Copy)]
pub struct Apart {
    pub turn: Turn,
    pub around: V3,
    pub by: V3,
}

impl Apart {
    pub const NOT: Apart = Apart { turn: UPRIGHT, around: [0.0; 3], by: [0.0; 3] };

    fn put(&self, p: V3) -> V3 {
        add(add(turned(&self.turn, sub(p, self.around)), self.around), self.by)
    }
}

impl Default for Hold {
    fn default() -> Hold {
        Hold { at: [0.0; 3], yaw: 0.0, pitch: 0.0, roll: 0.0, squash: 1.0, bend: 0.0, twist: 0.0, jitter: 5.0, pin: None, pull: None, blocks: [Apart::NOT; 3] }
    }
}

/// A `Hold` worked out: takes places of the logo to where they are.
pub struct Body {
    hold: Hold,
    pub turn: Turn,
    shift: V3,
}

impl Body {
    pub fn new(hold: Hold) -> Body {
        let turn = crate::space::both(&crate::space::roll(hold.roll), &crate::space::both(&crate::space::yaw(hold.yaw), &crate::space::pitch(hold.pitch)));
        let mut body = Body { hold, turn, shift: hold.at };
        if let Some((from, to)) = hold.pin {
            body.shift = sub(to, turned(&turn, body.soft(from)));
        }
        body
    }

    fn soft(&self, [mut x, mut y, mut z]: V3) -> V3 {
        let Hold { squash, bend, twist, pull, .. } = self.hold;
        let high = y / 560.0;
        let wide = 1.0 + (1.0 / squash.sqrt() - 1.0) * (1.25 - 0.5 * high);
        (x, y, z) = (x * wide, y * squash, z * wide);
        x += bend * high * high * 560.0;
        if twist != 0.0 {
            let (s, c) = (twist * high).sin_cos();
            (x, z) = (x * c + z * s, z * c - x * s);
        }
        if let Some((from, by, wide)) = pull {
            let k = (-((x - from[0]).hypot(y - from[1]) / wide).powi(2)).exp();
            (x, y, z) = (x + by[0] * k, y + by[1] * k, z * (1.0 - 0.45 * k));
        }
        [x, y, z]
    }

    /// A place given from the middle of the ground, y up.
    pub fn place(&self, p: V3) -> V3 {
        add(self.shift, turned(&self.turn, self.soft(p)))
    }

    /// A place on block `which`, which may have moved by itself.
    pub fn on(&self, which: usize, p: V3) -> V3 {
        self.place(self.hold.blocks[which].put(p))
    }

    /// How block `which` is turned by itself.
    pub fn apart(&self, which: usize) -> Turn {
        self.hold.blocks[which].turn
    }

    /// A place given as the logo is drawn: x right and y down from its top left corner.
    pub fn at(&self, x: f32, y: f32, z: f32) -> V3 {
        self.place([x - 280.0, 560.0 - y, z])
    }
}

impl Clay {
    /// Begins another pose; the memory is used again.
    pub fn clear(&mut self) {
        self.corners.clear();
        self.order.clear();
        self.shadows.clear();
        self.near.clear();
        self.ground = None;
    }

    fn corner(&mut self, at: V3, normal: V3, on: V3, colour: V3, gloss: f32) {
        let at = [at[0], self.ground.map_or(at[1], |g| at[1].max(g)), at[2]];
        self.corners.push(Corner { at, normal, on, colour, sky: 1.0, key: 1.0, gloss });
    }

    /// Joins the last `rows + 1` rows of `across + 1` corners.
    fn weave(&mut self, rows: usize, across: usize) {
        let first = self.corners.len() - (rows + 1) * (across + 1);
        for i in 0..rows {
            for j in 0..across {
                let a = (first + i * (across + 1) + j) as u16;
                let b = a + across as u16 + 1;
                self.order.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// A pressed ball around `middle`, `size` from its middle each way, turned.
    pub fn ball(&mut self, middle: V3, size: V3, turn: &Turn, colour: V3, how: Ball) {
        let (across, down) = (how.fine.0 as usize, how.fine.1 as usize);
        let (seed, lump) = (how.seed, how.lump.unwrap_or(self.lump));
        for i in 0..=down {
            let (s, c) = (i as f32 / down as f32 * PI).sin_cos();
            for j in 0..=across {
                let (sb, cb) = ((j % across) as f32 / across as f32 * TAU).sin_cos();
                let d = [s * cb, c, s * sb];
                let k = 1.0 + lump * 1.3 * hills([d[0] * 1.5 + seed * 7.7, d[1] * 1.5 + self.boil as f32 * 0.35, d[2] * 1.5 + seed], 0);
                let at = add(middle, turned(turn, [d[0] * size[0] * k, d[1] * size[1] * k, d[2] * size[2] * k]));
                let normal = unit(turned(turn, [d[0] / size[0], d[1] / size[1], d[2] / size[2]]));
                self.corner(at, normal, [d[0] * size[0] + seed * 91.0, d[1] * size[1] + seed * 53.0, d[2] * size[2]], colour, how.gloss);
            }
        }
        self.weave(down, across);
        if how.shades > 0.0 {
            self.shade(middle, (size[0] + size[1]) / 2.0 * how.shades);
        }
    }

    /// Something as large as this ball keeps light off what is near.
    pub fn shade(&mut self, middle: V3, size: f32) {
        self.near.push((middle, size));
    }

    /// A rolled sausage from `a` to `b`, bent towards `by`, with round ends.
    pub fn roll(&mut self, a: V3, by: V3, b: V3, thick: (f32, f32), colour: V3, how: Roll) {
        const CAP: usize = 2;
        let (pieces, across) = (how.fine.0 as usize, how.fine.1 as usize);
        let middle = how.middle.unwrap_or((thick.0 + thick.1) / 2.0);
        // Along it: how far, how much of the end's roundness points outwards, and how wide the ring is.
        let end = |i: usize| (i as f32 / CAP as f32 * FRAC_PI_2).sin_cos();
        let rings = (0..=CAP).map(|i| (0.0, -end(i).1, end(i).0)).chain((1..pieces).map(|i| (i as f32 / pieces as f32, 0.0, 1.0))).chain((0..=CAP).map(|i| (1.0, end(i).0, end(i).1)));
        let (mut far, mut before, mut up) = (0.0, a, None);
        let mut rows = 0;
        for (t, out, ring) in rings {
            let q = 1.0 - t;
            let p = [0, 1, 2].map(|i| q * q * a[i] + 2.0 * q * t * by[i] + t * t * b[i]);
            let mut way = [0, 1, 2].map(|i| 2.0 * q * (by[i] - a[i]) + 2.0 * t * (b[i] - by[i]));
            if long(way) < 1e-3 {
                way = sub(b, a);
            }
            let way = unit(way);
            let last = up.unwrap_or(if way[2].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] });
            let front = unit(sub(last, times(way, dot(last, way))));
            up = Some(front);
            let side = cross(way, front);
            far += long(sub(p, before));
            before = p;
            let fade = |k: f32| k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
            let r = if t < 0.5 { mix(thick.0, middle, fade(t * 2.0)) } else { mix(middle, thick.1, fade(t * 2.0 - 1.0)) };
            let wide = r * (1.0 + self.lump * 1.5 * hills([far / 26.0 + how.seed * 3.1, how.seed, self.boil as f32 * 0.35], 0));
            for j in 0..=across {
                let (z, x) = ((j % across) as f32 / across as f32 * TAU).sin_cos();
                let normal = unit([0, 1, 2].map(|i| (side[i] * x + front[i] * z / how.flat) * ring + way[i] * out));
                let at = [0, 1, 2].map(|i| p[i] + (side[i] * x + front[i] * z * how.flat) * ring * wide + way[i] * out * r);
                self.corner(at, normal, [x * r + how.seed * 71.0, far + out * r + how.seed * 37.0, z * r], colour, 1.0);
            }
            rows += 1;
        }
        self.weave(rows - 1, across);
    }

    /// The same, straight.
    pub fn line(&mut self, a: V3, b: V3, thick: (f32, f32), colour: V3, how: Roll) {
        self.roll(a, between(a, b, 0.5), b, thick, colour, how);
    }

    /// A lid over the ball of `size` around `middle`: the part of a ball `over` times as large from behind over the top down
    /// to `shut`, 0 to 1. From below with `below`. `tilt` lowers its edge on one side.
    #[allow(clippy::too_many_arguments)]
    pub fn lid(&mut self, middle: V3, size: V3, turn: &Turn, shut: f32, colour: V3, below: bool, over: f32, tilt: f32, seed: f32) {
        const ACROSS: usize = 10;
        const DOWN: usize = 5;
        let up = if below { -1.0 } else { 1.0 };
        let edge = mix(FRAC_PI_2, -PI * 0.36, shut);
        for i in 0..=DOWN + 1 {
            // The last row goes in under the edge, so it has a thickness.
            let under = i > DOWN;
            let around = if under { edge } else { mix(PI * 1.1, edge, i as f32 / DOWN as f32) };
            let far = if under { 0.94 } else { over * if i == DOWN { 0.985 } else { 1.0 } };
            for j in 0..=ACROSS {
                let (s, c) = (j as f32 / ACROSS as f32 * PI).sin_cos();
                let around = around + tilt * c * if i >= DOWN { 1.0 } else if i + 1 == DOWN { 0.5 } else { 0.0 };
                let d = [-c, s * around.sin() * up, s * around.cos()];
                let normal = if under { unit([0.0, -up, 0.5]) } else { unit([d[0] / size[0], d[1] / size[1], d[2] / size[2]]) };
                let at = add(middle, turned(turn, [d[0] * size[0] * far, d[1] * size[1] * far, d[2] * size[2] * far]));
                self.corner(at, turned(turn, normal), [d[0] * size[0] + seed * 31.0, d[1] * size[1], d[2] * size[2]], colour, 1.0);
            }
        }
        self.weave(DOWN + 1, ACROSS);
    }

    /// Something turned on a wheel: `shape` is how far out it is at which height.
    pub fn wheel(&mut self, middle: V3, turn: &Turn, shape: &[[f32; 2]], colour: V3, seed: f32) {
        const ACROSS: usize = 10;
        for (i, p) in shape.iter().enumerate() {
            let (a, b) = (shape[i.saturating_sub(1)], shape[(i + 1).min(shape.len() - 1)]);
            let normal = unit([b[1] - a[1], a[0] - b[0], 0.0]);
            for j in 0..=ACROSS {
                let (s, c) = ((j % ACROSS) as f32 / ACROSS as f32 * TAU).sin_cos();
                let k = 1.0 + self.lump * 0.7 * hills([c * 1.4 + seed, p[1] / 40.0, s * 1.4 + self.boil as f32 * 0.3], 0);
                let at = add(middle, turned(turn, [p[0] * c * k, p[1], p[0] * s * k]));
                self.corner(at, turned(turn, [normal[0] * c, normal[1], normal[0] * s]), [p[0] * c + seed * 50.0, p[1], p[0] * s], colour, 1.0);
            }
        }
        self.weave(shape.len() - 1, ACROSS);
    }

    /// A shadow on the ground around `x`, `z`, so wide and deep.
    pub fn shadow(&mut self, x: f32, z: f32, size: (f32, f32), dark: f32) {
        // On the ground until `finish` puts it on the canvas.
        self.shadows.push(Shadow { at: [x, z], size: [size.0, size.1], dark });
    }

    /// Where what is formed next begins, for `put`.
    pub fn mark(&self) -> (usize, usize) {
        (self.corners.len(), self.near.len())
    }

    /// Puts what was formed since `from`, around a middle of its own, at `to`: so large, and turned.
    pub fn put(&mut self, from: (usize, usize), size: f32, turn: &Turn, to: V3) {
        for corner in &mut self.corners[from.0..] {
            corner.at = add(to, turned(turn, times(corner.at, size)));
            corner.normal = turned(turn, corner.normal);
        }
        for (middle, near) in &mut self.near[from.1..] {
            *middle = add(to, turned(turn, times(*middle, size)));
            *near *= size;
        }
    }

    /// Block `which`, held as `body` says.
    pub fn block(&mut self, block: &Block, which: usize, colour: V3, body: &Body) {
        let shape = &block.kneaded[(self.boil as usize + which) % 3];
        let shake = |a: f32| hills([self.boil as f32 * a + which as f32 * 5.0, 0.5, 0.5], 0) * body.hold.jitter;
        let (shift, lean) = (shake(1.7), shake(1.3) * 0.004);
        let ground = self.ground.unwrap_or(f32::MIN);
        let held: Vec<V3> = shape
            .iter()
            .map(|&[x, y, z]| {
                let [x, y, z] = body.on(which, [x + shift + lean * y, y, z]);
                [x, y.max(ground), z]
            })
            .collect();
        let first = self.corners.len() as u16;
        let normals = normals(&held, &block.order);
        let across = [block.seed * 97.0, block.seed * 41.0, block.seed * 29.0];
        self.corners.extend(held.into_iter().zip(normals).enumerate().map(|(i, (at, normal))| {
            let light = block.light[i];
            Corner { at, normal, on: add(block.rest[i], across), colour: add(colour, times(light.bounce, 0.1)), sky: light.sky, key: light.key, gloss: 1.0 }
        }));
        self.order.extend(block.order.iter().map(|i| first + i));
    }

    /// A box around `middle`, `half` as wide, high and deep each way, with round edges.
    pub fn bar(&mut self, middle: V3, half: V3, round: f32, turn: &Turn, colour: V3, how: Ball) {
        const CUTS: [f32; 4] = [-1.0, -0.62, 0.62, 1.0];
        let round = round.min(half[0]).min(half[1]).min(half[2]);
        let core = half.map(|h| h - round);
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                for u in CUTS {
                    for v in CUTS {
                        let mut p = [0.0; 3];
                        p[axis] = half[axis] * side;
                        p[(axis + 1) % 3] = half[(axis + 1) % 3] * u;
                        p[(axis + 2) % 3] = half[(axis + 2) % 3] * v;
                        let near = [0, 1, 2].map(|i| p[i].clamp(-core[i], core[i]));
                        let out = unit(sub(p, near));
                        let wave = 1.0 + self.lump * hills([p[0] / 40.0 + how.seed, p[1] / 40.0, p[2] / 40.0 + self.boil as f32 * 0.3], 0);
                        let at = times(add(near, times(out, round)), wave);
                        self.corner(add(middle, turned(turn, at)), turned(turn, out), add(p, [how.seed * 91.0, how.seed * 53.0, 0.0]), colour, how.gloss);
                    }
                }
                self.weave(CUTS.len() - 1, CUTS.len() - 1);
            }
        }
    }

    /// Ends the pose: every place through `stage` (what he does as a whole), then what is near keeps the light off, then all
    /// of it onto a canvas `wide` points wide with the ground at `base` and `scale` points to a unit.
    pub fn finish(&mut self, stage: impl Fn(V3) -> V3, lean: &Turn, grounded: bool, wide: f32, base: f32, scale: f32) {
        // The camera: a little above him and to his right, far enough away to flatten little.
        const EYE: V3 = [-40.0, 510.0, 2700.0];
        let ahead = unit(sub([0.0, 280.0, 0.0], EYE));
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        let up = cross(right, ahead);
        let far = dot(sub([0.0, 0.0, 0.0], EYE), ahead);
        let zero = dot(sub([0.0, 0.0, 0.0], EYE), up);
        let onto = |p: V3| {
            let p = sub(p, EYE);
            let deep = dot(p, ahead);
            let k = far / deep * scale;
            [wide / 2.0 + (dot(p, right) - dot(times(EYE, -1.0), right)) * k, base - (dot(p, up) - zero) * k, -deep]
        };
        for c in &mut self.corners {
            let mut open = 1.0;
            for (middle, size) in &self.near {
                let d = sub(*middle, c.at);
                let l2 = dot(d, d).max(1.0);
                open *= 1.0 - 0.85 * (dot(c.normal, d).max(0.0) / l2.sqrt() * size * size / l2).clamp(0.0, 1.0);
            }
            if grounded {
                let k = (c.at[1] / 70.0).clamp(0.0, 1.0);
                open *= mix(0.62, 1.0, k * k * (3.0 - 2.0 * k));
            }
            c.sky *= open;
            c.key = mix(0.35, 1.0, c.key) * mix(0.55, 1.0, c.sky);
            c.normal = turned(lean, c.normal);
            c.at = onto(stage(c.at));
        }
        for s in &mut self.shadows {
            let [x, y, _] = onto(stage([s.at[0], 0.0, s.at[1]]));
            let deep = onto([0.0, 0.0, 0.0])[1] - onto([0.0, 0.0, -s.size[1]])[1];
            // It ends at the ground: what is below is the front of what he stands on.
            (s.at, s.size) = ([x, y.min(base - deep)], [s.size[0] * scale, deep]);
        }
    }
}

/// `rgb`, as `0xee9088`, linear.
pub fn colour(rgb: u32) -> V3 {
    [16, 8, 0].map(|shift| ((rgb >> shift & 0xff) as f32 / 255.0).powf(2.2))
}
