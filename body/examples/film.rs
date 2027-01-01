//! Looks at his thinking and his talking without a desktop.
//!   cargo run --release --example film -- LOOKS OUT.ppm beats NAMES        each beat of these looks in three pictures, three beats beside each other
//!   cargo run --release --example film -- LOOKS OUT.ppm live NAMES FROM EVERY COLUMNS [WORK]
//!   cargo run --release --example film -- LOOKS OUT.ppm aloud NAMES         a row for each look: listens, as he stirs, hears twice, speaks four times
//!   cargo run --release --example film -- LOOKS OUT.ppm aside NAMES         two rows for each look: what he does on the side, and how that ends; with `places` after NAMES: that wherever he is
//!       the program itself, a row for each look: pictures from that second on; with FROM below 0 the answer comes at 0.
//!       WORK: what the session does, or listens, hears, speaks
//! Prints what each row shows, and for `live` how many pictures he took and what they cost.

use std::io::Write;
use std::time::Instant;

use desktop_creature::app::App;
use desktop_creature::clay::Clay;
use desktop_creature::aside::Shown;
use desktop_creature::figure::{Doing, Face, Figure, loud, sentence};
use desktop_creature::form::{BASE, CANVAS, Worn, afford};
use desktop_creature::life::{HANGS, STEP};
use desktop_creature::look::finish;
use desktop_creature::paint::Painter;
use desktop_creature::sound::Sound;
use desktop_creature::wire::{Ended, Work};
use desktop_creature::world::{Screen, World, rect};
use serde_json::{Map, Value, json};

/// What is shown of his canvas, in its parts: from the left, from the top, wide, high.
const CUT: [f32; 4] = [0.12, 0.1, 0.8, 0.68];

/// Says something, always or never; nobody hears it.
struct Says(bool);

impl Sound for Says {
    fn play(&mut self, _rate: u32, _samples: &[u8]) {}
    fn hush(&mut self) {}
    fn plays(&self) -> bool {
        self.0
    }
    fn tick(&mut self) {}
}

struct Sheet {
    size: usize,
    cut: [usize; 4],
    wide: usize,
    pixels: Vec<[u8; 3]>,
}

impl Sheet {
    fn new(size: usize, columns: usize, rows: usize) -> Sheet {
        Sheet::cut(size, columns, rows, CUT)
    }

    fn cut(size: usize, columns: usize, rows: usize, cut: [f32; 4]) -> Sheet {
        let cut = cut.map(|part| (part * size as f32) as usize);
        Sheet { size, cut, wide: cut[2] * columns, pixels: vec![[243, 239, 230]; cut[2] * columns * cut[3] * rows] }
    }

    /// `aside`: how far he has walked, in pixels.
    fn put(&mut self, painter: &Painter, column: usize, row: usize, aside: i32) {
        let [left, top, wide, high] = self.cut;
        for y in 0..high {
            for x in 0..wide {
                let from = (left + x) as i32 - aside;
                if !(0..self.size as i32).contains(&from) {
                    continue;
                }
                let p = painter.pixels[(top + y) * self.size + from as usize];
                let under = 255 - (p >> 24);
                let at = &mut self.pixels[(row * high + y) * self.wide + column * wide + x];
                let was = *at;
                *at = [0, 1, 2].map(|i| ((p >> (16 - 8 * i) & 0xff) + under * u32::from(was[i]) / 255).min(255) as u8);
            }
        }
    }

    fn save(&self, path: &str) {
        let mut file = std::fs::File::create(path).unwrap();
        write!(file, "P6 {} {} 255\n", self.wide, self.pixels.len() / self.wide).unwrap();
        file.write_all(self.pixels.as_flattened()).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut looks = Map::new();
    for file in std::fs::read_dir(&args[0]).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let name = file.file_stem().unwrap().to_str().unwrap().to_string();
        let text = std::fs::read_to_string(&file).unwrap();
        looks.insert(name.clone(), serde_json::from_str::<Value>(&text).unwrap_or_else(|e| panic!("{name}: {e}")));
    }
    let names: Vec<String> = if args[3] == "all" { looks.keys().filter(|k| *k != "base").cloned().collect() } else { args[3].split(',').map(str::to_string).collect() };
    let finished: Vec<(String, Value)> = names.iter().map(|name| (name.clone(), finish(&looks[name], &looks).unwrap())).collect();
    for (name, look) in &finished {
        if let Err(why) = afford(look) {
            println!("{name}: {why}");
        }
    }
    let number = |at: usize, or: f32| args.get(at).and_then(|n| n.parse().ok()).unwrap_or(or);
    let mut painter = Painter::new(if args[2] == "live" { 1.0 } else if args[2] == "aside" { 2.0 } else { 1.4 });
    // What a picture costs on a sharp screen.
    let mut sharp = Painter::new(2.0);
    let size = painter.size;
    if args[2] == "beats" {
        const SHOWN: usize = 3;
        const ACROSS: usize = 3;
        let worn: Vec<(String, Worn)> = finished.iter().filter_map(|(name, look)| Some((name.clone(), Worn::new(look).ok()?))).collect();
        let count: usize = worn.iter().map(|(_, w)| w.beats().len()).sum();
        let mut sheet = Sheet::new(size, SHOWN * ACROSS, count.div_ceil(ACROSS));
        let (mut clay, mut cell) = (Clay::default(), 0);
        for (name, mut worn) in worn {
            for i in 0..worn.beats().len() {
                let (beat, how) = worn.beats()[i].clone();
                print!("{name} {beat}{}", if cell % ACROSS == ACROSS - 1 { "\n" } else { " | " });
                for shown in 0..SHOWN {
                    let walks = how.walks > 0.0 && shown > 0;
                    let figure = Figure {
                        doing: if walks { Doing::Walk } else { Doing::Think },
                        face: Face::Think,
                        sign: Some(Work::Think),
                        beat: Some(i),
                        t: 0.1 + shown as f32 * 0.23,
                        playing: true,
                        side: if walks { 3.0 - 2.0 * shown as f32 } else { 0.0 },
                        ..Figure::default()
                    };
                    worn.pose_now(&figure);
                    worn.form(&figure, &mut clay, None);
                    painter.paint(&clay);
                    sheet.put(&painter, cell % ACROSS * SHOWN + shown, cell / ACROSS, 0);
                }
                cell += 1;
            }
        }
        println!();
        return sheet.save(&args[1]);
    }
    if args[2] == "hangs" {
        // Every thing, one and several, once in each way he hangs on; the last two at the left edge of the screen.
        let does = |all: &[Work], t: f32, off: f32| {
            let mut aside = Shown { t, at_it: 1.0, off, ..Shown::default() };
            all.iter().enumerate().for_each(|(i, work)| aside.things[i] = Some(*work));
            aside
        };
        let three = [Work::Read, Work::Run, Work::Write];
        let all = [does(&[Work::Read], 0.0, 0.0), does(&[Work::Write], 0.75, 0.0), does(&[Work::Run], 2.25, 0.0), does(&[Work::Wait], 3.75, 0.0), does(&[Work::Think], 4.5, 0.0), does(&three, 0.3, 0.0), does(&[Work::Read], 0.0, 66.0), does(&three, 0.3, 66.0)];
        let mut sheet = Sheet::cut(size, all.len(), finished.len(), [0.04, 0.22, 0.84, 0.62]);
        let mut clay = Clay::default();
        for (row, (_, look)) in finished.iter().enumerate() {
            let Ok(mut worn) = Worn::new(look) else { continue };
            for (column, aside) in all.into_iter().enumerate() {
                let figure = Figure { doing: Doing::Cling, aside, ..Figure::default() };
                worn.pose_now(&figure);
                worn.form(&figure, &mut clay, None);
                painter.paint(&clay);
                sheet.put(&painter, column, row, 0);
            }
        }
        return sheet.save(&args[1]);
    }
    if args[2] == "aside" {
        let does = |all: &[Work], t: f32| {
            let mut aside = Shown { t, at_it: 1.0, ..Shown::default() };
            all.iter().enumerate().for_each(|(i, work)| aside.things[i] = Some(*work));
            aside
        };
        let ends = |end: Ended, far: f32| Shown { end: Some((end, far)), at_it: 1.0, ..Shown::default() };
        let calm = Figure::default();
        let asleep = Figure { doing: Doing::Sleep, face: Face::Asleep, blink: 1.0, ..calm };
        let (listens, speaks) = (Figure { face: Face::Listens, ..calm }, Figure { face: Face::Speaks, loud: 1.0, sentence: 2, ..calm });
        let held = Figure { doing: Doing::Held, face: Face::Surprised, ..calm };
        let three = [Work::Read, Work::Run, Work::Write];
        let doing = [
            (calm, does(&[Work::Read], 0.3)),
            (calm, does(&[Work::Write], 1.5)),
            (calm, does(&[Work::Run], 0.1)),
            (calm, does(&[Work::Think], 0.5)),
            (calm, does(&[Work::Wait], 0.2)),
            (calm, does(&three, 0.3)),
            (calm, Shown { many: 7, ..does(&three[..2], 0.1) }),
            (calm, ends(Ended::Done, 0.4)),
            (calm, ends(Ended::Failed, 0.4)),
            (listens, does(&[Work::Write], 1.0)),
            (speaks, does(&[Work::Read], 1.6)),
            (asleep, does(&[Work::Run], 0.1)),
            (held, does(&[Work::Read], 1.4)),
            (Figure { doing: Doing::Walk, side: 1.0, tip: 0.5, ..calm }, does(&[Work::Read], 1.4)),
        ];
        let thinks = |sign, beat| Figure { doing: Doing::Think, face: Face::Think, sign: Some(sign), beat: Some(beat), playing: true, ..calm };
        let places = [
            (Figure { doing: Doing::Cling, ..calm }, does(&[Work::Read], 0.3)),
            (Figure { doing: Doing::Cling, ..calm }, does(&three, 0.3)),
            (Figure { doing: Doing::Fall, face: Face::Surprised, angle: 0.7, ..calm }, does(&[Work::Run], 0.1)),
            (Figure { doing: Doing::Sit, ..calm }, does(&[Work::Write], 1.5)),
            (Figure { doing: Doing::Cheer, face: Face::Happy, playing: true, ..calm }, does(&[Work::Read], 0.3)),
            (thinks(Work::Run, 0), does(&[Work::Read], 0.3)),
            (thinks(Work::Think, 1), does(&[Work::Write, Work::Run], 0.3)),
            (held, does(&three, 0.3)),
            (Figure { face: Face::Hears, playing: true, ..calm }, does(&[Work::Write], 1.0)),
            (Figure { face: Face::Sad, ..calm }, does(&[Work::Wait], 0.2)),
            (Figure { wave: 1.0, ..calm }, does(&[Work::Read], 0.3)),
            (Figure { habit: 1.0, ..calm }, does(&[Work::Read], 0.3)),
            (asleep, does(&three, 0.3)),
            (Figure { doing: Doing::Dizzy, ..calm }, does(&[Work::Read], 0.3)),
        ];
        let shown = if args.get(4).is_some_and(|what| what == "places") { places } else { doing };
        let across = shown.len() / 2;
        let mut sheet = Sheet::cut(size, across, finished.len() * 2, [0.04, 0.22, 0.84, 0.62]);
        let mut clay = Clay::default();
        for (row, (name, look)) in finished.iter().enumerate() {
            let Ok(mut worn) = Worn::new(look) else { continue };
            let mut most = 0;
            for (at, (figure, aside)) in shown.into_iter().enumerate() {
                let figure = Figure { t: 0.45, aside, ..figure };
                worn.pose_now(&figure);
                let hand = (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]);
                worn.form(&figure, &mut clay, hand);
                most = most.max(clay.order.len() / 3);
                painter.paint(&clay);
                sheet.put(&painter, at % across, row * 2 + at / across, 0);
            }
            println!("{row}: {name}: at most {most} triangles");
        }
        return sheet.save(&args[1]);
    }
    if args[2] == "aloud" {
        let shown = [(Face::Listens, 0.0), (Face::Listens, 0.35), (Face::Hears, 0.1), (Face::Hears, 0.7), (Face::Speaks, 0.1), (Face::Speaks, 0.34), (Face::Speaks, 2.7), (Face::Speaks, 5.36)];
        let mut sheet = Sheet::new(size, shown.len(), finished.len());
        let mut clay = Clay::default();
        for (row, (name, look)) in finished.iter().enumerate() {
            println!("{row}: {name}");
            let Ok(mut worn) = Worn::new(look) else { continue };
            for (column, (face, t)) in shown.into_iter().enumerate() {
                let speaks = face == Face::Speaks;
                let figure = Figure { face, t, playing: true, stirs: f32::from(t > 0.0), loud: if speaks { loud(t) } else { 0.0 }, sentence: sentence(t), ..Figure::default() };
                worn.pose_now(&figure);
                worn.form(&figure, &mut clay, None);
                painter.paint(&clay);
                sheet.put(&painter, column, row, 0);
            }
        }
        return sheet.save(&args[1]);
    }
    let (from, every, columns) = (number(4, 0.0), number(5, 0.5), number(6, 12.0) as usize);
    let work = args.get(7).map_or("think", String::as_str);
    let mut sheet = Sheet::new(size, columns, finished.len());
    let world = World { screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 0.0, 1440.0, 860.0), unit: 1.0 }], pointer: desktop_creature::world::point(1300.0, 100.0), ..World::default() };
    for (row, (name, look)) in finished.iter().enumerate() {
        let mut app = App::new(row as u32 * 77 + 5, Box::new(Says(work == "speaks")));
        let ask = |app: &mut App, body: Value| app.asked(1, body.to_string().as_bytes(), &world);
        ask(&mut app, json!({ "do": "wear", "look": look, "size": 1 }));
        for _ in 0..180 {
            app.frame(STEP, &world);
        }
        if ["listens", "hears", "speaks", "listens+aside"].contains(&work) {
            ask(&mut app, json!({ "do": "talk", "can": true, "mode": "talk", "mic": true, "voice": true, "key": "m" }));
            ask(&mut app, json!({ "do": "phase", "phase": if work == "hears" { "hearing" } else { "listening" } }));
        }
        match work {
            "aside" | "listens+aside" => ask(&mut app, json!({ "do": "aside", "now": [{ "id": "read", "name": "", "seconds": 0, "work": "read" }], "ended": null })),
            "aside3" => ask(&mut app, json!({ "do": "aside", "now": [{ "id": "read", "name": "", "seconds": 0, "work": "read" }, { "id": "run", "name": "", "seconds": 0, "work": "run" }, { "id": "write", "name": "", "seconds": 0, "work": "write" }], "ended": null })),
            "listens" | "hears" | "speaks" | "free" => {}
            _ => ask(&mut app, json!({ "do": "busy", "on": true, "work": work })),
        }
        let home = app.frame(0.0, &world).at.map_or(0.0, |at| at.x);
        let (mut column, mut time, mut told, mut last) = (0, from.min(0.0) - if from < 0.0 { 8.0 } else { 0.0 }, false, String::new());
        let (mut pictures, mut formed, mut painted, mut line) = (0, 0.0, 0.0, String::new());
        let began = time;
        while column < columns {
            time += STEP;
            if from < 0.0 && time >= 0.0 && !told {
                told = true;
                ask(&mut app, json!({ "do": "busy", "on": false, "answered": true }));
            }
            let start = Instant::now();
            let frame = app.frame(STEP, &world);
            formed += start.elapsed().as_secs_f64();
            let aside = frame.at.map_or(0.0, |at| at.x - home);
            if let Some(clay) = frame.clay {
                let start = Instant::now();
                sharp.paint(clay);
                painted += start.elapsed().as_secs_f64();
                pictures += 1;
                painter.paint(clay);
            }
            let beat = app.beat().unwrap_or("-").to_string();
            if beat != last {
                line += &format!(" {:.1}:{beat}", time);
                last = beat;
            }
            if time >= from.max(from + column as f32 * every) {
                sheet.put(&painter, column, row, aside.round() as i32);
                column += 1;
            }
        }
        let long = f64::from(time - began);
        println!("{row}: {name}: {:.1} pictures a second, {:.1} % of a core{line}", f64::from(pictures) / long, (formed + painted) / long * 100.0);
    }
    sheet.save(&args[1]);
}
