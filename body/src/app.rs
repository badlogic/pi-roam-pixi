//! What ties him together, the same on every system: what the plugin asks, what a person does to him, his bubble. A system
//! asks for a `Frame`, shows it, and calls the methods below for what a person does.

use serde_json::{Value, json};

use crate::NAME;
use crate::bar::{Bar, Switch};
use crate::life::{Life, News, POSE, Place};
use crate::clay::Clay;
use crate::figure::{Aloud, Figure};
use crate::icons::Phase;
use crate::mind::{Mind, Turn};
use crate::form::{BASE, CANVAS, Worn, afford};
use crate::sound::{Mic, Sound};
use crate::wire::{Request, Said, Work};
use crate::world::{Point, Rect, Window, World, point};

/// What the field is for just now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Write,
    /// They talk with each other.
    Talk,
    /// What is said goes into the field.
    Dictate,
}

/// The buttons beside the field, as in Pi's own composer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Composer {
    /// There is speech: one can talk and dictate.
    pub can: bool,
    pub mode: Mode,
    pub phase: Phase,
    /// The person's microphone is open, and he is heard.
    pub mic: bool,
    pub voice: bool,
}

/// What stands in his bubble.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    /// Another number, another bubble.
    pub id: u32,
    /// What the person said or wrote last, as it was understood; it stands over his answer.
    pub mine: String,
    /// His words. Empty: only a field to write in.
    pub text: String,
    /// An answer is on its way.
    pub thinks: bool,
    /// What is beside the field.
    pub composer: Composer,
    /// What an empty field says; none: no field.
    pub hint: Option<String>,
    /// The first is the one Return presses while there is no field.
    pub buttons: Vec<String>,
    /// A person asked for it, so the keyboard goes there at once. A bubble of his own never takes it.
    pub wanted: bool,
    ask: Option<String>,
    /// On his clock; none: it stays until somebody answers or closes it.
    until: Option<f32>,
}

#[cfg(feature = "pictures")]
impl Bubble {
    /// One to look at.
    pub fn picture(mine: &str, text: &str, thinks: bool, composer: Composer) -> Bubble {
        Bubble { id: 1, mine: mine.into(), text: text.into(), thinks, composer, hint: Some(format!("Message {NAME}…")), buttons: Vec::new(), wanted: false, ask: None, until: None }
    }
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
    /// The switches of the conversation, `App::bar_at` where.
    pub bar: Option<Bar>,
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
    /// Until when the switches stay though nobody points at him, on his clock.
    pointed: f32,
    /// Something he said, which goes by itself.
    word: Option<Bubble>,
    /// Questions that stand, the oldest first. They wait while he says something.
    asks: Vec<Bubble>,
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
    last: u32,
}

/// The conversation by voice, as the plugin and the person set it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Talk {
    can: bool,
    on: bool,
    mic: bool,
    voice: bool,
    hears: bool,
    key: Option<char>,
}

/// How small and how large people may have him.
const SIZES: (f32, f32) = (0.6, 2.0);

/// How often a hidden him looks whether he can be seen again.
const HIDDEN: f32 = 1.0;

/// How often he looks whether he is still heard.
const SPEAKS: f32 = 0.1;

/// So long he doubts it: a system takes a moment to notice that he came back onto a screen.
const DOUBTS: f32 = 0.5;

impl App {
    pub fn new(seed: u32, sound: Box<dyn Sound>) -> App {
        App {
            life: Life::new(seed),
            sound,
            talk: Talk::default(),
            mic: Mic::Closed,
            pointed: -1.0,
            word: None,
            asks: Vec::new(),
            going: Vec::new(),
            kept: false,
            hint: format!("Write to {NAME}…"),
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
        self.sound.tick();
        if self.covered > DOUBTS || world.screens.is_empty() || self.worn.is_none() {
            // Nobody there to hear him: the screen is locked, or something fills it.
            self.falls_silent();
            // Nor does he hear anybody who can't see that he does.
            self.end_talk();
            self.drawn = 0.0;
            self.life.stay();
            self.said.extend(self.going.drain(..).map(|(id, _)| hidden(id)));
            return Frame { at: None, unit: self.life.unit, clay: None, bubble: None, bar: None, next: HIDDEN };
        }
        if !self.here {
            self.here = true;
            self.life.enter(world);
        }
        self.life.talking = self.word.is_some() || !self.asks.is_empty() || self.talk.on;
        self.life.lively = !world.still;
        self.life.step(seconds, world);
        self.hear(world);
        let speaks = self.sound.plays();
        self.talk_aloud(speaks);
        self.think();
        self.tell_mic();
        if let (true, Some(Bubble { until: Some(until), .. })) = (speaks, &mut self.word) {
            // It stays as long as he says it, and a moment more.
            *until = until.max(self.life.time + 1.5);
        }
        if !self.kept && self.word.as_ref().and_then(|b| b.until).is_some_and(|until| self.life.time > until) {
            self.word = None;
        }
        // Where one points at him, or came from there to the switch.
        let bar = self.bar_at(world);
        if self.talk.can && (self.touches(world.pointer) || self.life.time < self.pointed && bar.holds(world.pointer)) {
            self.pointed = self.life.time + 1.5;
        }
        let changed = self.pose();
        let (feet, unit) = (self.life.feet, self.life.unit);
        let settled = self.worn.as_ref().is_none_or(Worn::settled) && !self.figure.moves();
        Frame {
            at: Some(point(feet.x - CANVAS / 2.0 * unit, feet.y - BASE * unit)),
            unit,
            clay: changed.then_some(&self.clay),
            bubble: self.word.as_ref().or(self.asks.first()),
            bar: self.bar(),
            next: self.life.pace().min(if settled { f32::MAX } else { POSE }).min(if speaks || self.talk.on { SPEAKS } else { f32::MAX }),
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
        let Talk { on, mic, hears, .. } = self.talk;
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
    fn pose(&mut self) -> bool {
        let Some(worn) = &mut self.worn else { return false };
        let next = Figure::of(&self.life, &self.mind, self.aloud, &self.figure, &mut self.since, |face| worn.plays(face), worn.is_quick(&self.figure));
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
            Some(("switch", at)) => self.switched([Switch::Talk, Switch::Mic, Switch::Voice, Switch::End][at.as_u64().unwrap() as usize]),
            other => panic!("no hand does {other:?}"),
        }
    }

    /// Whether he is saying something aloud.
    pub fn is_heard(&self) -> bool {
        self.sound.plays()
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
        if let Some(Bubble { until: Some(until), .. }) = &mut self.word {
            *until = until.max(self.life.time + 3.0);
        }
    }

    /// Return in the field.
    pub fn typed(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.life.notice();
        let event = match self.take() {
            Some(Bubble { ask: Some(ask), .. }) => json!({ "event": "answered", "ask": ask, "text": text }),
            _ => json!({ "event": "said", "text": text }),
        };
        self.said.push(Said::Event(event));
    }

    /// Button `at` of the bubble.
    pub fn chosen(&mut self, at: usize) {
        self.life.notice();
        let Some(Bubble { ask: Some(ask), buttons, .. }) = self.take() else { return };
        if let Some(button) = buttons.get(at) {
            self.said.push(Said::Event(json!({ "event": "answered", "ask": ask, "button": button })));
        }
    }

    /// The bubble's cross, or Escape in it.
    pub fn closed(&mut self) {
        if let Some(Bubble { ask: Some(ask), .. }) = self.take() {
            self.said.push(Said::Event(json!({ "event": "answered", "ask": ask, "closed": true })));
        }
    }

    /// Takes the bubble that is shown away.
    fn take(&mut self) -> Option<Bubble> {
        self.kept = false;
        self.word.take().or_else(|| (!self.asks.is_empty()).then(|| self.asks.remove(0)))
    }

    // ---- his voice

    /// Another piece of what he says aloud, `rate` samples a second. Nobody hears him in the middle of a call.
    pub fn speaks(&mut self, rate: u32, samples: &[u8]) {
        if self.covered > DOUBTS || !(8_000..=48_000).contains(&rate) {
            return;
        }
        if self.talk.on && !self.talk.voice {
            return;
        }
        // In a conversation it is he who has the microphone.
        if !self.talk.on && !self.sound.plays() && self.sound.is_recorded() {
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

    // ---- the conversation

    fn bar(&self) -> Option<Bar> {
        let Talk { can, on, mic, voice, hears, .. } = self.talk;
        let deaf = mic && matches!(self.mic, Mic::Denied | Mic::Missing | Mic::Asks);
        (on || can && self.life.time < self.pointed).then_some(Bar { on, mic, deaf, voice, hears })
    }

    /// Where the switches go, and how large they are there: beside him, on his screen.
    pub fn bar_at(&self, world: &World) -> Rect {
        let (body, middle) = (self.life.body(), self.life.middle());
        let (screen, unit) = world.screen(middle).map_or((body, 1.0), |s| (s.work, s.unit));
        let bar = Bar { on: self.talk.on, mic: true, deaf: false, voice: true, hears: false };
        let (width, height) = (bar.size().0 * unit, bar.size().1 * unit);
        let (gap, edge) = (6.0 * unit, 8.0 * unit);
        let right = body.right() + gap;
        let x = if right + width <= screen.right() - edge { right } else { body.x - gap - width };
        let y = (middle.y - height / 2.0).min(screen.bottom() - edge - height).max(screen.y + edge);
        Rect { x, y, width, height }
    }

    /// Somebody clicked a switch: it is done at once, and the plugin hears of it.
    pub fn switched(&mut self, switch: Switch) {
        let Talk { can, on, mic, voice, .. } = self.talk;
        match switch {
            Switch::Talk if can && !on => self.talk = Talk { on: true, mic: true, voice: true, hears: false, ..self.talk },
            Switch::Mic if on => self.talk.mic = !mic,
            Switch::Voice if on => self.talk.voice = !voice,
            Switch::End if on => return self.end_talk(),
            _ => return,
        }
        self.talks();
        self.tell_talk();
    }

    /// The key that mutes the microphone, while a conversation is on; the system listens for it only then.
    pub fn key(&self) -> Option<char> {
        self.talk.key.filter(|_| self.talk.on)
    }

    fn end_talk(&mut self) {
        if self.talk.on {
            self.talk = Talk { can: self.talk.can, key: self.talk.key, ..Talk::default() };
            self.pointed = -1.0;
            self.talks();
            self.sound.hush();
            self.tell_talk();
        }
    }

    /// Has the sound follow what was set.
    fn talks(&mut self) {
        self.sound.listen(self.talk.on && self.talk.mic);
        if self.talk.on && !self.talk.voice {
            self.sound.hush();
        }
    }

    fn tell_talk(&mut self) {
        let Talk { on, mic, voice, .. } = self.talk;
        self.said.push(Said::Event(json!({ "event": "talk", "on": on, "mic": mic, "voice": voice })));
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
                self.hint = hint.clone();
                // As long as it takes to read, and then some.
                let seconds = (text.chars().count() as f32 * 0.085).clamp(6.0, 60.0);
                self.life.notice();
                self.word = Some(self.bubble(text, Some(hint), Vec::new(), None, Some(self.life.time + seconds)));
                self.kept = false;
            }
            Request::Ask { ask, text, buttons, hint } => {
                self.hint = hint.clone();
                self.life.notice();
                self.life.wave();
                let bubble = self.bubble(text, buttons.is_empty().then_some(hint), buttons, Some(ask.clone()), None);
                self.asks.retain(|b| b.ask.as_ref() != Some(&ask));
                self.asks.push(bubble);
            }
            Request::Unask { ask } => self.asks.retain(|b| b.ask.as_ref() != Some(&ask)),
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
            Request::Talk { on, .. } if on && self.is_hidden(world) => {
                self.said.push(hidden(id));
                return None;
            }
            Request::Talk { can, on, mic, voice, key } => {
                let key = Some(key.to_ascii_uppercase()).filter(char::is_ascii_uppercase);
                self.talk = Talk { can, on, mic: on && mic, voice: on && voice, hears: on && mic && self.talk.hears, key };
                self.talks();
            }
            Request::Hears { on } => self.talk.hears = on && self.talk.on && self.talk.mic,
            Request::Busy { on, work, answered } => {
                self.life.busy = on;
                self.life.notice();
                if !on || work == Work::Wait {
                    self.life.stop_pacing();
                }
                let beats = self.worn.as_ref().map_or(&[][..], Worn::beats);
                self.mind.works(on.then_some(work), answered && self.life.lively, self.life.time, beats);
            }
        }
        Some(json!({}))
    }

    fn bubble(&mut self, text: String, hint: Option<String>, buttons: Vec<String>, ask: Option<String>, until: Option<f32>) -> Bubble {
        self.last += 1;
        Bubble { id: self.last, mine: String::new(), text, thinks: false, composer: Composer::default(), hint, buttons, wanted: false, ask, until }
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
                    if let Some(window) = world.window(window) {
                        self.said.push(Said::Event(json!({ "event": "dropped", "window": about(window) })));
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

    fn settle(&mut self, window: u64, how: impl Fn(u32) -> Said) {
        let (mine, rest) = self.going.iter().partition(|(_, to)| *to == window);
        self.going = rest;
        let mine: Vec<(u32, u64)> = mine;
        self.said.extend(mine.into_iter().map(|(id, _)| how(id)));
    }

    /// A click opens what there is to write in, or closes that again.
    fn clicked(&mut self) {
        // While he talks a click only stops him.
        if self.falls_silent() {
            return;
        }
        self.said.push(Said::Event(json!({ "event": "clicked" })));
        let shown = self.word.as_ref().or(self.asks.first());
        match shown {
            Some(bubble) if bubble.wanted => self.closed(),
            Some(_) => {
                // The same words again, now with the keyboard.
                self.last += 1;
                let id = self.last;
                let bubble = self.word.as_mut().or(self.asks.first_mut()).expect("shown");
                (bubble.id, bubble.wanted) = (id, true);
            }
            None => {
                let hint = self.hint.clone();
                self.word = Some(Bubble { wanted: true, ..self.bubble(String::new(), Some(hint), Vec::new(), None, None) });
            }
        }
    }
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
    use crate::sound::Silent;
    use crate::life::STEP;
    use crate::world::{Screen, rect};

    fn desk() -> World {
        World {
            screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 25.0, 1440.0, 835.0), unit: 1.0 }],
            windows: vec![Window { id: 5, app: "Notes".into(), title: "Shopping".into(), frame: rect(200.0, 400.0, 500.0, 300.0) }],
            pointer: point(-900.0, 0.0),
            hidden: false,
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
        app.typed(" what now? ");
        assert_eq!(app.said(), [Said::Event(json!({ "event": "said", "text": "what now?" }))]);
        click(&mut app, &world);
        click(&mut app, &world);
        assert!(app.frame(0.0, &world).bubble.is_none(), "the second click closes it");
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
    fn a_click_or_a_lock_stops_what_he_says_and_in_a_call_he_says_nothing() {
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
        assert_eq!(click(&mut app, &world), [hushed.clone()], "no field opens");
        assert!(!heard.borrow().plays);
        app.speaks(24_000, &[0; 480]);
        world.hidden = true;
        assert_eq!(run(&mut app, 2.0, &world).1, [hushed.clone()]);
        app.speaks(24_000, &[0; 480]);
        assert!(!heard.borrow().plays, "nobody is there");
        world.hidden = false;
        run(&mut app, 1.0, &world);
        heard.borrow_mut().recorded = true;
        app.speaks(24_000, &[0; 480]);
        assert_eq!((app.said(), heard.borrow().pieces), (vec![hushed], 2), "somebody is in a call");
    }

    fn events(app: &mut App) -> Vec<Value> {
        app.said().into_iter().filter_map(|said| if let Said::Event(event) = said { Some(event) } else { None }).collect()
    }

    #[test]
    fn the_switches_come_when_one_points_at_him_and_stay_while_somebody_talks_with_him() {
        let mut world = desk();
        let mut app = settled(&world);
        world.pointer = app.life.middle();
        run(&mut app, 1.0, &world);
        assert_eq!(app.bar(), None, "there is no speech here");
        let off = json!({ "do": "talk", "can": true, "on": false, "mic": false, "voice": false, "key": "m" });
        ask(&mut app, 5, off, &world);
        run(&mut app, 0.5, &world);
        assert_eq!(app.bar().map(|bar| bar.switches()), Some(&[Switch::Talk][..]));
        let at = app.bar_at(&world);
        assert!(world.screens[0].work.holds(point(at.x, at.y)) && at.x >= app.life.body().right());
        world.pointer = point(-900.0, 0.0);
        run(&mut app, 3.0, &world);
        assert_eq!((app.bar(), app.key()), (None, None), "nobody points at him any more");

        app.said();
        app.switched(Switch::Talk);
        assert_eq!(events(&mut app), [json!({ "event": "talk", "on": true, "mic": true, "voice": true })]);
        run(&mut app, 3.0, &world);
        assert_eq!((app.bar().map(|bar| bar.switches().len()), app.key()), (Some(3), Some('M')));
        app.said();
        app.switched(Switch::Mic);
        app.switched(Switch::Voice);
        assert_eq!(events(&mut app)[1], json!({ "event": "talk", "on": true, "mic": false, "voice": false }));
        app.switched(Switch::End);
        assert_eq!(events(&mut app), [json!({ "event": "talk", "on": false, "mic": false, "voice": false })]);

        app.switched(Switch::Talk);
        app.said();
        world.hidden = true;
        let (_, said) = run(&mut app, 2.0, &world);
        assert!(said.contains(&Said::Event(json!({ "event": "talk", "on": false, "mic": false, "voice": false }))), "locked, it ends");
        world.hidden = false;
        run(&mut app, 2.0, &world);
        assert!(!app.talk.on, "and never begins by itself");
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
        ask(&mut app, 1, json!({ "do": "talk", "can": true, "on": true, "mic": true, "voice": true, "key": "m" }), world);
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
        ask(&mut app, 2, json!({ "do": "hears", "on": true }), &world);
        assert_eq!(shows(&mut app, 0.3), "hears");
        ask(&mut app, 3, json!({ "do": "hears", "on": false }), &world);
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
        ask(&mut app, 2, json!({ "do": "talk", "can": true, "on": false, "mic": false, "voice": false, "key": "m" }), &world);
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
