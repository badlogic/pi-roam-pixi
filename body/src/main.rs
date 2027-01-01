//! The program the plugin starts on a machine. It takes no arguments: everything comes over standard input.

// No console on Windows: one would open a window on the desktop.
#![windows_subsystem = "windows"]

use std::time::{SystemTime, UNIX_EPOCH};

use desktop_creature::app::App;
use desktop_creature::{system, wire};

fn main() {
    if wire::hello(&mut std::io::stdout().lock()).is_err() {
        return;
    }
    #[cfg(all(feature = "pictures", target_os = "macos"))]
    if let Some(folder) = std::env::args().nth(1) {
        return system::pictures(&folder);
    }
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
    system::run(App::new(seed, system::sound()));
}
