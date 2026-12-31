//! His switches as pictures, for looking at them: `cargo run --example bar FOLDER`, one PPM each on white.

use desktop_creature::bar::Bar;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let talks = Bar { on: true, mic: true, deaf: false, voice: true, hears: false };
    let all = [("begin", Bar { on: false, ..talks }), ("listens", talks), ("hears", Bar { hears: true, ..talks }), ("muted", Bar { mic: false, ..talks }), ("silent", Bar { voice: false, ..talks }), ("both", Bar { mic: false, voice: false, ..talks })];
    for (name, bar) in all {
        let (width, height, pixels) = bar.draw(3.0);
        let mut out = format!("P6 {width} {height} 255\n").into_bytes();
        out.extend(pixels.iter().flat_map(|p| [16, 8, 0].map(|s| ((p >> s & 0xff) + 255 - (p >> 24)).min(255) as u8)));
        std::fs::write(format!("{folder}/{name}.ppm"), out).expect("written");
    }
}
