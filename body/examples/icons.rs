//! The composer's signs as pictures: `cargo run --example icons FILE`, one PPM, each 80 pixels wide on the composer's grey.

use desktop_creature::icons::{Icon, Phase};

fn main() {
    let file = std::env::args().nth(1).expect("a file");
    let phases = [Phase::Starting, Phase::Listening, Phase::Hearing, Phase::Thinking, Phase::Speaking].map(Icon::Orb);
    let all: Vec<Icon> = [Icon::Wave, Icon::Dictate, Icon::Mic, Icon::MicOff, Icon::Voice, Icon::VoiceOff, Icon::Send].into_iter().chain(phases).collect();
    let drawn: Vec<Vec<u32>> = all.iter().map(|icon| icon.draw(80, if matches!(icon, Icon::MicOff | Icon::VoiceOff) { 0xc4302b } else { 0x111111 }, 0.3)).collect();
    let mut out = format!("P6 {} 80 255\n", 80 * all.len()).into_bytes();
    for row in 0..80 {
        for picture in &drawn {
            out.extend(picture[row * 80..][..80].iter().flat_map(|p| [16, 8, 0].map(|s| ((p >> s & 0xff) + (255 - (p >> 24)) * 0xee / 255).min(255) as u8)));
        }
    }
    std::fs::write(file, out).expect("written");
}
