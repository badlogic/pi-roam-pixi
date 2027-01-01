//! What he looks like, as data: one JSON object in which everything has a name (`docs/looks.md`). The program gets it
//! finished; only `when` stays to do here, the changes each mood and act makes, laid over it by the same rule as all changes.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::space::V3;

type Named<T> = BTreeMap<String, T>;

/// One look at one moment.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub name: String,
    pub about: String,
    pub speaks: String,
    pub colours: Named<String>,
    pub clay: Clay,
    pub blocks: Named<Option<Block>>,
    pub hold: Hold,
    pub eyes: Named<Option<Eye>>,
    pub brows: Named<Option<Brow>>,
    pub hands: Named<Option<Hand>>,
    pub solids: Named<Option<Solid>>,
    pub when: Map<String, Value>,
    /// How he does something on the side.
    pub aside: AsideLook,
    /// What he does while the session works, one after the other (`mind.rs`).
    pub thinks: Named<Option<Beat>>,
}

/// How he does something on the side (`things.rs`): with which hand and where, and his face when it is over.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AsideLook {
    /// Which of his hands (`Look::side_hand`).
    pub hand: Option<String>,
    /// Where the thing is, in front of which place of the logo.
    pub at: V3,
    /// How the arm is bent for it, as in `hands`.
    pub bend: f32,
    pub elbow: V3,
    /// What changes as one is done, and as one failed, as in `when`.
    pub done: Map<String, Value>,
    pub failed: Map<String, Value>,
}

impl Look {
    /// The hand he does something on the side with: the one the look names, else the one that begins furthest to the left, on the side
    /// of the blue block. None: he has no hand there.
    pub fn side_hand(&self) -> Option<&str> {
        let named = self.aside.hand.as_ref().filter(|id| matches!(self.hands.get(*id), Some(Some(_))));
        let left = || {
            let hands = self.hands.iter().filter_map(|(id, hand)| Some((id, hand.as_ref()?.shoulder[0])));
            hands.filter(|(_, x)| *x < 210.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
        };
        named.or_else(left).map(String::as_str)
    }
}

impl Default for AsideLook {
    fn default() -> AsideLook {
        AsideLook { hand: None, at: [-142.0, 344.0, 70.0], bend: -34.0, elbow: [0.0, 0.0, 30.0], done: Map::new(), failed: Map::new() }
    }
}

/// A moment of his thinking: what it changes, over the mood `think`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Beat {
    /// Seconds, at least and at most.
    pub lasts: [f32; 2],
    /// Only once he has thought this long; then it comes next.
    pub from: f32,
    /// What comes after it; none: any.
    pub then: Option<String>,
    /// Never by itself, only after another.
    pub only: bool,
    /// How often it comes beside the others; the one with the most is his first.
    pub often: f32,
    /// He walks to and fro meanwhile, so far each way, in his own points.
    pub walks: f32,
    /// As in `when`.
    pub change: Map<String, Value>,
}

impl Default for Beat {
    fn default() -> Beat {
        Beat { lasts: [2.5, 4.0], from: 0.0, then: None, only: false, often: 1.0, walks: 0.0, change: Map::new() }
    }
}

/// How his clay is worked. Not changed by a mood: the blocks are made once.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Clay {
    pub round: f32,
    pub depth: f32,
    /// How far out of true the blocks are, and how uneven what is rolled.
    pub lump: f32,
    pub uneven: f32,
    /// Both, as people turn it: 1 as the look has it.
    pub lumps: f32,
    pub seed: f32,
    /// Thumb marks: block 0 to 2, x, y, z, how wide, how deep. Their y counts up from the ground.
    pub dents: Vec<[f32; 6]>,
}

impl Default for Clay {
    fn default() -> Clay {
        Clay { round: 28.0, depth: 150.0, lump: 6.0, uneven: 0.05, lumps: 1.0, seed: 1.0, dents: Vec::new() }
    }
}

/// A small movement that is repeated: turns or shifts to and fro, comes to rest in the middle.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    /// How far: degrees clockwise, and sideways and up.
    pub turn: f32,
    pub shift: [f32; 2],
    /// How many seconds one takes, and which part of it, 0 to 1, it is behind.
    pub every: f32,
    pub after: f32,
    /// Goes there and back, not to the other side as well.
    pub one_way: bool,
    /// In which moods and acts; none named: in all but sleep.
    #[serde(rename = "in")]
    pub within: Vec<String>,
}

impl Default for Move {
    fn default() -> Move {
        Move { turn: 0.0, shift: [0.0; 2], every: 1.0, after: 0.0, one_way: false, within: Vec::new() }
    }
}

/// How a part moves with what he says, in every mood: its way while he is loudest, back as he pauses.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Voice {
    /// Degrees clockwise, and sideways and up.
    pub turn: f32,
    pub shift: [f32; 2],
    /// Larger by this part of its width and height: a ball that opens as a mouth. Balls, bars and eyes only.
    pub grow: [f32; 2],
    /// It speaks only every so many-th sentence: the first of three is `[1, 3]`.
    pub turns: [u8; 2],
}

impl Default for Voice {
    fn default() -> Voice {
        Voice { turn: 0.0, shift: [0.0; 2], grow: [0.0; 2], turns: [1, 1] }
    }
}

/// One of the logo's blocks: its colour, and what it does by itself. Turned clockwise around a place, then moved.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Block {
    pub colour: String,
    pub turn: f32,
    pub around: [f32; 2],
    pub by: V3,
    pub moves: Vec<Move>,
    pub voice: Option<Voice>,
}

/// How he holds himself, on top of what every look does. Degrees, clockwise.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Hold {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub bend: f32,
    pub squash: f32,
    /// How restless his blocks are while he moves.
    pub jitter: f32,
    /// Hops this high, one in so many seconds.
    pub hop: [f32; 2],
    /// Sways this far, once in so many seconds.
    pub sway: [f32; 2],
    /// The clay pulled out around a place: x, y, how far each way, how wide around.
    pub pull: [f32; 5],
    /// Where he looks, whatever is around him: right and down, each way -1 to 1.
    pub gaze: Option<[f32; 2]>,
    /// Whether his thoughts hang over him as he thinks; a look may bring its own.
    pub dots: bool,
    /// Where somebody holds him; else the right hand.
    pub grip: Option<V3>,
}

impl Default for Hold {
    fn default() -> Hold {
        Hold { yaw: 0.0, pitch: 0.0, roll: 0.0, bend: 0.0, squash: 1.0, jitter: 5.0, hop: [0.0, 1.0], sway: [0.0, 1.0], pull: [0.0; 5], gaze: None, dots: true, grip: None }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum EyeKind {
    #[default]
    Ball,
    /// A flat dot without lids: shut or glad it is a line.
    Dot,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Eye {
    pub kind: EyeKind,
    pub on: String,
    pub at: V3,
    pub size: V3,
    /// How large the pupil is of the eye, how wide and high it is then, how far it slides, how thick it is.
    pub pupil: f32,
    pub slit: [f32; 2],
    pub reach: f32,
    pub thick: f32,
    pub white: String,
    pub ink: String,
    pub lid: String,
    /// How far each lid is closed, 0 to 1, and how many degrees the upper one's edge falls outwards.
    pub upper: f32,
    pub lower: f32,
    pub tilt: f32,
    /// Sleep and blinks don't shut it, only `upper` does.
    pub awake: bool,
    /// It stands on a stalk from here, so thick at its foot and its end.
    pub stalk: Option<[f32; 4]>,
    pub moves: Vec<Move>,
    pub voice: Option<Voice>,
}

impl Default for Eye {
    fn default() -> Eye {
        let red = || "red".to_string();
        Eye {
            kind: EyeKind::Ball,
            on: red(),
            at: [210.0, 60.0, 78.0],
            size: [60.0, 66.0, 30.0],
            pupil: 0.42,
            slit: [1.0, 1.12],
            reach: 0.5,
            thick: 9.0,
            white: "white".into(),
            ink: "ink".into(),
            lid: red(),
            upper: 0.0,
            lower: 0.0,
            tilt: 0.0,
            awake: false,
            stalk: None,
            moves: Vec::new(),
            voice: None,
        }
    }
}

/// A roll of clay laid on him over an eye. `lean`: how many degrees its outer end falls; `lift` raises it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Brow {
    pub on: String,
    pub at: V3,
    pub wide: f32,
    pub bent: f32,
    pub thick: [f32; 2],
    pub colour: String,
    pub lean: f32,
    pub lift: f32,
    pub moves: Vec<Move>,
    pub voice: Option<Voice>,
}

impl Default for Brow {
    fn default() -> Brow {
        Brow { on: "red".into(), at: [210.0, -40.0, 66.0], wide: 96.0, bent: 19.0, thick: [11.0, 11.0], colour: "hair".into(), lean: 0.0, lift: 0.0, moves: Vec::new(), voice: None }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum HandKind {
    /// A palm with three fingers and a thumb.
    #[default]
    Glove,
    /// A flat paddle, arm and hand in one.
    Paddle,
    /// A ball with a stub of a thumb, close to him.
    Dough,
    /// A ball on an arm.
    Mitt,
    /// An arm alone: for what is made of solids.
    Bare,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fingers {
    Open,
    Fist,
    #[default]
    Rest,
    Point,
}

/// An arm and what is at its end. `at`: where the hand is now; `turn`: 0 with the fingers up, clockwise.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Hand {
    pub kind: HandKind,
    /// What its arm begins on.
    pub on: String,
    pub colour: String,
    pub size: f32,
    pub at: V3,
    pub turn: f32,
    pub fingers: Fingers,
    /// Whose palm faces the viewer.
    pub flip: bool,
    pub arm: String,
    /// How thick the arm is at the shoulder and at the hand; 0: none.
    pub thick: [f32; 2],
    pub shoulder: V3,
    /// How far the arm is bent out, and what to add to its elbow.
    pub bend: f32,
    pub elbow: V3,
    pub moves: Vec<Move>,
    pub voice: Option<Voice>,
}

impl Default for Hand {
    fn default() -> Hand {
        Hand {
            kind: HandKind::Glove,
            on: "body".into(),
            colour: "white".into(),
            size: 1.0,
            at: [490.0, 236.0, 74.0],
            turn: 172.0,
            fingers: Fingers::Rest,
            flip: false,
            arm: "red".into(),
            thick: [14.0, 12.0],
            shoulder: [412.0, 205.0, 0.0],
            bend: 0.0,
            elbow: [0.0, 0.0, 20.0],
            moves: Vec::new(),
            voice: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SolidKind {
    #[default]
    Ball,
    /// A box with round edges; its `size` is all of it, where a ball's is from its middle.
    Bar,
    /// A sausage from `at` over `by` to `to`.
    Roll,
    /// Turned on a wheel: `shape` is how far out at which height.
    Wheel,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Solid {
    pub kind: SolidKind,
    /// What it goes with when somebody else's eyes or hands are put on him: `eyes`, `hands`, else neither. Drawn all the same;
    /// `thoughts` only where his thoughts are, not in place of a sign for what the session does.
    pub part: String,
    /// What it moves with, and for the end of a roll, `onto`.
    pub on: String,
    pub onto: Option<String>,
    pub at: V3,
    pub size: V3,
    pub round: f32,
    /// Degrees: nods, turns to the right, leans clockwise.
    pub turn: V3,
    pub by: V3,
    pub to: V3,
    /// At its start, in its middle, at its end.
    pub thick: V3,
    pub flat: f32,
    pub shape: Vec<[f32; 2]>,
    pub colour: String,
    pub shine: f32,
    /// How far it goes with where he looks.
    pub drift: [f32; 2],
    pub moves: Vec<Move>,
    pub voice: Option<Voice>,
}

impl Default for Solid {
    fn default() -> Solid {
        Solid {
            kind: SolidKind::Ball,
            part: String::new(),
            on: "red".into(),
            onto: None,
            at: [210.0, 0.0, 0.0],
            size: [20.0; 3],
            round: 12.0,
            turn: [0.0; 3],
            by: [0.0; 3],
            to: [0.0; 3],
            thick: [10.0; 3],
            flat: 1.0,
            shape: Vec::new(),
            colour: "red".into(),
            shine: 1.0,
            drift: [0.0; 2],
            moves: Vec::new(),
            voice: None,
        }
    }
}

/// The names `when` knows, in the order they are laid over each other: what he feels, then what he does.
pub const FEELS: [&str; 11] = ["happy", "love", "sad", "angry", "surprised", "sleepy", "think", "sleep", "listens", "hears", "speaks"];
pub const DOES: [&str; 8] = ["walk", "sit", "held", "fall", "cling", "dizzy", "wave", "habit"];

/// Lays `change` over `base`: what it names is changed, `null` takes away (RFC 7396, but a `null` stays, so it still takes
/// away what comes from further below).
pub fn lay(base: &mut Value, change: &Value) {
    match (base, change) {
        (Value::Object(base), Value::Object(change)) => {
            for (key, value) in change {
                lay(base.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (base, change) => *base = change.clone(),
    }
}

/// What a look is put together from; everything else of it is one value or one group of them.
const PARTS: [&str; 5] = ["blocks", "eyes", "brows", "hands", "solids"];

/// Lays what a mood changes over a look. Among its parts `*` changes all of a kind, before what is named; a part the look took
/// away stays away, and one it hasn't comes only when the mood says where it is (`at`).
fn feel(look: &mut Value, change: &Value) {
    let (Value::Object(look), Value::Object(change)) = (look, change) else { return };
    for (key, change) in change {
        let there = look.entry(key.clone()).or_insert_with(|| Value::Object(Map::new()));
        let (true, Value::Object(there), Value::Object(change)) = (PARTS.contains(&key.as_str()), &mut *there, change) else {
            lay(there, change);
            continue;
        };
        if let Some(every) = change.get("*") {
            there.values_mut().filter(|part| !part.is_null()).for_each(|part| lay(part, every));
        }
        for (id, change) in change.iter().filter(|(id, _)| *id != "*") {
            match there.get_mut(id) {
                Some(Value::Null) => {}
                // Taken away for now: the next mood may put it back.
                Some(_) if change.is_null() => drop(there.remove(id)),
                Some(part) => lay(part, change),
                None if change.get("at").is_some() => drop(there.insert(id.clone(), change.clone())),
                None => {}
            }
        }
    }
}

/// Finishes a look: lays it over the one it comes `from`, that over the one it comes from, and all over `base`. `looks` are
/// those it may name.
pub fn finish(look: &Value, looks: &Map<String, Value>) -> Result<Value, String> {
    let mut chain = vec![look];
    while let Some(from) = chain[chain.len() - 1].get("from") {
        let name = from.as_str().ok_or("from: the name of a look")?;
        let found = looks.iter().find(|(key, _)| *key != "base" && key.eq_ignore_ascii_case(name)).ok_or_else(|| {
            let names: Vec<&str> = looks.keys().filter(|k| *k != "base").map(String::as_str).collect();
            format!("from: there is no look {name:?}; there are {}", names.join(", "))
        })?;
        chain.push(found.1);
        if chain.len() > 6 {
            return Err(format!("from: {name:?} goes round in a circle"));
        }
    }
    let mut whole = looks.get("base").cloned().unwrap_or_else(|| Value::Object(Map::new()));
    for look in chain.iter().rev() {
        lay(&mut whole, look);
    }
    if let Value::Object(whole) = &mut whole {
        whole.remove("from");
    }
    Ok(whole)
}

/// Reads a finished look; refused with where it is wrong and how to put it right.
pub fn read(value: &Value) -> Result<Look, String> {
    let look: Look = serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        format!("{path}: {}", error.inner())
    })?;
    check(&look)?;
    Ok(look)
}

/// The look with what `names` of `when` change, in that order.
pub fn when(value: &Value, names: &[&str]) -> Result<Look, String> {
    let mut whole = value.clone();
    for name in names {
        if let Some(change) = value.get("when").and_then(|w| w.get(name)) {
            feel(&mut whole, change);
        }
    }
    read(&whole).map_err(|error| if names.is_empty() { error } else { format!("when.{}: {error}", names.join(" and ")) })
}

/// The look at beat `name`: what `names` of `when` change, then what the beat does.
pub fn at_beat(value: &Value, names: &[&str], name: &str) -> Result<Look, String> {
    let mut whole = value.clone();
    let changes = names.iter().filter_map(|name| value.get("when")?.get(name));
    for change in changes.chain(value.get("thinks").and_then(|t| t.get(name)?.get("change"))) {
        feel(&mut whole, change);
    }
    read(&whole).map_err(|error| format!("thinks.{name}.change: {error}"))
}

/// The same as `when`, and over it his face as something on the side is over: `part` is `done` or `failed`.
pub fn at_end(value: &Value, names: &[&str], part: &str) -> Result<Look, String> {
    let mut whole = value.clone();
    let changes = names.iter().filter_map(|name| value.get("when")?.get(name));
    for change in changes.chain(value.get("aside").and_then(|a| a.get(part))) {
        feel(&mut whole, change);
    }
    read(&whole).map_err(|error| format!("aside.{part}: {error}"))
}

/// Refuses numbers nothing here could mean: whatever has no bounds of its own is within these.
fn sane(value: &Value, path: &str) -> Result<(), String> {
    let at = |key: &str| if path.is_empty() { key.to_string() } else { format!("{path}.{key}") };
    match value {
        Value::Number(n) if n.as_f64().is_none_or(|n| n.abs() > f64::from(FAR)) => Err(format!("{path} is {n}, it goes from -{FAR} to {FAR}")),
        Value::Array(all) => all.iter().enumerate().try_for_each(|(i, v)| sane(v, &format!("{path}[{i}]"))),
        Value::Object(all) => all.iter().try_for_each(|(key, v)| sane(v, &at(key))),
        _ => Ok(()),
    }
}

/// Reads a look and every change its moods and acts make: what this takes is a look, `afford` says whether he can wear it.
pub fn read_all(value: &Value) -> Result<Look, String> {
    sane(value, "")?;
    let look = when(value, &[])?;
    for name in look.when.keys() {
        if !FEELS.contains(&name.as_str()) && !DOES.contains(&name.as_str()) {
            return Err(format!("when.{name}: there is no such mood or act; there are {}, {}", FEELS.join(", "), DOES.join(", ")));
        }
        if let Some(clay) = value["when"][name].get("clay") {
            return Err(format!("when.{name}.clay: {clay}: the clay can't change with a mood, only at the top of the look"));
        }
        when(value, &[name])?;
    }
    for part in ["done", "failed"] {
        at_end(value, &[], part)?;
    }
    for (name, beat) in &look.thinks {
        let Some(beat) = beat else { continue };
        if let Some(then) = &beat.then
            && !matches!(look.thinks.get(then), Some(Some(_)))
        {
            return Err(format!("thinks.{name}.then: there is no beat {then:?}"));
        }
        if beat.change.contains_key("clay") {
            return Err(format!("thinks.{name}.change.clay: the clay can't change while he thinks, only at the top of the look"));
        }
        at_beat(value, &["think"], name)?;
    }
    Ok(look)
}

/// The most of everything.
pub const SOLIDS: usize = 60;
pub const EYES: usize = 6;
pub const HANDS: usize = 6;
pub const MOVES: usize = 2;
pub const BEATS: usize = 24;
/// Nothing is further from the logo's corner than this, nor larger.
const FAR: f32 = 1000.0;
const LARGE: f32 = 400.0;

fn check(look: &Look) -> Result<(), String> {
    let within = |path: String, value: f32, from: f32, to: f32| {
        if value.is_finite() && value >= from && value <= to { Ok(()) } else { Err(format!("{path} is {value}, it goes from {from} to {to}")) }
    };
    let all = |path: &str, values: &[f32], from: f32, to: f32| values.iter().enumerate().try_for_each(|(i, v)| within(format!("{path}[{i}]"), *v, from, to));
    let few = |path: &str, count: usize, most: usize| if count > most { Err(format!("{path} has {count}, at most {most}")) } else { Ok(()) };
    let known = |path: String, name: &str| {
        if look.colours.contains_key(name) || hex(name).is_some() {
            return Ok(());
        }
        let names: Vec<&str> = look.colours.keys().map(String::as_str).collect();
        Err(format!("{path}: there is no colour {name:?}; name one of colours ({}) or write one as \"#d9a93a\"", names.join(", ")))
    };
    let moves = |path: String, moves: &[Move]| {
        few(&path, moves.len(), MOVES)?;
        for (i, m) in moves.iter().enumerate() {
            within(format!("{path}[{i}].turn"), m.turn, -90.0, 90.0)?;
            all(&format!("{path}[{i}].shift"), &m.shift, -200.0, 200.0)?;
            within(format!("{path}[{i}].every"), m.every, 0.17, 20.0)?;
            within(format!("{path}[{i}].after"), m.after, 0.0, 1.0)?;
            for name in &m.within {
                if name != "calm" && !FEELS.contains(&name.as_str()) && !DOES.contains(&name.as_str()) {
                    return Err(format!("{path}[{i}].in: there is no mood or act {name:?}; there are calm, {}, {}", FEELS.join(", "), DOES.join(", ")));
                }
                if name == "sleep" {
                    return Err(format!("{path}[{i}].in: asleep nothing moves"));
                }
            }
        }
        Ok(())
    };
    let voice = |path: String, voice: &Option<Voice>| {
        let Some(v) = voice else { return Ok(()) };
        within(format!("{path}.turn"), v.turn, -90.0, 90.0)?;
        all(&format!("{path}.shift"), &v.shift, -200.0, 200.0)?;
        all(&format!("{path}.grow"), &v.grow, -0.9, 5.0)?;
        let [at, of] = v.turns;
        if at < 1 || at > of || of > 6 {
            return Err(format!("{path}.turns is [{at}, {of}]: which one it is of how many, as [1, 3], at most of 6"));
        }
        Ok(())
    };
    let place = |path: String, name: &str| {
        let hand = name.strip_suffix(" hand").is_some_and(|id| look.hands.contains_key(id));
        let eye = name.strip_suffix(" eye").is_some_and(|id| look.eyes.contains_key(id));
        if ["body", "red", "blue", "yellow", "ground"].contains(&name) || eye || hand {
            return Ok(());
        }
        Err(format!("{path}: nothing is called {name:?}; it can be on body, red, blue, yellow, ground, a hand or an eye, as \"left hand\" or \"left eye\""))
    };

    for (name, colour) in &look.colours {
        if hex(colour).is_none() {
            return Err(format!("colours.{name} is {colour:?}, write it as \"#d9a93a\""));
        }
    }
    let clay = &look.clay;
    within("clay.round".into(), clay.round, 4.0, 66.0)?;
    within("clay.depth".into(), clay.depth, 60.0, 260.0)?;
    within("clay.lump".into(), clay.lump, 0.0, 20.0)?;
    within("clay.uneven".into(), clay.uneven, 0.0, 0.3)?;
    within("clay.lumps".into(), clay.lumps, 0.0, 2.0)?;
    few("clay.dents", clay.dents.len(), 16)?;
    for (i, dent) in clay.dents.iter().enumerate() {
        all(&format!("clay.dents[{i}]"), &dent[1..4], -FAR, FAR)?;
        within(format!("clay.dents[{i}][4]"), dent[4], 5.0, LARGE)?;
        within(format!("clay.dents[{i}][5]"), dent[5], -30.0, 30.0)?;
    }
    for (id, block) in &look.blocks {
        if !["red", "blue", "yellow"].contains(&id.as_str()) {
            return Err(format!("blocks.{id}: the blocks are red, blue and yellow"));
        }
        let Some(block) = block else { continue };
        known(format!("blocks.{id}.colour"), &block.colour)?;
        within(format!("blocks.{id}.turn"), block.turn, -180.0, 180.0)?;
        all(&format!("blocks.{id}.by"), &block.by, -LARGE, LARGE)?;
        moves(format!("blocks.{id}.moves"), &block.moves)?;
        voice(format!("blocks.{id}.voice"), &block.voice)?;
    }
    let hold = &look.hold;
    for (name, value) in [("yaw", hold.yaw), ("pitch", hold.pitch), ("roll", hold.roll)] {
        within(format!("hold.{name}"), value, -90.0, 90.0)?;
    }
    within("hold.bend".into(), hold.bend, -0.5, 0.5)?;
    within("hold.squash".into(), hold.squash, 0.5, 1.4)?;
    within("hold.jitter".into(), hold.jitter, 0.0, 20.0)?;
    within("hold.hop[0]".into(), hold.hop[0], 0.0, 200.0)?;
    within("hold.hop[1]".into(), hold.hop[1], 0.3, 10.0)?;
    within("hold.sway[0]".into(), hold.sway[0], 0.0, 30.0)?;
    within("hold.sway[1]".into(), hold.sway[1], 0.3, 10.0)?;

    if let Some(gaze) = &hold.gaze {
        all("hold.gaze", gaze, -1.0, 1.0)?;
    }
    all("aside.at", &look.aside.at, -FAR, FAR)?;
    few("thinks", look.thinks.len(), BEATS)?;
    for (id, beat) in &look.thinks {
        let Some(beat) = beat else { continue };
        all(&format!("thinks.{id}.lasts"), &beat.lasts, 0.3, 60.0)?;
        within(format!("thinks.{id}.from"), beat.from, 0.0, 600.0)?;
        within(format!("thinks.{id}.often"), beat.often, 0.1, 10.0)?;
        within(format!("thinks.{id}.walks"), beat.walks, 0.0, 200.0)?;
    }
    few("eyes", look.eyes.values().flatten().count(), EYES)?;
    for (id, eye) in &look.eyes {
        let Some(eye) = eye else { continue };
        let path = |field: &str| format!("eyes.{id}.{field}");
        place(path("on"), &eye.on)?;
        all(&path("at"), &eye.at, -FAR, FAR)?;
        all(&path("size"), &eye.size, 3.0, 200.0)?;
        within(path("pupil"), eye.pupil, 0.05, 0.95)?;
        moves(path("moves"), &eye.moves)?;
        voice(path("voice"), &eye.voice)?;
        within(path("upper"), eye.upper, 0.0, 1.0)?;
        within(path("lower"), eye.lower, 0.0, 1.0)?;
        for (field, colour) in [("white", &eye.white), ("ink", &eye.ink), ("lid", &eye.lid)] {
            known(path(field), colour)?;
        }
    }
    few("brows", look.brows.values().flatten().count(), EYES)?;
    for (id, brow) in &look.brows {
        let Some(brow) = brow else { continue };
        let path = |field: &str| format!("brows.{id}.{field}");
        place(path("on"), &brow.on)?;
        all(&path("at"), &brow.at, -FAR, FAR)?;
        moves(path("moves"), &brow.moves)?;
        voice(path("voice"), &brow.voice)?;
        within(path("wide"), brow.wide, 5.0, LARGE)?;
        all(&path("thick"), &brow.thick, 1.0, 60.0)?;
        known(path("colour"), &brow.colour)?;
    }
    few("hands", look.hands.values().flatten().count(), HANDS)?;
    for (id, hand) in &look.hands {
        let Some(hand) = hand else { continue };
        let path = |field: &str| format!("hands.{id}.{field}");
        all(&path("at"), &hand.at, -FAR, FAR)?;
        all(&path("shoulder"), &hand.shoulder, -FAR, FAR)?;
        all(&path("thick"), &hand.thick, 0.0, 80.0)?;
        within(path("size"), hand.size, 0.2, 3.0)?;
        if !["body", "red", "blue", "yellow"].contains(&hand.on.as_str()) {
            return Err(format!("{} is {:?}: an arm begins on body, red, blue or yellow", path("on"), hand.on));
        }
        moves(path("moves"), &hand.moves)?;
        voice(path("voice"), &hand.voice)?;
        known(path("colour"), &hand.colour)?;
        known(path("arm"), &hand.arm)?;
    }
    few("solids", look.solids.values().flatten().count(), SOLIDS)?;
    for (id, solid) in &look.solids {
        let Some(solid) = solid else { continue };
        let path = |field: &str| format!("solids.{id}.{field}");
        place(path("on"), &solid.on)?;
        if !["", "eyes", "hands", "thoughts"].contains(&solid.part.as_str()) {
            return Err(format!("{} is {:?}: a solid goes with eyes, hands or thoughts, else leave it out", path("part"), solid.part));
        }
        if let Some(onto) = &solid.onto {
            place(path("onto"), onto)?;
        }
        for (field, value) in [("at", &solid.at), ("by", &solid.by), ("to", &solid.to)] {
            all(&path(field), value, -FAR, FAR)?;
        }
        all(&path("size"), &solid.size, 1.0, LARGE)?;
        all(&path("thick"), &solid.thick, 1.0, 120.0)?;
        moves(path("moves"), &solid.moves)?;
        voice(path("voice"), &solid.voice)?;
        within(path("flat"), solid.flat, 0.1, 3.0)?;
        within(path("shine"), solid.shine, 0.0, 3.0)?;
        known(path("colour"), &solid.colour)?;
        if solid.kind == SolidKind::Wheel && !(2..=12).contains(&solid.shape.len()) {
            return Err(format!("{} has {} places, a wheel needs 2 to 12 of [how far out, how high]", path("shape"), solid.shape.len()));
        }
        for (i, p) in solid.shape.iter().enumerate() {
            all(&format!("{}[{i}]", path("shape")), p, -LARGE, LARGE)?;
        }
    }
    Ok(())
}

/// `#d9a93a` as a number.
fn hex(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    (digits.len() == 6).then(|| u32::from_str_radix(digits, 16).ok()).flatten()
}

impl Look {
    /// A colour by its name or as `#d9a93a`, linear. `check` made sure it is there.
    pub fn colour(&self, name: &str) -> V3 {
        crate::clay::colour(hex(name).or_else(|| hex(self.colours.get(name)?)).unwrap_or(0xff_00ff))
    }

    /// Goes a part of the way to `to`; whether it is there. What can't be half way is there at once.
    pub fn ease(&mut self, to: &Look, part: f32) -> bool {
        let mut there = self.hold.ease(&to.hold, part);
        there &= named(&mut self.blocks, &to.blocks, |a, b| a.ease(b, part));
        there &= named(&mut self.eyes, &to.eyes, |a, b| a.ease(b, part));
        there &= named(&mut self.brows, &to.brows, |a, b| a.ease(b, part));
        there &= named(&mut self.hands, &to.hands, |a, b| a.ease(b, part));
        named(&mut self.solids, &to.solids, |a, b| a.ease(b, part)) && there
    }
}

fn named<T: Clone>(now: &mut Named<Option<T>>, to: &Named<Option<T>>, ease: impl Fn(&mut T, &T) -> bool) -> bool {
    now.retain(|id, _| to.contains_key(id));
    let mut there = true;
    for (id, to) in to {
        match (now.entry(id.clone()).or_default(), to) {
            (Some(now), Some(to)) => there &= ease(now, to),
            (now, to) => *now = to.clone(),
        }
    }
    there
}

/// A number, or some of them, on its way to another.
trait Ease {
    fn ease(&mut self, to: &Self, part: f32) -> bool;
}

impl Ease for f32 {
    fn ease(&mut self, to: &f32, part: f32) -> bool {
        // As near as makes no difference to the eye.
        let there = (to - *self).abs() < 0.004 * to.abs().max(1.0);
        *self = if there { *to } else { *self + (to - *self) * part };
        there
    }
}

impl<const N: usize> Ease for [f32; N] {
    fn ease(&mut self, to: &[f32; N], part: f32) -> bool {
        self.iter_mut().zip(to).fold(true, |there, (now, to)| now.ease(to, part) && there)
    }
}

/// Eases the fields named and takes over the others.
macro_rules! eases {
    ($type:ty: $($field:ident),*) => {
        impl Ease for $type {
            fn ease(&mut self, to: &$type, part: f32) -> bool {
                let before = std::mem::replace(self, to.clone());
                let mut there = true;
                $( let mut now = before.$field; there &= now.ease(&to.$field, part); self.$field = now; )*
                there
            }
        }
    };
}
eases!(Block: turn, around, by);
eases!(Hold: yaw, pitch, roll, bend, squash, gaze);

impl Ease for Option<[f32; 2]> {
    fn ease(&mut self, to: &Self, part: f32) -> bool {
        match (self, to) {
            (Some(now), Some(to)) => now.ease(to, part),
            (now, to) => {
                *now = *to;
                true
            }
        }
    }
}
eases!(Eye: at, size, pupil, upper, lower, tilt);
eases!(Brow: at, wide, bent, thick, lean, lift);
eases!(Hand: at, turn, size, bend, elbow);
eases!(Solid: at, size, turn, by, to, thick);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_change_says_only_what_differs_and_null_takes_away() {
        let mut look = json!({ "colours": { "red": "#ff0000", "white": "#ffffff", "ink": "#000000" }, "eyes": { "left": { "pupil": 0.4 }, "right": {} }, "solids": { "hat": { "at": [1, 2, 3] } } });
        lay(&mut look, &json!({ "eyes": { "left": { "upper": 0.5 }, "right": null }, "solids": { "hat": { "at": [4, 5, 6] } } }));
        let look = read(&look).unwrap();
        assert_eq!((look.eyes["left"].as_ref().unwrap().pupil, look.eyes["left"].as_ref().unwrap().upper), (0.4, 0.5));
        assert_eq!(look.eyes["right"], None);
        assert_eq!(look.solids["hat"].as_ref().unwrap().at, [4.0, 5.0, 6.0]);
    }

    #[test]
    fn a_wrong_look_is_told_where_and_how_to_put_it_right() {
        let says = |look: Value, words: &str| {
            let error = read_all(&look).expect_err(words);
            assert!(error.contains(words), "{error:?} for {words:?}");
        };
        let colours = json!({ "red": "#ff0000", "white": "#ffffff", "ink": "#000000" });
        says(json!({ "colours": colours, "solids": { "cap": { "size": [900, 1, 1] } } }), "solids.cap.size[0] is 900, it goes from 1 to 400");
        says(json!({ "colours": colours, "solids": { "cap": { "sise": [1, 1, 1] } } }), "solids.cap.sise");
        says(json!({ "colours": colours, "solids": { "cap": { "kind": "cone" } } }), "solids.cap.kind");
        says(json!({ "colours": colours, "solids": { "cap": { "colour": "gold" } } }), "there is no colour \"gold\"; name one of colours (ink, red, white)");
        says(json!({ "colours": colours, "solids": { "cap": { "on": "nose" } } }), "nothing is called \"nose\"");
        says(json!({ "colours": { "red": "red" } }), "write it as");
        says(json!({ "when": { "furious": {} } }), "when.furious: there is no such mood");
        says(json!({ "colours": colours, "eyes": { "left": { "slit": [1, 1e39] } } }), "eyes.left.slit[1] is 1e+39, it goes from -1000 to 1000");
        says(json!({ "colours": colours, "eyes": { "left": {} }, "when": { "sad": { "eyes": { "left": { "upper": 3 } } } } }), "when.sad: eyes.left.upper is 3");
        let many: Map<String, Value> = (0..61).map(|i| (format!("s{i}"), json!({}))).collect();
        says(json!({ "colours": colours, "solids": many }), "solids has 61, at most 60");
    }

    #[test]
    fn a_mood_changes_all_or_one_and_brings_nothing_back() {
        let look = json!({
            "colours": { "red": "#ff0000", "white": "#ffffff", "ink": "#000000" },
            "eyes": { "left": {}, "right": {}, "third": null },
            "when": { "sad": {
                "eyes": { "*": { "upper": 0.3 }, "right": { "upper": 0.6 }, "third": { "upper": 0.1 }, "fourth": { "upper": 0.1 } },
                "brows": { "*": { "lift": 3 }, "right": { "lift": 9 } },
                "solids": { "tear": { "at": [120, 90, 90] } },
                "hold": { "bend": 0.1 },
            } },
        });
        let sad = when(&look, &["sad"]).unwrap();
        let upper = |id: &str| sad.eyes.get(id).and_then(|e| e.as_ref()).map(|e| e.upper);
        assert_eq!((upper("left"), upper("right"), upper("third")), (Some(0.3), Some(0.6), None));
        assert!(!sad.eyes.contains_key("fourth") && sad.brows.is_empty(), "a mood makes no part that isn't there");
        assert!(sad.solids.contains_key("tear") && sad.hold.bend == 0.1);
    }

    #[test]
    fn a_look_is_finished_from_what_it_comes_from() {
        let looks = json!({ "base": { "clay": { "round": 20, "depth": 100 } }, "Buddy": { "clay": { "round": 30 } }, "loop": { "from": "loop" } });
        let looks = looks.as_object().unwrap();
        let mine = finish(&json!({ "from": "buddy", "name": "Mine" }), looks).unwrap();
        assert_eq!(mine, json!({ "clay": { "round": 30, "depth": 100 }, "name": "Mine" }));
        assert!(finish(&json!({ "from": "Bob" }), looks).unwrap_err().contains("there are Buddy, loop"));
        assert!(finish(&json!({ "from": "loop" }), looks).unwrap_err().contains("circle"));
    }

    #[test]
    fn it_eases_from_one_pose_to_the_next_and_is_there() {
        let mut now = Look::default();
        now.brows.insert("left".into(), Some(Brow { lift: 0.0, ..Brow::default() }));
        let mut to = now.clone();
        to.brows.insert("left".into(), Some(Brow { lift: 30.0, ..Brow::default() }));
        to.solids.insert("hat".into(), Some(Solid::default()));
        assert!(!now.ease(&to, 0.5));
        assert_eq!(now.brows["left"].as_ref().unwrap().lift, 15.0);
        assert!(now.solids.contains_key("hat"));
        let steps = (0..40).take_while(|_| !now.ease(&to, 0.5)).count();
        assert!(steps < 15, "{steps}");
        assert_eq!(now, to);
    }
}
