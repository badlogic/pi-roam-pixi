//! The light at him (`crate::light`): a layered window that only shows it, clicks go through.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::make;
use super::pixels::Picture;
use crate::light::Light;
use crate::world::Rect;

pub struct Lamp {
    window: HWND,
    /// What is drawn there, and how many pixels a point has.
    drawn: Option<(Light, f32)>,
    at: (i32, i32),
    shown: bool,
}

impl Lamp {
    pub fn new() -> Lamp {
        let extra = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        Lamp { window: make(w!("PixiLamp"), extra, None, None), drawn: None, at: (0, 0), shown: false }
    }

    /// Shows it there, `time` seconds after the program began; draws only what is new.
    pub fn show(&mut self, light: Option<Light>, there: Rect, time: f32) {
        let Some(light) = light else {
            if std::mem::take(&mut self.shown) {
                let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            }
            return;
        };
        let scale = there.width / light.size().0;
        let at = (there.x.round() as i32, there.y.round() as i32);
        if self.drawn != Some((light, scale)) || light.moves() {
            let (width, height, pixels) = light.draw(scale, time);
            let mut picture = Picture::new(width, height);
            picture.pixels().copy_from_slice(&pixels);
            picture.show(self.window, POINT { x: at.0, y: at.1 });
            self.drawn = Some((light, scale));
        } else if self.at != at {
            let _ = unsafe { SetWindowPos(self.window, None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        self.at = at;
        if !std::mem::replace(&mut self.shown, true) {
            let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
    }
}
