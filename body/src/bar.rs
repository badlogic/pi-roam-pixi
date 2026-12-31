//! The small switches at his side while somebody talks with him: his ears, his voice, the end of it. Drawn here, so that they are the
//! same on every system, which only shows the picture (`App::frame`) and tells where it was clicked.

/// What a switch does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Switch {
    /// Begins a conversation.
    Talk,
    /// Opens and closes the microphone.
    Mic,
    /// Has him say what he answers, or only write it.
    Voice,
    /// Ends the conversation.
    End,
}

/// Which switches there are, and how they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub on: bool,
    /// The microphone is open, or to be.
    pub mic: bool,
    /// macOS or Windows gives no microphone, or asks somebody just now.
    pub deaf: bool,
    pub voice: bool,
    /// Somebody is heard.
    pub hears: bool,
}

/// A switch is so large, and the room around them so wide.
const SIDE: f32 = 30.0;
const PAD: f32 = 4.0;

/// Colours with their alpha.
const BACK: [f32; 4] = [0.11, 0.12, 0.14, 0.88];
const LINE: [f32; 4] = [1.0, 1.0, 1.0, 0.16];
const ICON: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const OFF: [f32; 4] = [0.86, 0.23, 0.22, 1.0];
const HEARS: [f32; 4] = [0.16, 0.55, 0.36, 1.0];

impl Bar {
    pub fn switches(&self) -> &'static [Switch] {
        if self.on { &[Switch::Mic, Switch::Voice, Switch::End] } else { &[Switch::Talk] }
    }

    /// Its width and height in points.
    pub fn size(&self) -> (f32, f32) {
        (SIDE + 2.0 * PAD, SIDE * self.switches().len() as f32 + 2.0 * PAD)
    }

    /// The switch at a place in it, in points from its top left.
    pub fn at(&self, y: f32) -> Switch {
        let all = self.switches();
        all[(((y - PAD) / SIDE).max(0.0) as usize).min(all.len() - 1)]
    }

    /// What a switch says about itself.
    pub fn title(&self, switch: Switch) -> &'static str {
        match switch {
            Switch::Talk => "Talk with him",
            Switch::Mic if self.deaf => "He can't hear you",
            Switch::Mic if self.mic => "He hears you: mute your microphone",
            Switch::Mic => "Your microphone is off: turn it on",
            Switch::Voice if self.voice => "Mute him",
            Switch::Voice => "He is muted: let him speak",
            Switch::End => "End the conversation",
        }
    }

    /// Its picture at `scale` pixels a point: BGRA from the top left, colours times alpha; and how many pixels each way.
    pub fn draw(&self, scale: f32) -> (usize, usize, Vec<u32>) {
        let (wide, high) = self.size();
        let (width, height) = ((wide * scale).round() as usize, (high * scale).round() as usize);
        let mut pixels = Vec::with_capacity(width * height);
        for row in 0..height {
            for column in 0..width {
                let (x, y) = ((column as f32 + 0.5) / scale, (row as f32 + 0.5) / scale);
                let edge = capsule(x, y, [wide / 2.0, wide / 2.0], [wide / 2.0, high - wide / 2.0], wide / 2.0);
                let mut pixel = [0.0; 4];
                lay(&mut pixel, BACK, edge, scale);
                lay(&mut pixel, LINE, (edge + 0.5).abs() - 0.5, scale);
                let at = (((y - PAD) / SIDE).max(0.0) as usize).min(self.switches().len() - 1);
                self.icon(&mut pixel, self.switches()[at], x - wide / 2.0, y - PAD - SIDE * (at as f32 + 0.5), scale);
                let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                pixels.push(part(pixel[3]) << 24 | part(pixel[0]) << 16 | part(pixel[1]) << 8 | part(pixel[2]));
            }
        }
        (width, height, pixels)
    }

    /// One switch around its middle.
    fn icon(&self, pixel: &mut [f32; 4], switch: Switch, x: f32, y: f32, scale: f32) {
        let ground = match switch {
            Switch::Mic if !self.mic || self.deaf => Some(OFF),
            Switch::Mic if self.hears => Some(HEARS),
            Switch::Voice if !self.voice => Some(OFF),
            _ => None,
        };
        if let Some(colour) = ground {
            lay(pixel, colour, x.hypot(y) - 13.0, scale);
        }
        let shape = match switch {
            Switch::Talk | Switch::Mic => {
                let head = capsule(x, y, [0.0, -4.4], [0.0, -0.4], 2.7);
                let cup = arc(x, y + 0.6, 5.2, |_, y| y > 0.0);
                head.min(cup).min(capsule(x, y, [0.0, 5.2], [0.0, 7.4], 0.8)).min(capsule(x, y, [-2.6, 7.6], [2.6, 7.6], 0.8))
            }
            Switch::Voice => {
                let cone = polygon(x, y, &[[-7.4, -2.4], [-4.6, -2.4], [-0.6, -5.8], [-0.6, 5.8], [-4.6, 2.4], [-7.4, 2.4]]);
                let near = arc(x + 0.4, y, 4.2, |x, y| x > y.abs());
                cone.min(near).min(arc(x + 0.4, y, 7.4, |x, y| x > y.abs()))
            }
            Switch::End => capsule(x, y, [-4.4, -4.4], [4.4, 4.4], 1.0).min(capsule(x, y, [-4.4, 4.4], [4.4, -4.4], 1.0)),
        };
        let crossed = ground == Some(OFF);
        let slash = capsule(x, y, [-7.0, -7.6], [7.0, 7.6], 0.9);
        // Around the line it is clear, so that both are seen.
        lay(pixel, ICON, if crossed { shape.max(1.1 - slash) } else { shape }, scale);
        if crossed {
            lay(pixel, ICON, slash, scale);
        }
    }
}

/// Lays `colour` over `pixel` where `out` is below 0, smooth at the edge.
fn lay(pixel: &mut [f32; 4], colour: [f32; 4], out: f32, scale: f32) {
    let alpha = (0.5 - out * scale).clamp(0.0, 1.0) * colour[3];
    for (i, part) in pixel.iter_mut().enumerate() {
        *part = *part * (1.0 - alpha) + if i == 3 { alpha } else { colour[i] * alpha };
    }
}

/// How far a place is from a line with round ends, so thick.
fn capsule(x: f32, y: f32, from: [f32; 2], to: [f32; 2], thick: f32) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx * dx + dy * dy;
    let along = if long > 0.0 { (((x - from[0]) * dx + (y - from[1]) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
    (x - from[0] - dx * along).hypot(y - from[1] - dy * along) - thick
}

/// A part of a ring.
fn arc(x: f32, y: f32, radius: f32, part: impl Fn(f32, f32) -> bool) -> f32 {
    if part(x, y) { (x.hypot(y) - radius).abs() - 0.8 } else { f32::MAX }
}

fn polygon(x: f32, y: f32, corners: &[[f32; 2]]) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    for (i, to) in corners.iter().enumerate() {
        let from = corners[(i + corners.len() - 1) % corners.len()];
        near = near.min(capsule(x, y, from, *to, 0.0));
        if (from[1] > y) != (to[1] > y) && x < (to[0] - from[0]) * (y - from[1]) / (to[1] - from[1]) + from[0] {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALKS: Bar = Bar { on: true, mic: true, deaf: false, voice: true, hears: false };

    #[test]
    fn each_switch_is_where_it_is_drawn() {
        assert_eq!([10.0, 40.0, 70.0, 500.0].map(|y| TALKS.at(y)), [Switch::Mic, Switch::Voice, Switch::End, Switch::End]);
        assert_eq!(Bar { on: false, ..TALKS }.at(-3.0), Switch::Talk);
    }

    #[test]
    fn what_is_off_is_red_and_the_corners_are_clear() {
        let red = |bar: Bar, row: f32| {
            let (width, _, pixels) = bar.draw(2.0);
            let at = pixels[(row * 2.0) as usize * width + width / 2 + 22];
            at >> 16 & 0xff > 150 && at >> 8 & 0xff < 100
        };
        assert!(!red(TALKS, 19.0) && !red(TALKS, 49.0));
        assert!(red(Bar { mic: false, ..TALKS }, 19.0) && red(Bar { deaf: true, ..TALKS }, 19.0) && red(Bar { voice: false, ..TALKS }, 49.0));
        let (width, height, pixels) = TALKS.draw(2.0);
        assert_eq!((width, height, pixels.len(), pixels[0]), (76, 196, 76 * 196, 0));
        assert!(pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "a colour above its alpha");
    }
}
