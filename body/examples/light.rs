//! The light at him as pictures, for looking at it: `cargo run --example light FILE`, one PPM on light and dark.

use desktop_creature::icons::Phase;
use desktop_creature::light::Light;

fn main() {
    let file = std::env::args().nth(1).expect("a file");
    let open = Light { phase: Phase::Listening, mic: true, voice: true };
    let all = [open, Light { phase: Phase::Hearing, ..open }, Light { phase: Phase::Thinking, ..open }, Light { phase: Phase::Speaking, ..open }, Light { mic: false, ..open }, Light { voice: false, ..open }, Light { mic: false, voice: false, ..open }];
    let drawn: Vec<_> = all.iter().map(|light| light.draw(4.0, 0.3)).collect();
    let width: usize = drawn.iter().map(|d| d.0 + 20).sum();
    let mut out = format!("P6 {width} 160 255\n").into_bytes();
    for (row, back) in (0..160).map(|row| (row % 80, if row < 80 { 0xf3 } else { 0x20 })) {
        for (wide, _, pixels) in &drawn {
            let line = pixels[row * wide..][..*wide].iter().copied().chain(std::iter::repeat_n(0, 20));
            out.extend(line.flat_map(|p| [16, 8, 0].map(|s| ((p >> s & 0xff) + (255 - (p >> 24)) * back / 255).min(255) as u8)));
        }
    }
    std::fs::write(file, out).expect("written");
}
