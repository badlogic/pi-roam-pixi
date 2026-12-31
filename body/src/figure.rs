//! What he does at a moment, in the few words a look and its parts understand. Taken from his life twelve times a second,
//! as clay is animated, and held in between: he is drawn anew only when one of these numbers changed.

use crate::life::{Act, Life, POSE, Place};
use crate::mind::Mind;
use crate::wire::{Mood, Work};

/// How he holds himself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Idle,
    Walk,
    Sit,
    /// Hops on the spot.
    Cheer,
    Think,
    Sleep,
    /// Hangs from somebody's hand.
    Held,
    Fall,
    /// Holds on to the inside of a window.
    Cling,
    Dizzy,
}

/// What his face says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Face {
    #[default]
    Calm,
    Happy,
    Love,
    Sad,
    Angry,
    /// Also in somebody's hand, and falling.
    Surprised,
    Sleepy,
    Think,
    Asleep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Figure {
    pub doing: Doing,
    pub face: Face,
    /// His time in seconds; it stands still while he does.
    pub t: f32,
    /// Where he looks: right and down when above 0, each way to 1.
    pub look: [f32; 2],
    /// How far a blink has closed his eyes.
    pub blink: f32,
    /// 0 to 1: he waves, or does what only this look does now and then.
    pub wave: f32,
    pub habit: f32,
    /// Whether his time goes on.
    pub playing: bool,
    /// Above 0 he is flat and wide.
    pub flat: f32,
    /// How far he is turned to the side he walks to, and tips from block to block as he does.
    pub side: f32,
    pub tip: f32,
    /// Thrown, he turns around his middle.
    pub angle: f32,
    /// Which beat of his thinking he is at, by its place in the look.
    pub beat: Option<usize>,
    /// What the session does, as a sign over him.
    pub sign: Option<Work>,
}

/// Tumbling through the air or in somebody's hand he is drawn more often than a pose is held otherwise.
const QUICK: f32 = 1.0 / 24.0;
/// Thinking takes long and moves little.
const SLOW: f32 = 1.0 / 6.0;

impl Figure {
    /// Him now; none while the pose `last` is still held. `since`: when it was taken, on his clock.
    /// `plays`: whether the look moves by itself in that mood. `quick`: thinking, something of him moves fast now.
    pub fn of(life: &Life, mind: &Mind, last: &Figure, since: &mut f32, plays: impl Fn(Face) -> bool, quick: bool) -> Option<Figure> {
        let doing = match (life.place, life.act) {
            (Place::Held { .. }, _) => Doing::Held,
            (Place::Air, _) => Doing::Fall,
            (Place::Cling { .. }, _) => Doing::Cling,
            (_, Act::Sleep) => Doing::Sleep,
            (_, Act::Dizzy { .. }) => Doing::Dizzy,
            (_, Act::Walk { .. }) => Doing::Walk,
            _ if mind.is_on() => Doing::Think,
            (_, Act::Sit { .. }) => Doing::Sit,
            _ if matches!(life.mood, Mood::Happy | Mood::Love) => Doing::Cheer,
            _ => Doing::Idle,
        };
        let held = match doing {
            Doing::Held | Doing::Fall => QUICK,
            Doing::Think if !quick && mind.beat() == last.beat => SLOW,
            _ => POSE,
        };
        if doing == last.doing && life.time - *since < held * 0.98 {
            return None;
        }
        *since = life.time;
        let face = match (doing, life.mood) {
            (Doing::Sleep, _) => Face::Asleep,
            (Doing::Held | Doing::Fall, _) => Face::Surprised,
            (Doing::Think, _) => Face::Think,
            (Doing::Walk, _) if mind.is_on() => Face::Think,
            (_, Mood::Calm) => Face::Calm,
            (_, Mood::Happy) => Face::Happy,
            (_, Mood::Love) => Face::Love,
            (_, Mood::Sad) => Face::Sad,
            (_, Mood::Angry) => Face::Angry,
            (_, Mood::Surprised) => Face::Surprised,
            (_, Mood::Sleepy) => Face::Sleepy,
        };
        let shown = |act: Option<(f32, f32)>| {
            act.map_or(0.0, |(until, long)| {
                let left = until - life.time;
                crate::space::soft(((long - left).min(left) / 0.28).clamp(0.0, 1.0))
            })
        };
        let wave = shown(if let Act::Wave { until } = life.act { Some((until, crate::life::WAVES)) } else { None });
        let habit = shown(if let Act::Habit { until } = life.act { Some((until, crate::life::HABIT)) } else { None });
        let moves = moves(doing, wave, habit) || (!matches!(face, Face::Calm | Face::Asleep) && plays(face));
        let asleep = doing == Doing::Sleep;
        let thinks = face == Face::Think;
        // Waiting may take hours: he asks now and then, and stands still in between.
        let still = thinks && !life.lively || mind.work == Some(Work::Wait) && !asks(mind.times(life.time));
        Some(Figure {
            doing,
            face,
            t: if moves && !still { life.time } else { last.t },
            look: if asleep { [0.0; 2] } else { [life.gaze.x, life.gaze.y] },
            blink: if asleep { 1.0 } else { 1.0 - life.lids },
            wave,
            habit,
            playing: moves,
            flat: life.squash,
            side: life.facing,
            tip: if doing == Doing::Walk { (life.stride * std::f32::consts::TAU).sin() } else { 0.0 },
            angle: life.angle,
            beat: mind.beat().filter(|_| thinks),
            sign: mind.work.filter(|_| thinks),
        })
    }

    /// Hopping with `long` seconds to a hop: how high he is, 0 to 1, and how far he squats before the next.
    pub fn hop(&self, long: f32) -> (f32, f32) {
        const SQUAT: f32 = 0.26;
        let x = self.t.rem_euclid(long) / long;
        if x < SQUAT { (0.0, (x / SQUAT * std::f32::consts::PI).sin()) } else { (4.0 * (x - SQUAT) * (1.0 - x) / (1.0 - SQUAT).powi(2), 0.0) }
    }

    /// Up and down with time, `quick` radians a second.
    pub fn sway(&self, quick: f32, after: f32) -> f32 {
        (self.t * quick - after).sin()
    }

    /// Whether anything about him moves by itself.
    pub fn moves(&self) -> bool {
        self.playing || moves(self.doing, self.wave, self.habit)
    }

    /// How much small movements play: in a calm moment they come and go with it, so they end where he rests.
    pub fn play(&self) -> f32 {
        if !self.moves() {
            0.0
        } else if self.face == Face::Calm && matches!(self.doing, Doing::Idle | Doing::Sit | Doing::Cling) {
            self.wave.max(self.habit)
        } else {
            1.0
        }
    }

    /// Whether this is the mood or act of that name.
    pub fn is(&self, name: &str) -> bool {
        match name {
            "calm" => self.face == Face::Calm && matches!(self.doing, Doing::Idle | Doing::Sit | Doing::Walk),
            "happy" => self.face == Face::Happy,
            "love" => self.face == Face::Love,
            "sad" => self.face == Face::Sad,
            "angry" => self.face == Face::Angry,
            "surprised" => self.face == Face::Surprised,
            "sleepy" => self.face == Face::Sleepy,
            "think" => self.face == Face::Think,
            "walk" => self.doing == Doing::Walk,
            "sit" => self.doing == Doing::Sit,
            "held" => self.doing == Doing::Held,
            "fall" => self.doing == Doing::Fall,
            "cling" => self.doing == Doing::Cling,
            "dizzy" => self.doing == Doing::Dizzy,
            "wave" => self.wave > 0.0,
            "habit" => self.habit > 0.0,
            _ => false,
        }
    }

    /// Whether his weight is off the ground.
    pub fn floats(&self) -> bool {
        matches!(self.doing, Doing::Held | Doing::Fall | Doing::Cling)
    }
}

/// Whether he asks again right now, `waits` seconds after he began to: often in the first minute, then seldom.
fn asks((waits, _): (f32, f32)) -> bool {
    waits % if waits < 60.0 { 5.0 } else { 20.0 } < 1.6
}

fn moves(doing: Doing, wave: f32, habit: f32) -> bool {
    matches!(doing, Doing::Walk | Doing::Cheer | Doing::Think | Doing::Held | Doing::Fall | Doing::Dizzy) || wave > 0.0 || habit > 0.0
}
