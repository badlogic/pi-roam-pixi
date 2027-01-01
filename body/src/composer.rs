//! The field in his bubble and the buttons in it, as in Pi's own composer with the Voice mode plugin: talking, dictating, the two mutes,
//! sending. What they do is `App::pressed`'s; each system shows them in its own way.

use crate::icons::{Icon, Phase};

/// What the microphone is for just now.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// It is closed.
    #[default]
    Write,
    /// They talk with each other.
    Talk,
    /// What is said goes into the field.
    Dictate,
}

/// How the field stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Composer {
    /// There is speech: one can talk and dictate.
    pub can: bool,
    pub mode: Mode,
    /// While nothing is on, `Speaking`: he reads something aloud.
    pub phase: Phase,
    /// The person's microphone is open.
    pub mic: bool,
    /// He is heard.
    pub voice: bool,
}

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    /// Begins a talk; while he speaks it only stops that, else it ends it.
    Talk,
    Dictate,
    Mic,
    Voice,
    /// Sends what stands in the field.
    Send,
}

/// What colour a sign has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Ink,
    /// There is nothing to send.
    Idle,
    Sends,
    Off,
}

impl Tone {
    /// `0xRRGGBB`, as the page has it.
    pub fn colour(self, dark: bool) -> u32 {
        match (self, dark) {
            (Tone::Ink, false) => 0x111111,
            (Tone::Ink, true) => 0xececec,
            (Tone::Idle, false) => 0x9fb6c2,
            (Tone::Idle, true) => 0x5d7480,
            (Tone::Sends, false) => 0x1b6a8e,
            (Tone::Sends, true) => 0x6cc0e4,
            (Tone::Off, false) => 0xc4302b,
            (Tone::Off, true) => 0xff6b64,
        }
    }
}

/// A button as it is to be seen, and what it says about itself.
pub type Sign = (Button, Icon, Tone, &'static str);

impl Composer {
    /// The buttons from left to right; `written`: something stands in the field.
    pub fn signs(&self, written: bool) -> Vec<Sign> {
        let Composer { can, mode, phase, mic, voice } = *self;
        let speaks = phase == Phase::Speaking;
        let light = |title| (Button::Talk, Icon::Orb(phase), Tone::Ink, title);
        let mute = if mic { (Button::Mic, Icon::Mic, Tone::Ink, "Mute your microphone") } else { (Button::Mic, Icon::MicOff, Tone::Off, "Unmute your microphone") };
        let dictate = (Button::Dictate, Icon::Dictate, Tone::Ink, "Dictate");
        let mut all = match mode {
            Mode::Write if speaks && can => vec![light("Stop what he says"), dictate],
            Mode::Write if speaks => vec![light("Stop what he says")],
            Mode::Write if !can => Vec::new(),
            Mode::Write => vec![(Button::Talk, Icon::Wave, Tone::Ink, "Talk with him"), dictate],
            Mode::Dictate => vec![(Button::Dictate, Icon::Orb(phase), Tone::Ink, "End dictation"), mute],
            Mode::Talk => {
                let his = if voice { (Button::Voice, Icon::Voice, Tone::Ink, "Mute him") } else { (Button::Voice, Icon::VoiceOff, Tone::Off, "Unmute him") };
                vec![light(if speaks { "Stop what he says" } else { "End the talk" }), his, mute]
            }
        };
        all.push((Button::Send, Icon::Send, if written { Tone::Sends } else { Tone::Idle }, "Send"));
        all
    }
}
