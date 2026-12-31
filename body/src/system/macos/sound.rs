//! His voice on a Mac, through an audio queue: it takes any rate, follows the speaker somebody chooses, and needs no permission. While
//! somebody talks with him it goes through his ears (`ears.rs`), which then take it out of what the microphone hears.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::ears::{CLOSE, Ears, HUSH, OPEN};
use crate::sound::{AHEAD, LETS_GO, Mic, Sound};

#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

/// The head of `AudioQueueBuffer`; nothing here reads the rest.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

type Queue = *mut c_void;
type Done = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(format: *const Format, done: Done, user: *mut c_void, run_loop: *const c_void, mode: *const c_void, flags: u32, queue: *mut Queue) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueFreeBuffer(queue: Queue, buffer: *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: Queue, buffer: *mut Buffer, packets: u32, descriptions: *const c_void) -> i32;
    fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Queue, at_once: u8) -> i32;
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(object: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
}

struct Playing {
    queue: Queue,
    rate: u32,
    /// How many pieces the queue still has. It counts on a thread of the system.
    left: Arc<AtomicUsize>,
    started: bool,
    /// Seconds that wait for the start.
    ahead: f32,
    last: Instant,
}

impl Playing {
    fn plays(&self) -> bool {
        self.left.load(Ordering::Relaxed) > 0
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        // No piece is reported any more once this is back, so the count may go.
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

#[derive(Default)]
pub struct Speaker {
    queue: Option<Playing>,
    ears: Option<Ears>,
    listens: bool,
    /// They could not be started.
    failed: bool,
}

unsafe extern "C" fn done(left: *mut c_void, queue: Queue, buffer: *mut Buffer) {
    unsafe {
        AudioQueueFreeBuffer(queue, buffer);
        (*left.cast::<AtomicUsize>()).fetch_sub(1, Ordering::Relaxed);
    }
}

impl Speaker {
    fn open(rate: u32) -> Option<Playing> {
        // Whole numbers with a sign, packed.
        let format = Format { rate: f64::from(rate), id: u32::from_be_bytes(*b"lpcm"), flags: 4 | 8, bytes_per_packet: 2, frames_per_packet: 1, bytes_per_frame: 2, channels: 1, bits: 16, reserved: 0 };
        let (mut queue, left) = (null_mut(), Arc::new(AtomicUsize::new(0)));
        let user = Arc::as_ptr(&left).cast_mut().cast();
        let made = unsafe { AudioQueueNewOutput(&format, done, user, null(), null(), 0, &mut queue) };
        (made == 0).then(|| Playing { queue, rate, left, started: false, ahead: 0.0, last: Instant::now() })
    }
}

impl Sound for Speaker {
    fn play(&mut self, rate: u32, samples: &[u8]) {
        if let Some(ears) = self.ears.as_mut().filter(|ears| !ears.is_gone()) {
            return ears.play(rate, samples);
        }
        if self.queue.as_ref().is_some_and(|p| p.rate != rate) {
            self.queue = None;
        }
        if self.queue.is_none() {
            self.queue = Speaker::open(rate);
        }
        let Some(playing) = &mut self.queue else { return };
        let size = samples.len() & !1;
        let mut buffer = null_mut();
        unsafe {
            if size == 0 || AudioQueueAllocateBuffer(playing.queue, size as u32, &mut buffer) != 0 {
                return;
            }
            std::ptr::copy_nonoverlapping(samples.as_ptr(), (*buffer).data.cast(), size);
            (*buffer).size = size as u32;
            playing.left.fetch_add(1, Ordering::Relaxed);
            if AudioQueueEnqueueBuffer(playing.queue, buffer, 0, null()) != 0 {
                playing.left.fetch_sub(1, Ordering::Relaxed);
                AudioQueueFreeBuffer(playing.queue, buffer);
            }
        }
        if !playing.started && playing.ahead == 0.0 {
            playing.last = Instant::now();
        }
        playing.ahead += size as f32 / 2.0 / rate as f32;
        self.tick();
    }

    fn hush(&mut self) {
        self.queue = None;
        if let Some(ears) = &mut self.ears {
            ears.order(HUSH);
        }
    }

    fn plays(&self) -> bool {
        self.queue.as_ref().is_some_and(Playing::plays) || self.ears.as_ref().is_some_and(Ears::plays)
    }

    fn tick(&mut self) {
        // Closed, they are gone altogether, as soon as he said what he was saying.
        if self.ears.as_ref().is_some_and(|ears| ears.is_gone() || !self.listens && !ears.plays()) {
            self.failed = self.listens;
            self.ears = None;
        }
        let plays = self.queue.as_ref().is_some_and(Playing::plays);
        let Some(playing) = &mut self.queue else { return };
        let since = playing.last.elapsed().as_secs_f32();
        if !playing.started && (playing.ahead >= AHEAD || since >= AHEAD) {
            playing.started = unsafe { AudioQueueStart(playing.queue, null()) } == 0;
            if !playing.started {
                self.queue = None;
            }
        } else if plays {
            playing.last = if playing.started { Instant::now() } else { playing.last };
        } else if since > LETS_GO {
            self.queue = None;
        }
    }

    fn listen(&mut self, on: bool) {
        if self.listens == on {
            return;
        }
        (self.listens, self.failed) = (on, false);
        if on && self.ears.is_none() {
            self.ears = Ears::start().inspect_err(|error| eprintln!("his ears did not start: {error}")).ok();
            self.failed = self.ears.is_none();
        }
        if let Some(ears) = &mut self.ears {
            ears.order(if on { OPEN } else { CLOSE });
        }
    }

    fn mic(&self) -> Mic {
        match &self.ears {
            _ if !self.listens => Mic::Closed,
            Some(ears) if !self.failed => ears.mic(),
            _ => Mic::Missing,
        }
    }

    fn is_recorded(&self) -> bool {
        let read = |object: u32, selector: &[u8; 4]| {
            let address = Address { selector: u32::from_be_bytes(*selector), scope: u32::from_be_bytes(*b"glob"), element: 0 };
            let (mut value, mut size) = (0_u32, 4_u32);
            let read = unsafe { AudioObjectGetPropertyData(object, &address, 0, null(), &mut size, (&raw mut value).cast()) };
            (read == 0).then_some(value)
        };
        // The microphone somebody chose, and whether any program has it open.
        read(1, b"dIn ").filter(|device| *device != 0).and_then(|device| read(device, b"gone")) == Some(1)
    }
}
