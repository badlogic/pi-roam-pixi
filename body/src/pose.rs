//! What he looks like at a moment: each part of him, where it is and how it is turned. Shared by every system; a renderer
//! only draws the list, and only when it differs from the last: nothing here may move by itself while he rests.
//!
//! THE LOOK IS A PLACEHOLDER until Mario has picked one: the Pi logo's three blocks in clay, with eyes and hands. No feet,
//! which he decided: he stands on his blocks. Everything that belongs to a look is in this file.

use std::f32::consts::TAU;

use crate::life::{Act, HEIGHT, Life, Place};
use crate::mesh::{Mesh, ball, bar, joined, kneaded, solid};
use crate::wire::Mood;

/// The square he is drawn in, in his own points: room for his hands up, a stretch and a full turn.
pub const CANVAS: f32 = 136.0;
/// Where his feet are in it, from its top.
pub const BASE: f32 = 106.0;

/// A cell of the logo's grid of four by four.
const CELL: f32 = 16.4;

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
    let sits = matches!(life.act, Act::Sit { .. });
    let asleep = life.act == Act::Sleep;
    // One step is a tip to one side, the next to the other.
    let tip = if walks { (life.stride * TAU).sin() } else { 0.0 };

    // The canvas: from y up to y down, what he stands on at `BASE`. `angle` turns him around his middle.
    let middle = HEIGHT * 0.45;
    let canvas = Turn([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [CANVAS / 2.0, BASE, 0.0]]);
    let whole = canvas.at(0.0, middle, 0.0).roll(life.angle).at(0.0, -middle, 0.0);
    let low = if asleep { 0.07 } else if sits { 0.03 } else { 0.0 };
    let (flat, tall) = (1.0 + (life.squash + low) * 0.55, 1.0 - life.squash - low);

    // ---- the blocks: he stands on the blue and the yellow one, and walks by tipping from one to the other
    let sway = if let Act::Dizzy { .. } = life.act { (life.time * 9.0).sin() * 0.13 } else { tip * 0.13 };
    let edge = CELL * 2.0 * sway.signum();
    // Sitting he leans back on the rear edge of his blocks, asleep he hangs his head.
    let (nod, heel) = if sits { (-0.17, -CELL * 0.6) } else { (life.gaze.y * 0.10 + if asleep { 0.20 } else { 0.0 }, CELL * 0.6) };
    let turned = life.facing * if walks { 0.70 } else { 0.26 } + life.gaze.x * 0.40 + tip * 0.22;
    let ground = whole.sized(flat, tall, flat).at(edge, 0.0, 0.0).roll(sway).at(-edge, 0.0, 0.0).yaw(turned);
    let body = ground.at(0.0, 0.0, heel).pitch(nod).at(0.0, 0.0, -heel);
    let logo = body.at(-CELL * 2.0, CELL * 4.0, 0.0).sized(CELL, CELL, CELL);
    put(Shape::Red, logo, RED, 0.22);
    put(Shape::Blue, logo, BLUE, 0.22);
    put(Shape::Yellow, logo, YELLOW, 0.22);

    // ---- eyes on the top bar, brows over them; sizes in cells
    let front = CELL * 0.62;
    let wide = if life.mood == Mood::Surprised { 1.18 } else { 1.0 };
    let squint = if life.mood == Mood::Happy || life.mood == Mood::Love { 0.8 } else { 1.0 };
    let open = (life.lids * squint).max(0.09);
    for side in [-1.0_f32, 1.0] {
        let eye = body.at(CELL * (side * 0.78 - 0.45), CELL * 3.35, front).sized(CELL, CELL, CELL);
        put(Shape::Ball, eye.sized(0.55 * wide, 0.64 * wide * open, 0.34), WHITE, 0.9);
        if life.lids > 0.25 {
            let (size, colour) = if life.mood == Mood::Love { (0.34, PINK) } else { (0.27, INK) };
            let pupil = eye.at(life.gaze.x * 0.21, -life.gaze.y * 0.23 * open, 0.23);
            put(Shape::Ball, pupil.sized(size, size * open, 0.18), colour, 1.0);
        }
        let (lift, lean) = match life.mood {
            Mood::Angry => (-0.18, 0.45),
            Mood::Sad => (0.04, -0.42),
            Mood::Surprised => (0.32, -0.1),
            Mood::Happy | Mood::Love => (0.16, -0.12),
            Mood::Sleepy => (-0.07, -0.1),
            Mood::Calm => (if life.busy { 0.10 + side * 0.12 } else { 0.06 }, -0.05),
        };
        let brow = eye.at(side * 0.02, 0.80 + lift, 0.09).roll(-lean * side);
        put(Shape::Ball, brow.sized(0.41, 0.10, 0.11), INK, 0.2);
    }

    // ---- hands
    for side in [-1.0_f32, 1.0] {
        let (x, y, z) = if hangs || life.place == Place::Air {
            let flail = if life.place == Place::Air { (life.time * 17.0 + side).sin() * 0.22 } else { 0.0 };
            (2.35, 4.0 + flail, 0.45)
        } else if matches!(life.act, Act::Wave { .. }) && side > 0.0 {
            (2.60 + (life.time * 12.0).sin() * 0.30, 3.7, 0.6)
        } else if life.busy && side < 0.0 {
            (1.25, 1.9, 1.25)
        } else {
            (2.45, 1.45, 0.35 - tip * side * 0.7)
        };
        let hand = ground.at(side * x * CELL, y * CELL, z * CELL);
        put(Shape::Ball, hand.sized(0.40 * CELL, 0.40 * CELL, 0.36 * CELL), WHITE, 0.4);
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
