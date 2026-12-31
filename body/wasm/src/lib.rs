//! His drawing for Pi's server and its pages (`drawing.ts` calls it): the very code that draws him on a desktop, so what an
//! agent or a person sees here is what stands there. Text goes in and out as UTF-8 in memory: `room` for what comes, `said` for
//! what is answered.

use std::cell::RefCell;

use desktop_creature::app::App;
use desktop_creature::clay::Clay;
use desktop_creature::figure::{Doing, Face, Figure, loud, sentence, stirs};
use desktop_creature::form::{BASE, CANVAS, Worn, afford, poses};
use desktop_creature::life::HANGS;
use desktop_creature::paint::Painter;
use desktop_creature::sound::Silent;
use desktop_creature::wire::Said;
use desktop_creature::world::{Point, Screen, World, point, rect};

#[derive(Default)]
struct Here {
    text: Vec<u8>,
    worn: Option<Worn>,
    clay: Clay,
    painter: Option<Painter>,
    /// The picture as a page's canvas and a PNG take it: red, green, blue, and alpha, which the colours don't have in them.
    picture: Vec<u8>,
}

impl Here {
    /// Paints `clay`, `side` pixels each way, into `picture`.
    fn paint(&mut self, clay: &Clay, side: usize) {
        if self.painter.as_ref().is_none_or(|p| p.size != side) {
            // A hair less, so that rounding up to whole pixels gives `side`.
            self.painter = Some(Painter::new((side as f32 - 0.01) / CANVAS));
        }
        let Some(painter) = &mut self.painter else { return };
        painter.paint(clay);
        self.picture.clear();
        self.picture.extend(painter.pixels.iter().flat_map(|pixel| {
            let [b, g, r, a] = pixel.to_le_bytes();
            let whole = |c: u8| if a == 0 { 0 } else { (u32::from(c) * 255 / u32::from(a)).min(255) as u8 };
            [whole(r), whole(g), whole(b), a]
        }));
    }
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::default();
}

fn here<T>(act: impl FnOnce(&mut Here) -> T) -> T {
    HERE.with_borrow_mut(act)
}

/// Where to write `size` bytes of text for `wear`.
#[unsafe(no_mangle)]
pub extern "C" fn room(size: usize) -> *mut u8 {
    here(|here| {
        here.text = vec![0; size];
        here.text.as_mut_ptr()
    })
}

/// Puts on the finished look written in `room`: 0, or how many bytes at `said` say what is wrong; then he keeps the last one on.
/// `known`: it was checked in every mood before, which takes a while.
#[unsafe(no_mangle)]
pub extern "C" fn wear(known: bool) -> usize {
    here(|here| {
        let look = serde_json::from_slice(&here.text).map_err(|error| error.to_string());
        match look.and_then(|look| if known { Worn::new(&look) } else { afford(&look) }) {
            Ok(mut worn) => {
                worn.pose_now(&Figure::default());
                here.worn = Some(worn);
                here.text.clear();
            }
            Err(error) => here.text = error.into_bytes(),
        }
        here.text.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn said() -> *const u8 {
    here(|here| here.text.as_ptr())
}

/// Draws him in the pose of that number in `poses`, `t` seconds into it, looking at `x`, `y` (each -1 to 1), `side` pixels each way:
/// the picture, `side` * `side` * 4 bytes; null before he has a look on. `glide`: he goes on from the pose before, one twelfth of
/// a second further, instead of being there at once.
#[unsafe(no_mangle)]
pub extern "C" fn draw(pose: usize, t: f32, x: f32, y: f32, blink: f32, side: usize, glide: bool) -> *const u8 {
    here(|here| {
        let (Some(worn), Some((_, figure))) = (&mut here.worn, poses().into_iter().nth(pose)) else { return std::ptr::null() };
        let figure = Figure { t, look: [x, y], blink: figure.blink.max(blink), playing: true, ..figure };
        let figure = match figure.face {
            Face::Listens => Figure { stirs: stirs(t), ..figure },
            Face::Speaks => Figure { loud: loud(t), sentence: sentence(t), ..figure },
            _ => figure,
        };
        if glide { worn.pose(&figure) } else { worn.pose_now(&figure) };
        // Held, he hangs from a place over the middle.
        let hand = (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]);
        worn.form(&figure, &mut here.clay, hand);
        let clay = std::mem::take(&mut here.clay);
        here.paint(&clay, side);
        here.clay = clay;
        here.picture.as_ptr()
    })
}

// ---- he himself, on a small desktop of his own: what a page shows of his life is then the program's own, too

struct Living {
    app: App,
    world: World,
    at: Point,
    next: f32,
}

thread_local! {
    static LIVING: RefCell<Option<Living>> = const { RefCell::new(None) };
}

fn living<T: Default>(act: impl FnOnce(&mut Living) -> T) -> T {
    LIVING.with_borrow_mut(|living| living.as_mut().map(act).unwrap_or_default())
}

/// A desktop so many of his own points wide and high, with nothing on it but him; he falls in once he wears something.
#[unsafe(no_mangle)]
pub extern "C" fn live(width: f32, height: f32, seed: u32) {
    // He falls in at seven tenths of what he may stand on: in the middle, then.
    let screen = Screen { frame: rect(0.0, 0.0, width, height), work: rect(0.0, 0.0, width / 1.4, height), unit: 1.0 };
    let world = World { screens: vec![screen], pointer: point(-900.0, -900.0), ..World::default() };
    LIVING.set(Some(Living { app: App::new(seed, Box::new(Silent)), world, at: Point::default(), next: 0.0 }));
}

/// Asks him what is written in `room`, a request of `docs/protocol.md`: 0, or how many bytes at `said` say what is wrong.
#[unsafe(no_mangle)]
pub extern "C" fn live_ask() -> usize {
    here(|here| {
        let text = std::mem::take(&mut here.text);
        here.text = living(|living| {
            living.app.asked(1, &text, &living.world);
            let failed = living.app.said().into_iter().find_map(|said| if let Said::Failure(_, _, why) = said { Some(why) } else { None });
            failed.unwrap_or_default().into_bytes()
        });
        here.text.len()
    })
}

/// `seconds` later, with the pointer there, and `still` where a person wants less motion: another picture, `side` pixels each way,
/// or null while the last one is right.
#[unsafe(no_mangle)]
pub extern "C" fn live_frame(seconds: f32, x: f32, y: f32, still: bool, side: usize) -> *const u8 {
    let drawn = living(|living| {
        living.world.pointer = point(x, y);
        living.world.still = still;
        let frame = living.app.frame(seconds, &living.world);
        living.at = frame.at.unwrap_or_default();
        living.next = frame.next;
        here(|here| match frame.clay {
            Some(clay) if side > 0 => {
                here.paint(clay, side);
                true
            }
            _ => false,
        })
    });
    if drawn { here(|here| here.picture.as_ptr()) } else { std::ptr::null() }
}

/// Draws the next picture whatever changed.
#[unsafe(no_mangle)]
pub extern "C" fn live_redraw() {
    living(|living| living.app.redraw());
}

/// Where the picture goes, its top left, in his own points.
#[unsafe(no_mangle)]
pub extern "C" fn live_x() -> f32 {
    living(|living| living.at.x)
}

#[unsafe(no_mangle)]
pub extern "C" fn live_y() -> f32 {
    living(|living| living.at.y)
}

/// In how many seconds to ask for the next frame.
#[unsafe(no_mangle)]
pub extern "C" fn live_next() -> f32 {
    living(|living| living.next)
}
