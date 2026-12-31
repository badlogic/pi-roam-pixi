//! What he says aloud. Each system plays it in its own way (`system/*/sound.rs`); without one, as in tests and on a page, nobody
//! hears anything.

/// Plays what comes in pieces, in order, one after the other: 16 bit samples of one channel, little endian.
pub trait Sound {
    /// Another piece, of `rate` samples a second.
    fn play(&mut self, rate: u32, samples: &[u8]);
    /// Quiet at once; what waited is dropped.
    fn hush(&mut self);
    /// Whether something is heard, or about to be.
    fn plays(&self) -> bool;
    /// Now and then while it plays, and for a moment after: starts, and lets go of the speaker.
    fn tick(&mut self);
    /// Whether another program uses the microphone: somebody is in a call, or records.
    fn is_recorded(&self) -> bool {
        false
    }
    /// Opens or closes the microphone; what it hears goes to `wire::heard`. While it is open the system takes his own voice out of that.
    fn listen(&mut self, _on: bool) {}
    /// How it is with the microphone.
    fn mic(&self) -> Mic {
        Mic::Closed
    }
}

/// What became of the microphone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mic {
    #[default]
    Closed,
    /// Somebody is asked for it just now.
    Asks,
    Open,
    /// The system doesn't give it to him.
    Denied,
    /// There is none, or it can't be opened.
    Missing,
}

/// So much has to be there before it starts, in seconds; and so long it is waited for.
pub const AHEAD: f32 = 0.2;
/// So long after the last sound the speaker is let go.
pub const LETS_GO: f32 = 2.0;

/// Nobody hears him.
#[derive(Default)]
pub struct Silent;

impl Sound for Silent {
    fn play(&mut self, _: u32, _: &[u8]) {}
    fn hush(&mut self) {}
    fn plays(&self) -> bool {
        false
    }
    fn tick(&mut self) {}
}
