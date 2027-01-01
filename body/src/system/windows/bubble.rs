//! His bubble: two windows, one on the other. The shell is the picture around it, with round corners, tail and shadow, and
//! clicks go through it. The inside is an ordinary window without a frame, for only such a one can hold Windows' own field
//! and buttons; what it looks like is `sheet.rs`'s. Neither takes the keyboard until somebody wants to write.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_GETFIRSTVISIBLELINE, EM_GETLINECOUNT, EM_GETSEL, EM_LIMITTEXT, EM_LINESCROLL, EM_REPLACESEL, EM_SCROLLCARET, EM_SETSEL, EM_UNDO, ODS_FOCUS, TOOLTIPS_CLASS,
    TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_DELTOOLW, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTTOOLINFOW, WM_MOUSELEAVE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::edits::{Edits, Written};
use super::pixels::{Picture, Rounded, Shell, gdi};
use super::sheet::{RIM, Sheet, State};
use super::{Did, did, make};
use crate::app::{Bubble, CORNER, Spot, TAIL, Tail};
use crate::composer::{Button, Sign};
use crate::icons::{Icon, Phase};
use crate::world::{Point, point};

/// How far the shadow reaches, in his own points.
const BLUR: f32 = 16.0;

/// The most buttons a composer has. They are always there, hidden where there are fewer.
const MOST: usize = 4;
/// The most lines of what he does on the side; their buttons are always there, too.
const ASIDES: usize = 4;

/// What the parts of the inside are called in Windows' messages; a question's buttons count on from `FIRST`.
const THE_FIELD: usize = 2;
const THE_MINE: usize = 3;
const THE_TEXT: usize = 4;
const COMPOSER: usize = 5;
const STOPS: usize = COMPOSER + MOST;
const FIRST: usize = STOPS + ASIDES;

thread_local! {
    static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) };
    /// What was written in the field.
    static EDITS: RefCell<Edits> = RefCell::default();
    /// It is another now than `EDITS` knows.
    static CHANGED: Cell<bool> = const { Cell::new(false) };
    /// Who had the keyboard before the bubble.
    static BEFORE: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// The button under the pointer, and the one pressed.
    static HOT: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PRESSED: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// What Windows' own texts, field and buttons do.
    static FIELD_DOES: Cell<WNDPROC> = const { Cell::new(None) };
    static BUTTON_DOES: Cell<WNDPROC> = const { Cell::new(None) };
}

pub struct Speech {
    shell: HWND,
    inside: HWND,
    /// Says what a button of the composer is for when the pointer rests on it.
    tip: HWND,
    /// What the person said, and his words: one can select and copy them.
    mine: HWND,
    text: HWND,
    field: Option<HWND>,
    composer: Vec<HWND>,
    stops: Vec<HWND>,
    buttons: Vec<HWND>,
    /// What stands in it, and how many pixels a point has; it stays when he is hidden for a while.
    now: Option<(Bubble, f32)>,
    shown: bool,
    /// It takes the keyboard as soon as it is there.
    wants: bool,
    lines: i32,
    /// The most his words may be high before they scroll.
    most: i32,
    at: Option<Spot>,
}

impl Speech {
    pub fn new() -> Speech {
        let extra = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let shell = make(w!("PixiShell"), extra | WS_EX_LAYERED | WS_EX_TRANSPARENT, None, None);
        let inside = make(w!("PixiInside"), extra, Some(shell), Some(inside));
        // Also while another program is in front, as it is here.
        let style = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP);
        let tip = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, TOOLTIPS_CLASS, None, style, 0, 0, 0, 0, Some(inside), None, None, None) }.unwrap_or_default();
        Speech {
            shell,
            inside,
            tip,
            mine: HWND::default(),
            text: HWND::default(),
            field: None,
            composer: Vec::new(),
            stops: Vec::new(),
            buttons: Vec::new(),
            now: None,
            shown: false,
            wants: false,
            lines: 1,
            most: 0,
            at: None,
        }
    }

    /// Makes it say what `bubble` says, `unit` pixels to a point, its text at most `most` pixels high. True: it is a new one.
    pub fn say(&mut self, bubble: &Bubble, unit: f32, most: f32) -> bool {
        let before = self.now.as_ref().map(|(now, unit)| (now.id, *unit));
        if before == Some((bubble.id, unit)) {
            self.update(bubble);
            return false;
        }
        let (is_same, writes) = (before.is_some_and(|(id, _)| id == bubble.id), self.has_keyboard());
        self.make(bubble, unit, most as i32);
        self.wants = if is_same { writes } else { bubble.wanted || writes && !bubble.draft.is_empty() };
        if writes && !self.wants {
            self.give_keyboard_back();
        }
        !is_same
    }

    /// Makes the field and the buttons anew, and puts everything in.
    fn make(&mut self, bubble: &Bubble, unit: f32, most: i32) {
        const STOP: &str = "Stop this";
        self.composer.iter().chain(&self.stops).for_each(|button| self.tell_tip(TTM_DELTOOLW, *button, ""));
        let texts = [self.mine, self.text].into_iter().filter(|text| !text.is_invalid());
        for part in texts.chain(self.field.take()).chain(self.composer.drain(..)).chain(self.stops.drain(..)).chain(self.buttons.drain(..)) {
            let _ = unsafe { DestroyWindow(part) };
        }
        let sheet = Sheet::new(unit);
        let (font, tip_font) = (sheet.look.font, sheet.look.tip_font);
        // The fonts of the one before go with it, after the parts that used them.
        SHEET.set(Some(sheet));
        let button = |words: &str, id: usize| {
            let window = child(self.inside, w!("BUTTON"), words, BS_OWNERDRAW as u32, id, font);
            BUTTON_DOES.set(take_over(window, a_button));
            window
        };
        let text = |id: usize| {
            let window = child(self.inside, w!("EDIT"), "", (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32, id, font);
            FIELD_DOES.set(take_over(window, a_text));
            unsafe { SendMessageW(window, EM_LIMITTEXT, None, None) };
            window
        };
        (self.mine, self.text) = (text(THE_MINE), text(THE_TEXT));
        self.buttons = bubble.buttons.iter().enumerate().map(|(at, words)| button(words, FIRST + at)).collect();
        self.stops = (0..ASIDES).map(|at| button(STOP, STOPS + at)).collect();
        self.stops.iter().for_each(|button| self.tell_tip(TTM_ADDTOOLW, *button, STOP));
        EDITS.with_borrow_mut(|edits| edits.begin(lines_as_windows_has_them(&bubble.draft).to_vec()));
        if bubble.hint.is_some() {
            self.composer = (0..MOST).map(|at| button("", COMPOSER + at)).collect();
            let window = child(self.inside, w!("EDIT"), &bubble.draft, (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, THE_FIELD, font);
            FIELD_DOES.set(take_over(window, a_field));
            self.field = Some(window);
            self.composer.iter().for_each(|button| self.tell_tip(TTM_ADDTOOLW, *button, ""));
        }
        unsafe { SendMessageW(self.tip, WM_SETFONT, Some(WPARAM(tip_font.0 as usize)), None) };
        (self.most, self.now, self.at) = (most, Some((bubble.clone(), unit)), None);
        self.fill();
    }

    /// What stands in it is another now; what somebody writes, and where he is in it, stays.
    fn update(&mut self, bubble: &Bubble) {
        let Some((now, _)) = self.now.as_mut().filter(|(now, _)| now != bubble) else { return };
        let drafted = std::mem::replace(now, bubble.clone()).drafted != bubble.drafted;
        if let (Some(field), true) = (self.field, drafted) {
            let text = lines_as_windows_has_them(&bubble.draft);
            EDITS.with_borrow_mut(|edits| if text.is_empty() { edits.begin(Vec::new()) } else { edits.filled(text.to_vec()) });
            // Windows tells nobody of it, as it does when somebody writes.
            let _ = unsafe { SetWindowTextW(field, &text) };
            to_the_end(field);
        }
        self.fill();
    }

    /// Puts everything in that `now` says.
    fn fill(&mut self) {
        let Some((Bubble { mine, text, thinks, hint, asides, .. }, _)) = &self.now else { return };
        let waits = *thinks && text.is_empty();
        let (mine, words) = (mine.trim_end(), if waits { "Thinking…" } else { text.trim_end() });
        let units = |text: &str| text.replace('\r', "").encode_utf16().collect::<Vec<u16>>();
        let (mine_now, words_now) = (units(mine), units(words));
        // The last line counts what has no line of its own.
        let stops = if asides.len() > ASIDES { ASIDES - 1 } else { asides.len() };
        let mut lines: Vec<Vec<u16>> = asides[..stops].iter().map(|(_, line)| units(line)).collect();
        if asides.len() > stops {
            lines.push(units(&format!("and {} more", asides.len() - stops)));
        }
        let before = SHEET.with_borrow_mut(|sheet| {
            let sheet = sheet.as_mut()?;
            (sheet.waits, sheet.hint, sheet.asides, sheet.stops) = (waits, units(hint.as_deref().unwrap_or_default()), lines, stops);
            Some((std::mem::replace(&mut sheet.mine, mine_now.clone()), std::mem::replace(&mut sheet.text, words_now.clone())))
        });
        let Some((mine_before, words_before)) = before else { return };
        if mine_before != mine_now {
            let _ = unsafe { SetWindowTextW(self.mine, &lines_as_windows_has_them(mine)) };
        }
        // New words stay in view while he writes, unless somebody reads further up; another text begins at its top.
        let mut follows = false;
        match words_now.strip_prefix(&words_before[..]).filter(|_| !words_before.is_empty()) {
            Some([]) => {}
            Some(more) => {
                follows = unseen(self.text).1 == 0;
                say_more(self.text, &String::from_utf16_lossy(more));
            }
            None => drop(unsafe { SetWindowTextW(self.text, &lines_as_windows_has_them(words)) }),
        }
        for (at, stop) in self.stops.iter().enumerate() {
            unsafe {
                if at >= stops && GetFocus() == *stop {
                    let _ = SetFocus(self.field);
                }
                let _ = ShowWindow(*stop, if at < stops { SW_SHOWNA } else { SW_HIDE });
            }
        }
        self.sign();
        self.arrange();
        if follows {
            unsafe { SendMessageW(self.text, EM_LINESCROLL, None, Some(LPARAM(unseen(self.text).1 as isize))) };
            see_scrolled(self.text);
        }
    }

    /// Gives the composer's buttons their signs and words; `Send` waits for something to send.
    fn sign(&mut self) {
        let Some((Bubble { composer, .. }, _)) = self.now.as_ref().filter(|_| self.field.is_some()) else { return };
        let signs = composer.signs(!self.written().trim().is_empty());
        let before = SHEET.with_borrow_mut(|sheet| sheet.as_mut().map(|sheet| std::mem::replace(&mut sheet.signs, signs.clone()))).unwrap_or_default();
        if before == signs {
            return;
        }
        for (at, button) in self.composer.iter().enumerate() {
            let words = |signs: &[Sign]| signs.get(at).map(|(.., words)| *words);
            if let Some(now) = words(&signs).filter(|now| words(&before) != Some(now)) {
                // Its own text is what somebody hears who doesn't see it.
                let _ = unsafe { SetWindowTextW(*button, &HSTRING::from(now)) };
                self.tell_tip(TTM_UPDATETIPTEXTW, *button, now);
            }
            unsafe {
                if at >= signs.len() && GetFocus() == *button {
                    let _ = SetFocus(self.field);
                }
                let _ = ShowWindow(*button, if at < signs.len() { SW_SHOWNA } else { SW_HIDE });
                let _ = InvalidateRect(Some(*button), None, false);
            }
        }
    }

    fn tell_tip(&self, message: u32, button: HWND, words: &str) {
        /// As large as it was before its last field, which the older controls refuse, and those are what a program without a manifest
        /// gets.
        const SIZE: u32 = (size_of::<TTTOOLINFOW>() - size_of::<usize>()) as u32;
        let words = HSTRING::from(words);
        // The tip keeps a copy of the words.
        let tool = TTTOOLINFOW {
            cbSize: SIZE,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd: self.inside,
            uId: button.0 as usize,
            lpszText: PWSTR(words.as_ptr().cast_mut()),
            ..Default::default()
        };
        unsafe { SendMessageW(self.tip, message, None, Some(LPARAM(&raw const tool as isize))) };
    }

    /// Puts everything in its place.
    fn arrange(&mut self) {
        let words: Vec<Vec<u16>> = self.buttons.iter().map(|button| label(*button)).collect();
        let wide = SHEET.with_borrow(|sheet| sheet.as_ref().map(|sheet| (sheet.wide(self.field.is_some(), &words), sheet.line)));
        let Some(((mine, text, writes), line)) = wide else { return };
        // How many lines a text has depends on its width; where it is lower than one Windows counts them wrong.
        let counted = |window: HWND, wide: i32| unsafe {
            let mut now = RECT::default();
            let _ = GetClientRect(window, &mut now);
            if now.right != wide || now.bottom < line {
                let _ = SetWindowPos(window, None, 0, 0, wide, now.bottom.max(wide), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW);
            }
            lines(window)
        };
        let (mine, text) = (counted(self.mine, mine), counted(self.text, text));
        self.lines = self.field.map_or(1, |field| counted(field, writes));
        let arranged = SHEET.with_borrow_mut(|sheet| {
            let sheet = sheet.as_mut()?;
            let before = (sheet.layout.width, sheet.layout.height);
            sheet.arrange(mine, text, self.field.map(|_| self.lines), &words, self.most);
            Some((before, sheet.layout.clone()))
        });
        let Some((before, layout)) = arranged else { return };
        let put = |window: HWND, r: &RECT| {
            let _ = unsafe { SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
        };
        self.buttons.iter().zip(&layout.buttons).for_each(|(button, at)| put(*button, at));
        self.composer.iter().zip(&layout.signs).for_each(|(button, at)| put(*button, at));
        for (stop, line) in self.stops.iter().zip(&layout.asides) {
            put(*stop, &RECT { left: line.right - (line.bottom - line.top), ..*line });
        }
        put(self.mine, &layout.said);
        put(self.text, &layout.text);
        if let Some(field) = self.field {
            put(field, &layout.writes);
        }
        see_scrolled(self.text);
        if before != (layout.width, layout.height) {
            self.at = None;
        }
        let _ = unsafe { InvalidateRect(Some(self.inside), None, false) };
    }

    /// The composer's light as it is `time` seconds after the program began.
    pub fn shine(&self, time: f32) {
        let light = SHEET.with_borrow_mut(|sheet| {
            let sheet = sheet.as_mut()?;
            sheet.time = time;
            sheet.signs.iter().position(|(_, icon, ..)| matches!(icon, Icon::Orb(phase) if *phase != Phase::Listening))
        });
        if let Some(button) = light.and_then(|at| self.composer.get(at)).filter(|_| self.shown) {
            let _ = unsafe { InvalidateRect(Some(*button), None, false) };
        }
    }

    /// Button `at` of the composer.
    pub fn button(&self, at: usize) -> Option<Button> {
        SHEET.with_borrow(|sheet| sheet.as_ref()?.signs.get(at).map(|sign| sign.0))
    }

    /// What the button beside line `at` of what he does on the side stops.
    pub fn aside(&self, at: usize) -> Option<String> {
        self.now.as_ref()?.0.asides.get(at).map(|(id, _)| id.clone())
    }

    /// Its size without the tail.
    pub fn size(&self) -> (f32, f32) {
        SHEET.with_borrow(|sheet| {
            let Some(Sheet { layout, unit, .. }) = sheet else { return (0.0, 0.0) };
            let rim = 2.0 * (RIM * unit).round();
            (layout.width as f32 + rim, layout.height as f32 + rim)
        })
    }

    /// Shows it there.
    pub fn place(&mut self, spot: Spot) {
        let Some((_, unit)) = self.now else { return };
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
        let size = SHEET.with_borrow(|sheet| sheet.as_ref().map_or((0, 0), |sheet| (sheet.layout.width, sheet.layout.height)));
        // After another size what is there would stand in the wrong place for a moment.
        let keeps = if self.at.is_some() { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOCOPYBITS };
        let how = SWP_NOACTIVATE | SWP_NOOWNERZORDER | keeps | if self.shown { SWP_NOZORDER } else { SWP_SHOWWINDOW };
        unsafe {
            if !self.shown {
                let _ = SetWindowPos(self.shell, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            let _ = SetWindowPos(self.inside, Some(HWND_TOPMOST), spot.at.x as i32 + rim, spot.at.y as i32 + rim, size.0, size.1, how);
            // Not empty until the next message is looked at.
            let _ = RedrawWindow(Some(self.inside), None, None, RDW_ALLCHILDREN | RDW_UPDATENOW);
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
        self.give_keyboard_back();
        unsafe {
            let _ = ShowWindow(self.inside, SW_HIDE);
            let _ = ShowWindow(self.shell, SW_HIDE);
        }
    }

    /// The person wrote: it may need another line, and there is something to send, or nothing any more.
    pub fn wrote(&mut self) {
        let Some(field) = self.field else { return };
        self.sign();
        if lines(field) != self.lines {
            self.arrange();
            to_the_caret(field);
        }
        // Where its hint stood nothing is drawn anew by itself.
        let _ = unsafe { InvalidateRect(Some(field), None, true) };
    }

    /// Whether somebody looks at it or writes in it.
    pub fn is_used(&self, pointer: Point) -> bool {
        let over = || {
            let (width, height) = self.size();
            self.at.is_some_and(|Spot { at, .. }| pointer.x >= at.x && pointer.x < at.x + width && pointer.y >= at.y && pointer.y < at.y + height)
        };
        self.shown && (over() || self.has_keyboard())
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
        let on = unsafe { GetFocus() };
        let writes = self.field == Some(on);
        match VIRTUAL_KEY(message.wParam.0 as u16) {
            VK_ESCAPE => did(Did::Closed),
            VK_RETURN if writes && shift => return false,
            VK_RETURN => {
                let among = |buttons: &[HWND]| buttons.iter().position(|button| *button == on);
                match (among(&self.composer), among(&self.buttons), among(&self.stops)) {
                    (Some(at), ..) => did(Did::Pressed(at)),
                    (_, Some(at), _) => did(Did::Chosen(at)),
                    (.., Some(at)) => did(Did::Stopped(at)),
                    _ if self.field.is_some() => did(Did::Typed),
                    _ => did(Did::Chosen(0)),
                }
            }
            VK_TAB => self.step(if shift { -1 } else { 1 }),
            VK_LEFT | VK_UP if !writes => self.step(-1),
            VK_RIGHT | VK_DOWN if !writes => self.step(1),
            _ => return false,
        }
        true
    }

    /// The keyboard to the next part, or the one before.
    fn step(&self, by: i32) {
        let (signs, stops) = SHEET.with_borrow(|sheet| sheet.as_ref().map_or((0, 0), |sheet| (sheet.signs.len(), sheet.stops)));
        let all: Vec<HWND> = self.buttons.iter().chain(&self.field).chain(self.composer.iter().take(signs)).chain(self.stops.iter().take(stops)).copied().collect();
        let on = unsafe { GetFocus() };
        if let Some(next) = all.iter().position(|part| *part == on).map_or(all.first(), |at| all.get((at as i32 + by).rem_euclid(all.len() as i32) as usize)) {
            let _ = unsafe { SetFocus(Some(*next)) };
        }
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
            let _ = SetFocus(Some(self.field.or(self.buttons.first().copied()).unwrap_or(self.inside)));
        }
        // Behind what was begun.
        self.field.into_iter().for_each(to_the_end);
    }

    /// Gives it to who had it before, where the bubble still has it.
    fn give_keyboard_back(&self) {
        let before = BEFORE.take();
        unsafe {
            if self.has_keyboard() && IsWindow(Some(before)).as_bool() {
                let _ = SetForegroundWindow(before);
            }
        }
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
        SHEET.with_borrow(|sheet| {
            let Some(Sheet { look, .. }) = sheet else { return };
            let body = Rounded { sides: [around, around, right, bottom], radius: CORNER * unit };
            Shell { body, tail, colour: look.ground, line: look.edge, blur: BLUR * unit, dark: look.shadow }.draw(&mut picture);
        });
        picture
    }
}

/// The room the shell has around the bubble, for its shadow and tail.
fn around(unit: f32) -> i32 {
    ((BLUR + 4.0) * unit).ceil() as i32
}

fn label(window: HWND) -> Vec<u16> {
    let mut units = [0; 200];
    let length = unsafe { GetWindowTextW(window, &mut units) };
    units[..length.max(0) as usize].to_vec()
}

fn lines(field: HWND) -> i32 {
    unsafe { SendMessageW(field, EM_GETLINECOUNT, None, None).0 as i32 }
}

fn lines_as_windows_has_them(text: &str) -> HSTRING {
    HSTRING::from(text.replace('\n', "\r\n"))
}

/// How many lines of a text are in view, and how many come after those.
fn unseen(text: HWND) -> (i32, i32) {
    let line = SHEET.with_borrow(|sheet| sheet.as_ref().map_or(1, |sheet| sheet.line));
    let mut now = RECT::default();
    let _ = unsafe { GetClientRect(text, &mut now) };
    let first = unsafe { SendMessageW(text, EM_GETFIRSTVISIBLELINE, None, None) }.0 as i32;
    (now.bottom / line, (lines(text) - first - now.bottom / line).max(0))
}

/// Adds to his words; what somebody selected in them, and where he is, stays.
fn say_more(text: HWND, more: &str) {
    let more = lines_as_windows_has_them(more);
    unsafe {
        let (from, to) = selected(text);
        let first = SendMessageW(text, EM_GETFIRSTVISIBLELINE, None, None).0;
        SendMessageW(text, WM_SETREDRAW, Some(WPARAM(0)), None);
        select(text, i32::MAX as usize, i32::MAX as usize);
        SendMessageW(text, EM_REPLACESEL, None, Some(LPARAM(more.as_ptr() as isize)));
        select(text, from, to);
        let now = SendMessageW(text, EM_GETFIRSTVISIBLELINE, None, None).0;
        SendMessageW(text, EM_LINESCROLL, None, Some(LPARAM(first - now)));
        SendMessageW(text, WM_SETREDRAW, Some(WPARAM(1)), None);
        let _ = InvalidateRect(Some(text), None, true);
    }
}

fn selected(text: HWND) -> (usize, usize) {
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(text, EM_GETSEL, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    (from as usize, to as usize)
}

fn select(text: HWND, from: usize, to: usize) {
    unsafe { SendMessageW(text, EM_SETSEL, Some(WPARAM(from)), Some(LPARAM(to as isize))) };
}

/// Has the bar beside his words show where they are.
fn see_scrolled(text: HWND) {
    let first = unsafe { SendMessageW(text, EM_GETFIRSTVISIBLELINE, None, None) }.0 as i32;
    SHEET.with_borrow_mut(|sheet| sheet.iter_mut().for_each(|sheet| sheet.scrolled_to(first)));
}

fn to_the_end(field: HWND) {
    select(field, i32::MAX as usize, i32::MAX as usize);
    to_the_caret(field);
}

/// Scrolls the field to where one writes, after everything above: it scrolled while it was lower.
fn to_the_caret(field: HWND) {
    unsafe {
        SendMessageW(field, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None);
        SendMessageW(field, EM_SCROLLCARET, None, None);
    }
}

// ---- what its windows hear

fn child(inside: HWND, class: PCWSTR, text: &str, style: u32, id: usize, font: HFONT) -> HWND {
    let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WINDOW_STYLE(style);
    unsafe {
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), class, &lines_as_windows_has_them(text), style, 0, 0, 10, 10, Some(inside), Some(HMENU(id as _)), None, None);
        let window = window.expect("a part of the bubble");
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
        WM_PAINT => {
            let mut about = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut about) };
            SHEET.with_borrow(|sheet| sheet.iter().for_each(|sheet| sheet.draw(dc)));
            let _ = unsafe { EndPaint(window, &about) };
        }
        WM_ERASEBKGND => return LRESULT(1),
        // A click on a button, on words or beside them leaves the keyboard where it is.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // The field, and what can only be read.
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let is_his = unsafe { GetDlgCtrlID(HWND(second.0 as _)) } as usize == THE_TEXT;
            let brush = SHEET.with_borrow(|sheet| {
                let Sheet { look, waits, .. } = sheet.as_ref()?;
                let (ground, brush) = if is_his { (look.ground, look.ground_brush) } else { (look.box_, look.box_brush) };
                let dc = HDC(first.0 as _);
                unsafe {
                    SetTextColor(dc, gdi(if is_his && *waits { look.pale } else { look.ink }));
                    SetBkColor(dc, gdi(ground));
                }
                Some(brush)
            });
            return LRESULT(brush.map_or(0, |brush| brush.0 as isize));
        }
        // SAFETY: with this message Windows passes one of these.
        WM_DRAWITEM => draw_button(unsafe { &*(second.0 as *const DRAWITEMSTRUCT) }),
        WM_COMMAND => match (first.0 & 0xffff, (first.0 >> 16) as u32) {
            (THE_FIELD, EN_CHANGE) => {
                CHANGED.set(true);
                did(Did::Wrote);
            }
            (button, BN_CLICKED) if button >= FIRST => did(Did::Chosen(button - FIRST)),
            (button, BN_CLICKED) if button >= STOPS => did(Did::Stopped(button - STOPS)),
            (button, BN_CLICKED) if button >= COMPOSER => did(Did::Pressed(button - COMPOSER)),
            _ => {}
        },
        // Beside his words.
        WM_MOUSEWHEEL => {
            if let Ok(text) = unsafe { GetDlgItem(Some(window), THE_TEXT as i32) } {
                scroll(text, first);
            }
        }
        WM_DPICHANGED => {}
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}

fn draw_button(item: &DRAWITEMSTRUCT) {
    let window = item.hwndItem;
    let state = State {
        is_hot: HOT.get() == window,
        is_pressed: PRESSED.get() == window,
        has_keyboard: item.itemState.0 & ODS_FOCUS.0 != 0 && unsafe { GetForegroundWindow() == GetAncestor(window, GA_ROOT) },
    };
    let words = label(window);
    SHEET.with_borrow(|sheet| {
        let Some(sheet) = sheet else { return };
        match item.CtlID as usize {
            id if id >= FIRST => sheet.draw_answer(item.hDC, &item.rcItem, &words, id == FIRST, state),
            id if id >= STOPS => sheet.draw_stop(item.hDC, &item.rcItem, state),
            id => sheet.draw_sign(item.hDC, &item.rcItem, id - COMPOSER, state),
        }
    });
}

/// The wheel turned over a text, as `WM_MOUSEWHEEL` says it.
fn scroll(text: HWND, turned: WPARAM) {
    let lines = -i32::from((turned.0 >> 16) as i16) * 3 / 120;
    unsafe { SendMessageW(text, EM_LINESCROLL, None, Some(LPARAM(lines as isize))) };
    moved(text);
}

/// A text may begin with another line now: his has a bar beside it.
fn moved(text: HWND) {
    unsafe {
        if GetDlgCtrlID(text) as usize == THE_TEXT {
            see_scrolled(text);
            let _ = InvalidateRect(GetParent(text).ok(), None, false);
        }
    }
}

/// Who clicks here wants to write, or to select something: Windows brings the bubble to the front with the click itself.
fn comes_to_the_front(window: HWND) -> LRESULT {
    unsafe {
        let (front, top) = (GetForegroundWindow(), GetAncestor(window, GA_ROOT));
        if front != top {
            BEFORE.set(front);
        }
    }
    LRESULT(MA_ACTIVATE as isize)
}

/// What the field and the texts that can only be read have in common, before Windows' own part; none: that goes on.
fn either(window: HWND, message: u32, first: WPARAM) -> Option<LRESULT> {
    match message {
        WM_MOUSEACTIVATE => return Some(comes_to_the_front(window)),
        // Its menu goes away with a click elsewhere only where the window has the keyboard.
        WM_RBUTTONDOWN => unsafe {
            let _ = SetForegroundWindow(GetAncestor(window, GA_ROOT));
            let _ = SetFocus(Some(window));
        },
        // Ctrl+A, which Windows has only for a field of one line.
        WM_CHAR if first.0 == 0x01 => {
            unsafe { SendMessageW(window, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
            return Some(LRESULT(0));
        }
        _ => {}
    }
    None
}

/// Windows' own part of what its texts do. It keeps this thread for as long as a menu is open, and he lives on by a timer.
fn windows_part(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    unsafe {
        let timer = if message == WM_CONTEXTMENU { SetTimer(None, 0, 15, Some(lives_on)) } else { 0 };
        let answer = CallWindowProcW(FIELD_DOES.get(), window, message, first, second);
        if timer != 0 {
            let _ = KillTimer(None, timer);
        }
        answer
    }
}

unsafe extern "system" fn lives_on(_: HWND, _: u32, _: usize, _: u32) {
    super::live_under_a_menu();
}

/// A text that can only be read, and copied.
unsafe extern "system" fn a_text(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    if let Some(answer) = either(window, message, first) {
        return answer;
    }
    if message == WM_MOUSEWHEEL {
        scroll(window, first);
        return LRESULT(0);
    }
    let answer = windows_part(window, message, first, second);
    match message {
        // Nobody writes here.
        WM_SETFOCUS => drop(unsafe { HideCaret(Some(window)) }),
        // Somebody selects more than is to be seen.
        WM_MOUSEMOVE if first.0 & 1 != 0 => moved(window),
        WM_TIMER | WM_KEYDOWN => moved(window),
        _ => {}
    }
    answer
}

/// Takes away the word before the cursor, or what is selected.
fn take_word_away(field: HWND) {
    let (from, to) = selected(field);
    if from == to {
        let units = units_in(field);
        let is_space = |unit: &u16| char::from_u32(u32::from(*unit)).is_some_and(char::is_whitespace);
        let before = &units[..from.min(units.len())];
        let end = before.iter().rposition(|unit| !is_space(unit)).map_or(0, |last| last + 1);
        select(field, before[..end].iter().rposition(is_space).map_or(0, |space| space + 1), to);
    }
    write_over(field, &HSTRING::new());
}

/// Puts `text` in the place of what is selected.
fn write_over(field: HWND, text: &HSTRING) {
    // 1: with this "Undo" stays in Windows' menu.
    unsafe { SendMessageW(field, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize))) };
}

fn units_in(field: HWND) -> Vec<u16> {
    let mut units = vec![0; unsafe { GetWindowTextLengthW(field) } as usize + 1];
    let length = unsafe { GetWindowTextW(field, &mut units) };
    units.truncate(length.max(0) as usize);
    units
}

/// The field as it was a step before, or after.
fn turn_back(field: HWND, which: fn(&mut Edits) -> Option<&Written>) {
    let Some(Written { text, cursor }) = EDITS.with_borrow_mut(|edits| which(edits).cloned()) else { return };
    select(field, 0, i32::MAX as usize);
    write_over(field, &HSTRING::from_wide(&text));
    select(field, cursor, cursor);
    unsafe { SendMessageW(field, EM_SCROLLCARET, None, None) };
}

/// The text on the clipboard, with line ends as Windows' field has them: from elsewhere they often come as one character, and it would
/// show one long line.
fn pasted(window: HWND) -> Option<HSTRING> {
    unsafe {
        OpenClipboard(Some(window)).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT.0.into()).ok().and_then(|data| {
            let memory = HGLOBAL(data.0);
            let units = GlobalLock(memory).cast::<u16>();
            (!units.is_null()).then(|| {
                let all = std::slice::from_raw_parts(units, GlobalSize(memory) / 2);
                let text = String::from_utf16_lossy(all.split(|unit| *unit == 0).next().unwrap_or_default());
                let _ = GlobalUnlock(memory);
                text
            })
        });
        let _ = CloseClipboard();
        text.map(|text| lines_as_windows_has_them(&text.replace("\r\n", "\n").replace('\r', "\n")))
    }
}

unsafe extern "system" fn a_field(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    if let Some(answer) = either(window, message, first) {
        return answer;
    }
    match message {
        // Ctrl+V and the menu's "Paste" come as this, too.
        WM_PASTE => {
            if let Some(text) = pasted(window) {
                write_over(window, &text);
            }
            return LRESULT(0);
        }
        // Ctrl+Z, with Shift as Ctrl+Y; the menu's "Undo" comes as the message.
        WM_CHAR if first.0 == 0x1a || first.0 == 0x19 => {
            let forth = first.0 == 0x19 || unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
            turn_back(window, if forth { Edits::redo } else { Edits::undo });
            return LRESULT(0);
        }
        WM_UNDO | EM_UNDO => {
            turn_back(window, Edits::undo);
            return LRESULT(1);
        }
        // Ctrl+Backspace, for which Windows would write a box.
        WM_CHAR if first.0 == 0x7f => {
            take_word_away(window);
            return LRESULT(0);
        }
        _ => {}
    }
    let answer = windows_part(window, message, first, second);
    // Only now, for Windows may tell of several changes where somebody did one thing, as writing over what is selected.
    if CHANGED.take() {
        EDITS.with_borrow_mut(|edits| edits.wrote(Written { text: units_in(window), cursor: selected(window).1 }));
    }
    if message == WM_PAINT && unsafe { GetWindowTextLengthW(window) } == 0 {
        SHEET.with_borrow(|sheet| sheet.iter().for_each(|sheet| sheet.draw_hint(window)));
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
