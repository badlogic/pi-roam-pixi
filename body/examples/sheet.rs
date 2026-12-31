//! For working on his look, without a desktop: his poses on one sheet, and how long one takes to draw.
//!   cargo run --release --example sheet -- sheet.ppm

use std::io::Write;
use std::time::Instant;

use desktop_creature::life::{Act, Life, Place};
use desktop_creature::paint::Painter;
use desktop_creature::pose::{meshes, parts};
use desktop_creature::wire::Mood;
use desktop_creature::world::point;

fn main() {
    let still = || {
        let mut life = Life::new(1);
        life.place = Place::Ground;
        life.gaze = point(0.2, 0.0);
        life
    };
    let with = |change: &dyn Fn(&mut Life)| {
        let mut life = still();
        change(&mut life);
        life
    };
    let poses = [
        still(),
        with(&|l| l.gaze = point(-0.9, -0.5)),
        with(&|l| l.gaze = point(0.9, 0.5)),
        with(&|l| (l.act, l.stride, l.squash) = (Act::Walk { to: 0.0 }, 0.15, 0.02)),
        with(&|l| (l.act, l.stride, l.squash, l.facing) = (Act::Walk { to: 0.0 }, 0.4, 0.02, -1.0)),
        with(&|l| (l.act, l.lids) = (Act::Sleep, 0.0)),
        with(&|l| l.act = Act::Sit { until: 9.0 }),
        with(&|l| (l.act, l.mood) = (Act::Wave { until: 9.0 }, Mood::Happy)),
        with(&|l| l.mood = Mood::Angry),
        with(&|l| l.mood = Mood::Sad),
        with(&|l| l.mood = Mood::Love),
        with(&|l| l.mood = Mood::Surprised),
        with(&|l| (l.busy, l.gaze) = (true, point(0.25, -0.9))),
        with(&|l| l.squash = 0.35),
        with(&|l| (l.place, l.angle) = (Place::Air, 0.9)),
        with(&|l| l.place = Place::Cling { window: 1, at: point(0.0, 0.0) }),
    ];
    let mut painter = Painter::new(meshes(), 2.0);
    let (size, columns) = (painter.size, 6);
    let rows = poses.len().div_ceil(columns);
    let mut sheet = vec![[236_u8, 238, 240]; size * size * columns * rows];
    for (i, life) in poses.iter().enumerate() {
        painter.paint(&parts(life));
        let (left, top) = (i % columns * size, i / columns * size);
        for y in 0..size {
            for x in 0..size {
                let p = painter.pixels[y * size + x];
                let under = 255 - (p >> 24);
                let at = &mut sheet[(top + y) * size * columns + left + x];
                *at = [16, 8, 0].map(|s| ((p >> s & 0xff) + under * u32::from(at[1]) / 255).min(255) as u8);
            }
        }
    }
    let path = std::env::args().nth(1).expect("a file to write");
    let mut file = std::fs::File::create(path).unwrap();
    write!(file, "P6 {} {} 255\n", size * columns, size * rows).unwrap();
    file.write_all(sheet.as_flattened()).unwrap();

    let triangles: usize = parts(&poses[0]).iter().map(|p| meshes()[p.shape as usize].order.len() / 3).sum();
    for scale in [1.0, 2.0] {
        let mut painter = Painter::new(meshes(), scale);
        let start = Instant::now();
        for i in 0..2000 {
            painter.paint(&parts(&poses[i % poses.len()]));
        }
        println!("scale {scale}: {}x{} pixels, {triangles} triangles, {:.3} ms a frame", painter.size, painter.size, start.elapsed().as_secs_f64() / 2.0);
    }
}
