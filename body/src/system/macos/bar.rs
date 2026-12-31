//! The switches at his side on a Mac: a small panel with their picture (`crate::bar`), and the key that mutes the microphone.

use std::ffi::c_void;
use std::ptr::null_mut;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSView};
use objc2_core_graphics::{CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::{LEVEL, Panel, act};
use crate::bar::{Bar, Switch};
use crate::world::Rect;

pub struct Switches {
    panel: Retained<Panel>,
    view: Retained<SwitchView>,
    /// What the picture shows, and at how many pixels to a point.
    shown: Option<(Bar, f32)>,
}

impl Switches {
    pub fn new(mtm: MainThreadMarker) -> Switches {
        let panel = Panel::new(mtm, NSSize::new(38.0, 38.0), LEVEL + 1);
        panel.setAllowsToolTipsWhenApplicationIsInactive(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        let view: Retained<SwitchView> = unsafe { msg_send![SwitchView::alloc(mtm), initWithFrame: NSRect::new(NSPoint::ZERO, NSSize::new(38.0, 38.0))] };
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        Switches { panel, view, shown: None }
    }

    /// Shows them at `at`; `height`: the main screen's.
    pub fn show(&mut self, bar: Option<Bar>, at: Rect, scale: f32, height: f32) {
        let Some(bar) = bar else {
            if self.shown.take().is_some() {
                self.panel.orderOut(None);
            }
            return;
        };
        let was_shown = self.shown.is_some();
        if self.shown != Some((bar, scale)) {
            self.paint(bar, scale);
            self.shown = Some((bar, scale));
        }
        self.panel.setFrameTopLeftPoint(NSPoint::new(at.x.round().into(), (height - at.y).round().into()));
        if !was_shown {
            self.panel.orderFrontRegardless();
        }
    }

    fn paint(&self, bar: Bar, scale: f32) {
        let (width, height, mut pixels) = bar.draw(scale);
        let (wide, high) = bar.size();
        self.panel.setContentSize(NSSize::new(wide.into(), high.into()));
        let how = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
        let space = CGColorSpace::new_device_rgb();
        let picture = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width, height, 8, width * 4, space.as_deref(), how) };
        let image = CGBitmapContextCreateImage(picture.as_deref());
        if let (Some(layer), Some(image)) = (self.view.layer(), image) {
            layer.setContentsScale(scale.into());
            unsafe { layer.setContents(Some(AsRef::<AnyObject>::as_ref(&*image))) };
        }
        self.view.removeAllToolTips();
        let each = f64::from(high) / bar.switches().len() as f64;
        for (at, switch) in bar.switches().iter().enumerate() {
            let place = NSRect::new(NSPoint::new(0.0, f64::from(high) - each * (at + 1) as f64), NSSize::new(wide.into(), each));
            let title = NSString::from_str(bar.title(*switch));
            // The view doesn't keep it: these few live as long as he does.
            let title: &'static NSString = unsafe { &*Retained::into_raw(title) };
            unsafe { self.view.addToolTipRect_owner_userData(place, title, null_mut()) };
        }
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "CreatureSwitches"]
    struct SwitchView;

    impl SwitchView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            // Counted up from the bottom.
            let y = self.bounds().size.height - event.locationInWindow().y;
            act(|here| {
                if let Some((bar, _)) = here.switches.shown {
                    here.app.switched(bar.at(y as f32));
                }
            });
        }
    }
);

type Handle = *mut c_void;

#[repr(C)]
struct Kind {
    class: u32,
    kind: u32,
}

#[repr(C)]
struct Name {
    signature: u32,
    id: u32,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: Handle;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> Handle;
    fn TISGetInputSourceProperty(source: Handle, key: Handle) -> Handle;
    fn CFDataGetBytePtr(data: Handle) -> *const u8;
    fn CFRelease(object: Handle);
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(layout: *const u8, key: u16, action: u16, modifiers: u32, keyboard: u32, options: u32, dead: *mut u32, room: usize, length: *mut usize, text: *mut u16) -> i32;
    fn GetApplicationEventTarget() -> Handle;
    fn InstallEventHandler(target: Handle, handler: unsafe extern "C" fn(Handle, Handle, Handle) -> i32, count: usize, kinds: *const Kind, user: Handle, made: *mut Handle) -> i32;
    fn RegisterEventHotKey(key: u32, modifiers: u32, name: Name, target: Handle, options: u32, made: *mut Handle) -> i32;
    fn UnregisterEventHotKey(key: Handle) -> i32;
}

/// Control, Option and Command: hardly any program uses the three together.
const WITH: u32 = 1 << 12 | 1 << 11 | 1 << 8;

/// The key that mutes the microphone, taken only while a conversation is on.
#[derive(Default)]
pub struct Key {
    held: Option<Handle>,
    letter: Option<char>,
    listens: bool,
}

impl Key {
    pub fn set(&mut self, letter: Option<char>) {
        if self.letter == letter {
            return;
        }
        self.letter = letter;
        unsafe {
            if let Some(held) = self.held.take() {
                UnregisterEventHotKey(held);
            }
            let Some(key) = letter.and_then(place_of) else { return };
            if !self.listens {
                self.listens = true;
                let pressed = Kind { class: u32::from_be_bytes(*b"keyb"), kind: 5 };
                InstallEventHandler(GetApplicationEventTarget(), hears, 1, &pressed, null_mut(), null_mut());
            }
            let (mut held, name) = (null_mut(), Name { signature: u32::from_be_bytes(*b"pixi"), id: 1 });
            // Another program has it: then the switch alone does it.
            let taken = RegisterEventHotKey(key, WITH, name, GetApplicationEventTarget(), 0, &mut held);
            self.held = (taken == 0).then_some(held);
        }
    }
}

unsafe extern "C" fn hears(_: Handle, _: Handle, _: Handle) -> i32 {
    act(|here| here.app.switched(Switch::Mic));
    0
}

/// Where a letter is on the keyboard somebody has.
fn place_of(letter: char) -> Option<u32> {
    unsafe {
        let source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let found = (!data.is_null()).then(|| CFDataGetBytePtr(data)).and_then(|layout| {
            (0..51_u16).find(|key| {
                let (mut dead, mut length, mut text) = (0, 0, [0_u16; 4]);
                // Pressed, without dead keys.
                let error = UCKeyTranslate(layout, *key, 0, 0, LMGetKbdType().into(), 1, &mut dead, 4, &mut length, text.as_mut_ptr());
                error == 0 && length == 1 && char::from_u32(text[0].into()).is_some_and(|c| c.eq_ignore_ascii_case(&letter))
            })
        });
        CFRelease(source);
        found.map(u32::from)
    }
}
