//! Forms him: takes a look (`look.rs`) and what he does (`figure.rs`) and models it with the kit (`clay.rs`). It knows eyes,
//! brows, hands and solids, and no look by name.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use serde_json::Value;

use crate::blocks::{Block, Blocks, blocks};
use crate::clay::{Apart, Ball, Body, Clay, Hold, Roll};
use crate::figure::{Doing, Face, Figure};
use crate::life::{HANGS, HEIGHT};
use crate::things::Things;
use crate::wire::{Ended, Work};
use crate::look::{self, Voice, Beat, Brow, Eye, EyeKind, Fingers, Hand, HandKind, Look, Move, Solid, SolidKind};
use crate::space::{DEGREE, Turn, UPRIGHT, V3, add, between, both, cross, long, mix, pitch, roll, sub, times, turned, unit, yaw};

/// Room for him in every pose: the canvas is this wide and high in his own points, the ground this far from its top.
pub const CANVAS: f32 = 208.0;
pub const BASE: f32 = 150.0;
/// The most triangles a look may take: what the slowest computer draws in the time a pose has.
pub const TRIANGLES: usize = 10_000;
/// How far he goes towards another pose in one: three poses, and he has it.
const EASES: f32 = 0.5;

/// A look put on.
pub struct Worn {
    value: Value,
    /// What each mood and act makes of it, worked out when it first comes up.
    poses: HashMap<(&'static str, &'static str, bool, bool, Option<usize>, Option<Ended>), Rc<Look>>,
    beats: Vec<(String, Beat)>,
    now: Look,
    settled: bool,
    blocks: [Block; 3],
    uneven: f32,
    /// His own points to one of the logo's units.
    scale: f32,
}

/// Where what is laid on him is: his body, his hands, his eyes.
struct Places<'a> {
    look: &'a Look,
    body: &'a Body,
    hands: HashMap<&'a str, (V3, Turn)>,
    gaze: [f32; 2],
    f: &'a Figure,
}

impl Worn {
    pub fn name(&self) -> &str {
        &self.now.name
    }

    /// Puts on a finished look; refused with where it is wrong.
    pub fn new(value: &Value) -> Result<Worn, String> {
        let look = look::read_all(value)?;
        let lumps = look.clay.lumps;
        let how = Blocks { round: look.clay.round, depth: look.clay.depth, lump: look.clay.lump * lumps, seed: look.clay.seed, dents: look.clay.dents.clone() };
        let colour = |id: &str| look.blocks.get(id).and_then(Option::as_ref).map_or([0.5; 3], |b| look.colour(&b.colour));
        let blocks = blocks(&how, ["red", "blue", "yellow"].map(colour));
        let uneven = look.clay.uneven * lumps.max(0.2);
        let beats = look.thinks.iter().filter_map(|(name, beat)| Some((name.clone(), beat.clone()?))).collect();
        let mut worn = Worn { value: value.clone(), poses: HashMap::new(), beats, now: look, settled: true, blocks, uneven, scale: 1.0 };
        // As high as he is at rest, so every look stands equally tall.
        let mut clay = Clay::default();
        worn.form(&Figure::default(), &mut clay, None);
        let top = clay.corners.iter().map(|c| c.at[1]).fold(BASE, f32::min);
        worn.scale = HEIGHT / (BASE - top).clamp(300.0, 1400.0);
        Ok(worn)
    }

    /// Whether he has the pose he goes to: then nothing moves by itself.
    pub fn settled(&self) -> bool {
        self.settled
    }

    /// Whether something of this look moves by itself while he feels like that.
    pub fn plays(&self, face: Face) -> bool {
        let f = Figure { face, ..Figure::default() };
        let any = |moves: &[Move]| moves.iter().any(|m| m.within.is_empty() || m.within.iter().any(|name| f.is(name)));
        self.moving(any)
    }

    fn moving(&self, any: impl Fn(&[Move]) -> bool) -> bool {
        let look = &self.now;
        look.blocks.values().flatten().any(|p| any(&p.moves))
            || look.eyes.values().flatten().any(|p| any(&p.moves))
            || look.brows.values().flatten().any(|p| any(&p.moves))
            || look.hands.values().flatten().any(|p| any(&p.moves))
            || look.solids.values().flatten().any(|p| any(&p.moves))
    }

    /// What he does while he thinks, by name.
    pub fn beats(&self) -> &[(String, Beat)] {
        &self.beats
    }

    /// Whether, thinking, he goes to another pose or something of him moves fast: then he is drawn as often as he can be.
    pub fn is_quick(&self, f: &Figure) -> bool {
        const FAST: f32 = 1.3;
        let any = |moves: &[Move]| moves.iter().any(|m| m.every < FAST && (m.within.is_empty() || m.within.iter().any(|name| f.is(name))));
        !self.settled || matches!(f.face, Face::Think | Face::Hears) && self.moving(any)
    }

    /// Goes on towards what `figure` asks for.
    pub fn pose(&mut self, figure: &Figure) {
        let to = self.to(figure);
        self.settled = self.now.ease(&to, EASES);
    }

    /// Has the pose at once.
    pub fn pose_now(&mut self, figure: &Figure) {
        self.now = (*self.to(figure)).clone();
        self.settled = true;
    }

    fn to(&mut self, figure: &Figure) -> Rc<Look> {
        let feels = if figure.face == Face::Calm { "" } else { figure.face.name() };
        let does = match figure.doing {
            Doing::Walk => "walk",
            Doing::Sit => "sit",
            Doing::Held => "held",
            Doing::Fall => "fall",
            Doing::Cling => "cling",
            Doing::Dizzy => "dizzy",
            Doing::Idle | Doing::Cheer | Doing::Think | Doing::Sleep => "",
        };
        let (wave, habit) = (figure.wave > 0.5, figure.habit > 0.5);
        let (value, beats) = (&self.value, &self.beats);
        // Glad or sheepish he is only while he is awake and thinks of nothing else.
        let end = figure.aside.end.map(|(end, _)| end).filter(|_| matches!(figure.face, Face::Calm | Face::Listens | Face::Hears | Face::Speaks));
        let made = self.poses.entry((feels, does, wave, habit, figure.beat, end)).or_insert_with(|| {
            let names: Vec<&str> = [feels, does, if wave { "wave" } else { "" }, if habit { "habit" } else { "" }].into_iter().filter(|n| !n.is_empty()).collect();
            // Each was read when it was put on; two that don't go together leave him as he is.
            let beat = figure.beat.and_then(|i| beats.get(i)).map(|(name, _)| look::at_beat(value, &names, name));
            let over = end.map(|end| look::at_end(value, &names, if end == Ended::Done { "done" } else { "failed" }));
            Rc::new(beat.or(over).unwrap_or_else(|| look::when(value, &names)).or_else(|_| look::when(value, &[])).unwrap_or_default())
        });
        made.clone()
    }

    /// Forms him as he is now, on `clay`. `hand`: where on the canvas somebody holds him, when they do. Answers from which corner on it
    /// is what he does on the side.
    pub fn form(&self, f: &Figure, clay: &mut Clay, hand: Option<[f32; 2]>) -> usize {
        let look = &self.now;
        clay.clear();
        clay.lump = self.uneven;
        // Hands touch moving clay between poses; at rest nobody does.
        clay.boil = (f.t * 12.0) as u32 / 3 % 9;
        let body = Body::new(self.hold(f));
        let floats = f.floats();
        if !floats {
            for (which, x) in [(1, -210.0), (2, 210.0)] {
                // One right below each block, and one that falls to the side behind him.
                let [x, high, _] = body.on(which, [x, 0.0, 0.0]);
                let dark = 1.0 / (1.0 + high.max(0.0) / 90.0);
                clay.shadow(x + 12.0, 10.0, (118.0, 118.0), 0.6 * dark);
                clay.shadow(x + 80.0, -70.0, (170.0, 130.0), 0.24 * dark);
            }
        }
        clay.ground = (!floats).then_some(0.0);
        for (which, id) in ["red", "blue", "yellow"].into_iter().enumerate() {
            if let Some(Some(block)) = look.blocks.get(id) {
                clay.block(&self.blocks[which], which, look.colour(&block.colour), &body);
            }
        }
        clay.ground = (!floats).then_some(2.0);
        let mut places = Places { look, body: &body, hands: HashMap::new(), gaze: look.hold.gaze.unwrap_or_else(|| gaze(f)), f };
        // In somebody's hand he hangs from there, and that far to the left of his canvas' middle.
        let grip = || look.hold.grip.or_else(|| Some(look.hands.get("right")?.as_ref()?.at));
        let aslant = if f.doing == Doing::Held { grip().map_or(0.0, |[x, y, z]| body.at(x, y, z)[0]) } else { 0.0 };
        // Every look's things are as large to see.
        let things = Things::new(&f.aside, &look.aside, (HEIGHT / 560.0 / self.scale).clamp(1.0, 1.35), (CANVAS / 2.0 - f.aside.off) / self.scale - aslant);
        let (busy, holds) = hands_of(look, f.doing);
        let hangs = holds.filter(|_| things.is_some()).map(|id| (id, f.aside.hangs()));
        for (id, hand) in &look.hands {
            if let Some(hand) = hand {
                let held = things.as_ref().filter(|_| busy == Some(id)).map(|things| things.held(hand)).or_else(|| {
                    let (_, how) = hangs.filter(|(holds, _)| holds == id)?;
                    let [x, y, z] = hand.at;
                    Some(Hand { at: [x - 44.0 * how.along, y - 26.0 * how.lifts, z], fingers: if how.lifts > 0.3 { Fingers::Open } else { hand.fingers }, ..hand.clone() })
                });
                let at = places.arm(held.as_ref().unwrap_or(hand), clay);
                places.hands.insert(id, at);
            }
        }
        for eye in look.eyes.values().flatten() {
            places.eye(eye, clay);
        }
        for brow in look.brows.values().flatten() {
            places.brow(brow, clay);
        }
        let thoughts = matches!(f.sign, None | Some(Work::Think));
        for solid in look.solids.values().flatten().filter(|s| thoughts || s.part != "thoughts") {
            places.solid(solid, clay);
        }
        mind(look, f, clay, self.scale);
        let aside = clay.corners.len();
        if let Some(things) = things {
            let hand = busy.and_then(|id| Some((places.hands.get(id)?.0, look.hands.get(id)?.as_ref()?.size)));
            things.form(look, hand, &body, clay);
        }

        // What all of him does together: tumbling around his middle, tipping over the edge of a block as he walks, and in
        // somebody's hand hanging from exactly there.
        let tip = -f.tip * 0.12;
        // Hanging by one hand he hangs below it.
        let hangs = hangs.and_then(|(id, how)| Some((places.hands.get(id)?.0, how.swing)));
        let lean = roll(tip - f.angle + hangs.map_or(0.0, |(_, swing)| swing));
        let around = if let Some((hand, _)) = hangs { hand } else if f.angle != 0.0 { [0.0, 270.0, 0.0] } else { [280.0 * f.tip.signum(), 0.0, 0.0] };
        let grip = look.hold.grip.map(|[x, y, z]| body.at(x, y, z)).or_else(|| places.hands.get("right").map(|(at, _)| add(*at, [0.0, 40.0, 0.0])));
        let mut shift = [0.0; 3];
        if let (Some(hand), Some(grip)) = (hand, grip) {
            shift = [(hand[0] - CANVAS / 2.0) / self.scale - grip[0], (BASE - hand[1]) / self.scale - grip[1], 0.0];
        }
        let stage = |p: V3| add(add(turned(&lean, sub(p, around)), around), shift);
        clay.finish(stage, &lean, !floats, CANVAS, BASE, self.scale);
        aside
    }

    /// How he holds himself: what every look does, what this one adds, and what his life does to him.
    fn hold(&self, f: &Figure) -> Hold {
        let own = &self.now.hold;
        // Lost in thought or in somebody's hand he only moves his eyes.
        let [lx, ly] = match own.gaze {
            // What he thinks about he turns to, a little.
            Some([x, y]) => [x * 0.6, y * 0.6],
            None if f.doing == Doing::Held => [0.0; 2],
            None => f.look,
        };
        let walks = f.doing == Doing::Walk;
        let mut o = Hold {
            yaw: 0.11 + lx * 0.36 + if walks { f.side * 0.62 } else { 0.0 } + f.tip * 0.2 + own.yaw * DEGREE,
            pitch: ly * 0.06 + own.pitch * DEGREE,
            roll: -own.roll * DEGREE,
            twist: lx * 0.17,
            bend: own.bend,
            squash: own.squash * (1.0 - f.flat),
            jitter: own.jitter,
            ..Hold::default()
        };
        if own.sway[0] > 0.0 && f.moves() {
            let quick = TAU / own.sway[1];
            let far = own.sway[0] * if f.face == Face::Listens { f.play() } else { 1.0 };
            o.roll -= far * DEGREE * f.sway(quick, 0.0);
            o.bend += far * 0.0025 * f.sway(quick, 0.9);
        }
        if own.hop[0] > 0.0 && (f.doing == Doing::Cheer || f.beat.is_some()) {
            let (high, squat) = f.hop(own.hop[1]);
            o.at[1] = own.hop[0] * high;
            o.squash *= 1.0 - 0.15 * squat + 0.05 * high;
            o.roll += f.sway(3.0, 0.0) * 0.06;
        }
        o.squash = o.squash.clamp(0.45, 1.5);
        let [x, y, dx, dy, wide] = own.pull;
        if wide > 0.0 {
            o.pull = Some(([x - 280.0, 560.0 - y], [dx, -dy], wide));
        }
        for (which, id) in ["red", "blue", "yellow"].into_iter().enumerate() {
            if let Some(Some(b)) = self.now.blocks.get(id) {
                let Moved { turn, by, .. } = moved(&b.moves, b.voice.as_ref(), f);
                let around = [b.around[0] - 280.0, 560.0 - b.around[1], 0.0];
                o.blocks[which] = Apart { turn: roll(-(b.turn + turn) * DEGREE), around, by: [b.by[0] + by[0], by[1] - b.by[1], b.by[2]] };
            }
        }
        o
    }
}

/// The hand that is free for what he does on the side, and the one he hangs by meanwhile. Which hold on shows in how high they are.
fn hands_of(look: &Look, doing: Doing) -> (Option<&str>, Option<&str>) {
    /// Above his head, or nearly.
    const UP: f32 = 60.0;
    let side = look.side_hand();
    let high = |id: &str| look.hands.get(id).and_then(Option::as_ref).map_or(f32::MAX, |hand| hand.at[1]);
    match doing {
        // Somebody has him by that one.
        Doing::Held if look.hold.grip.is_none() && side == Some("right") => (None, None),
        Doing::Cling => {
            let other = look.hands.keys().map(String::as_str).filter(|id| side != Some(*id) && high(id) < UP).min_by(|a, b| high(a).total_cmp(&high(b)));
            let needed = other.is_none() && side.is_some_and(|id| high(id) < UP);
            (side.filter(|_| !needed), other.filter(|_| side.is_some()))
        }
        _ => (side, None),
    }
}

/// How far a hair of him may go over the edge of his canvas: nobody sees half a point missing.
const OVER: f32 = 0.5;

/// How far a blink or sleep has closed an eye.
fn shut(eye: &Eye, f: &Figure) -> f32 {
    if eye.awake { 0.0 } else { f.blink }
}

/// Puts on a look he can live with: refused when it is wrong, too dear to draw, or reaches out of the canvas in one of its poses.
pub fn afford(value: &Value) -> Result<Worn, String> {
    let mut worn = Worn::new(value)?;
    let mut clay = Clay::default();
    let think = |i: usize| Figure { doing: Doing::Think, face: Face::Think, sign: Some(Work::Think), beat: Some(i), ..Figure::default() };
    let beats: Vec<(String, Figure)> = worn.beats.iter().enumerate().map(|(i, (name, _))| (format!("thinks.{name}"), think(i))).collect();
    let walks = worn.beats.iter().enumerate().filter(|(_, (_, beat))| beat.walks > 0.0).map(|(i, (name, _))| (format!("thinks.{name}, as he walks"), Figure { doing: Doing::Walk, tip: 1.0, side: 1.0, ..think(i) }));
    let poses: Vec<(String, Figure)> = poses().into_iter().map(|(name, figure)| (name.to_string(), figure)).chain(walks).chain(beats).collect();
    for (name, figure) in poses {
        for t in [0.0, 0.3, 0.55, 0.8] {
            let figure = Figure { t, ..figure };
            worn.pose_now(&figure);
            let hand = (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]);
            worn.form(&figure, &mut clay, hand);
            let count = clay.order.len() / 3;
            if count > TRIANGLES {
                return Err(format!("{name}: it takes {count} triangles, at most {TRIANGLES}: leave out solids, or make them smaller"));
            }
            let out = clay.corners.iter().find(|c| c.at[..2].iter().any(|v| !(-OVER..=CANVAS + OVER).contains(v)));
            if let Some(out) = out {
                let (side, far) = if out.at[1] < -OVER {
                    ("above", -out.at[1])
                } else if out.at[1] > CANVAS + OVER {
                    ("below", out.at[1] - CANVAS)
                } else {
                    ("beside", (-out.at[0]).max(out.at[0] - CANVAS))
                };
                return Err(format!("{name}: something reaches {:.0} units out of his canvas {side} him: bring it closer, or make him smaller there", (far / worn.scale).max(1.0)));
            }
        }
    }
    Ok(worn)
}

/// Every mood and act by its name, as pictures and checks go through them.
pub fn poses() -> Vec<(&'static str, Figure)> {
    let face = |face| Figure { face, ..Figure::default() };
    let doing = |doing| Figure { doing, ..Figure::default() };
    vec![
        ("calm", Figure::default()),
        ("happy", Figure { doing: Doing::Cheer, ..face(Face::Happy) }),
        ("love", Figure { doing: Doing::Cheer, ..face(Face::Love) }),
        ("sad", face(Face::Sad)),
        ("angry", face(Face::Angry)),
        ("surprised", face(Face::Surprised)),
        ("sleepy", face(Face::Sleepy)),
        ("think", Figure { doing: Doing::Think, sign: Some(Work::Think), ..face(Face::Think) }),
        ("sleep", Figure { doing: Doing::Sleep, blink: 1.0, ..face(Face::Asleep) }),
        ("walk", Figure { tip: 1.0, side: 1.0, ..doing(Doing::Walk) }),
        ("sit", doing(Doing::Sit)),
        ("held", Figure { doing: Doing::Held, ..face(Face::Surprised) }),
        ("fall", Figure { doing: Doing::Fall, ..face(Face::Surprised) }),
        ("cling", doing(Doing::Cling)),
        ("dizzy", doing(Doing::Dizzy)),
        ("wave", Figure { wave: 1.0, ..Figure::default() }),
        ("habit", Figure { habit: 1.0, ..Figure::default() }),
        ("listens", Figure { stirs: 1.0, ..face(Face::Listens) }),
        ("hears", face(Face::Hears)),
        ("speaks", Figure { loud: 1.0, ..face(Face::Speaks) }),
    ]
}

/// How far something has gone from its place by itself: turned, shifted, and how much larger it is, each way.
struct Moved {
    turn: f32,
    by: [f32; 2],
    size: V3,
}

/// How far `moves` and what he says have taken something now.
fn moved(moves: &[Move], voice: Option<&Voice>, f: &Figure) -> Moved {
    let mut all = Moved { turn: 0.0, by: [0.0; 2], size: [1.0; 3] };
    for m in moves.iter().filter(|m| m.within.is_empty() || m.within.iter().any(|name| f.is(name))) {
        let k = f.t / m.every - m.after;
        let k = f.play() * if m.one_way { 0.5 - 0.5 * (k * TAU).cos() } else { (k * TAU).sin() };
        all.turn += m.turn * k;
        all.by = [all.by[0] + m.shift[0] * k, all.by[1] + m.shift[1] * k];
    }
    if let Some(v) = voice.filter(|v| f.loud > 0.0 && f.sentence % u32::from(v.turns[1]) == u32::from(v.turns[0]) - 1) {
        all.turn += v.turn * f.loud;
        all.by = [all.by[0] + v.shift[0] * f.loud, all.by[1] + v.shift[1] * f.loud];
        all.size = [1.0 + v.grow[0] * f.loud, 1.0 + v.grow[1] * f.loud, 1.0];
    }
    all
}

/// Where he looks, given what he does.
fn gaze(f: &Figure) -> [f32; 2] {
    match f.face {
        Face::Surprised if f.floats() => [0.3, -0.8],
        _ => f.look,
    }
}

/// One clear sign for each thing the session does, the same for every look, where his thoughts are.
/// It is as large whatever his look: `large` makes up for how small a tall one is drawn.
fn sign(work: Work, f: &Figure, clay: &mut Clay, large: f32, [red, blue, yellow, white, ink]: [V3; 5]) {
    let to = |[x, y]: [f32; 2], z: f32| [310.0 + (x - 300.0) * large, 590.0 + (y - 590.0) * large, z];
    let how = |seed: f32| Roll { seed, fine: (3, 7), ..Roll::default() };
    let bent = |clay: &mut Clay, l: [[f32; 2]; 3], [x, y]: [f32; 2], r: f32, colour: V3, seed: f32| {
        let [a, by, b] = l.map(|p| to([p[0] + x, p[1] + y], 30.0));
        clay.roll(a, by, b, (r * large, r * large), colour, how(seed));
    };
    let line = |clay: &mut Clay, a: [f32; 2], b: [f32; 2], [x, y]: [f32; 2], r: (f32, f32), colour: V3, seed: f32| {
        clay.line(to([a[0] + x, a[1] + y], 30.0), to([b[0] + x, b[1] + y], 30.0), (r.0 * large, r.1 * large), colour, Roll { fine: (1, 7), ..how(seed) });
    };
    let ball = |clay: &mut Clay, at: [f32; 2], size: V3, colour: V3| clay.ball(to(at, 30.0), times(size, large), &UPRIGHT, colour, Ball { seed: 4.0, fine: (10, 6), ..Ball::default() });
    match work {
        Work::Think => {}
        // A glass that goes over the lines.
        Work::Read => {
            let at = [350.0 + 26.0 * f.sway(2.2, 0.0), 655.0 + 9.0 * f.sway(4.4, 0.6)];
            let (r, k) = (40.0, 40.0 * 0.83);
            for (i, [x, y]) in [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]].into_iter().enumerate() {
                bent(clay, [[x * r, 0.0], [x * k * 1.18, y * k * 1.18], [0.0, y * r]], at, 9.5, white, i as f32);
            }
            clay.ball(to(at, 24.0), [33.0 * large, 33.0 * large, 5.0], &UPRIGHT, mixed(blue, white), Ball { seed: 2.0, fine: (12, 5), gloss: 2.0, ..Ball::default() });
            line(clay, [30.0, -32.0], [66.0, -70.0], at, (12.0, 15.0), yellow, 5.0);
        }
        // A pencil that writes.
        Work::Write => {
            let at = [335.0 + 30.0 * (f.t * 0.7).fract() + 6.0 * f.sway(17.0, 0.0), 606.0 + 7.0 * f.sway(23.0, 0.0)];
            line(clay, [0.0, 0.0], [14.0, 22.0], at, (5.0, 14.0), white, 1.0);
            line(clay, [16.0, 25.0], [58.0, 91.0], at, (16.0, 16.0), yellow, 2.0);
            line(clay, [60.0, 94.0], [67.0, 105.0], at, (16.5, 16.5), red, 3.0);
            ball(clay, [at[0] + 1.0, at[1] + 1.0], [6.5, 6.5, 6.5], ink);
            line(clay, [310.0, 594.0], [335.0 + 30.0 * (f.t * 0.7).fract(), 594.0], [0.0; 2], (6.0, 6.0), blue, 4.0);
        }
        // What a terminal says while it works.
        Work::Run => {
            line(clay, [305.0, 690.0], [350.0, 655.0], [0.0; 2], (14.0, 14.0), blue, 1.0);
            line(clay, [350.0, 655.0], [305.0, 620.0], [0.0; 2], (14.0, 14.0), blue, 2.0);
            if (f.t * 1.6).fract() < 0.6 {
                line(clay, [376.0, 618.0], [424.0, 618.0], [0.0; 2], (13.0, 13.0), yellow, 3.0);
            }
        }
        Work::Wait => {
            let at = [350.0, 610.0 + 22.0 * (f.t * 7.8).sin().abs() * f32::from(f.playing)];
            bent(clay, [[-34.0, 84.0], [-30.0, 132.0], [6.0, 128.0]], at, 15.0, red, 1.0);
            bent(clay, [[6.0, 128.0], [44.0, 122.0], [32.0, 84.0]], at, 15.0, red, 2.0);
            bent(clay, [[32.0, 84.0], [26.0, 62.0], [2.0, 58.0]], at, 15.0, red, 3.0);
            line(clay, [2.0, 58.0], [0.0, 38.0], at, (15.0, 13.0), red, 4.0);
            ball(clay, [at[0], at[1]], [17.0, 17.0, 16.0], red);
        }
    }
}

fn mixed(a: V3, b: V3) -> V3 {
    between(a, b, 0.6)
}

/// Thoughts are three balls of clay in the colours of his blocks, sleep is three rolled Zs.
fn mind(look: &Look, f: &Figure, clay: &mut Clay, scale: f32) {
    /// How large a sign is beside the logo alone.
    const SIGNS: f32 = 1.3;
    let large = SIGNS * HEIGHT / 560.0 / scale.min(HEIGHT / 560.0);
    let block = |id: &str| look.blocks.get(id).and_then(Option::as_ref).map_or_else(|| look.colour("white"), |b| look.colour(&b.colour));
    if let Some(work) = f.sign.filter(|work| *work != Work::Think) {
        sign(work, f, clay, large, [block("red"), block("blue"), block("yellow"), look.colour("white"), look.colour("ink")]);
    } else if f.sign.is_some() && look.hold.dots {
        for (i, (id, [x, y], r)) in [("yellow", [265.0, 575.0], 15.0), ("red", [315.0, 621.0], 22.0), ("blue", [383.0, 683.0], 31.0)].into_iter().enumerate() {
            let k = f.sway(2.6, i as f32);
            clay.ball([x, y + k * 7.0, 20.0], [r * (0.9 + 0.12 * k); 3], &UPRIGHT, block(id), Ball { seed: i as f32 + 4.0, ..Ball::default() });
        }
    }
    if f.doing == Doing::Sleep {
        let how = |i: usize| Roll { seed: i as f32, fine: (1, 5), ..Roll::default() };
        for (i, [x, y, s, r]) in [[250.0, 500.0, 20.0, 7.0], [312.0, 562.0, 28.0, 9.0], [388.0, 638.0, 38.0, 11.0]].into_iter().enumerate() {
            let at = |a: f32, b: f32| [x + a * s * 0.75 + b * s * 0.12, y + b * s - a * s * 0.1, 20.0];
            for (from, to) in [((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, -1.0)), ((-1.0, -1.0), (1.0, -1.0))] {
                clay.line(at(from.0, from.1), at(to.0, to.1), (r, r), look.colour("white"), how(i));
            }
        }
    }
}

// ---- arms and hands

/// Each finger from and to, and how thick: across the palm and up from the wrist. The last is the thumb.
type Reach = [f32; 6];
fn fingers(kind: Fingers) -> [Reach; 4] {
    match kind {
        Fingers::Open => [[-15.0, 30.0, -34.0, 70.0, 11.0, 11.0], [2.0, 34.0, 3.0, 84.0, 11.0, 11.0], [18.0, 30.0, 38.0, 68.0, 11.0, 11.0], [18.0, 8.0, 50.0, 26.0, 11.0, 10.0]],
        Fingers::Fist => [[-17.0, 30.0, -18.0, 44.0, 14.0, 13.0], [2.0, 32.0, 2.0, 49.0, 14.0, 13.0], [19.0, 30.0, 20.0, 43.0, 13.0, 12.0], [20.0, 10.0, 36.0, 24.0, 11.0, 10.0]],
        Fingers::Rest => [[-15.0, 28.0, -19.0, 58.0, 12.0, 11.0], [3.0, 30.0, 3.0, 66.0, 12.0, 11.0], [19.0, 26.0, 23.0, 54.0, 12.0, 11.0], [20.0, 8.0, 42.0, 28.0, 11.0, 10.0]],
        Fingers::Point => [[-10.0, 30.0, -13.0, 92.0, 12.0, 11.0], [8.0, 30.0, 10.0, 48.0, 13.0, 12.0], [24.0, 26.0, 25.0, 40.0, 11.0, 11.0], [10.0, 4.0, 34.0, 22.0, 11.0, 10.0]],
    }
}

// ---- what is on him

impl Places<'_> {
    /// A place given on something of him, x right and y down; and how that is turned.
    fn at(&self, on: &str, [x, y, z]: V3) -> (V3, Turn) {
        let body = self.body;
        match on {
            "body" => (body.at(x, y, z), body.turn),
            "red" | "blue" | "yellow" => {
                let which = if on == "red" { 0 } else if on == "blue" { 1 } else { 2 };
                (body.on(which, [x - 280.0, 560.0 - y, z]), both(&body.turn, &body.apart(which)))
            }
            "ground" => ([x - 280.0, 560.0 - y, z], UPRIGHT),
            _ => {
                if let Some((at, turn)) = on.strip_suffix(" hand").and_then(|id| self.hands.get(id)) {
                    return (add(*at, turned(turn, [x, -y, z])), *turn);
                }
                let eye = on.strip_suffix(" eye").and_then(|id| self.look.eyes.get(id)).and_then(Option::as_ref);
                // The eye's own `on` is never another eye: `check` lets it name one, so one step is followed and no more.
                let (middle, turn) = eye.map_or((body.at(0.0, 0.0, 0.0), body.turn), |e| if e.on.ends_with(" eye") { (body.at(e.at[0], e.at[1], e.at[2]), body.turn) } else { self.at(&e.on, e.at) });
                (add(middle, turned(&turn, [x, -y, z])), turn)
            }
        }
    }

    /// An arm and its hand; where the hand is, and how it is turned.
    fn arm(&self, hand: &Hand, clay: &mut Clay) -> (V3, Turn) {
        let (look, f, body) = (self.look, self.f, self.body);
        // The arm of his left side is on the viewer's left.
        let left = hand.shoulder[0] < 210.0;
        let side = if left { -1.0 } else { 1.0 };
        let Moved { turn: swing, by, .. } = moved(&hand.moves, hand.voice.as_ref(), f);
        let mut to = self.at(&hand.on, [hand.at[0] + by[0], hand.at[1] - by[1], hand.at[2]]).0;
        if !f.floats() {
            // A hand rests on the ground, it doesn't go in.
            to[1] = to[1].max(26.0 * hand.size);
        }
        let from = self.at(&hand.on, hand.shoulder).0;
        let (skin, colour) = (look.colour(&hand.arm), look.colour(&hand.colour));
        let turn = both(&roll(-(hand.turn + swing) * DEGREE), &UPRIGHT);
        let size = hand.size;
        let seed = if left { 3.0 } else { 5.0 };

        if hand.kind == HandKind::Dough {
            clay.ball(to, [40.0 * size, 37.0 * size, 36.0 * size], &body.turn, colour, Ball { seed, fine: (11, 7), shades: 1.0, ..Ball::default() });
            clay.ball(add(to, turned(&body.turn, [side * -20.0 * size, 26.0 * size, 18.0 * size])), [14.0 * size, 17.0 * size, 13.0 * size], &body.turn, colour, Ball { seed: seed + 1.0, fine: (6, 4), ..Ball::default() });
            return (to, turn);
        }
        if hand.kind == HandKind::Paddle {
            let by = add(between(from, to, 0.45), [side * 20.0, 0.0, 10.0]);
            clay.roll(from, by, to, (19.0 * size, 37.0 * size), colour, Roll { seed, fine: (5, 10), middle: Some(23.0 * size), flat: 0.8 });
            clay.shade(to, 38.0 * size);
            let way = unit(sub(to, from));
            let out = [-way[1] * side, way[0] * side, 0.0];
            let thumb = |far: f32, off: f32, z: f32| add(add(between(from, to, far), times(out, -off * size)), [0.0, 0.0, z]);
            clay.line(thumb(0.8, 22.0, 0.0), thumb(0.92, 52.0, 14.0), (14.0 * size, 12.0 * size), colour, Roll { seed: seed + 2.0, fine: (1, 5), ..Roll::default() });
            return (to, turn);
        }
        if hand.thick[1] > 0.0 {
            let way = sub(to, from);
            let far = way[0].hypot(way[1]).max(1.0);
            let bend = hand.bend * 2.0;
            let by = add(add(between(from, to, 0.5), [-way[1] / far * bend, -way[0] / far * bend, 0.0]), [hand.elbow[0], -hand.elbow[1], hand.elbow[2]]);
            // A long arm needs more pieces to bend smoothly.
            let pieces = ((far / 45.0) as u16).clamp(5, 9);
            clay.roll(from, by, to, (hand.thick[0], hand.thick[1]), skin, Roll { seed: seed + 8.0, fine: (pieces, 7), ..Roll::default() });
        }
        let at = |x: f32, y: f32, z: f32| add(to, turned(&turn, [x * size * if hand.flip { -1.0 } else { 1.0 }, y * size, z * size]));
        match hand.kind {
            HandKind::Mitt => {
                clay.ball(to, [36.0 * size, 36.0 * size, 32.0 * size], &UPRIGHT, colour, Ball { seed, shades: 1.0, ..Ball::default() });
                clay.line(add(to, [-side * 14.0, 12.0, 14.0]), add(to, [-side * 34.0, 28.0, 26.0]), (13.0, 12.0), colour, Roll { seed, fine: (1, 5), ..Roll::default() });
            }
            HandKind::Glove => {
                clay.ball(at(0.0, 20.0, 0.0), [28.0 * size, 29.0 * size, 19.0 * size], &turn, colour, Ball { seed, fine: (8, 5), shades: 1.0, ..Ball::default() });
                for (i, [x, y, tx, ty, a, b]) in fingers(hand.fingers).into_iter().enumerate() {
                    let z = if i == 3 { (6.0, 12.0) } else { (2.0, 4.0) };
                    clay.line(at(x, y, z.0), at(tx, ty, z.1), (a * size, b * size), colour, Roll { seed: seed + i as f32, fine: (1, 5), ..Roll::default() });
                }
                clay.line(at(-13.0, -3.0, 0.0), at(13.0, -3.0, 0.0), (10.0 * size, 10.0 * size), colour, Roll { seed: seed + 7.0, fine: (1, 5), ..Roll::default() });
            }
            HandKind::Dough | HandKind::Paddle | HandKind::Bare => {}
        }
        (to, turn)
    }

    /// A roll laid on him, bent through three places at one depth.
    fn laid(&self, clay: &mut Clay, on: &str, line: [V3; 3], thick: V3, colour: V3, seed: f32) {
        let [a, by, b] = line.map(|at| self.at(on, at).0);
        clay.roll(a, by, b, (thick[0], thick[2]), colour, Roll { seed, fine: (4, 5), middle: Some(thick[1]), flat: 1.0 });
    }

    fn brow(&self, brow: &Brow, clay: &mut Clay) {
        let Moved { turn, by, .. } = moved(&brow.moves, brow.voice.as_ref(), self.f);
        // Its outer end is the left one on his left.
        let outwards = if brow.at[0] < 210.0 { -1.0 } else { 1.0 };
        let (s, c) = ((brow.lean * outwards + turn) * DEGREE).sin_cos();
        let (x, y, q) = (brow.at[0] + self.gaze[0] * 4.0 + by[0], brow.at[1] - brow.lift + self.gaze[1] * 7.0 - by[1], brow.wide / 2.0);
        let line = [[x - q * c, y - q * s, brow.at[2]], [x, y - brow.bent * 2.0, brow.at[2]], [x + q * c, y + q * s, brow.at[2]]];
        self.laid(clay, &brow.on, line, [brow.thick[0], brow.thick[1], brow.thick[0]], self.look.colour(&brow.colour), brow.at[0]);
    }

    fn solid(&self, solid: &Solid, clay: &mut Clay) {
        let Moved { turn: lean, by, size: grown } = moved(&solid.moves, solid.voice.as_ref(), self.f);
        let size = [0, 1, 2].map(|i| solid.size[i] * grown[i]);
        // What moves a roll turns it around its start.
        let (s, c) = (lean * DEGREE).sin_cos();
        let go = |p: V3| {
            let (dx, dy) = (p[0] - solid.at[0], p[1] - solid.at[1]);
            let [x, y] = [solid.at[0] + dx * c - dy * s, solid.at[1] + dx * s + dy * c];
            [x + self.gaze[0] * solid.drift[0] + by[0], y + self.gaze[1] * solid.drift[1] - by[1], p[2]]
        };
        let (at, turn) = self.at(&solid.on, go(solid.at));
        let own = both(&turn, &both(&roll(-(solid.turn[2] + lean) * DEGREE), &both(&yaw(solid.turn[1] * DEGREE), &pitch(solid.turn[0] * DEGREE))));
        let colour = self.look.colour(&solid.colour);
        let seed = solid.at[0] * 0.013 + solid.at[1] * 0.007 + 1.0;
        let largest = size[0].max(size[1]);
        // Enough corners that its outline is round at his size.
        let across = ((largest / 5.0) as u16 + 5).clamp(6, 16);
        match solid.kind {
            SolidKind::Ball => clay.ball(at, size, &own, colour, Ball { seed, fine: (across, across / 2 + 1), gloss: solid.shine, ..Ball::default() }),
            SolidKind::Bar => clay.bar(at, times(size, 0.5), solid.round, &own, colour, Ball { seed, fine: (0, 0), gloss: solid.shine, ..Ball::default() }),
            SolidKind::Roll => {
                let to = solid.onto.as_deref().map_or_else(|| self.at(&solid.on, go(solid.to)).0, |onto| self.at(onto, solid.to).0);
                let by = self.at(&solid.on, go(solid.by)).0;
                let thick = solid.thick;
                let bent = long(sub(by, between(at, to, 0.5))) > 6.0;
                let pieces = if bent { ((long(sub(to, at)) / 30.0) as u16 + 3).clamp(4, 9) } else { 2 };
                let around = ((thick[0].max(thick[1]).max(thick[2]) / 5.0) as u16 + 4).clamp(5, 12);
                clay.roll(at, by, to, (thick[0], thick[2]), colour, Roll { seed, fine: (pieces, around), middle: Some(thick[1]), flat: solid.flat });
            }
            SolidKind::Wheel => clay.wheel(at, &own, &solid.shape, colour, seed),
        }
    }

    fn eye(&self, eye: &Eye, clay: &mut Clay) {
        let f = self.f;
        let Moved { by, size: grown, .. } = moved(&eye.moves, eye.voice.as_ref(), f);
        let (middle, turn) = self.at(&eye.on, [eye.at[0] + by[0], eye.at[1] - by[1], eye.at[2]]);
        if let Some([x, y, foot, end]) = eye.stalk {
            let foot_at = self.at(&eye.on, [x, y, 0.0]).0;
            let by = self.at(&eye.on, [x + (eye.at[0] - x) * 0.15, y - 70.0, 0.0]).0;
            clay.roll(foot_at, by, add(middle, [0.0, -eye.size[1] * 0.5, -8.0]), (foot, end), self.look.colour(&eye.lid), Roll { seed: x, fine: (5, 7), ..Roll::default() });
        }
        let ink = self.look.colour(&eye.ink);
        if eye.kind == EyeKind::Dot {
            return self.dot(eye, clay, ink);
        }
        let (size, lid) = ([0, 1, 2].map(|i| eye.size[i] * grown[i]), self.look.colour(&eye.lid));
        let upper = eye.upper.max(shut(eye, f));
        let seed = eye.at[0];
        let closed = upper > 0.93;
        let white = if closed { lid } else { self.look.colour(&eye.white) };
        clay.ball(middle, size, &turn, white, Ball { seed, fine: (14, 7), gloss: 0.8, lump: Some(0.025), shades: 0.9 });
        if closed {
            clay.lid(middle, size, &turn, 1.0, lid, false, 1.13, 0.0, seed);
            let at = |x: f32, y: f32, z: f32| add(middle, turned(&turn, [size[0] * x, size[1] * y, size[2] * z]));
            clay.roll(at(-0.7, -0.12, 1.0), at(0.0, -0.75, 1.5), at(0.7, -0.12, 1.0), (5.0, 5.0), ink, Roll { seed, fine: (4, 5), ..Roll::default() });
            return;
        }
        let (mut a, mut b) = (self.gaze[0] * eye.reach, -self.gaze[1] * eye.reach);
        // The pupil keeps out from under the lids.
        let edge = |shut: f32| mix(FRAC_PI_2, -PI * 0.36, shut).sin();
        if upper > 0.1 {
            b = b.min(edge(upper) - eye.pupil * 0.72);
        }
        if eye.lower > 0.1 {
            b = b.max(-edge(eye.lower) + eye.pupil * 0.62);
        }
        let far = a.hypot(b);
        if far > 0.62 {
            (a, b) = (a * 0.62 / far, b * 0.62 / far);
        }
        let to = [a, b, (1.0 - a * a - b * b).sqrt()];
        let out = unit([to[0] / size[0], to[1] / size[1], to[2] / size[2]]);
        let side = unit(cross([0.0, 1.0, 0.0], out));
        let on = both(&turn, &[side, cross(out, side), out]);
        let p = size[0].min(size[1]) * eye.pupil;
        let at = add(middle, turned(&turn, [to[0] * size[0], to[1] * size[1], to[2] * size[2]]));
        clay.ball(at, [p * eye.slit[0], p * eye.slit[1], eye.thick], &on, ink, Ball { seed: seed + 3.0, fine: (12, 5), gloss: 1.3, lump: Some(0.03), shades: 0.0 });
        let spot = p * 0.25_f32.min(eye.slit[0] * 0.4);
        clay.ball(add(at, turned(&on, [-p * eye.slit[0] * 0.34, p * 0.4, eye.thick * 0.86])), [spot, spot, 4.0], &on, self.look.colour("white"), Ball { seed: 9.0, fine: (6, 4), gloss: 0.3, lump: Some(0.0), shades: 0.0 });
        // Outwards is to the left for an eye on his left.
        let tilt = eye.tilt * DEGREE * if eye.at[0] < 210.0 { -1.0 } else { 1.0 };
        if upper > 0.03 {
            clay.lid(middle, size, &turn, upper, lid, false, 1.15, tilt, seed);
        }
        if eye.lower > 0.03 {
            clay.lid(middle, size, &turn, eye.lower, lid, true, 1.12, 0.0, seed + 2.0);
        }
    }

    /// A dot, which is a line when it is shut (`upper`) or glad (`lower`).
    fn dot(&self, eye: &Eye, clay: &mut Clay, ink: V3) {
        let f = self.f;
        let [w, h, thick] = eye.size;
        let (x, y) = (eye.at[0] + self.gaze[0] * w * eye.reach, eye.at[1] + self.gaze[1] * h * eye.reach);
        let glad = eye.lower > 0.5;
        if glad || shut(eye, f) > 0.5 || eye.upper > 0.5 {
            let k = if glad { -1.0 } else { 1.0 };
            let z = eye.at[2] + 2.0;
            let line = [[x - w * 1.14, y - k * 4.0, z], [x, y + k * h * 1.25, z], [x + w * 1.14, y - k * 4.0, z]];
            return self.laid(clay, &eye.on, line, [w * 0.36; 3], ink, x);
        }
        let (at, turn) = self.at(&eye.on, [x, y, eye.at[2]]);
        clay.ball(at, eye.size, &turn, ink, Ball { seed: x, lump: Some(0.03), gloss: 1.4, fine: (12, 6), shades: 0.0 });
        let spot = add(at, turned(&turn, [-w * 0.33, h * 0.38, thick * 0.85]));
        clay.ball(spot, [w * 0.31, w * 0.31, 4.0], &turn, self.look.colour("white"), Ball { lump: Some(0.0), gloss: 0.3, fine: (6, 4), ..Ball::default() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aside::Shown;
    use crate::look::finish;
    use serde_json::Map;

    fn looks() -> Map<String, Value> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../looks");
        let read = |file: std::fs::DirEntry| {
            let text = std::fs::read_to_string(file.path()).unwrap();
            (file.path().file_stem().unwrap().to_str().unwrap().to_string(), serde_json::from_str(&text).unwrap())
        };
        std::fs::read_dir(folder).unwrap().map(|file| read(file.unwrap())).collect()
    }

    #[test]
    fn he_can_wear_every_ready_look_also_with_a_mood_and_an_act_at_once() {
        let looks = looks();
        let (faces, acts): (Vec<_>, Vec<_>) = poses().into_iter().partition(|(_, figure)| figure.face != Face::Calm);
        let mut clay = Clay::default();
        for name in looks.keys().filter(|name| *name != "base") {
            let mut worn = afford(&finish(&looks[name], &looks).unwrap()).unwrap_or_else(|why| panic!("{name}: {why}"));
            // What he does on the side stays on his canvas, too, whatever else he does.
            let works = [[Some(Work::Write), None, None], [Some(Work::Wait), None, None], [Some(Work::Read), Some(Work::Run), Some(Work::Write)]];
            let many = Shown { things: [Some(Work::Write), Some(Work::Write), None], many: 42, ..Shown::default() };
            let ends = [Ended::Done, Ended::Failed].map(|end| Shown { end: Some((end, 0.45)), ..Shown::default() });
            let asides = works.map(|things| Shown { things, ..Shown::default() }).into_iter().chain([many]).chain(ends).flat_map(|aside| [aside, Shown { off: 70.0, ..aside }]);
            for (aside, (pose, figure)) in asides.flat_map(|aside| poses().into_iter().map(move |pose| (aside, pose))) {
                for t in [0.4, 1.3, 3.75] {
                    let figure = Figure { t: 0.3, aside: Shown { t, at_it: 1.0, ..aside }, ..figure };
                    worn.pose_now(&figure);
                    worn.form(&figure, &mut clay, (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]));
                    let out = clay.corners.iter().flat_map(|c| [c.at[0], c.at[1]]).map(|v| (-v).max(v - CANVAS)).fold(0.0, f32::max);
                    assert!(out <= OVER && clay.order.len() / 3 <= TRIANGLES, "{name}, {pose}, {:?}: {} triangles, {out} points out", figure.aside, clay.order.len() / 3);
                }
            }
            for ((mood, face), (act, figure)) in faces.iter().flat_map(|face| acts.iter().map(move |act| (face, act))) {
                let figure = Figure { face: face.face, t: 0.3, ..*figure };
                worn.pose_now(&figure);
                worn.form(&figure, &mut clay, None);
                assert!(clay.shadows.iter().all(|s| s.at[1] + s.size[1] <= BASE + 0.01), "{name}, {act}: a shadow below the ground");
                let inside = clay.corners.iter().all(|c| c.at.iter().take(2).all(|v| (-OVER..=CANVAS + OVER).contains(v)));
                assert!(inside && clay.order.len() / 3 <= TRIANGLES, "{name}, {mood} and {act}: {} triangles, inside: {inside}", clay.order.len() / 3);
            }
        }
    }

    /// A picture of it, and from which corner on it is what he does on the side.
    fn drawn(worn: &mut Worn, figure: &Figure, clay: &mut Clay, painter: &mut crate::paint::Painter) -> (Vec<u32>, usize) {
        worn.pose_now(figure);
        let aside = worn.form(figure, clay, (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]));
        painter.paint(clay);
        (painter.pixels.clone(), aside)
    }

    #[test]
    fn what_he_does_on_the_side_is_seen_in_every_look_and_pose_and_clear_of_the_light() {
        let looks = looks();
        let (mut clay, mut painter) = (Clay::default(), crate::paint::Painter::new(1.0));
        let one = [Work::Read, Work::Write, Work::Run, Work::Think, Work::Wait].map(|work| [Some(work), None, None]);
        let all: Vec<_> = one.into_iter().chain([[Some(Work::Read), Some(Work::Run), Some(Work::Write)]]).collect();
        // The light with both muted signs, to his right and, at the right edge of the screen, to his left. Its signs end a point inside.
        let (half, top) = (HEIGHT * 0.46 + 2.0, BASE - HEIGHT);
        let lights = [[CANVAS / 2.0 + half, CANVAS / 2.0 + half + 60.0], [CANVAS / 2.0 - half - 60.0, CANVAS / 2.0 - half]];
        for name in looks.keys().filter(|name| *name != "base") {
            let mut worn = Worn::new(&finish(&looks[name], &looks).unwrap()).unwrap();
            for (pose, figure) in poses() {
                let (without, _) = drawn(&mut worn, &figure, &mut clay, &mut painter);
                for (things, off) in all.iter().flat_map(|things| [(*things, 0.0), (*things, 66.0)]) {
                    let figure = Figure { aside: Shown { things, at_it: 1.0, t: 0.4, off, ..Shown::default() }, ..figure };
                    let (with, aside) = drawn(&mut worn, &figure, &mut clay, &mut painter);
                    let changed = with.iter().zip(&without).filter(|(a, b)| a != b).count();
                    assert!(changed > 100, "{name}, {pose}, {things:?}, {off}: {changed} pixels of it");
                    for [x, y, _] in clay.corners[aside..].iter().map(|c| c.at) {
                        assert!(x > off - 1.0, "{name}, {pose}, {things:?}: cut off at {x} of {off}");
                        assert!(["held", "walk"].contains(&pose) || y > top + 19.0 || lights.iter().all(|[from, to]| !(*from..*to).contains(&x)), "{name}, {pose}, {things:?}, {off}: over the light, {x} {y}");
                    }
                }
            }
        }
    }
}
