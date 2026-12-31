//! No desktop at all, for tests: one screen with two windows, nothing is drawn. What a person would do comes as frames of a
//! kind only this one knows, `HAND`: `{ "press": [x, y] }`, `{ "drag": [x, y] }`, `{ "release": true }`, `{ "typed": "…" }`,
//! `{ "chosen": 0 }`, `{ "closed": true }`, `{ "hidden": true }`, `{ "state": true }`; the last is answered.

use std::io::stdout;
use std::process::exit;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::app::App;
use crate::wire::{self, HAND, Heard, REQUEST, Said};
use crate::world::{Point, Screen, Window, World, point, rect};

pub fn run(mut app: App) -> ! {
    let (send, heard) = channel();
    wire::listen(move |message| drop(send.send(message)));
    let mut world = World {
        screens: vec![Screen { frame: rect(0.0, 0.0, 1440.0, 900.0), work: rect(0.0, 25.0, 1440.0, 835.0), unit: 1.0 }],
        windows: vec![
            Window { id: 11, app: "Notes".into(), title: "Shopping".into(), frame: rect(120.0, 380.0, 480.0, 320.0) },
            Window { id: 12, app: "Terminal".into(), title: "zsh".into(), frame: rect(640.0, 300.0, 700.0, 460.0) },
        ],
        pointer: point(-900.0, 0.0),
        hidden: false,
        still: false,
    };
    let mut before = Instant::now();
    loop {
        let now = Instant::now();
        let frame = app.frame((now - before).as_secs_f32(), &world);
        before = now;
        let mut state = json!({ "at": frame.at.map(|p| [p.x, p.y]), "bubble": frame.bubble.map(|b| json!({ "text": b.text, "hint": b.hint, "buttons": b.buttons })) });
        let wait = Duration::from_secs_f32(frame.next);
        state["wears"] = json!(app.worn());
        flush(&mut app);
        match heard.recv_timeout(wait) {
            Ok(Heard::Message(REQUEST, id, body)) => app.asked(id, &body, &world),
            Ok(Heard::Message(HAND, id, body)) => {
                let body: Value = serde_json::from_slice(&body).expect("a test writes JSON");
                let place = |v: &Value| -> Point { point(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32) };
                match body.as_object().and_then(|o| o.iter().next()).map(|(k, v)| (k.as_str(), v)) {
                    Some(("press", at)) => app.press(place(at)),
                    Some(("drag", at)) => app.drag(place(at)),
                    Some(("release", _)) => app.release(&world),
                    Some(("typed", text)) => app.typed(text.as_str().unwrap()),
                    Some(("chosen", at)) => app.chosen(at.as_u64().unwrap() as usize),
                    Some(("closed", _)) => app.closed(),
                    Some(("hidden", on)) => world.hidden = on.as_bool().unwrap(),
                    Some(("state", _)) => tell(&Said::Answer(id, state)),
                    other => panic!("no hand does {other:?}"),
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
