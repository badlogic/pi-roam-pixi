//! The key that mutes the microphone while somebody talks or dictates, wherever the keyboard is.

use std::ffi::c_void;
use std::ptr::null_mut;

use super::act;
use crate::composer::Button;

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

/// The key that mutes the microphone, taken only while one is on.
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
    act(|here| here.app.pressed(Button::Mic));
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
