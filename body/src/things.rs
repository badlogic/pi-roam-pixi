//! Forms what he does on the side (`aside.rs`): a book, a pad, a screen, a few thoughts or a sign, in one hand at his side. Nobody else
//! is there: his own hand holds it, or keeps several of them in the air, while his face stays with whoever he talks with.

use std::f32::consts::{PI, TAU};

use crate::aside::Shown;
use crate::clay::{Ball, Body, Clay, Roll};
use crate::look::{AsideLook, Fingers, Hand, Look};
use crate::space::{UPRIGHT, V3, add, both, mix, roll, soft, sub, turned, yaw};
use crate::wire::{Ended, Work};

/// What he has on the go in this picture.
pub struct Things<'a> {
    shown: &'a Shown,
    how: &'a AsideLook,
    /// He is carried, falls or clings: then he only holds on to one of them.
    floats: bool,
    large: f32,
    room: f32,
}

struct Colours {
    red: V3,
    blue: V3,
    yellow: V3,
    white: V3,
    ink: V3,
}

/// So far around a middle several of them go, sideways and up, and so large each is, by how many there are.
const RING: [f32; 2] = [76.0, 94.0];
const SIZES: [f32; 4] = [1.0, 1.0, 1.0, 0.9];
/// His face goes down to there, in the logo's units.
const FACE: f32 = 290.0;
/// How long one takes to go around.
const AROUND: f32 = 3.0;

impl<'a> Things<'a> {
    /// None where there is nothing to show.
    /// `room`: how far his canvas goes to the side from his middle, in the logo's units.
    pub fn new(shown: &'a Shown, how: &'a AsideLook, floats: bool, large: f32, room: f32) -> Option<Things<'a>> {
        (!shown.is_empty()).then_some(Things { shown, how, floats, large, room })
    }

    /// As many as he has in the air, the number among them.
    fn count(&self) -> usize {
        self.shown.count() + usize::from(self.shown.many > 0)
    }

    /// Where the thing is, as the logo is drawn: y down. A taller look's are further from it, as they are larger.
    fn middle(&self) -> V3 {
        let [x, y, z] = self.how.at;
        let lower = match (self.shown.end, self.count()) {
            (None, 1) if self.shown.things[0] == Some(Work::Write) => 74.0,
            (None, 1) if self.shown.things[0] == Some(Work::Wait) => -28.0,
            (None, 1) => 0.0,
            _ => -24.0,
        };
        // Several have more room further out, clear of his arm.
        let out = if self.shown.end.is_none() && self.count() > 1 { 40.0 } else { 0.0 };
        [(x - out) * self.large, y + lower, z]
    }

    /// Where his hand is from the middle of the thing, y up.
    fn grip(&self) -> [f32; 2] {
        match (self.shown.end, self.count(), self.shown.things[0]) {
            (Some((Ended::Done, far)), ..) => [6.0, -52.0 + 34.0 * (far * 2.0 * PI).sin().max(0.0)],
            (Some((Ended::Failed, _)), ..) => [14.0, -88.0],
            (None, 1, Some(Work::Write)) => {
                let [x, y] = self.tip();
                [x + 36.0, y + 56.0]
            }
            (None, 1, Some(Work::Wait)) => [0.0, -104.0 + self.hop()],
            (None, 1, Some(Work::Run)) => [8.0, -58.0],
            (None, 1, Some(Work::Think)) => [2.0, -98.0],
            (None, 1, _) => [4.0, -72.0],
            // It throws one after the other.
            _ => [0.0, -RING[1] - 44.0 + 12.0 * (self.shown.t / AROUND * self.count() as f32 * TAU).sin().max(0.0)],
        }
    }

    /// Where the pencil writes, on the pad.
    fn tip(&self) -> [f32; 2] {
        // It stands where he holds still, near the end of a line.
        let line = (self.shown.t / 1.5 + 0.86).fract();
        [-38.0 + 72.0 * line, 2.0 + 9.0 * (line * 4.0 * TAU).sin()]
    }

    fn hop(&self) -> f32 {
        12.0 * (self.shown.t / 0.75 * PI).sin().abs()
    }

    /// His hand as it is at it.
    pub fn held(&self, hand: &Hand) -> Hand {
        if self.floats {
            return hand.clone();
        }
        let ([x, y, z], [gx, gy], k) = (self.middle(), self.grip(), self.shown.at_it);
        let to = [x + gx * self.large, y - gy * self.large, z];
        let open = self.shown.end.is_some() || self.count() > 1 || self.shown.things[0] == Some(Work::Think);
        let turn = match (self.shown.end, open) {
            (Some((Ended::Failed, _)), _) => -70.0,
            (_, true) => -8.0,
            _ if self.shown.things[0] == Some(Work::Write) => 206.0,
            _ => 4.0,
        };
        Hand {
            at: [0, 1, 2].map(|i| mix(hand.at[i], to[i], k)),
            turn: mix(hand.turn, turn, k),
            fingers: if k < 0.5 { hand.fingers } else if open { Fingers::Open } else { Fingers::Fist },
            bend: mix(hand.bend, self.how.bend, k),
            elbow: [0, 1, 2].map(|i| mix(hand.elbow[i], self.how.elbow[i], k)),
            moves: Vec::new(),
            voice: None,
            ..hand.clone()
        }
    }

    /// Forms them; `hand`: where his hand is and how large, when one is at it.
    pub fn form(&self, look: &Look, hand: Option<(V3, f32)>, body: &Body, clay: &mut Clay) {
        let block = |id: &str| look.blocks.get(id).and_then(Option::as_ref).map_or_else(|| look.colour("white"), |b| look.colour(&b.colour));
        let c = Colours { red: block("red"), blue: block("blue"), yellow: block("yellow"), white: look.colour("white"), ink: look.colour("ink") };
        let [x, y, z] = self.middle();
        let mut middle = match hand {
            // Somebody has him by that hand, or he throws it up: nothing is before his face then.
            Some(([_, high, _], _)) if self.floats && high > body.at(x, FACE, z)[1] => return,
            // What he carries goes where his hand goes.
            Some((hand, _)) if self.floats => add(hand, [0.0, 60.0 * self.large, 20.0]),
            // A large hand holds it from behind, too.
            Some((hand, large)) => sub(hand, [self.grip()[0] * self.large, self.grip()[1] * self.large, -14.0 - 70.0 * (large - 1.0).max(0.0)]),
            None => body.at(x, y, z),
        };
        // Flat and wide as he may be: on his canvas they stay. What is before him is drawn a little larger and further out.
        const NEAR: f32 = 1.12;
        let wide = if self.count() > 1 { RING[0] + 84.0 * SIZES[3] } else { 90.0 };
        middle[0] = middle[0].max(wide * self.large - self.room / NEAR);
        let size = self.large * self.shown.at_it.max(0.02);
        // Formed around a middle of its own, where the ground is not.
        clay.ground = None;
        let from = clay.mark();
        if let Some((end, far)) = self.shown.end {
            ends(end, far, clay);
            return clay.put(from, self.large * soft((1.0 - far) * 5.0).max(0.02), &UPRIGHT, middle);
        }
        let count = self.count();
        if count == 1 || self.floats {
            if let Some(work) = self.shown.things[0] {
                self.thing(work, count == 1, &c, clay);
            }
            return clay.put(from, size * if self.floats { 0.8 } else { 1.0 }, &UPRIGHT, middle);
        }
        for i in 0..count {
            let from = clay.mark();
            match self.shown.things[i] {
                Some(work) => self.thing(work, false, &c, clay),
                None => number(self.shown.many, &c, clay),
            }
            let (s, k) = ((self.shown.t / AROUND + i as f32 / count as f32) * TAU).sin_cos();
            // All before his hand, and the number before the others, where it can be read.
            let near = if self.shown.things[i].is_some() { 44.0 + 26.0 * s } else { 84.0 };
            let at = [s * RING[0] * self.large, k * RING[1] * self.large, near];
            clay.put(from, size * SIZES[count.min(3)], &if self.shown.things[i].is_some() { roll(-0.14 * s) } else { UPRIGHT }, add(middle, at));
        }
    }

    /// One of them around its own middle, about as large as a cell of the logo. `alone`: it is the only one, and in his hand.
    fn thing(&self, work: Work, alone: bool, c: &Colours, clay: &mut Clay) {
        let t = self.shown.t;
        let line = |clay: &mut Clay, a: V3, b: V3, r: (f32, f32), colour: V3| clay.line(a, b, r, colour, Roll { seed: a[0] * 0.02 + a[1] * 0.01, fine: (1, 6), ..Roll::default() });
        match work {
            // A book he leafs through: every while a page goes over.
            Work::Read => {
                const OPEN: f32 = 0.42;
                let page = |clay: &mut Clay, angle: f32, half: V3, colour: V3| {
                    let turn = yaw(-angle);
                    clay.bar(turned(&turn, [half[0] + 1.0, 0.0, 0.0]), half, 4.0, &turn, colour, Ball { seed: angle, ..Ball::default() });
                };
                for (angle, side) in [(OPEN, 1.0), (PI - OPEN, -1.0)] {
                    page(clay, angle - 0.1 * side, [38.0, 57.0, 4.0], c.red);
                    let turn = yaw(-angle);
                    clay.bar(add(turned(&turn, [35.0, 0.0, 0.0]), [0.0, 0.0, 9.0]), [34.0, 51.0, 5.0], 4.0, &turn, c.white, Ball { seed: side, ..Ball::default() });
                    for (i, long) in [46.0, 41.0, 29.0].into_iter().enumerate() {
                        let on = |far: f32| add(turned(&turn, [far, 27.0 - 25.0 * i as f32, 0.0]), [0.0, 0.0, 17.0]);
                        let (a, b) = if side > 0.0 { (12.0, 12.0 + long) } else { (59.0, 59.0 - long) };
                        line(clay, on(a), on(b), (4.8, 4.8), c.blue);
                    }
                }
                let over = soft((t / 1.5).fract() * 2.2);
                if over > 0.0 && over < 1.0 {
                    let turn = yaw(-mix(OPEN + 0.1, PI - OPEN - 0.1, over));
                    clay.bar(add(turned(&turn, [35.0, 0.0, 0.0]), [0.0, 0.0, 15.0]), [34.0, 50.0, 2.5], 2.5, &turn, c.white, Ball { seed: 5.0, ..Ball::default() });
                }
            }
            // A pad on a board, one bold line, and the pencil in his hand.
            Work::Write => {
                let lean = both(&roll(0.1), &yaw(0.16));
                clay.bar([0.0; 3], [60.0, 62.0, 7.0], 7.0, &lean, c.white, Ball { seed: 2.0, ..Ball::default() });
                clay.bar(turned(&lean, [0.0, 3.0, -9.0]), [71.0, 75.0, 6.0], 6.0, &lean, c.blue, Ball { seed: 3.0, ..Ball::default() });
                clay.bar(turned(&lean, [-6.0, 64.0, 10.0]), [26.0, 12.0, 9.0], 8.0, &lean, c.ink, Ball { seed: 4.0, ..Ball::default() });
                let [x, y] = self.tip();
                if x > -36.0 {
                    line(clay, [-42.0, 0.0, 14.0], [x, 0.0, 14.0], (10.0, 10.0), c.ink);
                }
                let on = |k: f32| [x + 62.0 * k, y + 100.0 * k, 22.0 + 16.0 * k];
                line(clay, on(0.02), on(0.2), (5.0, 15.0), c.white);
                line(clay, on(0.23), on(0.86), (16.5, 16.5), c.yellow);
                line(clay, on(0.89), on(1.0), (17.0, 17.0), c.red);
                clay.ball(on(0.01), [7.0; 3], &UPRIGHT, c.ink, Ball { fine: (6, 4), ..Ball::default() });
            }
            // A screen with a prompt.
            Work::Run => {
                let lean = both(&roll(-0.05), &yaw(0.14));
                let on = |x: f32, y: f32| turned(&lean, [x, y, 13.0]);
                clay.bar([0.0; 3], [62.0, 46.0, 9.0], 9.0, &lean, c.ink, Ball { seed: 2.0, gloss: 1.4, ..Ball::default() });
                line(clay, on(-38.0, 24.0), on(-14.0, 4.0), (8.0, 8.0), c.white);
                line(clay, on(-14.0, 4.0), on(-38.0, -16.0), (8.0, 8.0), c.white);
                if (t / 0.75).fract() < 0.6 {
                    line(clay, on(4.0, -18.0), on(34.0, -18.0), (7.5, 7.5), c.yellow);
                }
            }
            // Three thoughts go round each other.
            Work::Think => {
                for (i, (colour, r)) in [(c.yellow, 21.0), (c.red, 24.0), (c.blue, 27.0)].into_iter().enumerate() {
                    let (s, k) = ((t / 2.4 + i as f32 / 3.0) * TAU).sin_cos();
                    clay.ball([k * 34.0, s * 30.0, 12.0 * s], [r; 3], &UPRIGHT, colour, Ball { seed: i as f32, fine: (10, 6), ..Ball::default() });
                }
            }
            // A sign he holds up.
            Work::Wait => {
                if alone {
                    line(clay, [0.0, -110.0, -8.0], [0.0, -36.0, -6.0], (7.0, 7.0), c.ink);
                }
                clay.ball([0.0; 3], [56.0, 58.0, 10.0], &UPRIGHT, c.white, Ball { seed: 2.0, fine: (16, 5), lump: Some(0.03), ..Ball::default() });
                for l in [[[-19.0, 13.0], [-17.0, 38.0], [4.0, 36.0]], [[4.0, 36.0], [27.0, 32.0], [18.0, 11.0]], [[18.0, 11.0], [13.0, 1.0], [1.0, -12.0]]] {
                    let [a, by, b] = l.map(|[x, y]| [x, y, 16.0]);
                    clay.roll(a, by, b, (9.0, 9.0), c.red, Roll { fine: (3, 6), ..Roll::default() });
                }
                clay.ball([1.0, -34.0, 16.0], [10.5; 3], &UPRIGHT, c.red, Ball { fine: (8, 5), ..Ball::default() });
            }
        }
    }
}

/// The last moment of one: a tick he throws up, or a cross that falls.
fn ends(end: Ended, far: f32, clay: &mut Clay) {
    /// A clay green and a clay red of their own: what they mean is the same whatever his colours are.
    const GOOD: V3 = [0.13, 0.42, 0.13];
    const BAD: V3 = [0.58, 0.07, 0.06];
    let line = |clay: &mut Clay, a: [f32; 2], b: [f32; 2], colour: V3| clay.line([a[0], a[1], 20.0], [b[0], b[1], 20.0], (17.0, 17.0), colour, Roll { fine: (1, 8), ..Roll::default() });
    match end {
        Ended::Done => {
            let up = 34.0 * (far * PI).sin();
            line(clay, [-50.0, 14.0 + up], [-14.0, -24.0 + up], GOOD);
            line(clay, [-14.0, -24.0 + up], [54.0, 60.0 + up], GOOD);
        }
        Ended::Failed => {
            let down = 44.0 * soft(far * 3.0);
            line(clay, [-34.0, 40.0 - down], [34.0, -28.0 - down], BAD);
            line(clay, [34.0, 40.0 - down], [-34.0, -28.0 - down], BAD);
        }
    }
}

/// How many there are, on a round plate: of the seven lines a digit can be made of.
fn number(many: usize, c: &Colours, clay: &mut Clay) {
    const LINES: [[[f32; 2]; 2]; 7] = [[[0.0, 2.0], [1.0, 2.0]], [[1.0, 2.0], [1.0, 1.0]], [[1.0, 1.0], [1.0, 0.0]], [[1.0, 0.0], [0.0, 0.0]], [[0.0, 0.0], [0.0, 1.0]], [[0.0, 1.0], [0.0, 2.0]], [[0.0, 1.0], [1.0, 1.0]]];
    const DIGITS: [u8; 10] = [0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111, 0b111_1111, 0b110_1111];
    clay.ball([0.0; 3], [62.0, 62.0, 10.0], &UPRIGHT, c.white, Ball { seed: 2.0, fine: (16, 5), lump: Some(0.03), ..Ball::default() });
    let many = many.min(99);
    let digits: &[usize] = if many > 9 { &[many / 10, many % 10] } else { &[many] };
    let (wide, apart) = if digits.len() > 1 { (24.0, 44.0) } else { (36.0, 0.0) };
    for (i, digit) in digits.iter().enumerate() {
        let middle = (i as f32 - (digits.len() as f32 - 1.0) / 2.0) * apart;
        let to = |[x, y]: [f32; 2]| [middle + (x - 0.5) * wide, (y - 1.0) * 32.0, 16.0];
        for (_, [a, b]) in LINES.iter().enumerate().filter(|(bit, _)| DIGITS[*digit] >> bit & 1 == 1) {
            clay.line(to(*a), to(*b), (9.5, 9.5), c.ink, Roll { seed: middle * 0.03, fine: (1, 6), ..Roll::default() });
        }
    }
}
