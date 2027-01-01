//! The small light at him while somebody talks or dictates and his bubble is closed: that he listens has to be plain at a glance. It is
//! the one in the composer, and beside it what is muted. Nothing to click: the pointer goes to what lies below.

use crate::icons::{Icon, Phase};

/// What it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub phase: Phase,
    /// The person's microphone is open.
    pub mic: bool,
    /// He is heard.
    pub voice: bool,
}

/// One sign's square, in points.
const SIDE: f32 = 20.0;
/// A muted sign stands on white, or it would be lost over a dark window.
const PLATE: f32 = 9.5;

impl Light {
    fn signs(&self) -> Vec<Icon> {
        let mut all = vec![Icon::Orb(self.phase)];
        all.extend((!self.mic).then_some(Icon::MicOff));
        all.extend((!self.voice).then_some(Icon::VoiceOff));
        all
    }

    /// Its width and height in points.
    pub fn size(&self) -> (f32, f32) {
        (SIDE * self.signs().len() as f32, SIDE)
    }

    /// Whether its picture changes with time.
    pub fn moves(&self) -> bool {
        self.phase != Phase::Listening
    }

    /// Its picture at `scale` pixels a point: BGRA from the top left, colours times alpha; and how many pixels each way.
    pub fn draw(&self, scale: f32, time: f32) -> (usize, usize, Vec<u32>) {
        let side = (SIDE * scale).round() as usize;
        let signs = self.signs();
        let width = side * signs.len();
        let mut pixels = vec![0; width * side];
        for (at, sign) in signs.into_iter().enumerate() {
            let plate = !matches!(sign, Icon::Orb(_));
            // The sign itself is smaller than its square.
            let small = if plate { side * 13 / 20 } else { side * 16 / 20 };
            let edge = (side - small) / 2;
            let picture = sign.draw(small, 0xc4302b, time);
            for row in 0..side {
                for column in 0..side {
                    let to = &mut pixels[row * width + at * side + column];
                    if plate {
                        let middle = side as f32 / 2.0;
                        let away = (column as f32 + 0.5 - middle).hypot(row as f32 + 0.5 - middle);
                        let alpha = ((PLATE * scale - away + 0.5).clamp(0.0, 1.0) * 242.0) as u32;
                        *to = alpha << 24 | alpha << 16 | alpha << 8 | alpha;
                    }
                    if (edge..edge + small).contains(&row) && (edge..edge + small).contains(&column) {
                        *to = over(picture[(row - edge) * small + column - edge], *to);
                    }
                }
            }
        }
        (width, side, pixels)
    }
}

fn over(top: u32, below: u32) -> u32 {
    let clear = 255 - (top >> 24);
    [24, 16, 8, 0].iter().fold(0, |all, shift| all | ((top >> shift & 0xff) + (below >> shift & 0xff) * clear / 255).min(255) << shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_muted_stands_beside_the_light_and_red() {
        let open = Light { phase: Phase::Listening, mic: true, voice: true };
        let muted = Light { mic: false, voice: false, ..open };
        assert_eq!((open.size().0, muted.size().0), (SIDE, 3.0 * SIDE));
        let red = |light: Light| {
            let (width, height, pixels) = light.draw(2.0, 0.0);
            assert_eq!(pixels.len(), width * height);
            assert!(pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "a colour above its alpha");
            pixels.iter().filter(|p| **p >> 16 & 0xff > 150 && **p >> 8 & 0xff < 90).count()
        };
        assert_eq!(red(open), 0);
        assert!(red(muted) > 100);
        assert!(!open.moves() && Light { phase: Phase::Thinking, ..open }.moves());
    }
}
