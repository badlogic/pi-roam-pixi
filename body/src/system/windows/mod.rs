//! His part on Windows: he is a layered window, a picture that Windows lays over the others with its own see-through places.
//! Where that is empty a click goes to what lies below, by Windows itself, so nothing here follows the pointer for it.
//!
//! One thread does everything: it waits for messages, lives through a frame, shows it. What a window hears it only notes
//! (`did`), for Windows calls it also in the middle of what we ask of it.

mod bubble;
mod desk;
mod ear;
mod edits;
mod lamp;
mod pixels;
mod sheet;
mod sound;

use std::cell::{Cell, RefCell};
use std::io::stdout;
use std::process::exit;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_LBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::NAME;
use crate::app::App;
use crate::clay::Clay;
use crate::composer::Button;
use crate::form::{BASE, CANVAS};
use crate::life::{HEIGHT, STEP};
use crate::paint::Painter;
use crate::wire::{self, Heard, REQUEST, VOICE};
use crate::world::{Point, World, point};
use bubble::Speech;
use desk::Desk;
use lamp::Lamp;
use pixels::Picture;

/// What a person did, or Windows.
enum Did {
    Press(Point),
    Drag(Point),
    Release,
    /// Return in the field.
    Typed,
    /// The field's text is another.
    Wrote,
    /// Of a question's buttons, and of the composer's, each from the left.
    Chosen(usize),
    Pressed(usize),
    /// The button beside something he does on the side.
    Stopped(usize),
    Closed,
    /// The key for the microphone.
    Muted,
    /// Something about the desktop changed: look at once.
    Look,
}

thread_local! {
    static DID: RefCell<Vec<Did>> = const { RefCell::new(Vec::new()) };
    /// Somebody moves a window of another program.
    static MOVING: Cell<bool> = const { Cell::new(false) };
}

fn did(what: Did) {
    DID.with_borrow_mut(|all| all.push(what));
}

/// His voice here.
pub fn sound() -> Box<dyn crate::sound::Sound> {
    Box::<sound::Speaker>::default()
}

pub fn run(app: App) -> ! {
    // Places are pixels, whatever the scale of a screen.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let him = Him::new();
    let (send, heard) = channel();
    let wakes = him.window.0 as isize;
    wire::listen(move |message| {
        if matches!(message, Heard::End) {
            // Here, for the other thread may be busy.
            exit(0);
        }
        let _ = send.send(message);
        let _ = unsafe { PostMessageW(Some(HWND(wakes as _)), WM_APP, WPARAM(0), LPARAM(0)) };
    });
    unsafe { SetWinEventHook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, None, Some(moves), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
    HERE.set(Some(Here::new(app, him, heard)));
    loop {
        take_messages();
        let next = HERE.with_borrow_mut(|here| here.as_mut().map_or(Next::Screen, |here| here.turn(Under::Nothing)));
        match next {
            Next::Screen => wait_for_screen(),
            Next::In(time) => wait(time),
        }
    }
}

/// He, all that is shown of him, and the clocks he lives by.
struct Here {
    app: App,
    heard: Receiver<Heard>,
    him: Him,
    desk: Desk,
    speech: Speech,
    lamp: Lamp,
    world: World,
    key: Option<char>,
    began: Instant,
    before: Instant,
    due: Instant,
    /// Time he has not lived yet, below 0 where he is ahead.
    owed: f32,
    kept: bool,
}

/// What Windows is at while he lives through a frame.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    Nothing,
    /// A menu of the bubble is open: the bubble stays as it is, or the menu would stand on something that is gone.
    Menu,
}

/// When his next frame is due.
enum Next {
    /// With the screen's next picture.
    Screen,
    In(Duration),
}

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

/// He lives on while Windows keeps this thread for a menu.
fn live_under_a_menu() {
    HERE.with(|here| {
        if let Ok(mut here) = here.try_borrow_mut()
            && let Some(here) = here.as_mut()
        {
            here.turn(Under::Menu);
        }
    });
}

impl Here {
    fn new(app: App, him: Him, heard: Receiver<Heard>) -> Here {
        let mut desk = Desk::new(him.window);
        let (world, now) = (desk.look(Point::default()), Instant::now());
        Here { app, heard, him, desk, speech: Speech::new(), lamp: Lamp::new(), world, key: None, began: now, before: now, due: now, owed: 0.0, kept: false }
    }

    /// Does what was asked and done meanwhile, and lives through a frame when it is time; says when the next one is.
    fn turn(&mut self, under: Under) -> Next {
        let (now, happened, asked) = (Instant::now(), DID.take(), self.heard.try_iter().collect::<Vec<_>>());
        if now < self.due && happened.is_empty() && asked.is_empty() {
            return Next::In(self.due - now);
        }
        self.owed += (now - self.before).as_secs_f32();
        self.before = now;
        let at = if self.him.unit > 0.0 { self.him.middle() } else { self.world.screens.first().map_or(Point::default(), |s| point(s.frame.x, s.frame.y)) };
        self.world = self.desk.look(at);
        // First the person: words that are dictated go to the end of what he has written.
        happened.into_iter().for_each(|what| self.does(what));
        for message in asked {
            match message {
                Heard::Message(REQUEST, id, body) => self.app.asked(id, &body, &self.world),
                Heard::Message(VOICE, rate, samples) => self.app.speaks(rate, &samples),
                _ => {}
            }
        }
        let next = self.frame(under);
        for said in self.app.said() {
            if wire::tell(&mut stdout().lock(), &said).is_err() {
                exit(0);
            }
        }
        if MOVING.get() && unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) } >= 0 {
            // Its end was not told, as when its program died.
            MOVING.set(false);
        }
        self.due = Instant::now();
        if next < 2.0 * STEP || MOVING.get() && !self.world.hidden {
            return Next::Screen;
        }
        let time = Duration::from_secs_f32(next);
        self.due += time;
        Next::In(time)
    }

    fn does(&mut self, what: Did) {
        let Here { app, him, speech, world, .. } = self;
        match what {
            Did::Press(at) => {
                him.grip = him.grip_at(at, app);
                app.press(him.held(at));
            }
            Did::Drag(at) => app.drag(him.held(at)),
            Did::Release => app.release(world),
            Did::Typed => app.typed(&speech.written()),
            Did::Wrote => {
                app.wrote(&speech.written());
                speech.wrote();
            }
            Did::Chosen(at) => app.chosen(at),
            Did::Pressed(at) => {
                if let Some(button) = speech.button(at) {
                    app.pressed(button);
                }
            }
            Did::Stopped(at) => {
                if let Some(id) = speech.aside(at) {
                    app.stopped(&id);
                }
            }
            Did::Closed => app.closed(),
            Did::Muted => app.pressed(Button::Mic),
            Did::Look => {}
        }
    }

    /// Shows how he is now; answers after how many seconds he wants to be asked again.
    fn frame(&mut self, under: Under) -> f32 {
        let Here { app, him, speech, lamp, world, .. } = self;
        // Whole steps: a screen's pictures come a little early or late, and he would stand still for one and leap for another.
        let steps = (self.owed / STEP).round();
        self.owed -= steps * STEP;
        let frame = app.frame(steps * STEP, world);
        let (next, light, time) = (frame.next, frame.light, self.began.elapsed().as_secs_f32());
        him.show(frame.at, frame.unit, frame.clay);
        if under == Under::Nothing {
            let (most, scale) = world.screen(him.middle()).map_or((400.0, 1.0), |s| (s.work.height * 0.45, s.unit));
            match frame.bubble.map(|bubble| speech.say(bubble, scale, most)) {
                Some(new) => {
                    let (width, height) = speech.size();
                    speech.place(app.bubble_at(width, height, world));
                    speech.shine(time);
                    self.kept &= !new;
                }
                None => {
                    speech.hide();
                    self.kept = false;
                }
            }
        }
        lamp.show(light, light.map(|light| app.light_at(light, world)).unwrap_or_default(), time);
        if app.key() != self.key {
            self.key = app.key();
            listen_for(him.window, self.key);
        }
        let keeps = under == Under::Menu || speech.is_used(world.pointer);
        if keeps != self.kept {
            self.kept = keeps;
            app.keep(keeps);
        }
        next
    }
}

/// Has Ctrl+Alt+Shift+`letter` heard wherever the keyboard is, instead of the letter before; none: no key any more.
fn listen_for(window: HWND, letter: Option<char>) {
    const KEY: i32 = 1;
    unsafe {
        let _ = UnregisterHotKey(Some(window), KEY);
        if let Some(letter) = letter
            && let Err(error) = RegisterHotKey(Some(window), KEY, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, letter.to_ascii_uppercase() as u32)
        {
            // Another program has it; the switch is still there.
            eprintln!("no key for the microphone: {error}");
        }
    }
}

/// Hands every message to its window. What a window does with it may take its time, as a menu does: nothing is held meanwhile.
fn take_messages() {
    let mut message = MSG::default();
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let taken = HERE.with_borrow(|here| here.as_ref().is_some_and(|here| here.speech.takes_key(&message)));
            if !taken {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

/// Until a message comes, at most so long.
fn wait(time: Duration) {
    unsafe { MsgWaitForMultipleObjectsEx(None, time.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
}

/// Until the screen took the last picture, so that each of ours is seen once.
fn wait_for_screen() {
    let before = Instant::now();
    let told = unsafe { DwmFlush() };
    // It answers at once where there is no screen.
    if told.is_err() || before.elapsed() < Duration::from_millis(1) {
        wait(Duration::from_millis(8));
    }
}

unsafe extern "system" fn moves(_: HWINEVENTHOOK, event: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    MOVING.set(event == EVENT_SYSTEM_MOVESIZESTART);
    did(Did::Look);
}

/// A window of ours, hidden and without a size.
fn make(class: PCWSTR, extra: WINDOW_EX_STYLE, owner: Option<HWND>, does: WNDPROC) -> HWND {
    unsafe extern "system" fn nothing(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(window, message, first, second) }
    }
    let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    let about = WNDCLASSW { lpfnWndProc: does.or(Some(nothing)), lpszClassName: class, hCursor: arrow, ..Default::default() };
    let title = windows::core::HSTRING::from(NAME);
    unsafe {
        RegisterClassW(&about);
        CreateWindowExW(extra, class, &title, WS_POPUP | WS_CLIPCHILDREN, 0, 0, 0, 0, owner, None, None, None).expect("Windows gives no window")
    }
}

/// His window and what is in it.
struct Him {
    window: HWND,
    /// The top left of his canvas.
    at: Point,
    /// 0 until he was shown.
    unit: f32,
    shown: bool,
    canvas: Option<Canvas>,
    /// From a pressed pointer to where on him it counts.
    grip: Point,
}

struct Canvas {
    painter: Painter,
    picture: Picture,
    /// In each row, from where to where he takes the pointer though nothing is drawn: between his legs he is still he.
    takes: Vec<(usize, usize)>,
}

impl Him {
    fn new() -> Him {
        let extra = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = make(w!("PixiHim"), extra, None, Some(hears));
        Him { window, at: Point::default(), unit: 0.0, shown: false, canvas: None, grip: Point::default() }
    }

    /// As `Life::middle` has it.
    fn middle(&self) -> Point {
        point(self.at.x + CANVAS / 2.0 * self.unit, self.at.y + (BASE - HEIGHT * 0.45) * self.unit)
    }

    fn held(&self, at: Point) -> Point {
        point(at.x + self.grip.x, at.y + self.grip.y)
    }

    /// The way from a hand or a foot that sticks out to the nearest place where a press counts.
    fn grip_at(&self, at: Point, app: &App) -> Point {
        let middle = self.middle();
        let way = |part: f32| point((middle.x - at.x) * part, (middle.y - at.y) * part);
        (0..=50).map(|i| way(i as f32 / 50.0)).find(|by| app.touches(point(at.x + by.x, at.y + by.y))).unwrap_or_default()
    }

    fn show(&mut self, at: Option<Point>, unit: f32, clay: Option<&Clay>) {
        let Some(at) = at else {
            if std::mem::take(&mut self.shown) {
                let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            }
            return;
        };
        if self.canvas.is_none() || self.unit != unit {
            self.canvas = Some(Canvas::new(unit));
        }
        let to = POINT { x: at.x.round() as i32, y: at.y.round() as i32 };
        let moved = (to.x, to.y) != (self.at.x.round() as i32, self.at.y.round() as i32);
        (self.at, self.unit) = (at, unit);
        if let (Some(canvas), Some(clay)) = (&mut self.canvas, clay) {
            canvas.paint(clay);
            canvas.picture.show(self.window, to);
        } else if moved {
            let _ = unsafe { SetWindowPos(self.window, None, to.x, to.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        if !self.shown {
            self.shown = true;
            let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
    }
}

impl Canvas {
    fn new(unit: f32) -> Canvas {
        let painter = Painter::new(unit);
        let size = painter.size;
        // The same circle as `App::touches`.
        let (middle, radius) = ((CANVAS / 2.0 * unit, (BASE - HEIGHT * 0.45) * unit), HEIGHT * 0.5 * unit);
        let takes = (0..size).map(|row| {
            let radius = if row as f32 + 0.5 < BASE * unit { radius } else { 0.0 };
            let half = (radius * radius - (row as f32 + 0.5 - middle.1).powi(2)).max(0.0).sqrt();
            ((middle.0 - half) as usize, (middle.0 + half) as usize)
        });
        Canvas { takes: takes.collect(), picture: Picture::new(size, size), painter }
    }

    fn paint(&mut self, clay: &Clay) {
        self.painter.paint(clay);
        let size = self.painter.size;
        let pixels = self.picture.pixels();
        pixels.copy_from_slice(&self.painter.pixels);
        for (row, (from, to)) in pixels.chunks_exact_mut(size).zip(&self.takes) {
            // One of 255: nobody sees it, and Windows gives the pointer to whom it belongs.
            row[*from..*to].iter_mut().filter(|pixel| **pixel == 0).for_each(|pixel| *pixel = 0x0100_0000);
        }
    }
}

/// What his window hears.
unsafe extern "system" fn hears(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let place = || {
        let mut at = POINT { x: i32::from(second.0 as i16), y: i32::from((second.0 >> 16) as i16) };
        let _ = unsafe { ClientToScreen(window, &mut at) };
        point(at.x as f32, at.y as f32)
    };
    match message {
        WM_LBUTTONDOWN => {
            // Also what happens outside of him comes here now, until the button is up.
            unsafe { SetCapture(window) };
            did(Did::Press(place()));
        }
        WM_MOUSEMOVE if unsafe { GetCapture() } == window => did(Did::Drag(place())),
        WM_LBUTTONUP => {
            let _ = unsafe { ReleaseCapture() };
        }
        // After the button, and when Windows takes the pointer away.
        WM_CAPTURECHANGED => did(Did::Release),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => unsafe {
            SetCursor(LoadCursorW(None, IDC_HAND).ok());
            return LRESULT(1);
        },
        WM_HOTKEY => did(Did::Muted),
        WM_CLOSE => exit(0),
        WM_DPICHANGED => {}
        _ if desk::hear(message, first.0, second.0) => {
            did(Did::Look);
            // To a question about power, yes.
            return LRESULT(1);
        }
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}
