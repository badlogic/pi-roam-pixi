//! His side of the protocol (`docs/protocol.md`): frames over standard input and output, JSON in them.

use std::io::{self, Read, Write};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::composer::Mode;
use crate::icons::Phase;

/// Which body this is: the tag it is released under (`README.md`, "A new body").
pub const BODY: &str = "body-v12";

pub const PROTOCOL: u32 = 1;

pub const HELLO: u8 = 1;
pub const REQUEST: u8 = 2;
pub const ANSWER: u8 = 3;
pub const FAILURE: u8 = 4;
pub const EVENT: u8 = 5;
/// His voice, from the plugin: the id is its rate, the body its samples.
pub const VOICE: u8 = 6;
/// What the microphone hears, from him: 16 kHz, 16 bit samples of one channel; the id is 0.
pub const HEARD: u8 = 7;
/// What a person would do, for the stand-in without a desktop alone (`system/still.rs`).
pub const HAND: u8 = 9;

/// The most one frame carries; nothing here is longer.
const FRAME_MAX: u32 = 1 << 20;

/// How he feels, on his face.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    #[default]
    Calm,
    Happy,
    Sad,
    Angry,
    Love,
    Surprised,
    Sleepy,
}

/// What the session does, as far as he shows it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Work {
    #[default]
    Think,
    /// Reads or searches.
    Read,
    Write,
    /// Runs a command.
    Run,
    /// Waits for somebody's yes.
    Wait,
}

/// Something he does on the side, while he can be talked to.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Aside {
    pub id: String,
    pub work: Work,
    /// What it is, as a person reads it: "Looking through your Downloads".
    pub name: String,
    /// How long he has been at it.
    pub seconds: f32,
}

/// How something he did on the side ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Ended {
    Done,
    Failed,
}

/// What the plugin asks of him.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum Request {
    Ping,
    /// What is on the desktop, and where he is.
    Look,
    /// Shows `text` in his bubble; `hint` stands in the empty field.
    Say { text: String, hint: String },
    /// The same with buttons. The answer comes as an event that names `ask`.
    Ask { ask: String, text: String, buttons: Vec<String>, hint: String },
    /// Takes the question back, when it still stands.
    Unask { ask: String },
    /// Goes to a window; answered once he is there.
    Go { window: String },
    Mood { mood: Mood, seconds: f32 },
    /// Puts on a finished look (`docs/looks.md`), so large. He is not to be seen before the first.
    Wear { look: Value, size: f32 },
    /// Stops what he says aloud, at once.
    Hush,
    /// Shows an exchange in his bubble: what the person said, as it was understood, and his answer, or that one is on its way.
    /// `open`: the bubble opens for it; else only what stands in it is another.
    Show { mine: String, text: String, thinks: bool, open: bool },
    /// Talking and dictating: whether there is speech for it (`can`), what is on, whether the microphone is open and he is heard, and the
    /// letter that mutes the microphone meanwhile.
    Talk { can: bool, mode: Mode, mic: bool, voice: bool, key: char },
    /// Whether he looks at the window somebody sets him down on, and tells of it.
    Looks { on: bool },
    /// All he does on the side now, and how what is no longer there ended; none: it was stopped, or nothing ended.
    Aside {
        now: Vec<Aside>,
        #[serde(default)]
        ended: Option<Ended>,
    },
    /// What goes on in it now.
    Phase { phase: Phase },
    /// Dictated words for the field, in place of the last that weren't `done`.
    Dictated { text: String, done: bool },
    /// Whether the session works on something, and what it does now; `answered`: it is done, and the answer is there.
    Busy {
        on: bool,
        #[serde(default)]
        work: Work,
        #[serde(default)]
        answered: bool,
    },
}

/// What he tells the plugin.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Answer(u32, Value),
    Failure(u32, &'static str, String),
    Event(Value),
}

/// What comes in.
#[derive(Debug, PartialEq)]
pub enum Heard {
    /// A frame's kind, id and body.
    Message(u8, u32, Vec<u8>),
    /// The input ended, or can't be read any further.
    End,
}

/// Reads standard input on a thread of its own and gives `take` everything that comes, `End` last.
pub fn listen(take: impl Fn(Heard) + Send + 'static) {
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            match read(&mut input) {
                Ok(Some((kind, id, body))) => take(Heard::Message(kind, id, body)),
                Ok(None) => break,
                Err(error) => {
                    eprintln!("the plugin broke the protocol: {error}");
                    break;
                }
            }
        }
        take(Heard::End);
    });
}

/// Reads the next frame; `None` at the end of the input.
pub fn read(input: &mut impl Read) -> io::Result<Option<(u8, u32, Vec<u8>)>> {
    let mut length = [0; 4];
    match input.read_exact(&mut length) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let length = u32::from_le_bytes(length);
    if !(5..=FRAME_MAX).contains(&length) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("a frame of {length} bytes")));
    }
    let mut frame = vec![0; length as usize];
    input.read_exact(&mut frame)?;
    let id = u32::from_le_bytes([frame[1], frame[2], frame[3], frame[4]]);
    Ok(Some((frame[0], id, frame.split_off(5))))
}

pub fn write(output: &mut impl Write, kind: u8, id: u32, body: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(body.len() + 9);
    frame.extend((body.len() as u32 + 5).to_le_bytes());
    frame.push(kind);
    frame.extend(id.to_le_bytes());
    frame.extend(body);
    output.write_all(&frame)?;
    output.flush()
}

/// Gives the plugin what the microphone hears, from whatever thread has it.
pub fn heard(samples: &[u8]) {
    // Nobody wants him any more.
    if write(&mut io::stdout().lock(), HEARD, 0, samples).is_err() {
        std::process::exit(0);
    }
}

pub fn hello(output: &mut impl Write) -> io::Result<()> {
    let body = json!({ "protocol": PROTOCOL, "version": BODY, "system": std::env::consts::OS });
    write(output, HELLO, 0, body.to_string().as_bytes())
}

pub fn tell(output: &mut impl Write, said: &Said) -> io::Result<()> {
    match said {
        Said::Answer(id, body) => write(output, ANSWER, *id, body.to_string().as_bytes()),
        Said::Failure(id, code, message) => write(output, FAILURE, *id, json!({ "code": code, "message": message }).to_string().as_bytes()),
        Said::Event(body) => write(output, EVENT, 0, body.to_string().as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_comes_back_as_it_went() {
        let mut bytes = Vec::new();
        write(&mut bytes, REQUEST, 7, b"{\"do\":\"ping\"}").unwrap();
        write(&mut bytes, REQUEST, 8, b"").unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(read(&mut input).unwrap(), Some((REQUEST, 7, b"{\"do\":\"ping\"}".to_vec())));
        assert_eq!(read(&mut input).unwrap(), Some((REQUEST, 8, Vec::new())));
        assert_eq!(read(&mut input).unwrap(), None);
    }

    #[test]
    fn a_frame_out_of_bounds_or_cut_off_is_an_error() {
        assert!(read(&mut [0, 0, 0, 0].as_slice()).is_err());
        assert!(read(&mut [255, 255, 255, 255, 1].as_slice()).is_err());
        assert!(read(&mut [9, 0, 0, 0, 1, 0].as_slice()).is_err());
    }

    #[test]
    fn requests_are_read_by_their_names() {
        let read = |text: &str| serde_json::from_str::<Request>(text);
        assert_eq!(read(r#"{"do":"go","window":"Notes"}"#).unwrap(), Request::Go { window: "Notes".into() });
        assert_eq!(read(r#"{"do":"mood","mood":"love","seconds":3}"#).unwrap(), Request::Mood { mood: Mood::Love, seconds: 3.0 });
        assert!(read(r#"{"do":"dance"}"#).is_err());
        assert!(read(r#"{"do":"mood","mood":"furious","seconds":3}"#).is_err());
    }
}
