//! No desktop at all, for tests: one screen with two windows, nothing is drawn. What a person would do comes as frames of a
//! kind only this one knows, `HAND`: `{ "press": [x, y] }`, `{ "drag": [x, y] }`, `{ "release": true }`, `{ "typed": "…" }`,
//! `{ "chosen": 0 }`, `{ "closed": true }`, `{ "written": "…" }`, `{ "button": "talk" }`, `{ "hidden": true }`, `{ "locked": true }`, `{ "state": true }`; the last is answered. A frame
//! `HEARD` is what somebody says into the microphone: it goes back as it came while that is open.

use std::io::{Write, stdout};
use std::process::exit;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::app::App;
use crate::sound::{Mic, Sound};
use crate::wire::{self, HAND, HEARD, Heard, REQUEST, Said, VOICE};
use crate::world::{Screen, Window, World, point, rect};

/// Lasts as long as it would, and writes it to the file `PIXI_SPEAKS` names.
#[derive(Default)]
struct Written(Option<Instant>, bool);

impl Sound for Written {
    fn play(&mut self, rate: u32, samples: &[u8]) {
        let now = Instant::now();
        let ends = self.0.filter(|ends| *ends > now).unwrap_or(now);
        self.0 = Some(ends + Duration::from_secs_f32(samples.len() as f32 / 2.0 / rate as f32));
        if let Some(path) = std::env::var_os("PIXI_SPEAKS") {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("a test's file");
            file.write_all(samples).expect("a test's file");
        }
    }

    fn hush(&mut self) {
        self.0 = None;
    }

    fn plays(&self) -> bool {
        self.0.is_some_and(|ends| ends > Instant::now())
    }

    fn tick(&mut self) {}

    fn listen(&mut self, on: bool) {
        self.1 = on;
    }

    fn mic(&self) -> Mic {
        match (self.1, std::env::var_os("PIXI_DEAF")) {
            (false, _) => Mic::Closed,
            (true, None) => Mic::Open,
            (true, Some(_)) => Mic::Denied,
        }
    }
}

/// His voice here.
pub fn sound() -> Box<dyn Sound> {
    Box::<Written>::default()
}

pub fn run(mut app: App) -> ! {
    let (send, heard) = channel();
    wire::listen(move |message| drop(send.send(message)));
    let mut world = World {
        screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 25.0, 1440.0, 835.0), unit: 1.0 }],
        windows: vec![
            Window { id: 11, app: "Notes".into(), title: "Shopping".into(), frame: rect(120.0, 380.0, 480.0, 320.0), pid: 501 },
            Window { id: 12, app: "Terminal".into(), title: "zsh".into(), frame: rect(640.0, 300.0, 700.0, 460.0), pid: 502 },
        ],
        pointer: point(-900.0, 0.0),
        hidden: false,
        away: false,
        still: false,
    };
    let mut before = Instant::now();
    loop {
        let now = Instant::now();
        let frame = app.frame((now - before).as_secs_f32(), &world);
        before = now;
        let mut state = json!({ "at": frame.at.map(|p| [p.x, p.y]), "bubble": frame.bubble.map(|b| json!({ "mine": b.mine, "text": b.text, "thinks": b.thinks, "hint": b.hint, "draft": b.draft, "buttons": b.buttons, "mode": format!("{:?}", b.composer.mode).to_lowercase() })) });
        let wait = Duration::from_secs_f32(frame.next);
        state["light"] = json!(frame.light.map(|l| format!("{l:?}")));
        state["wears"] = json!(app.worn());
        state["work"] = json!(app.work());
        state["face"] = json!(app.face());
        state["speaks"] = json!(app.is_heard());
        state["asides"] = json!(app.on_the_side());
        state["talk"] = app.talk_now();
        flush(&mut app);
        match heard.recv_timeout(wait) {
            Ok(Heard::Message(REQUEST, id, body)) => app.asked(id, &body, &world),
            Ok(Heard::Message(VOICE, rate, samples)) => app.speaks(rate, &samples),
            Ok(Heard::Message(HEARD, _, samples)) if app.hears() => wire::heard(&samples),
            Ok(Heard::Message(HAND, id, body)) => {
                let hand: Value = serde_json::from_slice(&body).expect("a test writes JSON");
                if let Some(on) = hand.get("hidden") {
                    world.hidden = on.as_bool().unwrap();
                } else if let Some(on) = hand.get("locked") {
                    world.away = on.as_bool().unwrap();
                    world.hidden = world.away;
                } else if hand.get("state").is_some() {
                    tell(&Said::Answer(id, state));
                } else {
                    app.by_hand(&body, &world);
                }
            }
            Ok(Heard::Message(..)) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Heard::End) | Err(RecvTimeoutError::Disconnected) => exit(0),
        }
        flush(&mut app);
    }
}

fn flush(app: &mut App) {
    app.said().iter().for_each(tell);
}

fn tell(said: &Said) {
    if wire::tell(&mut stdout().lock(), said).is_err() {
        exit(0);
    }
}
