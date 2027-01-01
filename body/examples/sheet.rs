//! Looks at looks without a desktop: a sheet with a row for each and a column for each pose, and what each costs to draw.
//!   cargo run --release --example sheet -- LOOKS OUT.ppm [POSES] [NAMES]     LOOKS: the folder; both lists with commas

use std::io::Write;
use std::time::Instant;

use desktop_creature::clay::Clay;
use desktop_creature::figure::{Doing, Figure};
use desktop_creature::form::{BASE, CANVAS, Worn, afford, poses};
use desktop_creature::life::HANGS;
use desktop_creature::look::finish;
use desktop_creature::paint::Painter;
use serde_json::{Map, Value};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = |at: usize| args.get(at).map(|s| s.split(',').map(str::to_string).collect::<Vec<_>>()).filter(|l| l[0] != "all");
    let mut looks = Map::new();
    let mut files: Vec<_> = std::fs::read_dir(&args[0]).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for file in files {
        let name = file.file_stem().unwrap().to_str().unwrap().to_string();
        let text = std::fs::read_to_string(&file).unwrap();
        looks.insert(name.clone(), serde_json::from_str::<Value>(&text).unwrap_or_else(|e| panic!("{name}: {e}")));
    }
    let names: Vec<String> = list(3).unwrap_or_else(|| looks.keys().filter(|k| *k != "base").cloned().collect());
    let wanted = list(2);
    let poses: Vec<_> = poses().into_iter().filter(|(name, _)| wanted.as_ref().is_none_or(|w| w.iter().any(|n| n == name))).collect();
    let mut painter = Painter::new(1.5);
    let size = painter.size;
    let (wide, high) = (size * poses.len(), size * names.len());
    let mut sheet = vec![[243_u8, 239, 230]; wide * high];
    let mut clay = Clay::default();
    for (row, name) in names.iter().enumerate() {
        let look = finish(&looks[name], &looks).unwrap();
        if let Err(why) = afford(&look) {
            println!("{name}: {why}");
        }
        let start = Instant::now();
        let mut worn = match Worn::new(&look) {
            Ok(worn) => worn,
            Err(why) => {
                println!("{name}: {why}");
                continue;
            }
        };
        let made = start.elapsed();
        for (column, (_, figure)) in poses.iter().enumerate() {
            let figure = Figure { t: 0.45, ..*figure };
            worn.pose_now(&figure);
            let hand = (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]);
            worn.form(&figure, &mut clay, hand);
            painter.paint(&clay);
            for y in 0..size {
                for x in 0..size {
                    let p = painter.pixels[y * size + x];
                    let under = 255 - (p >> 24);
                    let at = &mut sheet[(row * size + y) * wide + column * size + x];
                    let was = *at;
                    *at = [0, 1, 2].map(|i| ((p >> (16 - 8 * i) & 0xff) + under * u32::from(was[i]) / 255).min(255) as u8);
                }
            }
        }
        // What a picture costs at the size of a sharp screen: forming him, and painting.
        let mut sharp = Painter::new(2.0);
        let figure = Figure { t: 0.45, ..Figure::default() };
        worn.pose_now(&figure);
        let start = Instant::now();
        (0..200).for_each(|_| {
            worn.form(&figure, &mut clay, None);
        });
        let formed = start.elapsed().as_secs_f64() * 5.0;
        let start = Instant::now();
        (0..200).for_each(|_| sharp.paint(&clay));
        let painted = start.elapsed().as_secs_f64() * 5.0;
        println!("{name}: {} triangles, {} corners; formed in {formed:.2} ms, painted in {painted:.2} ms; put on in {:.0} ms", clay.order.len() / 3, clay.corners.len(), made.as_secs_f64() * 1e3);
    }
    let mut file = std::fs::File::create(&args[1]).unwrap();
    write!(file, "P6 {wide} {high} 255\n").unwrap();
    file.write_all(sheet.as_flattened()).unwrap();
}
