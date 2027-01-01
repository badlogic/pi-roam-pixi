//! How he moves and what he is up to: falls, stands, walks, rides windows, is carried and thrown, naps. Nothing here knows a
//! system or draws: `World` goes in at every step, `look.rs` draws what comes out.

use crate::wire::Mood;
use crate::world::{Point, Rect, Window, World, point, rect};

/// His height, in his own points.
pub const HEIGHT: f32 = 80.0;
/// Half his width where he stands, on two of his blocks: how much room he needs.
const FOOT: f32 = 20.0;
const GRAVITY: f32 = 2400.0;
const WALK: f32 = 54.0;
/// Let go faster than this he was thrown; slower than `SET_DOWN` somebody put him there on purpose.
const THROWN: f32 = 1300.0;
const SET_DOWN: f32 = 350.0;
/// How far a pressed pointer goes before it carries him.
const CARRIES: f32 = 5.0;
/// Without a word or a touch for this long he falls asleep.
const TIRES: f32 = 150.0;
/// A step of his time.
pub const STEP: f32 = 1.0 / 60.0;
/// The most he lives through at once: after a longer pause he goes on, he doesn't catch up.
const PAUSE: f32 = 1.0;
/// How often he looks up while nothing about him moves, and asleep: a window under him may move.
const RESTS: f32 = 0.125;
const SLEEPS: f32 = 0.5;
/// How long one of his poses is held, as clay is animated.
pub const POSE: f32 = 1.0 / 12.0;
/// Held, he hangs this far below the hand, in his own points.
pub const HANGS: f32 = 93.4;

/// How far he reaches from his middle whichever way he is turned, hat included, in parts of his height.
const ROUND: f32 = 0.66;
/// What a wall gives back of his speed, and how fast, a step, he slides in where he came over a corner.
const BOUNCES: f32 = 0.5;
const SLIDES: f32 = 16.0;
/// From this speed on a bump or a fall makes him dizzy.
const HARD: f32 = 1700.0;

/// What holds him up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Air,
    /// In somebody's hand: from the pointer to his feet, in his own points, as he may grow on another screen.
    Held { by: Point },
    Ground,
    /// On a window's top edge, this far from its left.
    Top { window: u64, along: f32 },
    /// Holding on to the inside of a window with no room above it.
    Cling { window: u64, at: Point },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Rest,
    Walk { to: f32 },
    /// About to jump.
    Crouch { until: f32 },
    Sit { until: f32 },
    Sleep,
    Dizzy { until: f32 },
    Wave { until: f32 },
    /// Does what only his look does.
    Habit { until: f32 },
}

/// How long each of these takes.
pub const WAVES: f32 = 2.0;
pub const HABIT: f32 = 2.6;

/// What happened to him.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Clicked,
    Thrown,
    /// Set down on this window by a person.
    Dropped { window: u64 },
    /// He is where `go` sent him.
    Arrived { window: u64 },
    /// Where `go` sent him is gone, or no longer to be seen.
    Lost { window: u64 },
}

/// On his way to a window. `perch`: where he lands, set as he jumps.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Going {
    window: u64,
    /// Whether somebody waits to hear of it.
    asked: bool,
    jumped: bool,
}

/// Walking to and fro.
#[derive(Clone, Copy, Debug)]
struct Paces {
    home: f32,
    far: f32,
    /// Which way he went first.
    side: f32,
    ways: u32,
    /// Until when he stands before he turns; 0: he doesn't yet.
    stands: f32,
    ends: bool,
}

/// A pressed pointer on him.
#[derive(Clone, Debug)]
struct Hold {
    from: Point,
    trail: Vec<(f32, Point)>,
}

pub struct Life {
    /// Where he stands: on the ground, in the middle between his two blocks. He has no feet.
    pub feet: Point,
    pub speed: Point,
    /// How far he is turned, clockwise, around his middle.
    pub angle: f32,
    spin: f32,
    /// Above 0 he is flat and wide, below tall and thin.
    pub squash: f32,
    squash_speed: f32,
    /// He bumped hard against something in the air.
    dazed: bool,
    /// -1 to the left, 1 to the right, turning in between.
    pub facing: f32,
    side: f32,
    pub place: Place,
    pub act: Act,
    /// How far through his steps he is, in turns.
    pub stride: f32,
    /// Where he looks, from his eyes, each way -1 to 1; `looks` is where his eyes are going.
    pub gaze: Point,
    looks: Point,
    glance: f32,
    /// 1: his eyes are open.
    pub lids: f32,
    pub mood: Mood,
    mood_until: f32,
    /// The session works.
    pub busy: bool,
    /// Moves by himself; not where the system is set to less motion.
    pub lively: bool,
    /// Walks to and fro as he thinks: around where, how far, and how many ways he has gone.
    paces: Option<Paces>,
    /// His bubble is open: he stays where he is.
    pub talking: bool,
    /// His own clock, in seconds.
    pub time: f32,
    /// Own points to the world's.
    pub unit: f32,
    /// How large a person wants him, 1 as he is.
    pub size: f32,
    left: f32,
    whim: f32,
    blink: f32,
    noticed: f32,
    /// When what he stands on last moved.
    carried: f32,
    going: Option<Going>,
    hold: Option<Hold>,
    pet: f32,
    pointer: Point,
    dice: u32,
    news: Vec<News>,
}

impl Life {
    pub fn new(seed: u32) -> Life {
        Life {
            feet: Point::default(),
            speed: Point::default(),
            angle: 0.0,
            spin: 0.0,
            squash: 0.0,
            squash_speed: 0.0,
            dazed: false,
            facing: 1.0,
            side: 1.0,
            place: Place::Air,
            act: Act::Rest,
            stride: 0.0,
            gaze: Point::default(),
            looks: Point::default(),
            glance: 0.0,
            lids: 1.0,
            mood: Mood::Calm,
            mood_until: 0.0,
            busy: false,
            lively: true,
            paces: None,
            talking: false,
            time: 0.0,
            unit: 1.0,
            size: 1.0,
            left: 0.0,
            whim: 3.0,
            blink: 2.0,
            noticed: 0.0,
            carried: -1.0,
            going: None,
            hold: None,
            pet: 0.0,
            pointer: Point::default(),
            dice: seed | 1,
            news: Vec::new(),
        }
    }

    /// Falls in from the top of the main screen.
    pub fn enter(&mut self, world: &World) {
        let Some(screen) = world.screens.first() else { return };
        self.unit = screen.unit * self.size;
        self.feet = point(screen.work.x + screen.work.width * 0.7, screen.work.y + HEIGHT * self.unit);
        self.speed = Point::default();
        self.place = Place::Air;
        self.act = Act::Rest;
    }

    pub fn news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// His middle.
    pub fn middle(&self) -> Point {
        point(self.feet.x, self.feet.y - HEIGHT * 0.45 * self.unit)
    }

    /// Where somebody holds him now.
    pub fn hand(&self) -> Option<Point> {
        matches!(self.place, Place::Held { .. }).then(|| self.hold.as_ref().map(|h| h.trail[h.trail.len() - 1].1)).flatten()
    }

    /// The box his body fills, standing.
    pub fn body(&self) -> Rect {
        let (w, h) = (HEIGHT * 0.92 * self.unit, HEIGHT * self.unit);
        rect(self.feet.x - w / 2.0, self.feet.y - h, w, h)
    }

    pub fn touches(&self, at: Point) -> bool {
        let m = self.middle();
        let r = HEIGHT * 0.5 * self.unit;
        // What he stands on takes its own clicks.
        (at.x - m.x).hypot(at.y - m.y) < r && at.y < self.feet.y
    }

    /// How long until he has to live on: a step while he goes somewhere, a pose while only he changes, else until he looks up.
    pub fn pace(&self) -> f32 {
        let glides = matches!(self.place, Place::Air | Place::Held { .. })
            || matches!(self.act, Act::Walk { .. } | Act::Crouch { .. })
            || self.time - self.carried < 0.4
            || self.going.is_some();
        let stirs = !matches!(self.act, Act::Rest | Act::Sit { .. } | Act::Sleep)
            || (self.squash, self.squash_speed, self.angle) != (0.0, 0.0, 0.0)
            || (self.facing, self.gaze) != (self.side, self.looks)
            || self.lids != self.open()
            || self.time > self.blink;
        match (glides, stirs, self.act) {
            (true, _, _) => STEP,
            (_, true, _) => POSE,
            (_, _, Act::Sleep) => SLEEPS,
            _ => (self.blink - self.time).clamp(STEP, RESTS),
        }
    }

    /// How far his eyes are open when he doesn't blink.
    fn open(&self) -> f32 {
        match (self.act, self.mood) {
            (Act::Sleep, _) => 0.0,
            (_, Mood::Sleepy) => 0.45,
            _ => 1.0,
        }
    }

    /// Somebody turned to him: he wakes.
    pub fn notice(&mut self) {
        self.noticed = self.time;
        if self.act == Act::Sleep {
            self.act = Act::Rest;
        }
    }

    pub fn feel(&mut self, mood: Mood, seconds: f32) {
        self.notice();
        self.mood = mood;
        self.mood_until = self.time + seconds;
        if mood == Mood::Surprised && self.stands() {
            self.squash_speed -= 3.0;
        }
    }

    pub fn wave(&mut self) {
        if self.stands() {
            self.act = Act::Wave { until: self.time + WAVES };
        }
    }

    /// Walks to and fro, `far` of his own points each way, until he is told to `go_home`.
    pub fn pace_about(&mut self, far: f32) {
        if far > 0.0 && self.stands() && !self.talking {
            self.paces = Some(Paces { home: self.feet.x, far: far * self.unit, side: self.side, ways: 0, stands: 0.0, ends: false });
        }
    }

    /// Whether he walks to and fro, or back from it.
    pub fn paces(&self) -> bool {
        self.paces.is_some()
    }

    pub fn go_home(&mut self) {
        if let Some(paces) = &mut self.paces {
            paces.ends = true;
        }
    }

    /// Stays right where he is.
    pub fn stop_pacing(&mut self) {
        if self.paces.take().is_some() && matches!(self.act, Act::Walk { .. }) {
            self.act = Act::Rest;
        }
    }

    /// The next number from 0 to 1.
    pub fn throw(&mut self) -> f32 {
        self.dice()
    }

    /// Sends him to a window; `Arrived` or `Lost` tells how it went. False: there is no way there.
    pub fn go(&mut self, window: u64, world: &World, asked: bool) -> bool {
        if self.landing(window, world).is_none() {
            return false;
        }
        self.give_up();
        self.notice();
        self.going = Some(Going { window, asked, jumped: false });
        true
    }

    /// He goes nowhere any more, and nobody is told: whoever calls this does.
    pub fn stay(&mut self) {
        self.going = None;
    }

    fn give_up(&mut self) {
        if let Some(Going { window, asked: true, .. }) = self.going.take() {
            self.news.push(News::Lost { window });
        }
    }

    // ---- in somebody's hand

    /// The pointer went down; whether it is on him.
    pub fn press(&mut self, at: Point) -> bool {
        if !self.touches(at) {
            return false;
        }
        self.notice();
        self.hold = Some(Hold { from: at, trail: vec![(self.time, at)] });
        true
    }

    pub fn drag(&mut self, at: Point) {
        let Some(hold) = &mut self.hold else { return };
        hold.trail.push((self.time, at));
        let from = self.time - 0.09;
        while hold.trail.len() > 2 && hold.trail[0].0 < from {
            hold.trail.remove(0);
        }
        let far = (at.x - hold.from.x).hypot(at.y - hold.from.y);
        if !matches!(self.place, Place::Held { .. }) && far > CARRIES * self.unit {
            let by = point((self.feet.x - hold.from.x) / self.unit, (self.feet.y - hold.from.y) / self.unit);
            self.give_up();
            self.place = Place::Held { by };
            self.act = Act::Rest;
            self.spin = 0.0;
        }
        if let Place::Held { by } = self.place {
            self.feet = point(at.x + by.x * self.unit, at.y + by.y * self.unit);
        }
    }

    pub fn release(&mut self, world: &World) {
        let Some(hold) = self.hold.take() else { return };
        if !matches!(self.place, Place::Held { .. }) {
            self.news.push(News::Clicked);
            return;
        }
        let (first, last) = (hold.trail[0], hold.trail[hold.trail.len() - 1]);
        let took = (self.time - first.0).max(1.0 / 60.0);
        let most = 3200.0 * self.unit;
        self.speed = point(((last.1.x - first.1.x) / took).clamp(-most, most), ((last.1.y - first.1.y) / took).clamp(-most, most));
        self.place = Place::Air;
        let fast = self.speed.x.hypot(self.speed.y) / self.unit;
        if fast > THROWN {
            self.spin = self.speed.x / self.unit / 110.0;
            self.feel(Mood::Surprised, 1.5);
            self.news.push(News::Thrown);
        } else if fast < SET_DOWN {
            self.speed = Point::default();
            if let Some(under) = world.under(self.middle()) {
                let window = under.id;
                self.news.push(News::Dropped { window });
                self.settle(under, world);
            }
        }
    }

    /// Takes hold of the window he was set down on: gets up to its edge where there is room, else clings right there.
    fn settle(&mut self, window: &Window, world: &World) {
        let near = self.feet.y - window.frame.y < HEIGHT * 0.6 * self.unit;
        if near && self.room_above(window, world) && stands_in(&world.edge(window.id), self.feet.x, FOOT * self.unit) {
            self.land(Place::Top { window: window.id, along: self.feet.x - window.frame.x }, window.frame.y, 0.0);
        } else {
            self.place = Place::Cling { window: window.id, at: point(self.feet.x - window.frame.x, self.feet.y - window.frame.y) };
            self.act = Act::Rest;
            self.squash_speed = 2.0;
        }
    }

    // ---- time

    /// Lives on for `seconds`.
    pub fn step(&mut self, seconds: f32, world: &World) {
        if world.screens.is_empty() {
            return;
        }
        self.left = (self.left + seconds).min(PAUSE);
        // Below a step's length nothing happens, so he lives the same however often he is drawn.
        while self.left >= STEP * 0.999 {
            self.left -= STEP;
            self.time += STEP;
            self.tick(world);
        }
    }

    fn tick(&mut self, world: &World) {
        let was = self.feet;
        if let Some(screen) = world.screen(self.middle()) {
            self.unit = screen.unit * self.size;
        }
        // A display was taken away, or the window he is on was moved off the screen: he falls in where he is nearest.
        if !matches!(self.place, Place::Air | Place::Held { .. })
            && !world.screens.iter().any(|s| s.frame.holds(self.middle()))
            && let Some(screen) = world.screen(self.middle())
        {
            let (f, r) = (screen.frame, FOOT * 1.6 * self.unit);
            self.feet = point(self.feet.x.clamp(f.x + r, f.right() - r), self.feet.y.clamp(screen.work.y + HEIGHT * self.unit, screen.work.bottom() - 1.0));
            self.give_up();
            self.fall();
        }
        match self.place {
            Place::Held { .. } => {
                let swing = self.hold.as_ref().map_or(0.0, |h| h.trail[h.trail.len() - 1].1.x - h.trail[0].1.x) / self.unit;
                self.angle += ((swing * 0.006).clamp(-0.6, 0.6) - self.angle) * 0.15;
                // He lets himself down from where he was grabbed until he hangs from the hand.
                if let (Place::Held { by }, Some(hold)) = (&mut self.place, &self.hold) {
                    *by = point(towards(by.x, 0.0, 0.2), towards(by.y, HANGS, 0.2));
                    let at = hold.trail[hold.trail.len() - 1].1;
                    self.feet = point(at.x + by.x * self.unit, at.y + by.y * self.unit);
                }
                // At an edge only his arm follows the hand, unless a screen goes on there.
                if let Some(frame) = world.screen(self.pointer_at()).map(|s| s.frame) {
                    let on = |x: f32, y: f32| world.screens.iter().any(|s| s.frame.holds(point(x, y)));
                    let (wide, y) = (HEIGHT * 0.46 * self.unit, self.middle().y);
                    if !on(frame.x - 2.0, y) {
                        self.feet.x = self.feet.x.max(frame.x + wide);
                    }
                    if !on(frame.right() + 2.0, y) {
                        self.feet.x = self.feet.x.min(frame.right() - wide);
                    }
                    if !on(self.feet.x, frame.y - 2.0) {
                        self.feet.y = self.feet.y.max(frame.y + HEIGHT * self.unit);
                    }
                    if !on(self.feet.x, frame.bottom() + 2.0) {
                        self.feet.y = self.feet.y.min(frame.bottom());
                    }
                }
            }
            Place::Air => self.fly(world),
            Place::Ground => match world.screen(self.feet) {
                // The dock came or went, or a display.
                Some(screen) if (screen.work.bottom() - self.feet.y).abs() > 1.0 && self.feet.y > screen.work.bottom() => self.feet.y = screen.work.bottom(),
                Some(screen) if (screen.work.bottom() - self.feet.y).abs() > 1.0 => self.fall(),
                _ => {}
            },
            Place::Top { window, along } => match world.window(window) {
                Some(w) if stands_in(&world.edge(window), w.frame.x + along, 0.0) && self.room_above(w, world) => self.feet = point(w.frame.x + along, w.frame.y),
                _ => self.fall(),
            },
            Place::Cling { window, at } => match world.window(window) {
                Some(w) => {
                    let inside = point(at.x.min(w.frame.width), at.y.min(w.frame.height));
                    self.feet = point(w.frame.x + inside.x, w.frame.y + inside.y);
                    if world.under(self.middle()).is_some_and(|front| front.id != window) {
                        self.fall();
                    }
                }
                None => self.fall(),
            },
        }
        if !self.stands() || self.going.is_some() {
            self.paces = None;
        }
        if !matches!(self.place, Place::Air | Place::Held { .. }) {
            if self.feet != was {
                self.carried = self.time;
            }
            self.angle = towards(self.angle, 0.0, 0.2);
            self.act(world);
        }
        self.breathe(world);
    }

    /// Where the hand is that holds him.
    fn pointer_at(&self) -> Point {
        self.hold.as_ref().map_or(self.feet, |hold| hold.trail[hold.trail.len() - 1].1)
    }

    fn fall(&mut self) {
        self.place = Place::Air;
        self.act = Act::Rest;
        self.speed = Point::default();
        self.feel(Mood::Surprised, 0.8);
        self.squash_speed = 0.0;
    }

    fn fly(&mut self, world: &World) {
        let was = self.feet;
        self.speed.y += GRAVITY * self.unit * STEP;
        if let Some(Going { window, jumped: true, .. }) = self.going {
            match self.landing(window, world) {
                Some(to) => self.steer(to),
                None => self.give_up(),
            }
        }
        self.feet.x += self.speed.x * STEP;
        self.feet.y += self.speed.y * STEP;
        self.angle += self.spin * STEP;
        self.spin *= 0.995;
        self.walls(was, world);
        if self.speed.y <= 0.0 {
            return;
        }
        if let Some(Going { window, jumped: true, .. }) = self.going {
            let Some(to) = self.landing(window, world) else { return };
            if was.y <= to.y + 1.0 && self.feet.y >= to.y && (self.feet.x - to.x).abs() < FOOT * 3.0 * self.unit {
                self.feet.x = to.x;
                self.arrive(window, to, world);
                return;
            }
        } else {
            for w in &world.windows {
                let y = w.frame.y;
                if was.y <= y + 1.0 && self.feet.y >= y && self.room_above(w, world) && stands_in(&world.edge(w.id), self.feet.x, 0.0) {
                    self.land(Place::Top { window: w.id, along: self.feet.x - w.frame.x }, y, self.speed.y);
                    return;
                }
            }
        }
        if let Some(screen) = world.screen(self.middle()) {
            let floor = screen.work.bottom();
            if self.feet.y >= floor {
                // A display right below: he falls on into it.
                let below = world.screens.iter().any(|s| s.frame != screen.frame && s.frame.holds(point(self.feet.x, screen.frame.bottom() + 2.0)));
                if !below {
                    self.give_up();
                    self.land(Place::Ground, floor, self.speed.y);
                }
            }
        }
    }

    /// Aims at `to`, wherever it moves meanwhile.
    fn steer(&mut self, to: Point) {
        let g = GRAVITY * self.unit;
        let down = to.y - self.feet.y;
        // When he comes down to its height; too low already, he gets another push.
        let root = self.speed.y * self.speed.y + 2.0 * g * down;
        if root < 0.0 {
            self.speed.y = -(2.0 * g * (-down + 30.0 * self.unit)).sqrt();
            return self.steer(to);
        }
        let time = (-self.speed.y + root.sqrt()) / g;
        self.speed.x = if time > STEP { (to.x - self.feet.x) / time } else { 0.0 };
    }

    fn arrive(&mut self, window: u64, to: Point, world: &World) {
        let asked = self.going.take().is_some_and(|g| g.asked);
        let Some(w) = world.window(window) else { return };
        if self.room_above(w, world) {
            self.land(Place::Top { window, along: to.x - w.frame.x }, w.frame.y, self.speed.y);
        } else {
            self.feet = to;
            self.speed = Point::default();
            self.spin = 0.0;
            self.place = Place::Cling { window, at: point(to.x - w.frame.x, to.y - w.frame.y) };
            self.squash_speed = 3.0;
        }
        if asked {
            self.news.push(News::Arrived { window });
        }
    }

    /// Comes down on `place` at `y`, `hard` as he fell.
    fn land(&mut self, place: Place, y: f32, hard: f32) {
        let hard = hard / self.unit;
        self.feet.y = y;
        self.place = place;
        self.squash_speed = (hard / 160.0).min(9.0);
        // To the nearest whole turn, so he doesn't unwind.
        self.angle = (self.angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.act = if hard > HARD || self.spin.abs() > 9.0 || std::mem::take(&mut self.dazed) { Act::Dizzy { until: self.time + 1.6 } } else { Act::Rest };
        self.spin = 0.0;
        self.speed = Point::default();
        self.whim = self.time + self.between(1.5, 4.0);
    }

    /// Keeps him on the screens: he bounces off an edge with no screen behind it, whichever way he is turned, hat and all. `was`: where he
    /// was before this step.
    fn walls(&mut self, was: Point, world: &World) {
        let middle = self.middle();
        let Some(screen) = world.screen(middle) else { return };
        let (f, unit) = (screen.frame, self.unit);
        // On his way to a window he may come as close to the top as he stands there.
        let round = HEIGHT * if self.going.is_some() { 0.54 } else { ROUND } * unit;
        let on = |x: f32, y: f32| world.screens.iter().any(|s| s.frame.holds(point(x, y)));
        let side = round * 0.7;
        let open = |x: f32| on(x, middle.y - side) && on(x, middle.y + side);
        // Out of it since this step he is stopped right there; come over a corner from another screen, he slides in.
        let into = |to: f32, now: f32, before: f32| if (before - to).signum() == (now - to).signum() && before != to { before + (to - before).clamp(-SLIDES * unit, SLIDES * unit) } else { to };
        let (left, right) = (f.x + round, f.right() - round);
        let hard = self.speed.x.abs();
        if self.feet.x < left && !open(f.x - 2.0) {
            self.feet.x = into(left, self.feet.x, was.x);
            if self.speed.x < 0.0 {
                self.speed.x = hard * BOUNCES;
                self.bumps(hard);
            }
        } else if self.feet.x > right && !open(f.right() + 2.0) {
            self.feet.x = into(right, self.feet.x, was.x);
            if self.speed.x > 0.0 {
                self.speed.x = -hard * BOUNCES;
                self.bumps(hard);
            }
        }
        // Below the menu bar, which would hide his head. Falling in from above he passes.
        let top = screen.work.y + round + (self.feet.y - middle.y);
        if self.speed.y < 0.0 && self.feet.y < top && !(on(middle.x - side, f.y - 2.0) && on(middle.x + side, f.y - 2.0)) {
            let hard = -self.speed.y;
            self.feet.y = into(top, self.feet.y, was.y);
            self.speed.y = (hard * BOUNCES).max(140.0 * unit);
            self.squash_speed = (hard / unit / 200.0).min(7.0);
            self.bumps(hard);
        }
    }

    /// What a bump does to him besides: he turns the other way, and a hard one he still feels when he is down.
    fn bumps(&mut self, hard: f32) {
        self.spin = -self.spin * 0.6;
        if hard / self.unit > HARD {
            self.dazed = true;
            self.feel(Mood::Surprised, 1.0);
        }
    }

    pub fn stands(&self) -> bool {
        matches!(self.place, Place::Ground | Place::Top { .. })
    }

    fn room_above(&self, window: &Window, world: &World) -> bool {
        let at = point(self.feet.x.clamp(window.frame.x, window.frame.right()), window.frame.y);
        world.screen(at).is_some_and(|s| window.frame.y - HEIGHT * 1.02 * self.unit >= s.work.y && window.frame.y < s.work.bottom() - 2.0)
    }

    /// Where he comes to stand on `window`: on what is seen of its edge, nearest to him, or inside it below its title.
    fn landing(&self, window: u64, world: &World) -> Option<Point> {
        let w = world.window(window)?;
        let foot = FOOT * self.unit;
        let middle = |from: f32, to: f32| if to - from > foot * 2.0 { self.feet.x.clamp(from + foot, to - foot) } else { (from + to) / 2.0 };
        if self.room_above(w, world) {
            let edge = world.edge(window);
            let (from, to) = edge.into_iter().filter(|(from, to)| to - from > foot).min_by(|a, b| {
                let far = |&(from, to): &(f32, f32)| (from - self.feet.x).max(self.feet.x - to).max(0.0);
                far(a).total_cmp(&far(b))
            })?;
            return Some(point(middle(from, to), w.frame.y));
        }
        let screen = world.screen(point(w.frame.x + w.frame.width / 2.0, w.frame.y + w.frame.height / 2.0))?;
        let top = w.frame.y.max(screen.work.y) + HEIGHT * 1.7 * self.unit;
        let (from, to) = (w.frame.x.max(screen.work.x), w.frame.right().min(screen.work.right()));
        let half = HEIGHT * 0.5 * self.unit;
        let at = |x: f32| point(x, top);
        let seen = |p: Point| world.under(point(p.x, p.y - half)).is_some_and(|front| front.id == window);
        [middle(from + half, to - half), to - half * 1.5, from + half * 1.5, (from + to) / 2.0].into_iter().map(at).find(|p| top < w.frame.bottom() && seen(*p))
    }

    // ---- what he does

    fn act(&mut self, world: &World) {
        if let Some(Going { window, jumped: false, .. }) = self.going {
            return self.set_off(window, world);
        }
        match self.act {
            Act::Crouch { .. } => self.act = Act::Rest,
            Act::Sit { until } | Act::Dizzy { until } | Act::Wave { until } | Act::Habit { until } if self.time > until => {
                self.act = Act::Rest;
                self.whim = self.time + self.between(1.0, 4.0);
            }
            Act::Walk { to } => self.walk(to, world),
            Act::Rest if self.paces.is_some() => self.go_on_pacing(),
            Act::Rest if self.busy || self.talking => self.whim = self.time + 3.0,
            Act::Rest if self.time - self.noticed > TIRES => self.act = Act::Sleep,
            Act::Rest if self.time > self.whim => self.do_something(world),
            _ => {}
        }
    }

    /// Stands for a moment at the end of a way, then goes the other.
    fn go_on_pacing(&mut self) {
        let Some(mut paces) = self.paces else { return };
        let away = (self.feet.x - paces.home).abs() > 4.0 * self.unit;
        if self.talking || paces.ends && !away {
            self.paces = None;
            return;
        }
        if paces.stands == 0.0 && paces.ways > 0 && !paces.ends {
            paces.stands = self.time + 0.45;
        }
        if self.time >= paces.stands {
            let side = if paces.ways.is_multiple_of(2) { paces.side } else { -paces.side };
            self.act = Act::Walk { to: paces.home + if paces.ends { 0.0 } else { side * paces.far } };
            (paces.ways, paces.stands) = (paces.ways + 1, 0.0);
        }
        self.paces = Some(paces);
    }

    fn set_off(&mut self, window: u64, world: &World) {
        let there = match self.place {
            Place::Top { window: on, .. } | Place::Cling { window: on, .. } => on == window,
            _ => false,
        };
        if there {
            if self.going.take().is_some_and(|g| g.asked) {
                self.news.push(News::Arrived { window });
            }
            return;
        }
        let Some(to) = self.landing(window, world) else { return self.give_up() };
        self.side = if to.x < self.feet.x { -1.0 } else { 1.0 };
        match self.act {
            Act::Crouch { until } if self.time < until => {
                self.squash += (0.32 - self.squash) * 0.3;
                self.squash_speed = 0.0;
            }
            Act::Crouch { .. } => {
                let up = (self.feet.y - to.y).max(0.0) + 46.0 * self.unit;
                self.speed = point(0.0, -(2.0 * GRAVITY * self.unit * up).sqrt());
                self.place = Place::Air;
                self.act = Act::Rest;
                self.squash_speed = -5.0;
                self.steer(to);
                if let Some(going) = &mut self.going {
                    going.jumped = true;
                }
            }
            _ => self.act = Act::Crouch { until: self.time + 0.22 },
        }
    }

    fn walk(&mut self, to: f32, world: &World) {
        let way = to - self.feet.x;
        let step = WALK * self.unit * STEP;
        if way.abs() <= step {
            self.act = Act::Rest;
            self.whim = self.time + self.between(2.0, 9.0);
            return;
        }
        self.side = way.signum();
        // He turns first.
        if self.facing * self.side < 0.3 {
            return;
        }
        let next = self.feet.x + step * self.side;
        let foot = FOOT * self.unit;
        let holds = match self.place {
            Place::Top { window, .. } => stands_in(&world.edge(window), next + foot * self.side, 0.0),
            _ => world.screens.iter().any(|s| s.frame.holds(point(next + foot * self.side, self.feet.y - 1.0)) && (s.work.bottom() - self.feet.y).abs() < 1.0),
        };
        if !holds {
            self.act = Act::Rest;
            self.whim = self.time + self.between(1.0, 4.0);
            return;
        }
        self.stride += step / self.unit / 30.0;
        self.feet.x = next;
        if let Place::Top { window, .. } = self.place
            && let Some(w) = world.window(window)
        {
            self.place = Place::Top { window, along: next - w.frame.x };
        }
    }

    fn do_something(&mut self, world: &World) {
        self.whim = self.time + self.between(3.0, 9.0);
        if matches!(self.place, Place::Cling { .. }) {
            // Hanging gets tiring.
            if self.dice() < 0.4 {
                self.fall();
            }
            return;
        }
        let what = self.dice();
        if what < 0.24 {
            self.act = Act::Habit { until: self.time + HABIT };
        } else if what < 0.5 {
            let far = self.between(50.0, 260.0) * self.unit;
            self.act = Act::Walk { to: self.feet.x + if self.dice() < 0.5 { -far } else { far } };
        } else if what < 0.68 {
            self.act = Act::Sit { until: self.time + self.between(6.0, 20.0) };
        } else if what < 0.8 {
            let near: Vec<u64> = world.windows.iter().filter(|w| self.room_above(w, world) && self.landing(w.id, world).is_some_and(|to| (to.x - self.feet.x).abs() < 700.0 * self.unit)).map(|w| w.id).collect();
            if !near.is_empty() {
                let pick = (self.dice() * near.len() as f32) as usize;
                self.going = Some(Going { window: near[pick.min(near.len() - 1)], asked: false, jumped: false });
            }
        } else if let Place::Top { .. } = self.place
            && what > 0.92
        {
            self.squash_speed = -3.0;
            self.place = Place::Air;
            self.speed = point(self.side * 170.0 * self.unit, -420.0 * self.unit);
        } else {
            self.side = -self.side;
        }
    }

    /// What goes on in every state: the spring in his body, eyes, mood, the hand that strokes him.
    fn breathe(&mut self, world: &World) {
        if !matches!(self.act, Act::Crouch { .. }) {
            self.squash_speed += (-self.squash * 260.0 - self.squash_speed * 15.0) * STEP;
            self.squash = (self.squash + self.squash_speed * STEP).clamp(-0.35, 0.45);
            if self.squash.abs() < 0.004 && self.squash_speed.abs() < 0.08 {
                (self.squash, self.squash_speed) = (0.0, 0.0);
            }
        }
        self.facing = towards(self.facing, self.side, 0.18);
        if self.time > self.mood_until {
            self.mood = Mood::Calm;
        }
        let near = self.touches(world.pointer);
        let moved = (world.pointer.x - self.pointer.x).hypot(world.pointer.y - self.pointer.y) / self.unit;
        if near && self.hold.is_none() && moved < 80.0 {
            self.pet += moved;
        } else {
            self.pet = (self.pet - 1.5).max(0.0);
        }
        if self.pet > 260.0 {
            self.pet = 160.0;
            self.feel(Mood::Happy, 1.5);
        }
        if moved > 0.0 && (near || self.talking) {
            self.noticed = self.time;
        }
        self.pointer = world.pointer;
        let eyes = self.middle();
        let (dx, dy) = ((world.pointer.x - eyes.x) / self.unit, (world.pointer.y - eyes.y) / self.unit);
        let far = dx.hypot(dy).max(1.0);
        let looks = if self.act == Act::Sleep {
            self.looks
        } else if self.busy {
            point(0.25 * self.side, -0.9)
        } else if far < 520.0 {
            point(dx / far.max(90.0), dy / far.max(90.0))
        } else {
            point(self.side * 0.5, 0.1)
        };
        // As eyes do he looks, rests there and looks again: following every way of the pointer would never let him rest.
        if self.time > self.glance && (looks.x - self.looks.x).hypot(looks.y - self.looks.y) > 0.2 {
            self.looks = looks;
            self.glance = self.time + if far < 200.0 { 0.25 } else { self.between(0.7, 2.0) };
        }
        self.gaze = point(towards(self.gaze.x, self.looks.x, 0.16), towards(self.gaze.y, self.looks.y, 0.16));
        if self.act == Act::Sleep {
            self.blink = self.time + 2.0;
        } else if self.time > self.blink + 0.12 {
            self.blink = self.time + self.between(2.5, 7.0);
        }
        self.lids = towards(self.lids, if self.time > self.blink { 0.0 } else { self.open() }, 0.45);
    }

    /// The next number from 0 to 1.
    fn dice(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.dice()
    }
}

/// A part of the way from `now` to `to`, and there once it is hardly any more.
fn towards(now: f32, to: f32, part: f32) -> f32 {
    if (to - now).abs() < 0.008 { to } else { now + (to - now) * part }
}

/// Whether `x` is on one of the parts of an edge, `margin` from its ends.
fn stands_in(edge: &[(f32, f32)], x: f32, margin: f32) -> bool {
    edge.iter().any(|(from, to)| x >= from + margin && x <= to - margin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Screen;

    const FLOOR: f32 = 860.0;

    fn desk(windows: Vec<(u64, Rect)>) -> World {
        World {
            screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 25.0, 1440.0, FLOOR - 25.0), unit: 1.0 }],
            windows: windows.into_iter().map(|(id, frame)| Window { id, app: format!("App {id}"), title: String::new(), frame, pid: 0 }).collect(),
            pointer: point(-900.0, -900.0),
            hidden: false,
            away: false,
            still: false,
        }
    }

    fn born(world: &World) -> Life {
        let mut life = Life::new(7);
        life.enter(world);
        life
    }

    fn lives(life: &mut Life, seconds: f32, world: &World) {
        for _ in 0..(seconds / STEP) as usize {
            life.step(STEP, world);
        }
    }

    /// Stands at `x` on the ground, with no whims for now.
    fn standing(world: &World, x: f32) -> Life {
        let mut life = born(world);
        life.feet.x = x;
        life.talking = true;
        lives(&mut life, 3.0, world);
        assert!(life.stands(), "{:?}", life.place);
        life.news();
        life
    }

    fn drag(life: &mut Life, world: &World, by: Point, steps: usize) {
        let from = life.middle();
        assert!(life.press(from));
        for i in 1..=steps {
            let part = i as f32 / steps as f32;
            life.step(STEP, world);
            life.drag(point(from.x + by.x * part, from.y + by.y * part));
        }
    }

    #[test]
    fn he_falls_in_and_stands_on_the_ground() {
        let world = desk(vec![]);
        let mut life = born(&world);
        lives(&mut life, 1.5, &world);
        assert_eq!(life.place, Place::Ground);
        assert_eq!(life.feet.y, FLOOR);
    }

    #[test]
    fn he_lands_on_a_window_and_rides_it() {
        let mut world = desk(vec![(1, rect(800.0, 400.0, 500.0, 300.0))]);
        let mut life = born(&world);
        life.talking = true;
        lives(&mut life, 1.5, &world);
        assert!(matches!(life.place, Place::Top { window: 1, .. }), "{:?}", life.place);
        world.windows[0].frame = rect(300.0, 500.0, 500.0, 300.0);
        let along = life.feet.x - 800.0;
        life.step(STEP, &world);
        assert_eq!(life.feet, point(300.0 + along, 500.0));
        assert_eq!(life.pace(), STEP, "he follows a window that moves at every step");
    }

    #[test]
    fn he_falls_when_the_window_goes_or_another_covers_its_edge() {
        for change in [|w: &mut World| w.windows.clear(), |w: &mut World| w.windows.insert(0, Window { id: 2, app: String::new(), title: String::new(), frame: rect(700.0, 100.0, 700.0, 600.0), pid: 0 })] {
            let mut world = desk(vec![(1, rect(800.0, 400.0, 500.0, 300.0))]);
            let mut life = born(&world);
            life.talking = true;
            lives(&mut life, 1.5, &world);
            change(&mut world);
            life.step(STEP, &world);
            assert_eq!(life.place, Place::Air);
            lives(&mut life, 2.0, &world);
            assert_eq!(life.place, Place::Ground);
        }
    }

    #[test]
    fn sent_to_a_window_he_arrives_also_when_it_moves_meanwhile() {
        let mut world = desk(vec![(1, rect(200.0, 500.0, 400.0, 300.0))]);
        let mut life = standing(&world, 1200.0);
        assert!(life.go(1, &world, true));
        for i in 0..240 {
            world.windows[0].frame.x = 200.0 + (i.min(60) as f32) * 4.0;
            life.step(STEP, &world);
        }
        assert!(matches!(life.place, Place::Top { window: 1, .. }), "{:?}", life.place);
        assert_eq!(life.news(), [News::Arrived { window: 1 }]);
    }

    #[test]
    fn a_full_window_has_no_edge_so_he_clings_to_it() {
        let world = desk(vec![(1, rect(0.0, 25.0, 1440.0, 835.0))]);
        let mut life = standing(&world, 700.0);
        assert!(life.go(1, &world, true));
        lives(&mut life, 3.0, &world);
        assert!(matches!(life.place, Place::Cling { window: 1, .. }), "{:?}", life.place);
        assert_eq!(life.news(), [News::Arrived { window: 1 }]);
    }

    #[test]
    fn there_is_no_way_to_a_window_nobody_sees() {
        let world = desk(vec![(1, rect(0.0, 25.0, 1440.0, 835.0)), (2, rect(300.0, 300.0, 300.0, 300.0))]);
        let mut life = standing(&world, 700.0);
        assert!(!life.go(2, &world, true));
        assert!(!life.go(9, &world, true));
    }

    #[test]
    fn a_window_that_closes_on_his_way_is_lost_and_said_so() {
        let mut world = desk(vec![(1, rect(200.0, 300.0, 400.0, 300.0))]);
        let mut life = standing(&world, 1200.0);
        life.go(1, &world, true);
        lives(&mut life, 0.4, &world);
        world.windows.clear();
        lives(&mut life, 2.0, &world);
        assert_eq!(life.news(), [News::Lost { window: 1 }]);
        assert_eq!(life.place, Place::Ground);
    }

    #[test]
    fn a_press_without_a_way_is_a_click() {
        let world = desk(vec![]);
        let mut life = standing(&world, 700.0);
        assert!(!life.press(point(10.0, 10.0)));
        drag(&mut life, &world, point(2.0, 1.0), 3);
        life.release(&world);
        assert_eq!(life.news(), [News::Clicked]);
        assert_eq!(life.place, Place::Ground);
    }

    #[test]
    fn let_go_fast_he_is_thrown_and_stays_on_the_screen() {
        let world = desk(vec![]);
        let mut life = standing(&world, 700.0);
        drag(&mut life, &world, point(600.0, -500.0), 12);
        assert!(matches!(life.place, Place::Held { .. }));
        life.release(&world);
        assert_eq!(life.news(), [News::Thrown]);
        for _ in 0..400 {
            life.step(STEP, &world);
            assert!(life.feet.x > 0.0 && life.feet.x < 1440.0 && life.feet.y <= FLOOR, "{:?}", life.feet);
        }
        assert_eq!(life.place, Place::Ground);
        assert!(life.angle.abs() < 0.01);
    }

    #[test]
    fn carried_to_a_sharper_screen_he_hangs_from_the_same_hand() {
        let mut world = desk(vec![]);
        world.screens.push(Screen { frame: rect(1440.0, 0.0, 2880.0, 1800.0), work: rect(1440.0, 0.0, 2880.0, 1800.0), unit: 2.0 });
        let mut life = standing(&world, 1200.0);
        drag(&mut life, &world, point(900.0, -200.0), 60);
        let at = point(2100.0, life.middle().y);
        for _ in 0..3 {
            life.step(STEP, &world);
            life.drag(at);
        }
        assert_eq!(life.unit, 2.0);
        assert_eq!(life.hand(), Some(at));
        assert!((life.feet.x - at.x).abs() < 1.0 && (life.feet.y - at.y - HANGS * 2.0).abs() < 1.0, "{:?} for {at:?}", life.feet);
    }

    #[test]
    fn set_down_on_a_window_he_stays_there_and_says_so() {
        let world = desk(vec![(1, rect(100.0, 200.0, 900.0, 600.0))]);
        let mut life = standing(&world, 1200.0);
        drag(&mut life, &world, point(-700.0, -300.0), 60);
        // The hand rests before it lets go.
        let at = life.hand().unwrap();
        for _ in 0..12 {
            life.step(STEP, &world);
            life.drag(at);
        }
        life.release(&world);
        assert_eq!(life.news(), [News::Dropped { window: 1 }]);
        lives(&mut life, 1.0, &world);
        assert!(matches!(life.place, Place::Cling { window: 1, .. }), "{:?}", life.place);
    }

    #[test]
    fn left_alone_he_sleeps_and_a_word_wakes_him() {
        let world = desk(vec![]);
        let mut life = born(&world);
        let mut slept = false;
        for _ in 0..(400.0 / STEP) as usize {
            life.step(STEP, &world);
            slept |= life.act == Act::Sleep;
        }
        assert!(slept);
        assert_eq!(life.act, Act::Sleep);
        assert_eq!(life.pace(), SLEEPS);
        life.notice();
        assert_eq!(life.act, Act::Rest);
    }

    #[test]
    fn he_lives_the_same_however_often_he_is_drawn() {
        let world = desk(vec![(1, rect(800.0, 400.0, 500.0, 300.0))]);
        let (mut often, mut seldom) = (born(&world), born(&world));
        for _ in 0..1200 {
            often.step(STEP, &world);
        }
        for _ in 0..200 {
            seldom.step(STEP * 6.0, &world);
        }
        assert!((often.feet.x - seldom.feet.x).abs() < 3.0, "{:?} {:?}", often.feet, seldom.feet);
    }

    #[test]
    fn hours_of_his_life_keep_him_on_the_desktop() {
        for seed in 1..12 {
            let mut world = desk(vec![(1, rect(100.0, 300.0, 500.0, 400.0)), (2, rect(500.0, 200.0, 700.0, 500.0)), (3, rect(0.0, 25.0, 1440.0, 835.0))]);
            world.screens.push(Screen { frame: rect(1440.0, 100.0, 1000.0, 700.0), work: rect(1440.0, 100.0, 1000.0, 660.0), unit: 1.0 });
            let mut life = Life::new(seed * 977);
            life.enter(&world);
            for i in 0..60 * 600 {
                if i % 900 == 0 {
                    life.notice();
                    world.windows.rotate_left(1);
                }
                life.step(STEP, &world);
                let on = world.screens.iter().any(|s| life.feet.x >= s.frame.x && life.feet.x <= s.frame.right());
                assert!(on && life.feet.y <= FLOOR + 40.0 && life.feet.y > -400.0, "seed {seed}, step {i}: {:?} {:?}", life.feet, life.place);
                assert!(life.squash.is_finite() && life.angle.is_finite());
            }
        }
    }
}
