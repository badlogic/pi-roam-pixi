//! What he looks like at a moment: each part of him, where it is and how it is turned. Shared by every system; a renderer
//! only draws the list, and only when it differs from the last: nothing here may move by itself while he rests. THE LOOK IS A PLACEHOLDER until Mario has picked one: the Pi logo's three blocks with eyes, hands
//! and feet. Everything that belongs to a look is in this file and `meshes`.

use std::f32::consts::{PI, TAU};

use crate::life::{Act, HEIGHT, Life, Place};
use crate::mesh::{Mesh, ball, bar, joined, kneaded, solid};
use crate::wire::Mood;

/// The square he is drawn in, in his own points: room for his hands up, a stretch and a full turn.
pub const CANVAS: f32 = 136.0;
/// Where his feet are in it, from its top.
pub const BASE: f32 = 106.0;

/// The shapes, by their place in `meshes`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(usize)]
pub enum Shape {
    Red,
    Blue,
    Yellow,
    Ball,
}

pub fn meshes() -> [Mesh; 4] {
    /// Half his depth, how round his edges are, and how smooth an inner corner.
    const DEEP: f32 = 0.6;
    const ROUND: f32 = 0.17;
    const SOFT: f32 = 0.16;
    // Bars over whole cells, from column and row to column and row; rows go down below 0.
    let cells = |from: (f32, f32), to: (f32, f32)| {
        let (x, y) = ((from.0 + to.0) / 2.0, -(from.1 + to.1) / 2.0);
        let half = [(to.0 - from.0) / 2.0 - 0.02, (to.1 - from.1) / 2.0 - 0.02, DEEP];
        move |at| bar(at, [x, y, 0.0], half, ROUND)
    };
    let shape = |field: &dyn Fn([f32; 3]) -> f32, from: (f32, f32), to: (f32, f32), seed: u32| {
        let clay = |at| kneaded(field(at), at, 0.035, seed);
        solid(clay, [from.0 - 0.2, -to.1 - 0.2, -DEEP - 0.2], [to.0 + 0.2, -from.1 + 0.2, DEEP + 0.2], 0.115)
    };
    let (bar_top, bar_side) = (cells((0.0, 0.0), (3.0, 1.0)), cells((2.0, 0.0), (3.0, 2.0)));
    let (post, arm) = (cells((0.0, 1.0), (1.0, 4.0)), cells((0.0, 2.0), (2.0, 3.0)));
    let last = cells((3.0, 2.0), (4.0, 4.0));
    [
        shape(&|at| joined(bar_top(at), bar_side(at), SOFT), (0.0, 0.0), (3.0, 2.0), 3),
        shape(&|at| joined(post(at), arm(at), SOFT), (0.0, 1.0), (2.0, 4.0), 5),
        shape(&last, (3.0, 2.0), (4.0, 4.0), 9),
        solid(ball, [-1.3; 3], [1.3; 3], 0.17),
    ]
}

/// One part: a shape, how it is stretched, turned and placed (the first three columns, then where), and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Part {
    pub shape: Shape,
    /// To the canvas: x right and y down in his own points, z towards the viewer.
    pub turn: Turn,
    pub colour: [f32; 3],
    /// How much of the light it throws back as a spot, 0 to 1.
    pub shine: f32,
    /// How deep its grain is, 0 for something smooth.
    pub grain: f32,
}

const RED: [f32; 3] = [0.94, 0.56, 0.52];
const BLUE: [f32; 3] = [0.29, 0.59, 0.78];
const YELLOW: [f32; 3] = [0.94, 0.75, 0.36];
const WHITE: [f32; 3] = [0.98, 0.98, 0.97];
const INK: [f32; 3] = [0.10, 0.10, 0.13];
const PINK: [f32; 3] = [0.92, 0.30, 0.45];

/// A place and a turning: columns x, y, z, then the shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn(pub [[f32; 3]; 4]);

impl Turn {
    pub const NONE: Turn = Turn([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]]);

    pub fn way(&self, v: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        [0, 1, 2].map(|i| m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2])
    }

    pub fn place(&self, v: [f32; 3]) -> [f32; 3] {
        let at = self.way(v);
        [0, 1, 2].map(|i| at[i] + self.0[3][i])
    }

    /// First `inner`, then this.
    fn of(&self, inner: Turn) -> Turn {
        let [x, y, z, at] = inner.0;
        Turn([self.way(x), self.way(y), self.way(z), self.place(at)])
    }

    fn at(self, x: f32, y: f32, z: f32) -> Turn {
        self.of(Turn([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [x, y, z]]))
    }

    fn sized(self, x: f32, y: f32, z: f32) -> Turn {
        self.of(Turn([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z], [0.0; 3]]))
    }

    /// Around the upright axis, to the right for the viewer.
    fn yaw(self, a: f32) -> Turn {
        let (s, c) = a.sin_cos();
        self.of(Turn([[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c], [0.0; 3]]))
    }

    /// Nods: down when above 0.
    fn pitch(self, a: f32) -> Turn {
        let (s, c) = a.sin_cos();
        self.of(Turn([[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c], [0.0; 3]]))
    }

    /// Leans to the viewer's right when above 0.
    fn roll(self, a: f32) -> Turn {
        let (s, c) = a.sin_cos();
        self.of(Turn([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0], [0.0; 3]]))
    }
}

/// Him now.
pub fn parts(life: &Life) -> Vec<Part> {
    let mut out = Vec::with_capacity(18);
    let mut put = |shape: Shape, turn: Turn, colour: [f32; 3], shine: f32| {
        let grain = if shape == Shape::Ball { 0.0 } else { 1.0 };
        out.push(Part { shape, turn, colour, shine, grain });
    };

    let walks = matches!(life.act, Act::Walk { .. });
    let hangs = matches!(life.place, Place::Cling { .. } | Place::Held { .. });
    let sits = matches!(life.act, Act::Sit { .. } | Act::Sleep);
    let asleep = life.act == Act::Sleep;
    let phase = life.stride * TAU;

    // The canvas: from y up to y down, his feet at `BASE`. `angle` turns him around his middle.
    let middle = HEIGHT * 0.45;
    let canvas = Turn([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [CANVAS / 2.0, BASE, 0.0]]);
    let whole = canvas.at(0.0, middle, 0.0).roll(life.angle).at(0.0, -middle, 0.0);
    let (flat, tall) = (1.0 + life.squash * 0.55, 1.0 - life.squash);

    // ---- the blocks: 14 points a cell, on legs of 13
    const CELL: f32 = 13.6;
    let legs = if sits { 5.0 } else { 13.0 };
    let bob = if walks { (phase * 2.0).sin().abs() * 2.2 } else { 0.0 };
    let nod = life.gaze.y * 0.20 + if asleep { 0.28 } else { 0.0 };
    let turned = life.facing * if walks { 0.75 } else { 0.28 } + life.gaze.x * 0.42;
    let sway = if walks { phase.sin() * 0.07 } else if let Act::Dizzy { .. } = life.act { (life.time * 9.0).sin() * 0.16 } else { 0.0 };
    let body = whole.sized(flat, tall, flat).at(0.0, legs + bob, 0.0).yaw(turned).roll(sway).at(0.0, CELL * 2.0, 0.0).pitch(nod).at(0.0, -CELL * 2.0, 0.0);
    let logo = body.at(-CELL * 2.0, CELL * 4.0, 0.0).sized(CELL, CELL, CELL);
    put(Shape::Red, logo, RED, 0.22);
    put(Shape::Blue, logo, BLUE, 0.22);
    put(Shape::Yellow, logo, YELLOW, 0.22);

    // ---- eyes on the top bar, brows over them
    let front = CELL * 0.62;
    let wide = if life.mood == Mood::Surprised { 1.18 } else { 1.0 };
    let squint = if life.mood == Mood::Happy || life.mood == Mood::Love { 0.8 } else { 1.0 };
    let open = (life.lids * squint).max(0.09);
    for side in [-1.0_f32, 1.0] {
        let eye = body.at(-CELL * 0.45 + side * CELL * 0.78, CELL * 3.35, front);
        put(Shape::Ball, eye.sized(7.6 * wide, 8.8 * wide * open, 4.6), WHITE, 0.9);
        if life.lids > 0.25 {
            let (gx, gy) = (life.gaze.x * 2.9, -life.gaze.y * 3.2 * open);
            let (size, colour) = if life.mood == Mood::Love { (4.6, PINK) } else { (3.7, INK) };
            put(Shape::Ball, eye.at(gx, gy, 3.1).sized(size, size * open.min(1.0), 2.4), colour, 1.0);
        }
        let (lift, lean) = match life.mood {
            Mood::Angry => (-2.4, 0.45),
            Mood::Sad => (0.6, -0.42),
            Mood::Surprised => (4.4, -0.1),
            Mood::Happy | Mood::Love => (2.2, -0.12),
            Mood::Sleepy => (-1.0, -0.1),
            Mood::Calm => (if life.busy { 1.4 + side * 1.6 } else { 0.8 }, -0.05),
        };
        let brow = body.at(-CELL * 0.45 + side * CELL * 0.80, CELL * 3.35 + 11.0 + lift, front + 1.2).roll(lean * side * -1.0);
        put(Shape::Ball, brow.sized(5.6, 1.35, 1.5), INK, 0.2);
    }

    // ---- hands
    for side in [-1.0_f32, 1.0] {
        let wave = matches!(life.act, Act::Wave { .. }) && side > 0.0;
        let swing = if walks { (phase + if side > 0.0 { PI } else { 0.0 }).sin() } else { 0.0 };
        let (x, y, z) = if hangs || matches!(life.place, Place::Air) {
            let flail = if life.place == Place::Air { (life.time * 17.0 + side).sin() * 3.0 } else { 0.0 };
            (31.0, 60.0 + flail, 6.0)
        } else if wave {
            (36.0 + (life.time * 12.0).sin() * 4.5, 57.0, 8.0)
        } else if life.busy && side < 0.0 {
            (17.0, 25.0, 17.0)
        } else {
            (32.5, legs + 17.0, 5.0 + swing * 10.0)
        };
        put(Shape::Ball, whole.sized(flat, tall, flat).yaw(turned * 0.8).at(side * x, y, z).sized(5.6, 5.6, 5.0), WHITE, 0.4);
    }

    // ---- feet
    for side in [-1.0_f32, 1.0] {
        let step = if walks { phase + if side > 0.0 { PI } else { 0.0 } } else { 0.0 };
        let (ahead, up) = if walks { (step.sin() * 9.0, step.cos().max(0.0) * 5.0) } else { (0.0, 0.0) };
        let (y, z) = if matches!(life.place, Place::Air | Place::Held { .. }) { (3.0 + (life.time * 5.0 + side).sin() * 1.6, 0.0) } else if sits { (4.6, 15.0) } else { (4.2 + up, 2.0 + ahead) };
        let foot = whole.yaw(turned * 0.8).at(side * CELL * 1.5, y, z);
        put(Shape::Ball, foot.sized(6.8, 4.2, 9.0), INK, 0.5);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Screen, World, point, rect};

    #[test]
    fn he_fits_his_canvas_in_every_pose() {
        let shapes = meshes();
        let world = World { screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 0.0, 1440.0, 860.0), unit: 1.0 }], pointer: point(720.0, 400.0), ..World::default() };
        let mut life = Life::new(3);
        life.enter(&world);
        for i in 0..60 * 240 {
            life.step(1.0 / 60.0, &world);
            if i % 7 > 0 {
                continue;
            }
            for part in parts(&life) {
                for corner in &shapes[part.shape as usize].corners {
                    let [x, y, _] = part.turn.place(corner.at);
                    assert!(x > 0.0 && x < CANVAS && y > 0.0 && y < CANVAS, "{:?} of {:?} at {x}, {y}", part.shape, life.act);
                }
            }
        }
    }
}
