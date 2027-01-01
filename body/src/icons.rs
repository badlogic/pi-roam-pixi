//! The signs in his bubble's composer, the same as in Pi's own (the Voice mode plugin's `icons.tsx` and `voice.module.css`): drawn here,
//! so that they are the same on every system, which only shows the picture.

/// What a button of the composer shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    /// Talking with each other.
    Wave,
    /// Speaking what is to be written.
    Dictate,
    /// The person's microphone, and the same struck through.
    Mic,
    MicOff,
    /// His voice, and the same struck through.
    Voice,
    VoiceOff,
    Send,
    /// Ends what he does on the side.
    Stop,
    /// A talk or a dictation that is on, and what goes on in it.
    Orb(Phase),
}

/// What goes on while somebody talks with him or dictates.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// On its way.
    Starting,
    #[default]
    Listening,
    Hearing,
    Thinking,
    Speaking,
}

/// An icon's square in points, as large as the page's.
pub const SIDE: f32 = 20.0;
/// The grid the signs are on, as the page's.
const GRID: f32 = 24.0;

impl Icon {
    /// Its picture, `side` pixels each way, in `colour` (`0xRRGGBB`; an orb has its own): BGRA from the top left, colours times alpha.
    /// `time`, in seconds, turns and breathes what moves.
    pub fn draw(self, side: usize, colour: u32, time: f32) -> Vec<u32> {
        let unit = GRID / side as f32;
        let places = (0..side * side).map(|i| (((i % side) as f32 + 0.5) * unit, ((i / side) as f32 + 0.5) * unit));
        if let Icon::Orb(phase) = self {
            return places.map(|(x, y)| orb(phase, x - GRID / 2.0, y - GRID / 2.0, unit, time)).collect();
        }
        let ink = rgb(colour);
        places.map(|(x, y)| pixel(ink, (0.5 - (self.away(x, y) - 1.0) / unit).clamp(0.0, 1.0))).collect()
    }

    /// How far a place is from the middle of its lines, which are 2 wide.
    fn away(self, x: f32, y: f32) -> f32 {
        let line = |from: [f32; 2], to: [f32; 2]| along(x, y, from, to);
        let lines = |all: &[[f32; 4]]| all.iter().map(|l| line([l[0], l[1]], [l[2], l[3]])).fold(f32::MAX, f32::min);
        /// The lower half of a ring, with round ends.
        fn cup(x: f32, y: f32, middle: [f32; 2], radius: f32) -> f32 {
            let (dx, dy) = (x - middle[0], y - middle[1]);
            if dy > 0.0 { (dx.hypot(dy) - radius).abs() } else { (dx.abs() - radius).hypot(dy) }
        }
        match self {
            Icon::Wave => lines(&[[4.0, 10.5, 4.0, 13.5], [8.0, 7.5, 8.0, 16.5], [12.0, 4.0, 12.0, 20.0], [16.0, 7.5, 16.0, 16.5], [20.0, 10.5, 20.0, 13.5]]),
            Icon::Dictate => {
                let head = (line([7.0, 5.5], [7.0, 10.5]) - 2.5).abs();
                head.min(cup(x, y, [7.0, 11.0], 5.5)).min(lines(&[[7.0, 16.5, 7.0, 21.0], [15.0, 5.0, 22.5, 5.0], [16.5, 10.5, 22.5, 10.5], [15.0, 16.0, 20.0, 16.0]]))
            }
            Icon::Mic | Icon::MicOff => {
                let head = (line([12.0, 6.0], [12.0, 11.0]) - 3.0).abs();
                let mic = head.min(cup(x, y, [12.0, 11.0], 7.0)).min(line([12.0, 18.0], [12.0, 21.0]));
                if self == Icon::MicOff { mic.min(line([4.0, 3.0], [20.0, 21.0])) } else { mic }
            }
            Icon::Voice | Icon::VoiceOff => {
                let cone = lines(&[[11.0, 5.0, 6.0, 9.0], [6.0, 9.0, 2.5, 9.0], [2.5, 9.0, 2.5, 15.0], [2.5, 15.0, 6.0, 15.0], [6.0, 15.0, 11.0, 19.0], [11.0, 19.0, 11.0, 5.0]]);
                // Parts of rings towards the right.
                let sound = |radius: f32, half: f32| {
                    let (dx, dy) = (x - 12.0, (y - 12.0).abs());
                    let end = [radius * half.cos(), radius * half.sin()];
                    if dy.atan2(dx) < half { (dx.hypot(dy) - radius).abs() } else { (dx - end[0]).hypot(dy - end[1]) }
                };
                let voice = cone.min(sound(5.0, 0.72)).min(sound(9.6, 0.78));
                if self == Icon::VoiceOff { voice.min(line([4.0, 3.0], [20.0, 21.0])) } else { voice }
            }
            Icon::Send => lines(&[[12.0, 20.0, 12.0, 4.5], [5.5, 11.0, 12.0, 4.5], [18.5, 11.0, 12.0, 4.5]]),
            Icon::Stop => lines(&[[7.0, 7.0, 17.0, 17.0], [17.0, 7.0, 7.0, 17.0]]),
            Icon::Orb(_) => f32::MAX,
        }
    }
}

/// The light that says what goes on: its colours and how it moves are the page's.
fn orb(phase: Phase, x: f32, y: f32, unit: f32, time: f32) -> u32 {
    let wave = (time * std::f32::consts::TAU / if phase == Phase::Starting { 1.0 } else { 2.4 }).cos() * 0.5 + 0.5;
    let (colour, size, clear) = match phase {
        Phase::Starting => (0x7b8cff, 0.85 + 0.15 * wave, 0.5),
        Phase::Listening => (0x7b8cff, 0.85 + 0.15 * wave, 0.8 + 0.2 * wave),
        Phase::Hearing => (0x2fb36b, 1.0 + 0.12 * (time * 9.0).sin().abs(), 1.0),
        Phase::Thinking => (0xe0a020, 1.0, 1.0),
        Phase::Speaking => (0xa26bff, 1.0 + 0.12 * (time * 7.0).sin().abs(), 1.0),
    };
    let (colour, radius) = (rgb(colour), 9.6 * size);
    let mixed = |to: [f32; 3], part: f32| [0, 1, 2].map(|i| colour[i] + (to[i] - colour[i]) * part.clamp(0.0, 1.0));
    let ink = if phase == Phase::Thinking {
        // White goes around in it.
        let around = (y.atan2(x) / std::f32::consts::TAU + 0.25 - time / 1.2).rem_euclid(1.0);
        mixed([1.0; 3], 1.0 - (around * 2.0 - 1.0).abs())
    } else {
        // Lit from the top left.
        let from = (x + radius * 0.3).hypot(y + radius * 0.4) / (radius * 1.6);
        if from < 0.55 { mixed([1.0; 3], 1.0 - from / 0.55) } else { mixed([0.0; 3], (from - 0.55) / 0.45 * 0.4) }
    };
    pixel(ink, (0.5 - (x.hypot(y) - radius) / unit).clamp(0.0, 1.0) * clear)
}

fn rgb(colour: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (colour >> shift & 0xff) as f32 / 255.0)
}

fn pixel(ink: [f32; 3], alpha: f32) -> u32 {
    let part = |v: f32| (v * alpha * 255.0).round() as u32;
    ((alpha * 255.0).round() as u32) << 24 | part(ink[0]) << 16 | part(ink[1]) << 8 | part(ink[2])
}

/// How far a place is from a line.
fn along(x: f32, y: f32, from: [f32; 2], to: [f32; 2]) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let part = (((x - from[0]) * dx + (y - from[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - from[0] - dx * part).hypot(y - from[1] - dy * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_is_drawn_within_its_square_and_no_colour_is_above_its_alpha() {
        let phases = [Phase::Starting, Phase::Listening, Phase::Hearing, Phase::Thinking, Phase::Speaking].map(Icon::Orb);
        for icon in [Icon::Wave, Icon::Dictate, Icon::Mic, Icon::MicOff, Icon::Voice, Icon::VoiceOff, Icon::Send, Icon::Stop].into_iter().chain(phases) {
            let pixels = icon.draw(40, 0x111111, 0.3);
            let inked = pixels.iter().filter(|p| **p >> 24 > 90).count();
            assert!((90..1400).contains(&inked), "{icon:?} covers {inked} of 1600");
            assert!([0, 39, 1560, 1599].iter().all(|corner| pixels[*corner] == 0), "{icon:?} in a corner");
            assert!(pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "{icon:?}");
        }
    }
}
