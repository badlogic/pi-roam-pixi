//! His bubble: two windows, one on the other. The shell is the picture around it, with round corners, tail and shadow, and
//! clicks go through it. The inside is an ordinary window without a frame, for only such a one can hold Windows' own field
//! and buttons. Neither takes the keyboard until somebody wants to write.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, EM_GETLINECOUNT, EM_SETSEL, ODS_FOCUS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use super::pixels::{Picture, Rounded, Shell, gdi, mix};
use super::{Did, did, make};
use crate::app::{Bubble, CORNER, Spot, TAIL, Tail};
use crate::world::{Point, point};

/// All in his own points. How far the inside stays off the bubble's edge: there it fits between the round corners.
const RIM: f32 = 5.0;
const PADDING: f32 = 14.0;
const TEXT: f32 = 14.0;
const WIDE: f32 = 280.0;
/// The least there is room for beside a field.
const FIELD: f32 = 230.0;
/// How far the field's text stays off its line.
const INSET: (f32, f32) = (8.0, 6.0);
const LINES: i32 = 5;
const CROSS: f32 = 18.0;
const BUTTON: f32 = 28.0;
const GAP: f32 = 8.0;
/// How far the shadow reaches.
const BLUR: f32 = 16.0;

/// What the parts of the inside are called in Windows' messages; buttons count on from `FIRST`.
const THE_CROSS: usize = 1;
const THE_FIELD: usize = 2;
const FIRST: usize = 10;

struct Look {
    ground: u32,
    ink: u32,
    pale: u32,
    line: u32,
    button: u32,
    accent: u32,
    dark: f32,
    brush: HBRUSH,
    font: HFONT,
    signs: HFONT,
}

/// Where everything is, in the inside's pixels.
#[derive(Clone, Debug, Default, PartialEq)]
struct Layout {
    width: i32,
    height: i32,
    text: RECT,
    cross: RECT,
    /// The field's line; its text is `INSET` from it.
    field: Option<RECT>,
    buttons: Vec<RECT>,
}

/// What the inside's window needs to draw itself, between two calls of Windows'.
struct Inside {
    look: Look,
    unit: f32,
    layout: Layout,
    text: Vec<u16>,
    hint: Vec<u16>,
    /// The height of all the text, of one line, and how far it is scrolled.
    long: i32,
    line: i32,
    scrolled: i32,
}

thread_local! {
    static INSIDE: RefCell<Option<Inside>> = const { RefCell::new(None) };
    /// Who had the keyboard before the bubble.
    static BEFORE: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// The button under the pointer, and the one pressed.
    static HOT: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PRESSED: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// What Windows' own field and buttons do.
    static FIELD_DOES: Cell<WNDPROC> = const { Cell::new(None) };
    static BUTTON_DOES: Cell<WNDPROC> = const { Cell::new(None) };
}

pub struct Speech {
    shell: HWND,
    inside: HWND,
    field: Option<HWND>,
    buttons: Vec<HWND>,
    cross: HWND,
    /// The bubble it was made of; it stays when he is hidden for a while.
    made: Option<(u32, f32)>,
    text: String,
    drafted: u32,
    shown: bool,
    /// It takes the keyboard as soon as it is there.
    wants: bool,
    lines: i32,
    /// The most its text may be high before it scrolls.
    most: i32,
    at: Option<Spot>,
}

impl Speech {
    pub fn new() -> Speech {
        let extra = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let shell = make(w!("PixiShell"), extra | WS_EX_LAYERED | WS_EX_TRANSPARENT, None, None);
        let inside = make(w!("PixiInside"), extra, Some(shell), Some(inside));
        Speech { shell, inside, field: None, buttons: Vec::new(), cross: HWND::default(), made: None, text: String::new(), drafted: 0, shown: false, wants: false, lines: 1, most: 0, at: None }
    }

    /// Makes it say what `bubble` says, `unit` pixels to a point, its text at most `most` pixels high. True: it is a new one.
    pub fn say(&mut self, bubble: &Bubble, unit: f32, most: f32) -> bool {
        // Until the composer is drawn here as on a Mac, what the person said stands in quotes over his answer, and there are no buttons
        // for talking and dictating.
        let answer = if bubble.thinks && bubble.text.is_empty() { "Thinking…" } else { &bubble.text };
        let text = if bubble.mine.is_empty() { answer.to_string() } else { format!("“{}”\n{answer}", bubble.mine) };
        let same = self.made == Some((bubble.id, unit));
        if same && self.text == text && self.drafted == bubble.drafted {
            return false;
        }
        let begun = if same && self.drafted == bubble.drafted { self.written() } else { bubble.draft.clone() };
        let writes = same && self.field.is_some_and(|field| unsafe { GetFocus() } == field);
        self.clear();
        (self.text, self.drafted) = (text.clone(), bubble.drafted);
        self.most = most as i32;
        let inside = Inside {
            look: look(unit),
            unit,
            layout: Layout::default(),
            text: text.replace('\r', "").encode_utf16().collect(),
            hint: bubble.hint.iter().flat_map(|hint| hint.encode_utf16()).collect(),
            long: 0,
            line: 1,
            scrolled: 0,
        };
        let font = inside.look.font;
        INSIDE.set(Some(inside));
        let button = |text: &str, id: usize| {
            let window = child(self.inside, w!("BUTTON"), text, BS_OWNERDRAW as u32, id, font);
            BUTTON_DOES.set(take_over(window, a_button));
            window
        };
        self.buttons = bubble.buttons.iter().enumerate().map(|(at, text)| button(text, FIRST + at)).collect();
        self.cross = button("Close", THE_CROSS);
        self.field = bubble.hint.as_ref().map(|_| {
            let style = ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
            let window = child(self.inside, w!("EDIT"), &begun, style as u32, THE_FIELD, font);
            FIELD_DOES.set(take_over(window, a_field));
            window
        });
        self.made = Some((bubble.id, unit));
        self.wants = if same { writes } else { bubble.wanted };
        self.at = None;
        self.arrange();
        !same
    }

    /// Its size without the tail.
    pub fn size(&self) -> (f32, f32) {
        INSIDE.with_borrow(|inside| {
            let Some(Inside { layout, unit, .. }) = inside else { return (0.0, 0.0) };
            let rim = 2.0 * (RIM * unit).round();
            (layout.width as f32 + rim, layout.height as f32 + rim)
        })
    }

    /// Shows it there.
    pub fn place(&mut self, spot: Spot) {
        let Some((_, unit)) = self.made else { return };
        let spot = Spot { at: point(spot.at.x.round(), spot.at.y.round()), tail: spot.tail };
        if self.shown && self.at == Some(spot) {
            return;
        }
        let around = around(unit);
        let to = POINT { x: spot.at.x as i32 - around, y: spot.at.y as i32 - around };
        if !self.shown || self.at.is_none_or(|at| at.tail != spot.tail) {
            self.draw_shell(&spot, unit).show(self.shell, to);
        } else {
            let _ = unsafe { SetWindowPos(self.shell, None, to.x, to.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        let rim = (RIM * unit).round() as i32;
        let size = INSIDE.with_borrow(|inside| inside.as_ref().map_or((0, 0), |i| (i.layout.width, i.layout.height)));
        let how = SWP_NOACTIVATE | SWP_NOOWNERZORDER | if self.shown { SWP_NOZORDER } else { SWP_SHOWWINDOW };
        unsafe {
            if !self.shown {
                let _ = SetWindowPos(self.shell, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            let _ = SetWindowPos(self.inside, Some(HWND_TOPMOST), spot.at.x as i32 + rim, spot.at.y as i32 + rim, size.0, size.1, how);
            // Not empty until the next message is looked at.
            let _ = UpdateWindow(self.inside);
        }
        (self.shown, self.at) = (true, Some(spot));
        if std::mem::take(&mut self.wants) {
            self.take_keyboard();
        }
    }

    /// Takes it off the screen, and gives the keyboard back.
    pub fn hide(&mut self) {
        if !std::mem::take(&mut self.shown) {
            return;
        }
        let before = BEFORE.take();
        unsafe {
            if self.has_keyboard() && IsWindow(Some(before)).as_bool() {
                let _ = SetForegroundWindow(before);
            }
            let _ = ShowWindow(self.inside, SW_HIDE);
            let _ = ShowWindow(self.shell, SW_HIDE);
        }
    }

    /// The field's text changed: it may need another line.
    pub fn wrote(&mut self) {
        if self.field.is_some_and(|field| lines(field) != self.lines) {
            self.arrange();
            self.at = None;
        }
        if let Some(field) = self.field {
            // Where its hint stood nothing is drawn anew by itself.
            let _ = unsafe { InvalidateRect(Some(field), None, true) };
        }
    }

    /// Whether somebody looks at it or writes in it.
    pub fn is_used(&self, pointer: Point) -> bool {
        let over = || {
            let (width, height) = self.size();
            self.at.is_some_and(|Spot { at, .. }| pointer.x >= at.x && pointer.x < at.x + width && pointer.y >= at.y && pointer.y < at.y + height)
        };
        self.shown && (over() || self.has_keyboard() || self.field.is_some_and(|field| unsafe { GetWindowTextLengthW(field) } > 0))
    }

    /// What is written in the field.
    pub fn written(&self) -> String {
        let Some(field) = self.field else { return String::new() };
        unsafe {
            let mut units = vec![0; GetWindowTextLengthW(field) as usize + 1];
            let length = GetWindowTextW(field, &mut units);
            String::from_utf16_lossy(&units[..length as usize]).replace("\r\n", "\n")
        }
    }

    /// A key for the bubble as a whole, not for what is in it; whether it was one.
    pub fn takes_key(&self, message: &MSG) -> bool {
        if message.message != WM_KEYDOWN || !self.shown || unsafe { GetAncestor(message.hwnd, GA_ROOT) } != self.inside {
            return false;
        }
        let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
        match VIRTUAL_KEY(message.wParam.0 as u16) {
            VK_ESCAPE => did(Did::Closed),
            VK_RETURN if self.field.is_some() => {
                if shift {
                    return false;
                }
                did(Did::Typed);
            }
            VK_RETURN => {
                let on = unsafe { GetFocus() };
                match self.buttons.iter().position(|button| *button == on) {
                    _ if on == self.cross => did(Did::Closed),
                    Some(at) => did(Did::Chosen(at)),
                    None => did(Did::Chosen(0)),
                }
            }
            VK_TAB => self.step(if shift { -1 } else { 1 }),
            VK_LEFT | VK_UP if self.field.is_none() => self.step(-1),
            VK_RIGHT | VK_DOWN if self.field.is_none() => self.step(1),
            _ => return false,
        }
        true
    }

    /// The keyboard to the next part, or the one before.
    fn step(&self, by: i32) {
        let all: Vec<HWND> = self.field.iter().chain(&self.buttons).copied().chain([self.cross]).collect();
        let on = unsafe { GetFocus() };
        let at = all.iter().position(|part| *part == on).map_or(0, |at| (at as i32 + by).rem_euclid(all.len() as i32));
        let _ = unsafe { SetFocus(Some(all[at as usize])) };
    }

    fn has_keyboard(&self) -> bool {
        unsafe { GetForegroundWindow() == self.inside }
    }

    fn take_keyboard(&self) {
        if !self.has_keyboard() {
            BEFORE.set(unsafe { GetForegroundWindow() });
        }
        unsafe {
            // Windows allows it to who was clicked last, and that was he.
            if !SetForegroundWindow(self.inside).as_bool() {
                eprintln!("Windows keeps the keyboard where it is");
            }
            let first = self.field.or(self.buttons.first().copied()).unwrap_or(self.cross);
            let _ = SetFocus(Some(first));
            if let Some(field) = self.field {
                // Behind what was begun.
                SendMessageW(field, EM_SETSEL, Some(WPARAM(i32::MAX as usize)), Some(LPARAM(i32::MAX as isize)));
            }
        }
    }

    fn clear(&mut self) {
        // Whoever has the keyboard in here keeps the window; only its parts go.
        for part in self.field.take().into_iter().chain(self.buttons.drain(..)).chain((!self.cross.is_invalid()).then_some(self.cross)) {
            let _ = unsafe { DestroyWindow(part) };
        }
        self.cross = HWND::default();
        if let Some(inside) = INSIDE.take() {
            inside.look.end();
        }
    }

    /// Puts everything in its place.
    fn arrange(&mut self) {
        self.lines = self.field.map_or(1, lines);
        let Some((unit, layout)) = INSIDE.with_borrow_mut(|inside| {
            let inside = inside.as_mut()?;
            let (unit, font) = (inside.unit, inside.look.font);
            let text = measure(font, &inside.text, (WIDE * unit) as i32);
            let line = measure(font, &[b'X'.into()], 1000).cy;
            let buttons: Vec<i32> = self.buttons.iter().map(|button| measure(font, &label(*button), 10_000).cx).collect();
            (inside.long, inside.line) = (text.cy, line.max(1));
            // Whole lines, also while it scrolls.
            let text = SIZE { cx: text.cx, cy: text.cy.min(self.most / inside.line * inside.line) };
            inside.layout = layout(unit, text, self.field.map(|_| line * self.lines.clamp(1, LINES)), &buttons);
            Some((unit, inside.layout.clone()))
        }) else {
            return;
        };
        let put = |window: HWND, r: &RECT, by: (f32, f32)| {
            let (dx, dy) = ((by.0 * unit) as i32, (by.1 * unit) as i32);
            let _ = unsafe { SetWindowPos(window, None, r.left + dx, r.top + dy, r.right - r.left - 2 * dx, r.bottom - r.top - 2 * dy, SWP_NOZORDER | SWP_NOACTIVATE) };
        };
        put(self.cross, &layout.cross, (0.0, 0.0));
        self.buttons.iter().zip(&layout.buttons).for_each(|(button, at)| put(*button, at, (0.0, 0.0)));
        if let (Some(field), Some(at)) = (self.field, &layout.field) {
            put(field, at, INSET);
            if self.lines <= LINES {
                // It scrolled while it was too low.
                unsafe { SendMessageW(field, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None) };
            }
        }
        let _ = unsafe { InvalidateRect(Some(self.inside), None, false) };
    }

    fn draw_shell(&self, spot: &Spot, unit: f32) -> Picture {
        let (width, height) = self.size();
        let around = around(unit) as f32;
        let (right, bottom) = (around + width, around + height);
        let mut picture = Picture::new((right + around) as usize, (bottom + around) as usize);
        let (tip, half) = (TAIL * unit, TAIL * unit);
        // It begins inside, so that nothing shows between the two.
        let tail = match spot.tail {
            Tail::Bottom(x) => [[around + x + half, bottom - 1.0], [around + x, bottom + tip], [around + x - half, bottom - 1.0]],
            Tail::Top(x) => [[around + x - half, around + 1.0], [around + x, around - tip], [around + x + half, around + 1.0]],
            Tail::Left(y) => [[around + 1.0, around + y + half], [around - tip, around + y], [around + 1.0, around + y - half]],
            Tail::Right(y) => [[right - 1.0, around + y - half], [right + tip, around + y], [right - 1.0, around + y + half]],
        };
        INSIDE.with_borrow(|inside| {
            let Some(Inside { look, .. }) = inside else { return };
            let body = Rounded { sides: [around, around, right, bottom], radius: CORNER * unit };
            Shell { body, tail, colour: look.ground, line: look.line, blur: BLUR * unit, dark: look.dark }.draw(&mut picture);
        });
        picture
    }
}

/// The room the shell has around the bubble, for its shadow and tail.
fn around(unit: f32) -> i32 {
    ((BLUR + 4.0) * unit).ceil() as i32
}

/// Arranges an inside `unit` pixels to a point: text of that size, a field with text so high, buttons with text so wide.
fn layout(unit: f32, text: SIZE, field: Option<i32>, buttons: &[i32]) -> Layout {
    let px = |points: f32| (points * unit).round() as i32;
    let (edge, gap, cross) = (px(PADDING - RIM), px(GAP), px(CROSS));
    let wide: Vec<i32> = buttons.iter().map(|wide| (wide + px(24.0)).max(px(64.0))).collect();
    let row = wide.iter().sum::<i32>() + gap * (wide.len() as i32 - 1).max(0);
    let in_row = row <= px(WIDE) + gap + cross;
    // What is on the left of the cross, then the whole.
    let beside = text.cx.max(if field.is_some() { px(FIELD) } else { 0 }).max(if in_row { row - gap - cross } else { px(WIDE) });
    let right = edge + beside + gap + cross;
    let mut at = Layout {
        width: right + edge,
        cross: RECT { left: right - cross + px(4.0), top: edge - px(3.0), right: right + px(4.0), bottom: edge - px(3.0) + cross },
        ..Default::default()
    };
    let mut y = edge;
    if text.cy > 0 {
        at.text = RECT { left: edge, top: y, right: edge + beside, bottom: y + text.cy };
        y += text.cy;
    }
    if let Some(height) = field {
        let height = height + 2 * px(INSET.1);
        // Alone it shares its line with the cross.
        let right = if text.cy > 0 {
            y += gap;
            right
        } else {
            at.cross.top = y + (height - cross) / 2;
            at.cross.bottom = at.cross.top + cross;
            edge + beside
        };
        at.field = Some(RECT { left: edge, top: y, right, bottom: y + height });
        y += height;
    }
    let mut x = edge;
    if !wide.is_empty() {
        y += px(12.0);
    }
    for (number, wide) in wide.iter().enumerate() {
        if in_row {
            at.buttons.push(RECT { left: x, top: y, right: x + wide, bottom: y + px(BUTTON) });
            x += wide + gap;
        } else {
            y += if number > 0 { px(BUTTON) + gap } else { 0 };
            at.buttons.push(RECT { left: edge, top: y, right, bottom: y + px(BUTTON) });
        }
    }
    y += if wide.is_empty() { 0 } else { px(BUTTON) };
    at.height = y.max(at.cross.bottom) + edge;
    at
}

// ---- how it looks

fn look(unit: f32) -> Look {
    let light = setting(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) != Some(0);
    // 0xAABBGGRR there.
    let accent = setting(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map_or(0x00_67_c0, |colour| colour.swap_bytes() >> 8);
    let mut about = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
    // At a scale of 1, but as large as somebody set all text to be.
    let _ = unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, about.cbSize, Some((&raw mut about).cast()), 0, 96) };
    let mut text = about.lfMessageFont;
    let normal = if text.lfHeight == 0 { 12.0 } else { text.lfHeight.abs() as f32 };
    text.lfHeight = -(TEXT * unit * normal / 12.0).round() as i32;
    let mut signs = LOGFONTW { lfHeight: -(9.0 * unit).round() as i32, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    "Segoe MDL2 Assets".encode_utf16().zip(&mut signs.lfFaceName).for_each(|(from, to)| *to = from);
    let (ground, ink, pale, line, button, dark) =
        if light { (0xffffff, 0x1b1b1b, 0x707070, 0xc9c9c9, 0xececec, 0.22) } else { (0x2b2b2b, 0xf4f4f4, 0xa0a0a0, 0x555555, 0x414141, 0.42) };
    unsafe { Look { ground, ink, pale, line, button, accent, dark, brush: CreateSolidBrush(gdi(ground)), font: CreateFontIndirectW(&text), signs: CreateFontIndirectW(&signs) } }
}

impl Look {
    fn end(self) {
        for thing in [self.brush.into(), self.font.into(), self.signs.into()] {
            let _ = unsafe { DeleteObject(thing) };
        }
    }
}

/// A number among the person's settings.
fn setting(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut size)) }.is_ok().then_some(value)
}

/// How his words are broken into lines.
const WORDS: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0 | DT_NOPREFIX.0 | DT_EXPANDTABS.0);

fn measure(font: HFONT, text: &[u16], wide: i32) -> SIZE {
    if text.is_empty() {
        return SIZE::default();
    }
    let mut at = RECT { right: wide, ..Default::default() };
    unsafe {
        let dc = GetDC(None);
        let before = SelectObject(dc, font.into());
        DrawTextW(dc, &mut text.to_vec(), &mut at, WORDS | DT_CALCRECT);
        SelectObject(dc, before);
        ReleaseDC(None, dc);
    }
    SIZE { cx: at.right, cy: at.bottom }
}

fn write(dc: HDC, font: HFONT, colour: u32, text: &[u16], at: &RECT, how: DRAW_TEXT_FORMAT) {
    // Windows reads the first letter also when it is told that there is none, and dies of it.
    if text.is_empty() {
        return;
    }
    unsafe {
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, gdi(colour));
        DrawTextW(dc, &mut text.to_vec(), &mut at.clone(), how);
        SelectObject(dc, before);
    }
}

/// Draws the inside, but for the field and the buttons, which do it themselves.
fn draw(window: HWND) {
    let mut about = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(window, &mut about) };
    INSIDE.with_borrow(|inside| {
        let Some(Inside { look, unit, layout, text, long, scrolled, .. }) = inside else { return };
        let mut picture = Picture::new(layout.width as usize, layout.height as usize);
        picture.pixels().fill(look.ground);
        if let Some(r) = &layout.field {
            let on = unsafe { GetForegroundWindow() } == window;
            line(&mut picture, r, 6.0 * unit, unit.max(1.0), if on { look.accent } else { look.line }, look.ground);
        }
        let t = &layout.text;
        let high = t.bottom - t.top;
        if *long > high {
            let bar = |part: i32| t.top as f32 + (high * part / long) as f32;
            let left = (layout.width as f32) - 5.0 * unit;
            Rounded { sides: [left, bar(*scrolled), left + 3.0 * unit, bar(scrolled + high)], radius: 1.5 * unit }.fill(&mut picture, look.line);
        }
        unsafe {
            IntersectClipRect(picture.dc, t.left, t.top, t.right, t.bottom);
            write(picture.dc, look.font, look.ink, text, &RECT { top: t.top - scrolled, bottom: t.top - scrolled + long, ..*t }, WORDS);
            let _ = BitBlt(dc, 0, 0, layout.width, layout.height, Some(picture.dc), 0, 0, SRCCOPY);
        }
    });
    let _ = unsafe { EndPaint(window, &about) };
}

/// A line with round corners along `r`, `wide` pixels wide.
fn line(picture: &mut Picture, r: &RECT, radius: f32, wide: f32, colour: u32, ground: u32) {
    let sides = [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32];
    Rounded { sides, radius }.fill(picture, colour);
    let [left, top, right, bottom] = sides;
    Rounded { sides: [left + wide, top + wide, right - wide, bottom - wide], radius: radius - wide }.fill(picture, ground);
}

fn draw_button(item: &DRAWITEMSTRUCT) {
    let (window, r) = (item.hwndItem, &item.rcItem);
    let text = label(window);
    INSIDE.with_borrow(|inside| {
        let Some(Inside { look, unit, .. }) = inside else { return };
        let mut picture = Picture::new(r.right as usize, r.bottom as usize);
        picture.pixels().fill(look.ground);
        let (hot, pressed) = (HOT.get() == window, PRESSED.get() == window);
        let shade = |colour: u32| {
            mix(
                colour,
                look.ink,
                if pressed {
                    0.2
                } else if hot {
                    0.08
                } else {
                    0.0
                },
            )
        };
        let (cross, first) = (item.CtlID as usize == THE_CROSS, item.CtlID as usize == FIRST);
        let colour = shade(if cross {
            look.ground
        } else if first {
            look.accent
        } else {
            look.button
        });
        let whole = Rounded { sides: [0.0, 0.0, r.right as f32, r.bottom as f32], radius: if cross { 4.0 } else { 6.0 } * unit };
        whole.fill(&mut picture, colour);
        if item.itemState.0 & ODS_FOCUS.0 != 0 && unsafe { GetForegroundWindow() == GetAncestor(window, GA_ROOT) } {
            line(&mut picture, r, whole.radius, 2.0 * unit, look.ink, look.ground);
            let inner = 3.0 * unit;
            Rounded { sides: [inner, inner, r.right as f32 - inner, r.bottom as f32 - inner], radius: whole.radius - inner / 2.0 }.fill(&mut picture, colour);
        }
        let middle = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS;
        if cross {
            // Windows' own sign for closing.
            write(picture.dc, look.signs, look.pale, &[0xe8bb], r, middle);
        } else {
            let bright = [16, 8, 0].iter().zip([0.30, 0.59, 0.11]).map(|(shift, part)| (colour >> shift & 0xff) as f32 * part).sum::<f32>() > 150.0;
            write(picture.dc, look.font, if bright { 0x1b1b1b } else { 0xffffff }, &text, r, middle);
        }
        let _ = unsafe { BitBlt(item.hDC, 0, 0, r.right, r.bottom, Some(picture.dc), 0, 0, SRCCOPY) };
    });
}

fn label(window: HWND) -> Vec<u16> {
    let mut units = [0; 200];
    let length = unsafe { GetWindowTextW(window, &mut units) };
    units[..length.max(0) as usize].to_vec()
}

fn lines(field: HWND) -> i32 {
    unsafe { SendMessageW(field, EM_GETLINECOUNT, None, None).0 as i32 }
}

// ---- what its windows hear

fn child(inside: HWND, class: PCWSTR, text: &str, style: u32, id: usize, font: HFONT) -> HWND {
    let text = windows::core::HSTRING::from(text.replace('\n', "\r\n"));
    let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WINDOW_STYLE(style);
    unsafe {
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), class, &text, style, 0, 0, 10, 10, Some(inside), Some(HMENU(id as _)), None, None).expect("a part of the bubble");
        SendMessageW(window, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
        window
    }
}

type Does = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// Has `does` hear everything first; answers who did before.
fn take_over(window: HWND, does: Does) -> WNDPROC {
    // SAFETY: what Windows gives back is the procedure of its own class.
    unsafe { std::mem::transmute::<isize, WNDPROC>(SetWindowLongPtrW(window, GWLP_WNDPROC, does as *const () as isize)) }
}

unsafe extern "system" fn inside(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => draw(window),
        WM_ERASEBKGND => return LRESULT(1),
        // A click on a button, on words or beside them leaves the keyboard where it is.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ACTIVATE => {
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        WM_CTLCOLOREDIT => {
            let brush = INSIDE.with_borrow(|inside| {
                let look = &inside.as_ref()?.look;
                let dc = HDC(first.0 as _);
                unsafe {
                    SetTextColor(dc, gdi(look.ink));
                    SetBkColor(dc, gdi(look.ground));
                }
                Some(look.brush)
            });
            return LRESULT(brush.map_or(0, |brush| brush.0 as isize));
        }
        // SAFETY: with this message Windows passes one of these.
        WM_DRAWITEM => draw_button(unsafe { &*(second.0 as *const DRAWITEMSTRUCT) }),
        WM_COMMAND => match (first.0 & 0xffff, (first.0 >> 16) as u32) {
            (THE_CROSS, BN_CLICKED) => did(Did::Closed),
            (THE_FIELD, EN_CHANGE) => did(Did::Wrote),
            (button, BN_CLICKED) if button >= FIRST => did(Did::Chosen(button - FIRST)),
            _ => {}
        },
        WM_MOUSEWHEEL => {
            let turned = i32::from((first.0 >> 16) as i16);
            INSIDE.with_borrow_mut(|inside| {
                if let Some(Inside { layout, long, scrolled, line, .. }) = inside {
                    let most = (*long - (layout.text.bottom - layout.text.top)).max(0);
                    *scrolled = (*scrolled - turned * 3 / 120 * *line).clamp(0, most);
                }
            });
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        WM_DPICHANGED => {}
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}

unsafe extern "system" fn a_field(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    match message {
        // Whoever clicks here wants to write. Windows brings the bubble to the front with the click itself.
        WM_MOUSEACTIVATE => {
            unsafe {
                let (front, top) = (GetForegroundWindow(), GetAncestor(window, GA_ROOT));
                if front != top {
                    BEFORE.set(front);
                }
            }
            return LRESULT(MA_ACTIVATE as isize);
        }
        // Ctrl+Backspace, which would write a box.
        WM_CHAR if first.0 == 0x7f => return LRESULT(0),
        _ => {}
    }
    let answer = unsafe { CallWindowProcW(FIELD_DOES.get(), window, message, first, second) };
    if message == WM_PAINT && unsafe { GetWindowTextLengthW(window) } == 0 {
        INSIDE.with_borrow(|inside| {
            let Some(Inside { look, hint, .. }) = inside else { return };
            let mut at = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut at);
                let _ = HideCaret(Some(window));
                let dc = GetDC(Some(window));
                write(dc, look.font, look.pale, hint, &at, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
                ReleaseDC(Some(window), dc);
                let _ = ShowCaret(Some(window));
            }
        });
    }
    answer
}

/// Windows' own button takes the keyboard with a click; this one doesn't.
unsafe extern "system" fn a_button(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let again = || {
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    };
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            PRESSED.set(window);
            unsafe { SetCapture(window) };
            again();
        }
        WM_LBUTTONUP if PRESSED.get() == window => {
            let (x, y) = (i32::from(second.0 as i16), i32::from((second.0 >> 16) as i16));
            let mut r = RECT::default();
            unsafe {
                let _ = ReleaseCapture();
                let _ = GetClientRect(window, &mut r);
                if (0..r.right).contains(&x)
                    && (0..r.bottom).contains(&y)
                    && let Ok(inside) = GetParent(window)
                {
                    let id = GetDlgCtrlID(window) as usize | (BN_CLICKED as usize) << 16;
                    SendMessageW(inside, WM_COMMAND, Some(WPARAM(id)), Some(LPARAM(window.0 as isize)));
                }
            }
        }
        WM_CAPTURECHANGED => {
            PRESSED.take();
            again();
        }
        WM_MOUSEMOVE if HOT.get() != window => {
            HOT.set(window);
            let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut leave) };
            again();
        }
        WM_MOUSELEAVE => {
            HOT.take();
            again();
        }
        WM_ERASEBKGND => return LRESULT(1),
        _ => return unsafe { CallWindowProcW(BUTTON_DOES.get(), window, message, first, second) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(cx: i32, cy: i32) -> SIZE {
        SIZE { cx, cy }
    }

    #[test]
    fn everything_lies_inside_and_nothing_on_anything_else() {
        for unit in [1.0, 1.25, 2.25] {
            for (text, field, buttons) in [
                (size(200, 40), None, vec![]),
                (size(0, 0), Some(19), vec![]),
                (size(120, 19), Some(57), vec![]),
                (size(60, 19), None, vec![30, 20]),
                (size(280, 80), None, vec![200, 180, 90]),
            ] {
                let all = layout(unit, text, field, &buttons);
                let mut parts: Vec<RECT> = all.buttons.iter().chain(&all.field).copied().chain([all.cross]).collect();
                assert_eq!(all.buttons.len(), buttons.len());
                if text.cy > 0 {
                    parts.push(all.text);
                }
                for (i, a) in parts.iter().enumerate() {
                    assert!(a.left >= 0 && a.top >= 0 && a.right <= all.width && a.bottom <= all.height && a.right > a.left && a.bottom > a.top, "{unit} {all:?}");
                    for b in &parts[..i] {
                        assert!(a.left >= b.right || b.left >= a.right || a.top >= b.bottom || b.top >= a.bottom, "{unit}: {a:?} on {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_to_write_is_no_reason_to_die() {
        let picture = Picture::new(50, 20);
        let font = look(1.0).font;
        write(picture.dc, font, 0, &[], &RECT { right: 50, bottom: 20, ..Default::default() }, WORDS);
        assert_eq!(measure(font, &[], 100), SIZE::default());
        assert!(measure(font, &[b'X'.into()], 100).cy > 8);
    }

    #[test]
    fn buttons_that_fit_stand_in_a_row_and_others_below_each_other() {
        let tops = |buttons: &[i32]| layout(1.0, size(100, 20), None, buttons).buttons.iter().map(|b| b.top).collect::<Vec<_>>();
        let row = tops(&[30, 40]);
        assert_eq!(row[0], row[1]);
        let stack = tops(&[200, 200]);
        assert!(stack[1] >= stack[0] + BUTTON as i32);
    }
}
