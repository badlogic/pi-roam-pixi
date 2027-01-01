//! The part each system has of its own: `run(app)`, which never comes back. It owns the main thread and does this:
//!
//! 1. **Listens** with `wire::listen`, whose closure passes each message to the main thread and wakes it.
//! 2. **Looks**: makes the `World` before every frame. Screens, windows of other programs from front to back that a person
//!    can see on this desktop (no menus, tooltips, docks, nothing of his own, nothing see-through), the pointer. `hidden`
//!    while the screen is locked or sleeps, or an app fills the screen he is on; whether he is on a screen at all is `App`'s to know.
//! 3. **Shows** what `App::frame` answers, `frame.next` seconds later or as soon as anything happened:
//!    - `at`: his window, without a frame, over the others but under menus, never in front of anybody's keyboard, on every
//!      desktop or space. Only moved, not drawn, while `parts` is none. None: hidden.
//!    - `parts`: draws them. Nothing else draws, so at rest nothing does.
//!    - `bubble`: made of the system's own text, field and buttons when its `id` is another than the one shown; while it is the same
//!      only what stands in it changes, and who writes there notices nothing (`drafted`: the field's text is another). Placed by
//!      `App::bubble_at` at every frame, with a tail to him where that says. The same on every system: text of 14 up to 280 wide, 14 of
//!      padding, round corners (`CORNER`), a soft shadow, light and dark after the system. What the person said stands at the right in
//!      grey, his answer or "Thinking…" below it, then the buttons of a question, then the field with `Composer::signs`; it grows to 5
//!      lines: Return sends, Shift+Return makes a line. `wanted`: it takes the keyboard, and gives it back to who had it once it goes.
//!    - `light`: shown at `App::light_at`, clicks go through it.
//! 4. **Passes on** what a person does: `touches` says whether his window takes the pointer at a place, then `press`, `drag`
//!    and `release` in the world's places, also outside his window while the button is down; `wrote`, `typed`, `pressed`, `chosen`,
//!    `closed` and `keep` for the bubble, and `pressed` for the key (`App::key`).
//! 5. **Writes** `App::said` after every frame and every call, with `wire::tell`. When that fails, or the input ends, the
//!    program ends: nobody wants him any more.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{run, sound};
#[cfg(all(feature = "pictures", target_os = "macos"))]
pub use macos::pictures;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{run, sound};

#[cfg(not(any(target_os = "macos", windows)))]
mod still;
#[cfg(not(any(target_os = "macos", windows)))]
pub use still::{run, sound};
