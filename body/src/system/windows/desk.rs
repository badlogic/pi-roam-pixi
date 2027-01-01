//! Looks at Windows' desktop: screens, the windows of other programs as a person sees them, and whether anybody could see
//! him at all.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSRegisterSessionNotification, WTSSessionInfoEx};
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PWSTR, w};

use crate::world::{Point, Rect, Screen, Sleeps, Window, World, point, rect};

thread_local! {
    /// What Windows told (`hear`).
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    static DARK: Cell<bool> = const { Cell::new(false) };
}

/// Windows below this many pixels are an app's own business.
const SMALL: i32 = 40;

pub struct Desk {
    own: u32,
    /// The desktop people work on was there: it isn't for a program started by a service or over SSH.
    reached: bool,
    /// The names of apps by window and process: reading one takes a while.
    names: HashMap<(isize, u32), String>,
    front: Vec<HWND>,
    sleeps: Sleeps,
}

impl Desk {
    /// `window` hears of the lock and of the display from now on, and passes it to `hear`.
    pub fn new(window: HWND) -> Desk {
        LOCKED.set(is_locked());
        unsafe {
            if let Err(error) = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) {
                eprintln!("Windows won't tell of its lock: {error}");
            }
            if let Err(error) = RegisterPowerSettingNotification(HANDLE(window.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) {
                eprintln!("Windows won't tell of its display: {error}");
            }
        }
        Desk { own: std::process::id(), reached: false, names: HashMap::new(), front: Vec::new(), sleeps: Sleeps::default() }
    }

    /// The desktop now. `him`: where he is, or was before he was hidden.
    pub fn look(&mut self, him: Point) -> World {
        let mut screens: Vec<Screen> = Vec::new();
        let mut pointer = POINT::default();
        self.front.clear();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(screen), LPARAM(&raw mut screens as isize));
            let _ = EnumWindows(Some(collect), LPARAM(&raw mut self.front as isize));
            // Fails while another desktop is there, as the lock's.
            let _ = GetCursorPos(&mut pointer);
        }
        screens.sort_by_key(|s| (s.frame.x, s.frame.y) != (0.0, 0.0));
        self.reached = self.reached || has_input();
        let mut world = World {
            screens,
            windows: Vec::new(),
            pointer: point(pointer.x as f32, pointer.y as f32),
            hidden: !cfg!(feature = "always-seen") && (LOCKED.get() || DARK.get() || !self.reached),
            // A dark display alone is no lock: somebody who talks touches nothing.
            away: self.sleeps.slept() || !cfg!(feature = "always-seen") && LOCKED.get(),
            still: wants_less_motion(),
        };
        let mut names = HashMap::with_capacity(self.names.len());
        // The front window at the middle of his screen fills it: a film, a game, a presentation.
        let mut filled = None;
        let his = world.screen(him).copied();
        for &window in &self.front {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
            if pid == self.own {
                continue;
            }
            let Some((frame, class)) = seen(window) else { continue };
            if let Some(screen) = his
                && filled.is_none()
                && frame.holds(point(screen.frame.x + screen.frame.width / 2.0, screen.frame.y + screen.frame.height / 2.0))
            {
                let style = WINDOW_STYLE(unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32);
                let maximized = unsafe { IsZoomed(window) }.as_bool() && style.contains(WS_CAPTION);
                filled = Some(fills(&frame, &screen, maximized));
            }
            let title = title(window);
            let key = (window.0 as isize, pid);
            let app = self.names.remove(&key).unwrap_or_else(|| if class == FRAME { last_of(&title) } else { name(pid) });
            world.windows.push(Window { id: window.0 as u64, app: app.clone(), title, frame, pid });
            names.insert(key, app);
        }
        self.names = names;
        world.hidden |= filled == Some(true);
        world
    }
}

/// What his window hears that is meant for this file; whether it was.
pub fn hear(message: u32, first: usize, second: isize) -> bool {
    match (message, first as u32) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => LOCKED.set(true),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => LOCKED.set(false),
        (WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE) => {
            // SAFETY: with this message Windows passes one of these; it is asked for the display's alone: 0 is off.
            let setting = unsafe { &*(second as *const POWERBROADCAST_SETTING) };
            DARK.set(setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE && setting.Data[0] == 0);
        }
        (WM_DISPLAYCHANGE | WM_SETTINGCHANGE, _) => {}
        _ => return false,
    }
    true
}

/// Whether a window with this frame fills the screen, so that nothing else is seen there. One that is only maximized
/// leaves the taskbar, and where that hides by itself it is known by being `maximized`.
fn fills(frame: &Rect, screen: &Screen, maximized: bool) -> bool {
    let (f, s) = (frame, &screen.frame);
    let whole = f.x <= s.x && f.y <= s.y && f.right() >= s.right() && f.bottom() >= s.bottom();
    whole && (screen.work != screen.frame || !maximized)
}

fn boxed(r: &RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}

/// Whether the system's animations are turned off.
fn wants_less_motion() -> bool {
    let mut animates = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut animates).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    !animates.as_bool()
}

unsafe extern "system" fn screen(monitor: HMONITOR, _: HDC, _: *mut RECT, screens: LPARAM) -> BOOL {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    unsafe {
        if GetMonitorInfoW(monitor, &mut about).as_bool() {
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let screen = Screen { frame: boxed(&about.rcMonitor), work: boxed(&about.rcWork), unit: dpi as f32 / 96.0 };
            (*(screens.0 as *mut Vec<Screen>)).push(screen);
        }
    }
    TRUE
}

unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
    unsafe { (*(found.0 as *mut Vec<HWND>)).push(window) };
    TRUE
}

/// The frame Windows puts around apps of its own kind, for all of them from one process.
const FRAME: &str = "ApplicationFrameWindow";

/// Windows' own surface, the insides of its apps, and what opens for a moment.
const NONE: [&str; 11] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
    "Windows.UI.Core.CoreWindow",
    "#32768",
    "ComboLBox",
    "Microsoft.UI.Content.PopupWindowSiteBridge",
    "Xaml_WindowedPopupClass",
];

/// The frame and the class of a window a person sees and uses as one, with something to stand on. What rules out most of
/// them comes first: there are hundreds.
fn seen(window: HWND) -> Option<(Rect, String)> {
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        let kind = WINDOW_EX_STYLE(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
        let listed = kind.contains(WS_EX_APPWINDOW);
        // Clicks go through, so it is no thing to the hand; the others are tools beside a window.
        if kind.contains(WS_EX_TRANSPARENT) || !listed && (kind.contains(WS_EX_TOOLWINDOW) || kind.contains(WS_EX_NOACTIVATE)) {
            return None;
        }
        let mut hidden = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
        if hidden != 0 || kind.contains(WS_EX_LAYERED) && is_faint(window) {
            return None;
        }
        // Without the border nobody sees, by which a window is resized.
        let mut frame = RECT::default();
        if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size_of::<RECT>() as u32).is_err() {
            GetWindowRect(window, &mut frame).ok()?;
        }
        if frame.right - frame.left < SMALL || frame.bottom - frame.top < SMALL {
            return None;
        }
        let class = class(window);
        if NONE.contains(&class.as_str()) || is_popup(window, &class) {
            return None;
        }
        Some((boxed(&frame), class))
    }
}

fn is_faint(window: HWND) -> bool {
    let (mut alpha, mut how) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
    let told = unsafe { GetLayeredWindowAttributes(window, None, Some(&mut alpha), Some(&mut how)) };
    told.is_ok() && how.contains(LWA_ALPHA) && alpha < 128
}

/// A menu or a list of Chromium's: it belongs to a window and has no frame.
fn is_popup(window: HWND, class: &str) -> bool {
    let style = WINDOW_STYLE(unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32);
    let owned = || unsafe { GetWindow(window, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid());
    class.starts_with("Chrome_WidgetWin") && style.contains(WS_POPUP) && !style.contains(WS_THICKFRAME) && owned()
}

fn class(window: HWND) -> String {
    let mut units = [0; 128];
    let length = unsafe { GetClassNameW(window, &mut units) };
    String::from_utf16_lossy(&units[..length.max(0) as usize])
}

fn title(window: HWND) -> String {
    let mut units = [0; 256];
    let length = unsafe { GetWindowTextW(window, &mut units) };
    String::from_utf16_lossy(&units[..length.max(0) as usize])
}

/// The app in a title of Windows' own apps: `Holiday.mp4 - Films & TV`.
fn last_of(title: &str) -> String {
    title.rsplit(" - ").next().unwrap_or(title).to_owned()
}

/// What a person calls process `pid`: the name its program gives itself, else its file's.
fn name(pid: u32) -> String {
    let path = program(pid);
    let file = || Path::new(&path).file_stem().map(|stem| stem.to_string_lossy().into_owned());
    description(&path).or_else(file).unwrap_or_default()
}

/// The program of a process; empty where Windows doesn't tell.
fn program(pid: u32) -> String {
    let mut units = [0; 1024];
    let mut length = units.len() as u32;
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(units.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        if read.is_ok() { String::from_utf16_lossy(&units[..length as usize]) } else { String::new() }
    }
}

/// The name a program's file gives itself: `Microsoft Edge`.
fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        let (mut value, mut length) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(block.as_ptr().cast(), w!("\\VarFileInfo\\Translation"), &mut value, &mut length).as_bool() || length < 4 {
            return None;
        }
        let [language, page] = value.cast::<[u16; 2]>().read_unaligned();
        let key = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{page:04x}\\FileDescription"));
        if !VerQueryValueW(block.as_ptr().cast(), &key, &mut value, &mut length).as_bool() || length == 0 {
            return None;
        }
        let units = std::slice::from_raw_parts(value.cast::<u16>(), length as usize);
        let name = String::from_utf16_lossy(units).trim_end_matches('\0').trim().to_owned();
        (!name.is_empty()).then_some(name)
    }
}

/// Whether the screen is locked as he starts; later Windows tells.
fn is_locked() -> bool {
    let (mut buffer, mut bytes) = (PWSTR::null(), 0);
    unsafe {
        // -1: this session.
        if WTSQuerySessionInformationW(None, u32::MAX, WTSSessionInfoEx, &mut buffer, &mut bytes).is_err() {
            return false;
        }
        let info = buffer.0.cast::<WTSINFOEXW>().read_unaligned();
        WTSFreeMemory(buffer.0.cast());
        // 0 is locked, 1 is not.
        info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == 0
    }
}

/// Whether this process reaches the desktop that has keyboard and pointer.
fn has_input() -> bool {
    unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS).map(|desktop| CloseDesktop(desktop)).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_covers_a_whole_screen_fills_it() {
        let screen = |work: f32| Screen { frame: rect(0.0, 0.0, 1920.0, 1080.0), work: rect(0.0, 0.0, 1920.0, work), unit: 1.0 };
        let whole = rect(0.0, 0.0, 1920.0, 1080.0);
        assert!(fills(&whole, &screen(1040.0), false));
        assert!(fills(&whole, &screen(1040.0), true), "over the taskbar");
        assert!(!fills(&rect(0.0, 0.0, 1920.0, 1040.0), &screen(1040.0), true));
        assert!(!fills(&whole, &screen(1080.0), true), "maximized beside a taskbar that hides");
        assert!(fills(&whole, &screen(1080.0), false));
    }

    #[test]
    fn an_app_of_windows_is_named_by_its_title() {
        assert_eq!(last_of("Settings"), "Settings");
        assert_eq!(last_of("A - B.mp4 - Films & TV"), "Films & TV");
    }
}
