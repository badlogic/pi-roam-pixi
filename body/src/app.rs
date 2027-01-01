//! What ties him together, the same on every system: what the plugin asks, what a person does to him, his bubble. A system
//! asks for a `Frame`, shows it, and calls the methods below for what a person does.

use serde_json::{Value, json};

use crate::NAME;
use crate::aside::{OnTheSide, Own};
use crate::composer::{Button, Composer, Mode};
use crate::life::{Life, News, POSE, Place};
use crate::clay::Clay;
use crate::figure::{Aloud, Figure};
use crate::icons::Phase;
use crate::light::Light;
use crate::mind::{Mind, Turn};
use crate::form::{BASE, CANVAS, Worn, afford};
use crate::sound::{Mic, Sound};
use crate::wire::{Aside, Ended, Request, Said, Work};
use crate::world::{Point, Rect, Window, World, point};

/// What stands in his bubble.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bubble {
    /// Another number, another bubble; while it is the same only what stands in it changes.
    pub id: u32,
    /// What the person said or wrote last, as it was understood; it stands over his answer.
    pub mine: String,
    /// His words.
    pub text: String,
    /// An answer is on its way.
    pub thinks: bool,
    /// What an empty field says; none: no field, only the buttons of a question.
    pub hint: Option<String>,
    /// What stands in the field, and a number that is another whenever it is not the person who wrote it there.
    pub draft: String,
    pub drafted: u32,
    pub composer: Composer,
    /// What he does on the side, one line each, with the id to stop it by; the most recent last.
    pub asides: Vec<(String, String)>,
    /// The answers to a question; the first is the one Return presses while there is no field.
    pub buttons: Vec<String>,
    /// A person opened it, so the keyboard goes there at once. A bubble of his own never takes it.
    pub wanted: bool,
}

/// A question that waits for its answer.
struct Ask {
    ask: String,
    id: u32,
    text: String,
    buttons: Vec<String>,
    hint: Option<String>,
}

/// A window somebody set him down on: where in it, and when, on his clock.
struct Looking {
    window: u64,
    at: Point,
    since: f32,
}

/// The last exchange with a person: what stands in the bubble over the field.
#[derive(Default)]
struct Exchange {
    mine: String,
    text: String,
    thinks: bool,
    /// On his clock.
    at: f32,
}

/// The bubble is open on the exchange.
struct Open {
    id: u32,
    wanted: bool,
    /// On his clock; none: until somebody closes it.
    until: Option<f32>,
}

/// How far the bubble's tail reaches, and how round its corners are, in his own points.
pub const TAIL: f32 = 8.0;
pub const CORNER: f32 = 14.0;

/// Which of the bubble's sides its tail is on, and how far along it the tip is: from the left, or from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tail {
    Top(f32),
    Bottom(f32),
    Left(f32),
    Right(f32),
}

/// A bubble's place: its top left without the tail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Point,
    pub tail: Tail,
}

/// What a system shows until the next one.
#[derive(Debug)]
pub struct Frame<'a> {
    /// The top left of his canvas, `CANVAS` of his own points each way; none: he isn't to be seen.
    pub at: Option<Point>,
    /// The world's units for one of his points here.
    pub unit: f32,
    /// To draw; none: the picture there is still right.
    pub clay: Option<&'a Clay>,
    pub bubble: Option<&'a Bubble>,
    /// The light at him, `App::light_at` where; while it moves, every frame another picture.
    pub light: Option<Light>,
    /// Ask for the next one after so many seconds, or as soon as anything happens.
    pub next: f32,
}

pub struct App {
    life: Life,
    /// What he says aloud goes there.
    sound: Box<dyn Sound>,
    talk: Talk,
    /// What was last told of the microphone.
    mic: Mic,
    exchange: Exchange,
    open: Option<Open>,
    /// Questions that stand, the oldest first. They wait while the bubble is open on something else.
    asks: Vec<Ask>,
    /// What stands in the field, also while the bubble is closed.
    draft: String,
    drafted: u32,
    /// How much at its end is dictated and may still be understood in another way.
    unsure: usize,
    /// The bubble as it was last shown.
    bubble: Option<Bubble>,
    /// Whether he looks at what he is set down on, and the window he looks at before he tells of it.
    looks: bool,
    looking: Option<Looking>,
    /// What the plugin says the session does.
    work: Option<Work>,
    /// What he does on the side, and since when, on his clock.
    aside: Vec<(Aside, f32)>,
    /// When that was told, on the clock that never stands still.
    aside_told: f32,
    /// How the last of it ended, and when.
    aside_ended: Option<(Ended, f32)>,
    /// What the session itself does, or did last.
    own: Option<Own>,
    /// Requests that wait for him to get to a window.
    going: Vec<(u32, u64)>,
    /// The bubble is looked at or written in: it stays.
    kept: bool,
    hint: String,
    said: Vec<Said>,
    worn: Option<Worn>,
    mind: Mind,
    aloud: Aloud,
    /// Until when he still speaks or hears, on his clock: a gap between two words is none.
    aloud_until: f32,
    figure: Figure,
    /// When the pose shown was taken, on his clock.
    since: f32,
    clay: Clay,
    /// How large the last pose formed is shown; 0: it isn't.
    drawn: f32,
    here: bool,
    /// For how long the system has said, while he was on a screen, that nobody can see him.
    covered: f32,
    /// Time that goes on also while he is out of sight, when his own stands still.
    clock: f32,
    away: bool,
    last: u32,
}

/// Talking and dictating, as the plugin and the person set it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Talk {
    can: bool,
    mode: Mode,
    mic: bool,
    voice: bool,
    phase: Phase,
    key: Option<char>,
}

impl Talk {
    fn is_on(&self) -> bool {
        self.mode != Mode::Write
    }
}

/// How small and how large people may have him.
const SIZES: (f32, f32) = (0.6, 2.0);

/// How often a hidden him looks whether he can be seen again.
const HIDDEN: f32 = 1.0;

/// How often he looks whether he is still heard, and how it is with the microphone.
const SPEAKS: f32 = 0.1;
const LISTENS: f32 = 0.25;

/// He stays so long before he tells of a window: carried on, nobody meant it. And so long he may take to get hold of it.
const MEANT: f32 = 1.2;
const SETTLES: f32 = 4.0;

/// What was said so long ago no longer stands in the bubble when it is opened.
const OLD: f32 = 600.0;

/// So long he doubts it: a system takes a moment to notice that he came back onto a screen.
const DOUBTS: f32 = 0.5;

impl App {
    pub fn new(seed: u32, sound: Box<dyn Sound>) -> App {
        App {
            life: Life::new(seed),
            sound,
            talk: Talk::default(),
            mic: Mic::Closed,
            exchange: Exchange::default(),
            open: None,
            asks: Vec::new(),
            draft: String::new(),
            drafted: 0,
            unsure: 0,
            bubble: None,
            looks: false,
            looking: None,
            work: None,
            aside: Vec::new(),
            aside_told: 0.0,
            aside_ended: None,
            own: None,
            going: Vec::new(),
            kept: false,
            hint: format!("Message {NAME}…"),
            said: Vec::new(),
            worn: None,
            mind: Mind::default(),
            aloud: Aloud::Nothing,
            aloud_until: 0.0,
            figure: Figure::default(),
            since: -1.0,
            clay: Clay::default(),
            drawn: 0.0,
            here: false,
            covered: 0.0,
            clock: 0.0,
            away: false,
            last: 0,
        }
    }

    /// `seconds` later, on the desktop as it is now.
    pub fn frame(&mut self, seconds: f32, world: &World) -> Frame<'_> {
        // Beside every screen, too, he can't be seen, and only by living on does he come back.
        self.covered = match world.hidden && (self.is_on_screen(world) || !self.here) {
            true if !self.here => f32::INFINITY,
            true => self.covered + seconds,
            false => 0.0,
        };
        self.clock += seconds;
        self.away = world.away;
        self.sound.tick();
        if world.away {
            // Nobody there to hear him, nor does he hear anybody.
            self.falls_silent();
            self.end_talk();
        }
        if self.covered > DOUBTS || world.away || world.screens.is_empty() || self.worn.is_none() {
            // Out of sight he goes on talking and listening: on another desktop, or under an app that fills the screen, the person is
            // still there. Only they end that.
            self.tell_mic();
            self.drawn = 0.0;
            self.life.stay();
            self.said.extend(self.going.drain(..).map(|(id, _)| hidden(id)));
            let next = if self.talk.is_on() || self.sound.plays() { SPEAKS } else { HIDDEN };
            return Frame { at: None, unit: self.life.unit, clay: None, bubble: None, light: None, next };
        }
        if !self.here {
            self.here = true;
            self.life.enter(world);
        }
        self.life.talking = self.open.is_some() || !self.asks.is_empty() || self.talk.is_on();
        self.life.lively = !world.still;
        self.life.step(seconds, world);
        self.hear(world);
        self.look(world);
        let speaks = self.sound.plays();
        self.talk_aloud(speaks);
        self.think();
        self.tell_mic();
        if let (true, Some(Open { until: Some(until), .. })) = (speaks, &mut self.open) {
            // It stays as long as he says it, and a moment more.
            *until = until.max(self.life.time + 1.5);
        }
        let kept = self.kept || !self.draft.is_empty();
        if !kept && self.open.as_ref().and_then(|open| open.until).is_some_and(|until| self.life.time > until) {
            self.open = None;
        }
        let light = self.light();
        let moves = self.talk.is_on() && self.talk.phase != Phase::Listening;
        let listens = if speaks || moves { SPEAKS } else if self.talk.is_on() { LISTENS } else { f32::MAX };
        let changed = self.pose(world);
        let own = self.hangs_at();
        let (feet, unit) = (self.life.feet, self.life.unit);
        let settled = self.worn.as_ref().is_none_or(Worn::settled) && !self.figure.moves();
        Frame {
            at: Some(point(feet.x - CANVAS / 2.0 * unit, feet.y - BASE * unit)),
            unit,
            clay: changed.then_some(&self.clay),
            bubble: {
                self.bubble = self.shows(speaks);
                self.bubble.as_ref()
            },
            light,
            next: self.life.pace().min(if settled { f32::MAX } else { POSE }).min(listens).min(OnTheSide { now: &self.aside, ended: self.aside_ended, own, off: 0.0 }.next(self.life.time)),
        }
    }

    /// Whether nobody sees him: locked or off, under an app that fills the screen, or not dressed yet.
    fn is_hidden(&self, world: &World) -> bool {
        world.hidden && self.is_on_screen(world) || self.covered > DOUBTS || world.screens.is_empty() || self.worn.is_none()
    }

    fn is_on_screen(&self, world: &World) -> bool {
        world.screens.iter().any(|s| s.frame.holds(self.life.middle()))
    }

    /// The picture there is no longer right: the next frame brings one.
    pub fn redraw(&mut self) {
        self.drawn = 0.0;
    }

    /// What goes on aloud between him and a person now.
    fn talk_aloud(&mut self, speaks: bool) {
        let Talk { mic, phase, .. } = self.talk;
        let (on, hears) = (self.talk.is_on(), self.talk.is_on() && phase == Phase::Hearing);
        let time = self.life.time;
        let (now, stays) = match () {
            () if speaks => (Aloud::Speaks, 0.3),
            () if hears => (Aloud::Hears, 0.5),
            // What stood until now goes on over a gap; not when the conversation is over.
            () if time < self.aloud_until && (on || self.aloud == Aloud::Speaks) => return,
            () if on && mic => (Aloud::Listens, 0.0),
            () => (Aloud::Nothing, 0.0),
        };
        self.aloud = now;
        self.aloud_until = time + stays;
    }

    /// Goes on thinking: another beat when it is time. With less motion he only has the face of it.
    fn think(&mut self) {
        let (Some(worn), true) = (&self.worn, self.mind.is_on()) else { return };
        let life = &mut self.life;
        // While he speaks or somebody speaks to him he does nothing else, and begins anew after.
        let talks = matches!(self.aloud, Aloud::Speaks | Aloud::Hears);
        if talks || !life.lively || !matches!(life.place, Place::Ground | Place::Top { .. }) {
            life.stop_pacing();
            return self.mind.rest(life.time);
        }
        if life.paces() {
            // He goes back to where he began before he does something else.
            if self.mind.is_due(life.time) {
                life.go_home();
            }
            return;
        }
        let time = life.time;
        if let Turn::Next(walks) = self.mind.step(time, worn.beats(), || life.throw()) {
            life.pace_about(walks);
        }
    }

    /// Takes his next pose when it is time; whether there is another picture of him.
    fn pose(&mut self, world: &World) -> bool {
        let side = OnTheSide { now: &self.aside, ended: self.aside_ended, own: self.hangs_at(), off: self.off(world) };
        let Some(worn) = &mut self.worn else { return false };
        let next = Figure::of(&self.life, &self.mind, self.aloud, side, &self.figure, &mut self.since, |face| worn.plays(face), worn.is_quick(&self.figure));
        let another = next.is_some_and(|next| next != self.figure || !worn.settled());
        if another || self.drawn != self.life.unit {
            self.figure = next.unwrap_or(self.figure);
            worn.pose(&self.figure);
            let feet = self.life.feet;
            let unit = self.life.unit;
            let hand = self.life.hand().map(|at| [(at.x - feet.x) / unit + CANVAS / 2.0, (at.y - feet.y) / unit + BASE]);
            worn.form(&self.figure, &mut self.clay, hand);
            self.drawn = unit;
            return true;
        }
        false
    }

    /// What the session itself does, where he hangs: else he has poses and a sign for it.
    fn hangs_at(&self) -> Option<Own> {
        self.own.filter(|_| matches!(self.life.place, crate::life::Place::Cling { .. }))
    }

    /// How much of his canvas is off the screen to his left, in points as he is drawn.
    fn off(&self, world: &World) -> f32 {
        let left = world.screen(self.life.middle()).map_or(f32::MIN, |screen| screen.frame.x);
        (CANVAS / 2.0 - (self.life.feet.x - left) / self.life.unit).max(0.0).round()
    }

    /// Does what a person would, as `body` says (`system/still.rs`): for tests, in no program people get.
    #[cfg(any(feature = "hands", not(any(target_os = "macos", windows))))]
    pub fn by_hand(&mut self, body: &[u8], world: &World) {
        let body: Value = serde_json::from_slice(body).expect("a test writes JSON");
        let place = |v: &Value| -> Point { point(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32) };
        match body.as_object().and_then(|o| o.iter().next()).map(|(k, v)| (k.as_str(), v)) {
            Some(("press", at)) => self.press(place(at)),
            Some(("drag", at)) => self.drag(place(at)),
            Some(("release", _)) => self.release(world),
            Some(("typed", text)) => self.typed(text.as_str().unwrap()),
            Some(("chosen", at)) => self.chosen(at.as_u64().unwrap() as usize),
            Some(("closed", _)) => self.closed(),
            Some(("stopAt", at)) => {
                let (aside, _) = &self.aside[at.as_u64().unwrap() as usize];
                self.stopped(&aside.id.clone());
            }
            Some(("written", text)) => self.wrote(text.as_str().unwrap()),
            Some(("button", name)) => self.pressed(match name.as_str().unwrap() {
                "talk" => Button::Talk,
                "dictate" => Button::Dictate,
                "mic" => Button::Mic,
                "voice" => Button::Voice,
                _ => Button::Send,
            }),
            other => panic!("no hand does {other:?}"),
        }
    }

    /// Whether he is saying something aloud.
    pub fn is_heard(&self) -> bool {
        self.sound.plays()
    }

    /// What he does on the side, in lines; for tests.
    pub fn on_the_side(&self) -> Vec<String> {
        self.asides().into_iter().map(|(_, line)| line).collect()
    }

    /// How talking and dictating stand, for tests.
    pub fn talk_now(&self) -> Value {
        let Talk { mode, mic, voice, phase, .. } = self.talk;
        json!({ "mode": format!("{mode:?}").to_lowercase(), "mic": mic, "voice": voice, "phase": format!("{phase:?}").to_lowercase() })
    }

    /// Whether the microphone is open.
    pub fn hears(&self) -> bool {
        self.sound.mic() == Mic::Open
    }

    /// What he shows of the session's work.
    pub fn work(&self) -> Option<String> {
        self.mind.work.map(|work| format!("{work:?}").to_lowercase())
    }

    /// What his face says, by the name his look has for it.
    pub fn face(&self) -> &'static str {
        self.figure.face.name()
    }

    /// Which beat of his thinking he is at.
    pub fn beat(&self) -> Option<&str> {
        let (worn, beat) = (self.worn.as_ref()?, self.mind.beat()?);
        worn.beats().get(beat).map(|(name, _)| name.as_str())
    }

    /// The name of the look he has on.
    pub fn worn(&self) -> Option<&str> {
        self.worn.as_ref().map(Worn::name)
    }

    /// What to write to the plugin now.
    pub fn said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    /// Where a bubble of this size goes: over him, else below, else beside, always on his screen. The size is without its
    /// tail, which reaches `TAIL` points out of it towards him. It stays as large as text is on that screen, whatever his size.
    pub fn bubble_at(&self, width: f32, height: f32, world: &World) -> Spot {
        let (body, middle) = (self.life.body(), self.life.middle());
        let Some(screen) = world.screen(middle) else { return Spot { at: point(body.x, body.y), tail: Tail::Bottom(width / 2.0) } };
        let (s, unit) = (screen.work, screen.unit);
        let (gap, edge) = ((TAIL + 3.0) * unit, 8.0 * unit);
        // Along a side the tail stays off the round corners.
        let along = |to: f32, long: f32| to.clamp((CORNER + TAIL) * unit, (long - (CORNER + TAIL) * unit).max((CORNER + TAIL) * unit));
        let x = (middle.x - width / 2.0).min(s.right() - edge - width).max(s.x + edge);
        let over = body.y - gap - height;
        if over >= s.y + edge {
            return Spot { at: point(x, over), tail: Tail::Bottom(along(middle.x - x, width)) };
        }
        let below = body.bottom() + gap;
        if below + height <= s.bottom() - edge {
            return Spot { at: point(x, below), tail: Tail::Top(along(middle.x - x, width)) };
        }
        let y = (middle.y - height / 2.0).min(s.bottom() - edge - height).max(s.y + edge);
        let right = body.right() + gap;
        if right + width <= s.right() - edge {
            return Spot { at: point(right, y), tail: Tail::Left(along(middle.y - y, height)) };
        }
        Spot { at: point((body.x - gap - width).max(s.x + edge), y), tail: Tail::Right(along(middle.y - y, height)) }
    }

    // ---- a person

    /// Whether the pointer is on him: only there does his window take it, everywhere else it goes to what lies below.
    pub fn touches(&self, at: Point) -> bool {
        self.life.touches(at)
    }

    pub fn press(&mut self, at: Point) {
        self.life.press(at);
    }

    pub fn drag(&mut self, at: Point) {
        self.life.drag(at);
    }

    pub fn release(&mut self, world: &World) {
        self.life.release(world);
    }

    /// The bubble is looked at, or has something written in it, or no longer.
    pub fn keep(&mut self, on: bool) {
        self.kept = on;
        // Then he gives it a moment more.
        if let Some(Open { until: Some(until), .. }) = &mut self.open {
            *until = until.max(self.life.time + 3.0);
        }
    }

    /// What stands in the field is another now: the person wrote.
    pub fn wrote(&mut self, text: &str) {
        self.draft = text.into();
        self.unsure = 0;
    }

    /// Return in the field.
    pub fn typed(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.life.notice();
        self.fill(String::new());
        if self.open.is_none() && !self.asks.is_empty() {
            let Ask { ask, .. } = self.asks.remove(0);
            self.said.push(Said::Event(json!({ "event": "answered", "ask": ask, "text": text })));
            return;
        }
        // It stays open: the answer comes to where the question was asked.
        self.exchange = Exchange { mine: text.into(), text: String::new(), thinks: true, at: self.life.time };
        self.opens(true, None);
        self.said.push(Said::Event(json!({ "event": "said", "text": text })));
    }

    /// Button `at` of a question.
    pub fn chosen(&mut self, at: usize) {
        self.life.notice();
        let button = self.asks.first().and_then(|ask| ask.buttons.get(at)).cloned();
        if let (None, Some(button)) = (&self.open, button) {
            let Ask { ask, .. } = self.asks.remove(0);
            self.said.push(Said::Event(json!({ "event": "answered", "ask": ask, "button": button })));
        }
    }

    /// Escape in the bubble, or a click on him while it is open: it goes, and nothing else ends.
    pub fn closed(&mut self) {
        self.kept = false;
        if self.open.take().is_none() && !self.asks.is_empty() {
            let Ask { ask, .. } = self.asks.remove(0);
            self.said.push(Said::Event(json!({ "event": "answered", "ask": ask, "closed": true })));
        }
    }

    /// Opens the bubble on the exchange, or leaves it open at least as long.
    fn opens(&mut self, wanted: bool, seconds: Option<f32>) {
        let until = seconds.map(|seconds| self.life.time + seconds);
        match &mut self.open {
            Some(open) => {
                open.wanted |= wanted;
                open.until = if open.wanted { None } else { until };
            }
            None => {
                self.last += 1;
                self.open = Some(Open { id: self.last, wanted, until });
            }
        }
    }

    /// Puts `text` into the field, as no person does.
    fn fill(&mut self, text: String) {
        if self.draft != text {
            self.draft = text;
            self.drafted += 1;
        }
        self.unsure = 0;
    }

    /// What he does on the side, in lines for the bubble.
    fn asides(&self) -> Vec<(String, String)> {
        let line = |(aside, _): &(Aside, f32)| {
            let minutes = ((aside.seconds + self.clock - self.aside_told) / 60.0) as u32;
            let long = match minutes {
                0 => String::new(),
                1..60 => format!(", {minutes} min"),
                _ => format!(", {} h {} min", minutes / 60, minutes % 60),
            };
            (aside.id.clone(), format!("{}{long}", aside.name.trim_end_matches('.')))
        };
        self.aside.iter().map(line).collect()
    }

    /// Somebody stops what he does on the side.
    pub fn stopped(&mut self, id: &str) {
        self.life.notice();
        self.said.push(Said::Event(json!({ "event": "stopped", "id": id })));
    }

    /// The bubble as it stands now.
    fn shows(&self, speaks: bool) -> Option<Bubble> {
        let Talk { mode, mic, voice, phase, .. } = self.talk;
        let phase = match mode {
            Mode::Write if speaks => Phase::Speaking,
            Mode::Write => Phase::Listening,
            _ => phase,
        };
        let composer = Composer { mode, phase, mic, voice };
        let bubble = Bubble { draft: self.draft.clone(), drafted: self.drafted, composer, asides: self.asides(), ..Bubble::default() };
        if let Some(Open { id, wanted, .. }) = self.open {
            let Exchange { mine, text, thinks, .. } = &self.exchange;
            return Some(Bubble { id, mine: mine.clone(), text: text.clone(), thinks: *thinks, hint: Some(self.hint.clone()), wanted, ..bubble });
        }
        let Ask { id, text, buttons, hint, .. } = self.asks.first()?;
        Some(Bubble { id: *id, text: text.clone(), buttons: buttons.clone(), hint: hint.clone(), ..bubble })
    }

    // ---- his voice

    /// Another piece of what he says aloud, `rate` samples a second. Nobody hears him in the middle of a call.
    pub fn speaks(&mut self, rate: u32, samples: &[u8]) {
        // Out of sight he reads nothing aloud: an app may fill the screen. In a talk he goes on.
        if self.away || self.covered > DOUBTS && self.talk.mode != Mode::Talk && !self.sound.plays() || !(8_000..=48_000).contains(&rate) {
            return;
        }
        if self.talk.mode == Mode::Talk && !self.talk.voice {
            return;
        }
        // While somebody talks with him or dictates it is he who has the microphone.
        if !self.talk.is_on() && !self.sound.plays() && self.sound.is_recorded() {
            self.said.push(Said::Event(json!({ "event": "hushed" })));
            return;
        }
        self.sound.play(rate, samples);
    }

    /// Stops what he says, and tells the plugin that nothing more of it is wanted; whether he was saying something.
    fn falls_silent(&mut self) -> bool {
        let spoke = self.sound.plays();
        self.sound.hush();
        if spoke {
            self.said.push(Said::Event(json!({ "event": "hushed" })));
        }
        spoke
    }

    // ---- talking and dictating

    /// The light at him: only while his bubble, which has one too, is closed.
    fn light(&self) -> Option<Light> {
        let Talk { mode, mic, voice, phase, .. } = self.talk;
        let is_closed = self.open.is_none() && self.asks.is_empty();
        (self.talk.is_on() && is_closed).then_some(Light { phase, mic, voice: voice || mode == Mode::Dictate })
    }

    /// Where the light goes, and how large it is there: beside his head, on his screen.
    pub fn light_at(&self, light: Light, world: &World) -> Rect {
        let (body, middle) = (self.life.body(), self.life.middle());
        let (screen, unit) = world.screen(middle).map_or((body, 1.0), |s| (s.work, s.unit));
        let (width, height) = (light.size().0 * unit, light.size().1 * unit);
        let right = body.right() + 2.0 * unit;
        let x = if right + width <= screen.right() { right } else { body.x - 2.0 * unit - width };
        Rect { x, y: body.y.max(screen.y), width, height }
    }

    /// Somebody pressed a button of the composer, or the key for the microphone: it is done at once, and the plugin hears of it.
    pub fn pressed(&mut self, button: Button) {
        let Talk { can, mode, mic, voice, .. } = self.talk;
        // Whoever uses it has it open.
        if let Some(open) = &mut self.open {
            (open.wanted, open.until) = (true, None);
        }
        match (button, mode) {
            (Button::Send, _) => return self.typed(&self.draft.clone()),
            // As in the page: while he speaks it stops only that.
            (Button::Talk, _) if self.sound.plays() => {
                self.falls_silent();
                return;
            }
            // Without speech here nothing begins and no microphone opens: the plugin hears of the wish, and says what is missing.
            (Button::Talk | Button::Dictate, Mode::Write) if !can => {
                let mode = if matches!(button, Button::Talk) { "talk" } else { "dictate" };
                return self.said.push(Said::Event(json!({ "event": "talk", "mode": mode, "mic": true, "voice": true })));
            }
            (Button::Talk, Mode::Write) => self.begins(Mode::Talk),
            (Button::Dictate, Mode::Write) => self.begins(Mode::Dictate),
            (Button::Talk, Mode::Talk) | (Button::Dictate, Mode::Dictate) => return self.end_talk(),
            (Button::Mic, Mode::Talk | Mode::Dictate) => self.talk.mic = !mic,
            (Button::Voice, Mode::Talk) => self.talk.voice = !voice,
            _ => return,
        }
        self.talks();
        self.tell_talk();
    }

    fn begins(&mut self, mode: Mode) {
        self.talk = Talk { mode, mic: true, voice: true, phase: Phase::Starting, ..self.talk };
    }

    /// The key that mutes the microphone while it is used; the system listens for it only then.
    pub fn key(&self) -> Option<char> {
        self.talk.key.filter(|_| self.talk.is_on())
    }

    fn end_talk(&mut self) {
        if self.talk.is_on() {
            self.talk = Talk { can: self.talk.can, key: self.talk.key, ..Talk::default() };
            self.unsure = 0;
            self.talks();
            self.sound.hush();
            self.tell_talk();
        }
    }

    /// Has the sound follow what was set.
    fn talks(&mut self) {
        self.sound.listen(self.talk.is_on() && self.talk.mic);
        if self.talk.mode == Mode::Talk && !self.talk.voice {
            self.sound.hush();
        }
    }

    fn tell_talk(&mut self) {
        let Talk { mode, mic, voice, .. } = self.talk;
        self.said.push(Said::Event(json!({ "event": "talk", "mode": format!("{mode:?}").to_lowercase(), "mic": mic, "voice": voice })));
    }

    /// Dictated words go to the end of what stands in the field.
    fn dictated(&mut self, text: &str, done: bool) {
        let sure = self.draft.len() - self.unsure;
        let mut draft = self.draft[..sure].trim_end().to_string();
        let before = draft.len();
        let text = text.trim();
        if !text.is_empty() && before > 0 {
            draft.push(' ');
        }
        draft.push_str(text);
        // The next words come after these; the space belongs to them.
        let unsure = if done { 0 } else { draft.len() - before };
        self.fill(draft);
        self.unsure = unsure;
    }

    /// Says when it is another way with the microphone.
    fn tell_mic(&mut self) {
        let mic = self.sound.mic();
        if std::mem::replace(&mut self.mic, mic) != mic {
            self.said.push(Said::Event(json!({ "event": "mic", "is": format!("{mic:?}").to_lowercase() })));
        }
    }

    // ---- the plugin

    /// Message `body` as request `id`.
    pub fn asked(&mut self, id: u32, body: &[u8], world: &World) {
        match serde_json::from_slice(body) {
            Ok(request) => {
                if let Some(answer) = self.does(id, request, world) {
                    self.said.push(Said::Answer(id, answer));
                }
            }
            Err(error) => self.said.push(Said::Failure(id, "bad_request", error.to_string())),
        }
    }

    /// Does it; none: its answer comes later, or was a failure.
    fn does(&mut self, id: u32, request: Request, world: &World) -> Option<Value> {
        match request {
            Request::Ping => {}
            Request::Look => {
                let on = self.window().and_then(|id| world.window(id)).map(about);
                let windows: Vec<Value> = world.windows.iter().map(about).collect();
                return Some(json!({ "on": on, "windows": windows, "hidden": self.is_hidden(world) }));
            }
            Request::Say { text, hint } => {
                self.hint = hint;
                self.life.notice();
                let seconds = reading(&text);
                self.exchange = Exchange { mine: String::new(), text, thinks: false, at: self.life.time };
                self.opens(false, Some(seconds));
            }
            Request::Show { mine, text, thinks, open } => {
                self.life.notice();
                let seconds = reading(&text);
                self.exchange = Exchange { mine, text, thinks, at: self.life.time };
                if open {
                    self.opens(false, Some(seconds));
                }
            }
            Request::Ask { ask, text, buttons, hint } => {
                self.life.notice();
                self.life.wave();
                self.last += 1;
                self.asks.retain(|other| other.ask != ask);
                self.asks.push(Ask { ask, id: self.last, text, hint: buttons.is_empty().then_some(hint), buttons });
            }
            Request::Unask { ask } => self.asks.retain(|other| other.ask != ask),
            Request::Go { .. } if self.is_hidden(world) => {
                self.said.push(hidden(id));
                return None;
            }
            Request::Go { window } => {
                let Some(found) = world.find(&window) else {
                    self.said.push(Said::Failure(id, "no_window", format!("there is no window {window:?} to be seen")));
                    return None;
                };
                if !self.life.go(found.id, world, true) {
                    self.said.push(Said::Failure(id, "covered", format!("{} is covered: there is no place to stand on it", found.app)));
                    return None;
                }
                self.going.push((id, found.id));
                return None;
            }
            Request::Mood { mood, seconds } => self.life.feel(mood, seconds.clamp(1.0, 600.0)),
            Request::Wear { look, size } => match afford(&look) {
                Ok(mut worn) => {
                    worn.pose_now(&self.figure);
                    self.worn = Some(worn);
                    self.mind.rest(self.life.time);
                    self.life.size = size.clamp(SIZES.0, SIZES.1);
                    self.life.notice();
                    self.drawn = 0.0;
                }
                Err(error) => {
                    self.said.push(Said::Failure(id, "bad_look", error));
                    return None;
                }
            },
            Request::Hush => self.sound.hush(),
            Request::Talk { mode, .. } if mode != Mode::Write && world.away => {
                self.said.push(hidden(id));
                return None;
            }
            Request::Talk { can, mode, mic, voice, key } => {
                let key = Some(key.to_ascii_uppercase()).filter(char::is_ascii_uppercase);
                let on = mode != Mode::Write;
                let phase = if self.talk.mode == mode { self.talk.phase } else { Phase::Starting };
                self.talk = Talk { can, mode, mic: on && mic, voice: on && voice, phase, key };
                self.talks();
            }
            Request::Phase { phase } => self.talk.phase = phase,
            Request::Dictated { text, done } => self.dictated(&text, done),
            Request::Looks { on } => self.looks = on,
            Request::Aside { now, ended } => {
                let time = self.life.time;
                self.aside_told = self.clock;
                self.aside = now.into_iter().map(|aside| { let since = time - aside.seconds; (aside, since) }).collect();
                if let Some(ended) = ended {
                    self.aside_ended = Some((ended, self.life.time));
                }
            }
            Request::Busy { on, work, answered } => {
                self.work = on.then_some(work);
                // Whatever came of it, no answer is on its way any more.
                self.exchange.thinks &= on;
                if self.looking.is_none() {
                    self.shows_work(self.work, answered);
                }
            }
        }
        Some(json!({}))
    }

    fn window(&self) -> Option<u64> {
        use crate::life::Place::{Cling, Top};
        match self.life.place {
            Top { window, .. } | Cling { window, .. } => Some(window),
            _ => None,
        }
    }

    /// What happened to him since the last frame.
    fn hear(&mut self, world: &World) {
        for news in self.life.news() {
            match news {
                News::Clicked => self.clicked(),
                News::Thrown => self.said.push(Said::Event(json!({ "event": "thrown" }))),
                News::Dropped { window } => {
                    if let (true, Some(frame)) = (self.looks, world.window(window).map(|w| w.frame)) {
                        let middle = self.life.middle();
                        self.looking = Some(Looking { window, at: point(middle.x - frame.x, middle.y - frame.y), since: self.life.time });
                        // One sees at once that he is at it.
                        self.shows_work(Some(Work::Read), false);
                    }
                }
                News::Arrived { window } => {
                    let answer = json!({ "on": world.window(window).map(about) });
                    self.settle(window, |id| Said::Answer(id, answer.clone()));
                }
                News::Lost { window } => self.settle(window, |id| Said::Failure(id, "lost", "the window went away, or somebody picked him up".into())),
            }
        }
    }

    /// Tells of the window he was set down on, once he stayed there.
    fn look(&mut self, world: &World) {
        let Some(Looking { window, at, since }) = self.looking else { return };
        let stays = self.life.time - since;
        let is_there = self.window() == Some(window);
        if matches!(self.life.place, Place::Held { .. }) || stays > SETTLES || world.window(window).is_none() {
            self.looking = None;
            self.shows_work(self.work, false);
        } else if is_there && stays > MEANT {
            self.looking = None;
            if let Some(found) = world.window(window) {
                let mut about = about(found);
                about["pid"] = json!(found.pid);
                about["at"] = json!([at.x.round(), at.y.round()]);
                self.said.push(Said::Event(json!({ "event": "dropped", "window": about })));
            }
        }
    }

    fn shows_work(&mut self, work: Option<Work>, glad: bool) {
        let time = self.life.time;
        self.own = match (work, self.own) {
            (Some(work), Some(own)) if own.over.is_none() => Some(Own { work, ..own }),
            (Some(work), _) => Some(Own { work, since: time, over: None }),
            (None, own) => own.map(|own| Own { over: own.over.or(Some(time)), ..own }),
        };
        self.life.busy = work.is_some();
        self.life.notice();
        if work.is_none_or(|work| work == Work::Wait) {
            self.life.stop_pacing();
        }
        let beats = self.worn.as_ref().map_or(&[][..], Worn::beats);
        self.mind.works(work, glad && self.life.lively, self.life.time, beats);
    }

    fn settle(&mut self, window: u64, how: impl Fn(u32) -> Said) {
        let (mine, rest) = self.going.iter().partition(|(_, to)| *to == window);
        self.going = rest;
        let mine: Vec<(u32, u64)> = mine;
        self.said.extend(mine.into_iter().map(|(id, _)| how(id)));
    }

    /// A click opens his bubble, or closes it. Nothing else begins or ends with it.
    fn clicked(&mut self) {
        self.said.push(Said::Event(json!({ "event": "clicked" })));
        if self.open.is_some() || !self.asks.is_empty() {
            return self.closed();
        }
        if !self.talk.is_on() && !self.exchange.thinks && self.life.time - self.exchange.at > OLD {
            self.exchange = Exchange::default();
        }
        self.opens(true, None);
    }
}

/// As long as it takes to read, and then some, in seconds.
fn reading(text: &str) -> f32 {
    (text.chars().count() as f32 * 0.085).clamp(6.0, 60.0)
}

/// Why he goes nowhere: nobody would see it, and out of sight his time stands still.
fn hidden(id: u32) -> Said {
    Said::Failure(id, "hidden", "he can't be seen now: the screen is locked or off, or an app fills it".into())
}

fn about(window: &Window) -> Value {
    let Rect { x, y, width, height } = window.frame;
    let frame = [x, y, width, height].map(f32::round);
    json!({ "window": window.id, "app": window.app, "title": window.title, "frame": frame })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aside::Shown;
    use crate::figure::Doing;
    use crate::sound::Silent;
    use crate::life::{Act, HEIGHT, STEP};
    use crate::world::{Screen, rect};

    fn desk() -> World {
        World {
            screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 25.0, 1440.0, 835.0), unit: 1.0 }],
            windows: vec![Window { id: 5, app: "Notes".into(), title: "Shopping".into(), frame: rect(200.0, 400.0, 500.0, 300.0), pid: 7 }],
            pointer: point(-900.0, 0.0),
            hidden: false,
            away: false,
            still: false,
        }
    }

    fn ask(app: &mut App, id: u32, body: Value, world: &World) {
        app.asked(id, body.to_string().as_bytes(), world);
    }

    /// Lives for `seconds` as a system would: a frame when the last one said, how many were drawn, and what he said.
    fn run(app: &mut App, seconds: f32, world: &World) -> (usize, Vec<Said>) {
        let (mut left, mut drawn, mut said) = (seconds, 0, Vec::new());
        let mut wait = 0.0;
        while left > 0.0 {
            let frame = app.frame(wait, world);
            drawn += usize::from(frame.clay.is_some());
            wait = frame.next;
            left -= wait;
            said.extend(app.said());
        }
        (drawn, said)
    }

    fn settled(world: &World) -> App {
        let mut app = App::new(3, Box::new(Silent));
        ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": 1 }), world);
        assert_eq!(app.said(), [Said::Answer(0, json!({}))]);
        run(&mut app, 3.0, world);
        app
    }

    /// A look of the logo and two eyes.
    fn plain() -> Value {
        let eye = |x: f32| json!({ "at": [x, 40, 78] });
        json!({
            "colours": { "red": "#ee9088", "blue": "#4f98c1", "yellow": "#eebd5c", "white": "#efece6", "ink": "#34343c" },
            "blocks": { "red": { "colour": "red" }, "blue": { "colour": "blue" }, "yellow": { "colour": "yellow" } },
            "eyes": { "left": eye(120.0), "right": eye(300.0) },
        })
    }

    #[test]
    fn without_a_look_he_is_not_seen_and_a_wrong_one_is_told() {
        let world = desk();
        let mut app = App::new(1, Box::new(Silent));
        assert!(app.frame(0.0, &world).at.is_none());
        ask(&mut app, 1, json!({ "do": "wear", "look": { "eyes": { "left": { "pupil": 7 } } }, "size": 1 }), &world);
        assert_eq!(app.said(), [Said::Failure(1, "bad_look", "eyes.left.pupil is 7, it goes from 0.05 to 0.95".into())]);
        assert!(app.frame(0.0, &world).at.is_none());
    }

    #[test]
    fn another_size_a_sharper_screen_or_a_lost_picture_brings_a_picture_at_once() {
        let mut world = desk();
        let mut app = settled(&world);
        assert!(app.frame(0.0, &world).clay.is_none());
        world.screens[0].unit = 1.5;
        let frame = app.frame(STEP, &world);
        assert!(frame.unit == 1.5 && frame.clay.is_some());
        assert!(app.frame(0.0, &world).clay.is_none());
        app.redraw();
        assert!(app.frame(0.0, &world).clay.is_some());
    }

    #[test]
    fn he_is_drawn_twelve_times_a_second_while_he_walks_and_glides_in_between() {
        let world = desk();
        let mut app = settled(&world);
        app.life.act = crate::life::Act::Walk { to: app.life.feet.x - 300.0 };
        run(&mut app, 0.5, &world);
        let mut frames = 0;
        let mut pictures = 0;
        for _ in 0..60 {
            let frame = app.frame(STEP, &world);
            frames += usize::from(frame.next <= STEP);
            pictures += usize::from(frame.clay.is_some());
        }
        assert!(frames > 50 && (11..=13).contains(&pictures), "{frames} frames, {pictures} pictures");
    }

    fn click(app: &mut App, world: &World) -> Vec<Said> {
        let at = app.life.middle();
        app.press(at);
        app.release(world);
        run(app, STEP, world).1
    }

    #[test]
    fn he_says_something_and_it_goes_by_itself() {
        let world = desk();
        let mut app = settled(&world);
        ask(&mut app, 1, json!({ "do": "say", "text": "Hello.", "hint": "Reply…" }), &world);
        let (_, said) = run(&mut app, 1.0, &world);
        assert_eq!(said, [Said::Answer(1, json!({}))]);
        assert_eq!(app.frame(0.0, &world).bubble.unwrap().text, "Hello.");
        app.keep(true);
        run(&mut app, 20.0, &world);
        assert!(app.frame(0.0, &world).bubble.is_some(), "it went while somebody read it");
        app.keep(false);
        run(&mut app, 10.0, &world);
        assert!(app.frame(0.0, &world).bubble.is_none());
    }

    #[test]
    fn a_question_stands_until_it_is_answered_also_under_other_words() {
        let world = desk();
        let mut app = settled(&world);
        ask(&mut app, 1, json!({ "do": "ask", "ask": "q1", "text": "Tea?", "buttons": ["Yes", "No"], "hint": "" }), &world);
        ask(&mut app, 2, json!({ "do": "say", "text": "By the way.", "hint": "" }), &world);
        run(&mut app, 1.0, &world);
        assert_eq!(app.frame(0.0, &world).bubble.unwrap().text, "By the way.");
        run(&mut app, 60.0, &world);
        assert_eq!(app.frame(0.0, &world).bubble.unwrap().text, "Tea?");
        app.chosen(1);
        assert_eq!(app.said(), [Said::Event(json!({ "event": "answered", "ask": "q1", "button": "No" }))]);
        assert!(app.frame(0.0, &world).bubble.is_none());
    }

    #[test]
    fn a_question_taken_back_goes_and_a_closed_one_is_said() {
        let world = desk();
        let mut app = settled(&world);
        for ask_id in ["q1", "q2"] {
            ask(&mut app, 1, json!({ "do": "ask", "ask": ask_id, "text": ask_id, "buttons": [], "hint": "…" }), &world);
        }
        ask(&mut app, 2, json!({ "do": "unask", "ask": "q1" }), &world);
        app.said();
        assert_eq!(app.frame(0.0, &world).bubble.unwrap().text, "q2");
        app.closed();
        assert_eq!(app.said(), [Said::Event(json!({ "event": "answered", "ask": "q2", "closed": true }))]);
    }

    #[test]
    fn a_click_opens_a_field_and_what_is_written_there_is_told() {
        let world = desk();
        let mut app = settled(&world);
        assert_eq!(click(&mut app, &world), [Said::Event(json!({ "event": "clicked" }))]);
        let bubble = app.frame(0.0, &world).bubble.unwrap().clone();
        assert!(bubble.wanted && bubble.text.is_empty() && bubble.hint.is_some());
        app.typed("  ");
        app.wrote("what");
        app.typed(" what now? ");
        assert_eq!(app.said(), [Said::Event(json!({ "event": "said", "text": "what now?" }))]);
        let id = bubble.id;
        let bubble = app.frame(0.0, &world).bubble.unwrap().clone();
        assert_eq!((bubble.id, bubble.mine.as_str(), bubble.thinks, bubble.draft.as_str()), (id, "what now?", true, ""), "it stays for the answer");
        ask(&mut app, 1, json!({ "do": "show", "mine": "what now?", "text": "Tea.", "thinks": false, "open": true }), &world);
        run(&mut app, 120.0, &world);
        assert_eq!(app.frame(0.0, &world).bubble.map(|b| (b.id, b.text.as_str())), Some((id, "Tea.")), "opened by hand it stays");
        app.wrote("and");
        click(&mut app, &world);
        assert!(app.frame(0.0, &world).bubble.is_none(), "the next click closes it");
        click(&mut app, &world);
        assert_eq!(app.frame(0.0, &world).bubble.map(|b| (b.text.as_str(), b.draft.as_str())), Some(("Tea.", "and")), "nothing of it is lost");
    }

    #[test]
    fn going_to_a_window_answers_on_arrival_or_says_why_not() {
        let world = desk();
        let mut app = settled(&world);
        ask(&mut app, 4, json!({ "do": "go", "window": "notes" }), &world);
        assert_eq!(app.said(), []);
        let (_, said) = run(&mut app, 4.0, &world);
        let window = json!({ "window": 5, "app": "Notes", "title": "Shopping", "frame": [200.0, 400.0, 500.0, 300.0] });
        assert_eq!(said, [Said::Answer(4, json!({ "on": window }))]);
        ask(&mut app, 5, json!({ "do": "go", "window": "Photoshop" }), &world);
        assert!(matches!(&app.said()[..], [Said::Failure(5, "no_window", _)]));
        ask(&mut app, 6, json!({ "do": "sing" }), &world);
        assert!(matches!(&app.said()[..], [Said::Failure(6, "bad_request", _)]));
    }

    #[test]
    fn he_looks_at_the_window_he_is_set_down_on_and_tells_of_it_once_he_stays() {
        let mut world = desk();
        let mut app = settled(&world);
        let put = |app: &mut App, world: &mut World, to: Point| {
            let from = app.life.middle();
            app.press(from);
            for i in 1..=30 {
                let part = i as f32 / 30.0;
                world.pointer = point(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part);
                app.drag(world.pointer);
                app.frame(STEP, world);
            }
            for _ in 0..20 {
                app.drag(to);
                app.frame(STEP, world);
            }
            app.said();
            app.release(world);
        };
        let on = point(450.0, 560.0);
        put(&mut app, &mut world, on);
        run(&mut app, 4.0, &world);
        assert_eq!(app.work(), None, "switched off he doesn't look");
        ask(&mut app, 1, json!({ "do": "looks", "on": true }), &world);
        put(&mut app, &mut world, point(1300.0, 300.0));
        put(&mut app, &mut world, on);
        let (_, said) = run(&mut app, 0.6, &world);
        assert_eq!((app.work().as_deref(), said), (Some("read"), vec![]), "one sees it at once");
        put(&mut app, &mut world, point(1300.0, 300.0));
        let (_, said) = run(&mut app, 3.0, &world);
        assert!(!said.iter().any(|s| matches!(s, Said::Event(e) if e["event"] == "dropped")), "carried on, nobody meant it");
        assert_eq!(app.work(), None);
        put(&mut app, &mut world, on);
        let (_, said) = run(&mut app, 3.0, &world);
        let told: Vec<&Value> = said.iter().filter_map(|s| if let Said::Event(e) = s { Some(e) } else { None }).filter(|e| e["event"] == "dropped").collect();
        assert_eq!(told.len(), 1);
        let window = &told[0]["window"];
        assert_eq!((&window["window"], &window["pid"], window["at"][0].as_f64().unwrap().round()), (&json!(5), &json!(7), 250.0));
        assert_eq!(app.work().as_deref(), Some("read"), "until the plugin says what comes of it");
        ask(&mut app, 2, json!({ "do": "busy", "on": false }), &world);
        assert_eq!(app.work(), None);
    }

    #[test]
    fn hidden_on_his_way_he_says_so() {
        let mut world = desk();
        let mut app = settled(&world);
        ask(&mut app, 4, json!({ "do": "go", "window": "notes" }), &world);
        app.frame(STEP, &world);
        world.hidden = true;
        assert!(matches!(&run(&mut app, 1.0, &world).1[..], [Said::Failure(4, "hidden", _)]));
        world.hidden = false;
        assert_eq!(run(&mut app, 3.0, &world).1, [], "and doesn't set off again by himself");
    }

    #[test]
    fn at_rest_he_is_hardly_drawn_and_asleep_or_hidden_not_at_all() {
        let mut world = desk();
        world.windows.clear();
        let mut app = settled(&world);
        app.life.act = crate::life::Act::Sit { until: 1e9 };
        app.life.feel(crate::wire::Mood::Calm, 0.0);
        run(&mut app, 2.0, &world);
        let (drawn, _) = run(&mut app, 60.0, &world);
        assert!(drawn < 60 * 4, "{drawn} pictures in a minute at rest");
        app.life.act = crate::life::Act::Sleep;
        run(&mut app, 3.0, &world);
        assert_eq!(run(&mut app, 60.0, &world).0, 0);
        world.hidden = true;
        app.life.notice();
        ask(&mut app, 9, json!({ "do": "go", "window": "x" }), &world);
        assert!(matches!(&app.said()[..], [Said::Failure(9, "hidden", _)]));
        let frame = app.frame(1.0, &world);
        assert!(frame.at.is_none() && frame.next >= 1.0);
        world.hidden = false;
        assert!(app.frame(1.0, &world).clay.is_some(), "seen again, he is drawn again");
    }

    /// A Mac around him: it says he can't be seen when his window touches no screen (its occlusion state), or `covered`.
    struct Mac {
        world: World,
        covered: bool,
        window: Point,
        unit: f32,
        /// How long he asked it to wait for the next frame.
        waits: f32,
    }

    impl Mac {
        fn new(world: World, app: &mut App) -> Mac {
            let frame = app.frame(0.0, &world);
            Mac { window: frame.at.unwrap(), unit: frame.unit, waits: STEP, covered: false, world }
        }

        fn frame(&mut self, app: &mut App) -> f32 {
            let side = CANVAS * self.unit;
            let him = rect(self.window.x, self.window.y, side, side);
            let touches = |s: &Screen| him.x < s.frame.right() && him.right() > s.frame.x && him.y < s.frame.bottom() && him.bottom() > s.frame.y;
            self.world.hidden = self.covered || !self.world.screens.iter().any(touches);
            let frame = app.frame(self.waits, &self.world);
            (self.window, self.unit, self.waits) = (frame.at.unwrap_or(self.window), frame.unit, frame.next.max(STEP));
            self.waits
        }

        /// Whether his middle is on a screen.
        fn sees(&self, app: &App) -> bool {
            self.world.screens.iter().any(|s| s.frame.holds(app.life.middle()))
        }

        /// The longest he was out of sight in the next `seconds`, by the clock.
        fn longest_away(&mut self, app: &mut App, seconds: f32) -> f32 {
            let (mut clock, mut away, mut longest) = (0.0, 0.0, 0.0_f32);
            while clock < seconds {
                let waits = self.frame(app);
                clock += waits;
                away = if self.sees(app) { 0.0 } else { away + waits };
                longest = longest.max(away);
                // Landed where he is seen, the rest is another story.
                if away == 0.0 && clock > 0.5 && app.life.stands() {
                    break;
                }
            }
            longest
        }
    }

    fn screen(x: f32, y: f32, width: f32, height: f32) -> Screen {
        Screen { frame: rect(x, y, width, height), work: rect(x, y + 25.0, width, height - 65.0), unit: 1.0 }
    }

    #[test]
    fn thrown_anywhere_he_is_back_in_sight_within_two_seconds() {
        let one = vec![screen(0.0, 0.0, 1728.0, 1117.0)];
        let beside = vec![screen(0.0, 0.0, 1728.0, 1117.0), screen(1728.0, -300.0, 2560.0, 1440.0)];
        let above = vec![screen(0.0, 0.0, 1728.0, 1117.0), screen(400.0, -900.0, 1440.0, 900.0), screen(-1200.0, 500.0, 1200.0, 900.0)];
        for (which, screens) in [one, beside, above].into_iter().enumerate() {
            for size in [0.6, 1.0, 2.0] {
                for speed in [800.0, 3200.0, 20000.0] {
                    for (turn, across) in (0..16).flat_map(|turn| [0.06, 0.6, 0.94].map(|across| (turn, across))) {
                        for home in 0..screens.len() {
                            let mut app = App::new(3, Box::new(Silent));
                            let world = World { screens: screens.clone(), ..World::default() };
                            ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": size }), &world);
                            let mut mac = Mac::new(world, &mut app);
                            // From close to the top of a screen, by a hand that lets go this fast.
                            let frame = screens[home].frame;
                            app.life.feet = point(frame.x + frame.width * across, frame.y + 200.0 * size);
                            mac.frame(&mut app);
                            let at = app.life.middle();
                            app.press(at);
                            let (s, c) = (turn as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
                            for i in 1..=5 {
                                let far = speed * STEP * i as f32;
                                app.drag(point(at.x + c * far, at.y + s * far));
                                mac.frame(&mut app);
                            }
                            app.release(&mac.world);
                            let away = mac.longest_away(&mut app, 6.0);
                            assert!(away <= 2.0 && mac.sees(&app), "screens {which}, from {home}, at {across}, size {size}, {speed} a second towards {turn}/16: away for {away} s, now at {:?}", app.life.middle());
                        }
                    }
                }
            }
        }
    }

    /// How much of his body, turned as he is, is on a screen: of a hundred places all over it.
    fn in_sight(app: &App, world: &World) -> f32 {
        let (middle, unit) = (app.life.middle(), app.life.unit);
        let (sin, cos) = app.life.angle.sin_cos();
        let seen = (0..100).filter(|i| {
            let (x, y) = (((i % 10) as f32 / 9.0 - 0.5) * HEIGHT * 0.92 * unit, ((i / 10) as f32 / 9.0 - 0.55) * HEIGHT * unit);
            let at = point(middle.x + x * cos - y * sin, middle.y + x * sin + y * cos);
            world.screens.iter().any(|s| s.frame.holds(at))
        });
        seen.count() as f32 / 100.0
    }

    #[test]
    fn thrown_anywhere_he_bounces_off_the_edges_and_is_always_in_sight() {
        let one = vec![screen(0.0, 0.0, 1728.0, 1117.0)];
        let small = vec![screen(0.0, 0.0, 1024.0, 640.0)];
        let beside = vec![screen(0.0, 0.0, 1728.0, 1117.0), screen(1728.0, -300.0, 2560.0, 1440.0)];
        let above = vec![screen(0.0, 0.0, 1728.0, 1117.0), screen(400.0, -900.0, 1440.0, 900.0), screen(-1200.0, 500.0, 1200.0, 900.0)];
        let mut flew_up = 0;
        for (which, screens) in [one, small, beside, above].into_iter().enumerate() {
            for size in [0.6, 1.0, 2.0] {
                for speed in [1600.0, 20000.0] {
                    for (turn, across, down) in (0..12).flat_map(|turn| [(0.1, 0.3), (0.5, 0.9), (0.9, 0.3)].map(|(x, y)| (turn, x, y))) {
                        for home in 0..screens.len() {
                            let mut app = App::new(3, Box::new(Silent));
                            let world = World { screens: screens.clone(), ..World::default() };
                            ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": size }), &world);
                            app.frame(0.0, &world);
                            let frame = screens[home].frame;
                            app.life.feet = point(frame.x + frame.width * across, frame.y + (frame.height * down).max(200.0 * size));
                            app.frame(STEP, &world);
                            let at = app.life.middle();
                            app.press(at);
                            let (s, c) = (turn as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                            for i in 1..=5 {
                                // No hand leaves the screens.
                                let (x, y) = (at.x + c * speed * STEP * i as f32, at.y + s * speed * STEP * i as f32);
                                app.drag(point(x.clamp(frame.x, frame.right() - 1.0), y.clamp(frame.y, frame.bottom() - 1.0)));
                                app.frame(STEP, &world);
                            }
                            app.release(&world);
                            let (mut short, mut worst, mut clock) = (0, 0, 0.0);
                            while clock < 8.0 && !(clock > 0.3 && app.life.stands()) {
                                app.frame(STEP, &world);
                                clock += STEP;
                                short = if in_sight(&app, &world) < 0.8 { short + 1 } else { 0 };
                                worst = worst.max(short);
                                flew_up += usize::from(app.life.middle().y < 0.0);
                            }
                            let said = format!("screens {which}, from {home} at {across}, size {size}, {speed} a second towards {turn}/12: {worst} pictures, now at {:?}", app.life.middle());
                            // Over a corner between two screens of different height he may be cut for a moment.
                            assert!(worst <= if screens.len() == 1 { 0 } else { 8 }, "out of sight, {said}");
                            assert!(app.life.stands(), "he never came down, {said}");
                        }
                    }
                }
            }
        }
        assert!(flew_up > 100, "into a screen above he flies on");
    }

    #[test]
    fn against_the_top_he_bumps_squashes_and_comes_down_dizzy() {
        let world = World { screens: vec![screen(0.0, 0.0, 1728.0, 1117.0)], ..World::default() };
        let mut app = App::new(3, Box::new(Silent));
        ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": 1 }), &world);
        run(&mut app, 4.0, &world);
        let at = app.life.middle();
        app.press(at);
        for i in 1..=5 {
            app.drag(point(at.x, at.y - 50.0 * i as f32));
            app.frame(STEP, &world);
        }
        app.release(&world);
        let (mut highest, mut squashed, mut bounced) = (f32::MAX, 0.0_f32, 0.0_f32);
        for _ in 0..240 {
            app.frame(STEP, &world);
            if app.life.feet.y < highest {
                highest = app.life.feet.y;
            }
            squashed = squashed.max(app.life.squash);
            bounced = bounced.max(if app.life.feet.y < 300.0 { app.life.speed.y } else { 0.0 });
            if app.life.stands() {
                break;
            }
        }
        assert!((105.0..130.0).contains(&highest), "his feet were at {highest}: his head just below the menu bar");
        assert!(squashed > 0.05 && bounced > 400.0, "squashed {squashed}, {bounced} a second back");
        run(&mut app, 0.3, &world);
        assert_eq!(app.life.act, Act::Dizzy { until: if let Act::Dizzy { until } = app.life.act { until } else { 0.0 } });
    }

    #[test]
    fn a_display_taken_away_while_he_is_on_it_or_above_it_brings_him_to_another() {
        for high in [-400.0, 300.0, 860.0] {
            let mut app = App::new(3, Box::new(Silent));
            let world = World { screens: vec![screen(0.0, 0.0, 1440.0, 900.0), screen(1440.0, 0.0, 1440.0, 900.0)], ..World::default() };
            ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": 1 }), &world);
            run(&mut app, 3.0, &world);
            let mut mac = Mac::new(world, &mut app);
            app.life.feet = point(2200.0, high);
            mac.frame(&mut app);
            mac.world.screens.pop();
            let away = mac.longest_away(&mut app, 6.0);
            assert!(away <= 2.0 && mac.sees(&app), "from {high}: away for {away} s, now at {:?}", app.life.middle());
        }
    }

    /// Hears everything, for as long as it lasts by his clock.
    #[derive(Default)]
    struct Heard {
        pieces: usize,
        plays: bool,
        recorded: bool,
    }

    impl Sound for std::rc::Rc<std::cell::RefCell<Heard>> {
        fn play(&mut self, _: u32, _: &[u8]) {
            let mut heard = self.borrow_mut();
            (heard.pieces, heard.plays) = (heard.pieces + 1, true);
        }
        fn hush(&mut self) {
            self.borrow_mut().plays = false;
        }
        fn plays(&self) -> bool {
            self.borrow().plays
        }
        fn tick(&mut self) {}
        fn is_recorded(&self) -> bool {
            self.borrow().recorded
        }
    }

    #[test]
    fn the_light_or_a_lock_stops_what_he_says_and_in_a_call_he_says_nothing() {
        let mut world = desk();
        world.windows.clear();
        let heard = std::rc::Rc::<std::cell::RefCell<Heard>>::default();
        let mut app = App::new(3, Box::new(heard.clone()));
        ask(&mut app, 0, json!({ "do": "wear", "look": plain(), "size": 1 }), &world);
        run(&mut app, 3.0, &world);
        app.said();
        ask(&mut app, 1, json!({ "do": "say", "text": "Hello.", "hint": "" }), &world);
        app.speaks(24_000, &[0; 480]);
        app.said();
        run(&mut app, 20.0, &world);
        assert!(app.frame(0.0, &world).bubble.is_some(), "what he says stays as long as he says it");
        let hushed = Said::Event(json!({ "event": "hushed" }));
        assert_eq!(app.frame(0.0, &world).bubble.unwrap().composer.signs(false)[0].3, "Stop what he says");
        click(&mut app, &world);
        assert!(heard.borrow().plays && app.frame(0.0, &world).bubble.is_none(), "a click only closes the bubble");
        app.pressed(Button::Talk);
        assert_eq!((events(&mut app), heard.borrow().plays), (vec![json!({ "event": "hushed" })], false));
        app.speaks(24_000, &[0; 480]);
        world.hidden = true;
        assert_eq!(run(&mut app, 2.0, &world).1, [], "on another desktop he finishes what he says");
        world.away = true;
        assert_eq!(run(&mut app, 2.0, &world).1, [hushed.clone()]);
        app.speaks(24_000, &[0; 480]);
        assert!(!heard.borrow().plays, "nobody is there");
        world.away = false;
        run(&mut app, 2.0, &world);
        app.speaks(24_000, &[0; 480]);
        assert!(!heard.borrow().plays, "under an app that fills the screen he reads nothing aloud");
        world.hidden = false;
        run(&mut app, 1.0, &world);
        heard.borrow_mut().recorded = true;
        app.speaks(24_000, &[0; 480]);
        assert_eq!((app.said(), heard.borrow().pieces), (vec![hushed], 2), "somebody is in a call");
    }

    fn events(app: &mut App) -> Vec<Value> {
        app.said().into_iter().filter_map(|said| if let Said::Event(event) = said { Some(event) } else { None }).collect()
    }

    /// Turns on what `mode` says, as the plugin does.
    fn turn(app: &mut App, mode: &str, world: &World) {
        let on = mode != "write";
        ask(app, 90, json!({ "do": "talk", "can": true, "mode": mode, "mic": on, "voice": on, "key": "m" }), world);
    }

    #[test]
    fn a_talk_begins_and_ends_with_its_button_and_goes_on_while_the_bubble_is_closed() {
        let mut world = desk();
        let mut app = settled(&world);
        let signs = |app: &mut App, world: &World| -> Vec<Button> { app.frame(0.0, world).bubble.map(|b| b.composer.signs(false).iter().map(|sign| sign.0).collect()).unwrap_or_default() };
        click(&mut app, &world);
        assert_eq!(signs(&mut app, &world), [Button::Talk, Button::Dictate, Button::Send]);
        app.said();
        app.pressed(Button::Talk);
        assert_eq!(events(&mut app), [json!({ "event": "talk", "mode": "talk", "mic": true, "voice": true })], "there is no speech here: he asks");
        assert!(!app.talk.is_on(), "and nothing begins");
        turn(&mut app, "write", &world);
        assert_eq!(signs(&mut app, &world), [Button::Talk, Button::Dictate, Button::Send]);
        app.said();
        app.pressed(Button::Talk);
        assert_eq!(events(&mut app), [json!({ "event": "talk", "mode": "talk", "mic": true, "voice": true })]);
        assert_eq!(signs(&mut app, &world), [Button::Talk, Button::Voice, Button::Mic, Button::Send]);
        assert_eq!((app.light(), app.key()), (None, Some('M')), "the composer has one");

        click(&mut app, &world);
        ask(&mut app, 1, json!({ "do": "phase", "phase": "listening" }), &world);
        run(&mut app, 60.0, &world);
        let light = app.light().unwrap();
        assert_eq!((light, app.talk.mode), (Light { phase: Phase::Listening, mic: true, voice: true }, Mode::Talk), "a closed bubble ends nothing");
        let at = app.light_at(light, &world);
        assert!(world.screens[0].work.holds(point(at.x, at.y)) && at.x >= app.life.body().right());
        ask(&mut app, 2, json!({ "do": "show", "mine": "Tea?", "text": "Yes.", "thinks": false, "open": false }), &world);
        assert!(app.frame(0.0, &world).bubble.is_none(), "he says it");
        app.pressed(Button::Mic);
        assert!(!app.light().unwrap().mic, "the key works, and it shows");
        click(&mut app, &world);
        assert_eq!(app.frame(0.0, &world).bubble.map(|b| (b.mine.as_str(), b.text.as_str())), Some(("Tea?", "Yes.")));
        app.said();
        app.pressed(Button::Talk);
        assert_eq!(events(&mut app), [json!({ "event": "talk", "mode": "write", "mic": false, "voice": false })]);

        app.pressed(Button::Talk);
        app.said();
        (world.hidden, world.away) = (true, true);
        let (_, said) = run(&mut app, 2.0, &world);
        assert!(said.contains(&Said::Event(json!({ "event": "talk", "mode": "write", "mic": false, "voice": false }))), "locked, it ends");
        (world.hidden, world.away) = (false, false);
        run(&mut app, 2.0, &world);
        assert!(!app.talk.is_on(), "and never begins by itself");
    }

    #[test]
    fn hanging_under_a_full_window_he_shows_what_he_does_on_the_side_also_at_the_edge_and_it_costs_little() {
        let mut world = desk();
        world.windows = vec![Window { id: 1, frame: world.screens[0].work, ..world.windows[0].clone() }];
        let mut app = settled(&world);
        let left = world.screens[0].frame.x;
        // Talked with he doesn't tire of it.
        turn(&mut app, "talk", &world);
        ask(&mut app, 2, json!({ "do": "phase", "phase": "listening" }), &world);
        app.life.place = crate::life::Place::Cling { window: 1, at: point(45.0, 300.0) };
        run(&mut app, 1.0, &world);
        assert_eq!((app.figure.doing, app.figure.aside), (Doing::Cling, Shown::default()));
        ask(&mut app, 1, json!({ "do": "aside", "now": [{ "id": "7", "work": "read", "name": "Reading", "seconds": 0.0 }] }), &world);
        run(&mut app, 1.0, &world);
        let Figure { doing, aside, .. } = app.figure;
        assert_eq!((doing, aside.things[0], aside.at_it), (Doing::Cling, Some(Work::Read), 1.0));
        assert!((aside.off - (CANVAS / 2.0 - (app.life.feet.x - left))).abs() <= 1.0 && aside.off > 0.0, "{}", aside.off);
        ask(&mut app, 3, json!({ "do": "busy", "on": true, "work": "wait" }), &world);
        run(&mut app, 1.0, &world);
        assert_eq!((app.figure.doing, app.figure.aside.things), (Doing::Cling, [Some(Work::Wait), Some(Work::Read), None]), "the session's own, too");
        ask(&mut app, 4, json!({ "do": "busy", "on": false, "answered": true }), &world);
        run(&mut app, 1.0, &world);
        assert_eq!(app.figure.aside.things, [Some(Work::Read), None, None]);
        let (mut time, mut pictures) = (0.0, 0);
        while time < 60.0 {
            let frame = app.frame(0.0, &world);
            let next = frame.next.clamp(1.0 / 60.0, 1.0);
            time += next;
            pictures += usize::from(app.frame(next, &world).clay.is_some());
        }
        assert!((90..240).contains(&pictures), "{pictures} pictures in a minute");
    }

    #[test]
    fn what_he_does_on_the_side_stands_in_his_bubble_and_can_be_stopped() {
        let world = desk();
        let mut app = settled(&world);
        let aside = |id: &str, name: &str, seconds: f32| json!({ "id": id, "work": "read", "name": name, "seconds": seconds });
        ask(&mut app, 1, json!({ "do": "aside", "now": [aside("7", "Looking through your Downloads", 130.0), aside("8", "Counting.", 3.0)] }), &world);
        assert!(app.frame(0.0, &world).bubble.is_none(), "it doesn't open for that");
        assert_eq!(app.work(), None, "he is free");
        click(&mut app, &world);
        let lines = |app: &mut App| app.frame(0.0, &world).bubble.unwrap().asides.iter().map(|(_, line)| line.clone()).collect::<Vec<_>>();
        assert_eq!(lines(&mut app), ["Looking through your Downloads, 2 min", "Counting"]);
        run(&mut app, 60.0, &world);
        assert_eq!(lines(&mut app), ["Looking through your Downloads, 3 min", "Counting, 1 min"]);
        app.said();
        app.stopped("7");
        assert_eq!(events(&mut app), [json!({ "event": "stopped", "id": "7" })]);
        ask(&mut app, 2, json!({ "do": "aside", "now": [], "ended": "failed" }), &world);
        assert_eq!((lines(&mut app).len(), app.aside_ended.map(|(how, _)| how)), (0, Some(Ended::Failed)));
    }

    #[test]
    fn out_of_sight_a_talk_or_a_dictation_goes_on() {
        // What macOS tells in the order it does: his window is gone with the old desktop, for longer than he doubts it, and back with the
        // new one; then an app that fills the screen; then a display taken away.
        for mode in ["talk", "dictate"] {
            let mut world = desk();
            let mut app = settled(&world);
            turn(&mut app, mode, &world);
            ask(&mut app, 1, json!({ "do": "phase", "phase": "listening" }), &world);
            app.said();
            let windows = std::mem::take(&mut world.windows);
            for hidden in [0.2, 0.9, 30.0] {
                world.hidden = true;
                let (_, said) = run(&mut app, hidden, &world);
                assert_eq!(said, [], "{mode}, {hidden} s");
                assert_eq!(app.key(), Some('M'), "the key works");
                world.hidden = false;
                assert_eq!(run(&mut app, 1.0, &world).1, []);
                assert!(app.talk.is_on() && app.talk.mic && app.light().is_some(), "{mode}, {hidden} s");
            }
            world.windows = windows;
            world.hidden = true;
            run(&mut app, 2.0, &world);
            app.pressed(Button::Mic);
            assert_eq!(events(&mut app), [json!({ "event": "talk", "mode": mode, "mic": false, "voice": true })], "muted out of sight");
            app.pressed(Button::Mic);
            app.said();
            if mode == "talk" {
                ask(&mut app, 2, json!({ "do": "show", "mine": "Tea?", "text": "Yes.", "thinks": false, "open": false }), &world);
            } else {
                ask(&mut app, 2, json!({ "do": "dictated", "text": "Dear Steffi", "done": true }), &world);
                assert_eq!(app.draft, "Dear Steffi");
            }
            world.screens[0].frame.width = 1000.0;
            world.hidden = false;
            run(&mut app, 2.0, &world);
            assert!(app.talk.is_on());
            (world.hidden, world.away) = (true, true);
            app.frame(0.1, &world);
            assert!(!app.talk.is_on(), "locked, at once");
        }
    }

    #[test]
    fn dictated_words_go_into_the_field_also_while_the_bubble_is_closed() {
        let world = desk();
        let mut app = settled(&world);
        turn(&mut app, "dictate", &world);
        app.wrote("Dear Steffi,");
        let dictate = |app: &mut App, text: &str, done: bool| ask(app, 1, json!({ "do": "dictated", "text": text, "done": done }), &world);
        dictate(&mut app, "I am", false);
        dictate(&mut app, "I'm late", false);
        assert_eq!(app.draft, "Dear Steffi, I'm late");
        dictate(&mut app, "I'm late.", true);
        dictate(&mut app, "Sorry", false);
        dictate(&mut app, "", true);
        dictate(&mut app, "See you.", true);
        click(&mut app, &world);
        let bubble = app.frame(0.0, &world).bubble.unwrap().clone();
        assert_eq!((bubble.draft.as_str(), bubble.composer.mode), ("Dear Steffi, I'm late. See you.", Mode::Dictate));
        app.wrote("Dear Steffi, see you.");
        dictate(&mut app, "Yours", true);
        app.said();
        app.pressed(Button::Send);
        assert_eq!(events(&mut app), [json!({ "event": "said", "text": "Dear Steffi, see you. Yours" })]);
        assert_eq!((app.draft.as_str(), app.talk.mode), ("", Mode::Dictate), "it goes on");
    }

    #[test]
    fn locked_or_under_a_full_app_he_pauses_where_he_is() {
        let mut world = desk();
        world.windows.clear();
        let mut app = settled(&world);
        let mut mac = Mac::new(world, &mut app);
        mac.covered = true;
        while mac.frame(&mut app) < HIDDEN {}
        let (at, time) = (app.life.feet, app.life.time);
        for _ in 0..60 {
            assert!(mac.frame(&mut app) >= HIDDEN);
        }
        assert_eq!((app.life.feet, app.life.time), (at, time), "nothing of him goes on");
        mac.covered = false;
        mac.frame(&mut app);
        assert!(app.life.time > time);
    }

    /// The look above, with things to do while he thinks.
    fn thinker(world: &World) -> App {
        let mut look = plain();
        look["thinks"] = json!({
            "paces": { "lasts": [4, 4], "often": 5, "walks": 40 },
            "stares": { "lasts": [2, 2], "change": { "hold": { "gaze": [1, 0] } } },
            "aha": { "lasts": [1, 1], "only": true, "change": { "hold": { "hop": [40, 0.6] } } },
            "waits": { "lasts": [1, 1], "only": true },
        });
        let mut app = App::new(3, Box::new(Silent));
        ask(&mut app, 0, json!({ "do": "wear", "look": look, "size": 1 }), world);
        run(&mut app, 3.0, world);
        app.said();
        app
    }

    #[test]
    fn thinking_he_walks_to_and_fro_and_is_back_when_the_answer_comes() {
        let mut world = desk();
        world.windows.clear();
        let mut app = thinker(&world);
        let home = app.life.feet.x;
        ask(&mut app, 1, json!({ "do": "busy", "on": true }), &world);
        let (mut names, mut farthest) = (Vec::new(), 0.0_f32);
        for _ in 0..60 * 30 {
            app.frame(STEP, &world);
            farthest = farthest.max((app.life.feet.x - home).abs());
            let beat = app.beat().unwrap_or("").to_string();
            if names.last() != Some(&beat) {
                names.push(beat);
            }
            assert!(app.beat() != Some("stares") || (app.life.feet.x - home).abs() < 5.0, "he stands where he began");
        }
        assert_eq!(names[..3], ["", "paces", "stares"]);
        assert!((38.0..42.0).contains(&farthest), "{farthest}");
        ask(&mut app, 2, json!({ "do": "busy", "on": false, "answered": true }), &world);
        assert_eq!(app.beat(), Some("aha"));
        run(&mut app, 3.0, &world);
        assert!(app.beat().is_none() && !app.mind.is_on());
        assert!((app.life.feet.x - home).abs() < 60.0);
    }

    #[test]
    fn with_less_motion_he_only_has_the_face_of_it() {
        let mut world = desk();
        world.still = true;
        let mut app = thinker(&world);
        ask(&mut app, 1, json!({ "do": "busy", "on": true, "work": "read" }), &world);
        run(&mut app, 2.0, &world);
        let (drawn, _) = run(&mut app, 30.0, &world);
        assert!(drawn < 30 * 4, "{drawn} pictures in half a minute: he blinks and looks, no more");
        assert_eq!((app.beat(), app.figure.sign), (None, Some(Work::Read)));
        ask(&mut app, 2, json!({ "do": "busy", "on": false, "answered": true }), &world);
        assert!(app.beat().is_none());
    }

    #[test]
    fn waiting_for_a_yes_he_asks_now_and_then_and_costs_little() {
        let world = desk();
        let mut app = thinker(&world);
        ask(&mut app, 1, json!({ "do": "busy", "on": true, "work": "wait" }), &world);
        run(&mut app, 60.0, &world);
        assert_eq!(app.beat(), Some("waits"));
        let (drawn, _) = run(&mut app, 60.0, &world);
        assert!((10..240).contains(&drawn), "{drawn} pictures in a later minute");
    }

    #[test]
    fn picked_up_he_forgets_what_he_was_at_and_thinks_on_after() {
        let world = desk();
        let mut app = thinker(&world);
        ask(&mut app, 1, json!({ "do": "busy", "on": true }), &world);
        run(&mut app, 2.0, &world);
        assert_eq!(app.beat(), Some("paces"));
        let at = app.life.middle();
        app.press(at);
        app.drag(point(at.x + 60.0, at.y - 90.0));
        app.frame(STEP, &world);
        assert_eq!(app.beat(), None);
        app.release(&world);
        run(&mut app, 4.0, &world);
        assert!(app.beat().is_some());
    }

    /// A conversation with somebody who wears a look that moves in every mood, his voice in one's hand.
    fn talker(world: &World) -> (App, std::rc::Rc<std::cell::RefCell<Heard>>) {
        let heard = std::rc::Rc::<std::cell::RefCell<Heard>>::default();
        let mut app = App::new(3, Box::new(heard.clone()));
        let mut look = plain();
        look["blocks"]["red"]["voice"] = json!({ "turn": -8 });
        look["blocks"]["blue"]["moves"] = json!([{ "turn": 1, "every": 2 }]);
        look["thinks"] = json!({ "stares": { "lasts": [2, 2] } });
        ask(&mut app, 0, json!({ "do": "wear", "look": look, "size": 1 }), world);
        run(&mut app, 3.0, world);
        ask(&mut app, 1, json!({ "do": "talk", "can": true, "mode": "talk", "mic": true, "voice": true, "key": "m" }), world);
        run(&mut app, 1.0, world);
        (app, heard)
    }

    #[test]
    fn he_shows_who_speaks_and_that_comes_before_what_he_thinks_about() {
        let world = desk();
        let (mut app, heard) = talker(&world);
        let shows = |app: &mut App, seconds: f32| {
            run(app, seconds, &world);
            app.face()
        };
        assert_eq!(shows(&mut app, 0.5), "listens");
        ask(&mut app, 2, json!({ "do": "phase", "phase": "hearing" }), &world);
        assert_eq!(shows(&mut app, 0.3), "hears");
        ask(&mut app, 3, json!({ "do": "phase", "phase": "listening" }), &world);
        assert_eq!(shows(&mut app, 0.2), "hears", "between two words");
        ask(&mut app, 4, json!({ "do": "busy", "on": true }), &world);
        assert_eq!(shows(&mut app, 1.5), "think");
        assert!(app.beat().is_some());
        heard.borrow_mut().plays = true;
        assert_eq!(shows(&mut app, 0.3), "speaks");
        assert_eq!((app.beat(), app.figure.sign), (None, None));
        heard.borrow_mut().plays = false;
        assert_eq!(shows(&mut app, 1.0), "think", "the session still works");
        ask(&mut app, 5, json!({ "do": "busy", "on": false }), &world);
        assert_eq!(shows(&mut app, 0.5), "listens");
        // A mood goes first, but his mouth moves in it.
        ask(&mut app, 6, json!({ "do": "mood", "mood": "happy", "seconds": 5 }), &world);
        heard.borrow_mut().plays = true;
        assert_eq!(shows(&mut app, 1.0), "happy");
        let mut loudest = 0.0_f32;
        for _ in 0..90 {
            app.frame(STEP, &world);
            loudest = loudest.max(app.figure.loud);
        }
        assert!(loudest > 0.5, "{loudest}");
    }

    #[test]
    fn listening_he_stays_awake_and_where_he_is_and_costs_no_more_than_at_rest() {
        let mut world = desk();
        world.windows.clear();
        let (mut app, _) = talker(&world);
        let at = app.life.feet;
        let (drawn, _) = run(&mut app, 300.0, &world);
        assert_eq!((app.face(), app.life.feet), ("listens", at));
        assert!(drawn < 300 * 4, "{drawn} pictures in five minutes");
        // Picked up he is held, and listens again where he was put.
        let middle = app.life.middle();
        app.press(middle);
        app.drag(point(middle.x - 80.0, middle.y - 120.0));
        app.frame(STEP, &world);
        assert_eq!(app.face(), "surprised");
        app.release(&world);
        run(&mut app, 3.0, &world);
        assert_eq!(app.face(), "listens");
        ask(&mut app, 2, json!({ "do": "talk", "can": true, "mode": "write", "mic": false, "voice": false, "key": "m" }), &world);
        run(&mut app, 0.5, &world);
        assert_eq!(app.face(), "calm");
    }

    #[test]
    fn with_less_motion_he_has_the_face_of_it_and_his_mouth_is_still() {
        let mut world = desk();
        world.still = true;
        let (mut app, heard) = talker(&world);
        heard.borrow_mut().plays = true;
        run(&mut app, 2.0, &world);
        assert_eq!((app.face(), app.figure.loud), ("speaks", 0.0));
        let (drawn, _) = run(&mut app, 20.0, &world);
        assert!(drawn < 20 * 3, "{drawn} pictures in twenty seconds");
    }

    #[test]
    fn a_bubble_stays_on_his_screen() {
        let world = desk();
        let mut app = settled(&world);
        for (x, y) in [(20.0, 860.0), (1420.0, 860.0), (700.0, 110.0), (1420.0, 300.0)] {
            app.life.feet = point(x, y);
            let Spot { at, tail } = app.bubble_at(320.0, 180.0, &world);
            let (Tail::Top(along) | Tail::Bottom(along) | Tail::Left(along) | Tail::Right(along)) = tail;
            assert!((CORNER..=320.0 - CORNER).contains(&along), "{tail:?}");
            assert!(at.x >= 0.0 && at.x + 320.0 <= 1440.0 && at.y >= 25.0 && at.y + 180.0 <= 860.0, "{at:?} for {x}, {y}");
        }
    }
}
