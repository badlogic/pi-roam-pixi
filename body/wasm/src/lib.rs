//! His drawing for Pi's server and its pages (`drawing.ts` calls it): the very code that draws him on a desktop, so what an
//! agent or a person sees here is what stands there. Text goes in and out as UTF-8 in memory: `room` for what comes, `said` for
//! what is answered.

use std::cell::RefCell;

use desktop_creature::clay::Clay;
use desktop_creature::figure::{Doing, Figure};
use desktop_creature::form::{BASE, CANVAS, Worn, afford, poses};
use desktop_creature::life::HANGS;
use desktop_creature::paint::Painter;

#[derive(Default)]
struct Here {
    text: Vec<u8>,
    worn: Option<Worn>,
    clay: Clay,
    painter: Option<Painter>,
    /// The picture as a page's canvas and a PNG take it: red, green, blue, and alpha, which the colours don't have in them.
    picture: Vec<u8>,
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
        if glide { worn.pose(&figure) } else { worn.pose_now(&figure) };
        // Held, he hangs from a place over the middle.
        let hand = (figure.doing == Doing::Held).then_some([CANVAS / 2.0, BASE - HANGS]);
        worn.form(&figure, &mut here.clay, hand);
        if here.painter.as_ref().is_none_or(|p| p.size != side) {
            // A hair less, so that rounding up to whole pixels gives `side`.
            here.painter = Some(Painter::new((side as f32 - 0.01) / CANVAS));
        }
        let Some(painter) = &mut here.painter else { return std::ptr::null() };
        painter.paint(&here.clay);
        here.picture.clear();
        here.picture.extend(painter.pixels.iter().flat_map(|pixel| {
            let [b, g, r, a] = pixel.to_le_bytes();
            let whole = |c: u8| if a == 0 { 0 } else { (u32::from(c) * 255 / u32::from(a)).min(255) as u8 };
            [whole(r), whole(g), whole(b), a]
        }));
        here.picture.as_ptr()
    })
}
