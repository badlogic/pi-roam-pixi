//! The switches of a conversation, beside him: a layered window with the picture that `Bar` draws, on every system the same. It
//! takes clicks and says what each switch is for, and never the keyboard.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, HFONT};
use windows::Win32::UI::Controls::{TOOLTIPS_CLASS, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_DELTOOLW, TTS_ALWAYSTIP, TTTOOLINFOW};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, w};

use super::pixels::Picture;
use super::{Did, did, make};
use crate::bar::{Bar, Switch};
use crate::world::Rect;

/// As large as `TTTOOLINFOW` was before its last field, which the older controls refuse, and those are what a program without
/// a manifest gets.
const TOOL: u32 = (size_of::<TTTOOLINFOW>() - size_of::<usize>()) as u32;

pub struct Switches {
    window: HWND,
    /// Says what a switch is for when the pointer rests on it.
    tip: HWND,
    tips: usize,
    font: HFONT,
    /// What is drawn there, and how many pixels a point has.
    drawn: Option<(Bar, f32)>,
    at: (i32, i32),
    shown: bool,
}

impl Switches {
    pub fn new() -> Switches {
        let extra = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = make(w!("PixiSwitches"), extra, None, Some(hears));
        // Also while another program is in front, as it is here.
        let style = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP);
        let tip = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, TOOLTIPS_CLASS, None, style, 0, 0, 0, 0, Some(window), None, None, None) };
        Switches { window, tip: tip.unwrap_or_default(), tips: 0, font: HFONT::default(), drawn: None, at: (0, 0), shown: false }
    }

    /// Shows them as they stand, there; draws only what is new.
    pub fn show(&mut self, bar: Option<Bar>, there: Rect) {
        let Some(bar) = bar else {
            if std::mem::take(&mut self.shown) {
                let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            }
            return;
        };
        let scale = there.width / bar.size().0;
        let at = (there.x.round() as i32, there.y.round() as i32);
        if self.drawn != Some((bar, scale)) {
            let (width, height, pixels) = bar.draw(scale);
            let mut picture = Picture::new(width, height);
            picture.pixels().copy_from_slice(&pixels);
            picture.show(self.window, POINT { x: at.0, y: at.1 });
            self.explain(&bar, scale, (width as i32, height as i32));
            self.drawn = Some((bar, scale));
        } else if self.at != at {
            let _ = unsafe { SetWindowPos(self.window, None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        self.at = at;
        if !std::mem::replace(&mut self.shown, true) {
            let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
    }

    /// The switch clicked, so many pixels from the top.
    pub fn at(&self, y: f32) -> Option<Switch> {
        self.drawn.filter(|_| self.shown).map(|(bar, scale)| bar.at(y / scale))
    }

    /// Gives each switch its words.
    fn explain(&mut self, bar: &Bar, scale: f32, (width, height): (i32, i32)) {
        let tool = |at: usize| TTTOOLINFOW { cbSize: TOOL, uFlags: TTF_SUBCLASS, hwnd: self.window, uId: at, ..Default::default() };
        let tell = |message: u32, tool: &TTTOOLINFOW| unsafe { SendMessageW(self.tip, message, None, Some(LPARAM(std::ptr::from_ref(tool) as isize))) };
        for at in 0..self.tips {
            tell(TTM_DELTOOLW, &tool(at));
        }
        if self.drawn.is_none_or(|(_, before)| before != scale) {
            let font = font(scale);
            unsafe { SendMessageW(self.tip, WM_SETFONT, Some(WPARAM(font.0 as usize)), None) };
            let _ = unsafe { DeleteObject(std::mem::replace(&mut self.font, font).into()) };
        }
        let all = bar.switches();
        // Where one switch ends the next begins, as `Bar::at` has it.
        let ends = |at: usize| (0..height).find(|y| all.iter().position(|s| *s == bar.at(*y as f32 / scale)) >= Some(at)).unwrap_or(height);
        for (at, switch) in all.iter().enumerate() {
            // The tip keeps a copy.
            let text = HSTRING::from(bar.title(*switch));
            let rect = RECT { left: 0, top: ends(at), right: width, bottom: ends(at + 1) };
            tell(TTM_ADDTOOLW, &TTTOOLINFOW { rect, lpszText: PWSTR(text.as_ptr().cast_mut()), ..tool(at) });
        }
        self.tips = all.len();
    }
}

/// Windows' font for tips, as large as it should be on that screen.
fn font(scale: f32) -> HFONT {
    let mut about = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
    let _ = unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, about.cbSize, Some((&raw mut about).cast()), 0, (96.0 * scale) as u32) };
    unsafe { CreateFontIndirectW(&about.lfStatusFont) }
}

unsafe extern "system" fn hears(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    match message {
        WM_LBUTTONUP => did(Did::Switched(f32::from((second.0 >> 16) as i16))),
        WM_LBUTTONDOWN | WM_DPICHANGED => {}
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => unsafe {
            SetCursor(LoadCursorW(None, IDC_HAND).ok());
            return LRESULT(1);
        },
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}
