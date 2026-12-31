//! His ears on a Mac: `Pixi.app` (`ears/ears.m`), which this program carries, lays beside itself and starts when somebody wants to talk
//! with him. macOS asks for the microphone in the name of whoever is responsible for a program; that one answers for itself, else it
//! would be Pi's own connection, or the terminal it was started from, that asks.

use std::ffi::{CString, c_char, c_int, c_void};
use std::fs::{self, File};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::sound::Mic;
use crate::wire;

#[cfg(target_arch = "aarch64")]
macro_rules! part {
    ($name:literal) => {
        include_bytes!(concat!("../../../ears/arm64/", $name))
    };
}
#[cfg(target_arch = "x86_64")]
macro_rules! part {
    ($name:literal) => {
        include_bytes!(concat!("../../../ears/x86_64/", $name))
    };
}

/// The app, file by file.
const APP: [(&str, &[u8]); 3] = [("Contents/MacOS/Pixi", part!("Pixi")), ("Contents/Info.plist", part!("Info.plist")), ("Contents/_CodeSignature/CodeResources", part!("CodeResources"))];

/// Its frames, as `ears/ears.m` has them.
const ORDER: u8 = 2;
const NEWS: u8 = 5;
const PLAYED: u8 = 8;
pub const HUSH: u32 = 0;
pub const OPEN: u32 = 1;
pub const CLOSE: u32 = 2;
/// It is gone, though nobody sent it away.
const GONE: u32 = 9;

type Handle = *mut c_void;

unsafe extern "C" {
    fn pipe(ends: *mut c_int) -> c_int;
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    fn dlsym(library: Handle, name: *const c_char) -> Handle;
    fn posix_spawn(pid: *mut c_int, path: *const c_char, actions: *const Handle, how: *const Handle, arguments: *const *const c_char, surroundings: *const *const c_char) -> c_int;
    fn posix_spawnattr_init(how: *mut Handle) -> c_int;
    fn posix_spawnattr_setflags(how: *mut Handle, flags: i16) -> c_int;
    fn posix_spawnattr_destroy(how: *mut Handle) -> c_int;
    fn posix_spawn_file_actions_init(actions: *mut Handle) -> c_int;
    fn posix_spawn_file_actions_adddup2(actions: *mut Handle, from: c_int, to: c_int) -> c_int;
    fn posix_spawn_file_actions_destroy(actions: *mut Handle) -> c_int;
}

/// Closes what isn't handed on (`POSIX_SPAWN_CLOEXEC_DEFAULT`).
const CLOSES_REST: i16 = 0x4000;
/// Looks in everything loaded (`RTLD_DEFAULT`).
const ANYWHERE: isize = -2;

/// They run while this is there.
pub struct Ears {
    input: File,
    state: Arc<AtomicU32>,
    played: Arc<AtomicU32>,
    sent: u32,
}

impl Ears {
    pub fn start() -> io::Result<Ears> {
        let program = lay_down()?;
        let (theirs_in, input) = both_ends()?;
        let (output, theirs_out) = both_ends()?;
        let pid = spawn(&program, theirs_in.as_raw_fd(), theirs_out.as_raw_fd())?;
        drop((theirs_in, theirs_out));
        let (state, played) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (tells, counts) = (state.clone(), played.clone());
        std::thread::spawn(move || {
            let mut output = File::from(output);
            while let Ok(Some((kind, id, body))) = wire::read(&mut output) {
                match kind {
                    wire::HEARD => wire::heard(&body),
                    NEWS => tells.store(id, Ordering::Relaxed),
                    PLAYED => counts.store(id, Ordering::Relaxed),
                    _ => {}
                }
            }
            tells.store(GONE, Ordering::Relaxed);
            unsafe { waitpid(pid, null_mut(), 0) };
        });
        Ok(Ears { input: File::from(input), state, played, sent: 0 })
    }

    pub fn order(&mut self, order: u32) {
        if order == HUSH {
            self.played.store(self.sent, Ordering::Relaxed);
        }
        // That it is gone its output says.
        let _ = wire::write(&mut self.input, ORDER, order, &[]);
    }

    pub fn play(&mut self, rate: u32, samples: &[u8]) {
        if wire::write(&mut self.input, wire::VOICE, rate, samples).is_ok() {
            self.sent = self.sent.wrapping_add(samples.len() as u32 / 2);
        }
    }

    pub fn plays(&self) -> bool {
        self.played.load(Ordering::Relaxed) != self.sent && !self.is_gone()
    }

    pub fn is_gone(&self) -> bool {
        self.state.load(Ordering::Relaxed) == GONE
    }

    pub fn mic(&self) -> Mic {
        match self.state.load(Ordering::Relaxed) {
            0 | 1 => Mic::Asks,
            2 => Mic::Open,
            3 => Mic::Denied,
            _ => Mic::Missing,
        }
    }
}

/// The app beside this program, laid there anew unless it is there byte for byte; its program.
fn lay_down() -> io::Result<PathBuf> {
    let me = std::env::current_exe()?;
    let folder = me.parent().unwrap_or(Path::new("/"));
    let app = folder.join("Pixi.app");
    if !APP.iter().all(|(name, bytes)| fs::read(app.join(name)).is_ok_and(|there| there == *bytes)) {
        // Whole or not at all: another one of him may do the same just now.
        let new = folder.join(format!("Pixi.{}.app", std::process::id()));
        let _ = fs::remove_dir_all(&new);
        for (name, bytes) in APP {
            let path = new.join(name);
            fs::create_dir_all(path.parent().expect("in the app"))?;
            fs::write(&path, bytes)?;
        }
        fs::set_permissions(new.join(APP[0].0), fs::Permissions::from_mode(0o755))?;
        let _ = fs::remove_dir_all(&app);
        fs::rename(&new, &app)?;
    }
    Ok(app.join(APP[0].0))
}

/// A pipe: where one reads, where one writes.
fn both_ends() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    if unsafe { pipe(ends.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: just made, and nobody else's.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Starts `program`, which answers for itself.
fn spawn(program: &Path, input: RawFd, output: RawFd) -> io::Result<c_int> {
    let path = CString::new(program.as_os_str().as_bytes())?;
    let (mut pid, mut how, mut actions): (c_int, Handle, Handle) = (0, null_mut(), null_mut());
    let error = unsafe {
        posix_spawnattr_init(&mut how);
        posix_spawnattr_setflags(&mut how, CLOSES_REST);
        // Apple's own debugger does it so. Without it macOS asks in the name of what started him.
        let disclaim = dlsym(ANYWHERE as Handle, c"responsibility_spawnattrs_setdisclaim".as_ptr());
        if !disclaim.is_null() {
            let disclaim: extern "C" fn(*mut Handle, c_int) -> c_int = std::mem::transmute(disclaim);
            disclaim(&mut how, 1);
        }
        posix_spawn_file_actions_init(&mut actions);
        for (from, to) in [(input, 0), (output, 1), (2, 2)] {
            posix_spawn_file_actions_adddup2(&mut actions, from, to);
        }
        let error = posix_spawn(&mut pid, path.as_ptr(), &actions, &how, [path.as_ptr(), null()].as_ptr(), [null()].as_ptr());
        posix_spawn_file_actions_destroy(&mut actions);
        posix_spawnattr_destroy(&mut how);
        error
    };
    if error == 0 { Ok(pid) } else { Err(io::Error::from_raw_os_error(error)) }
}
