//! What Settings and setup ask the system, on a thread of its own: some of it runs programs, and
//! the window must not wait for them.

use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Debug, Default)]
pub struct Seen {
    pub offer_wsl: bool,
}

pub type Look = Receiver<Seen>;

pub fn look() -> Look {
    let (answer, look) = mpsc::channel();
    thread::spawn(move || {
        let wsl = cfg!(windows) && wsl_installed();
        // Fails when the window is gone.
        let _ = answer.send(Seen {
            offer_wsl: offer_wsl(cfg!(windows), wsl),
        });
    });
    look
}

fn offer_wsl(windows: bool, installed: bool) -> bool {
    windows && !installed
}

/// `wsl.exe` is on every Windows, so whether it answers is what tells.
fn wsl_installed() -> bool {
    crate::setup::succeeds("wsl.exe", &["--status"])
        || crate::setup::succeeds("wsl.exe", &["-l", "-q"])
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: setup offers to install WSL on Linux or macOS, or where it is installed.
    #[test]
    fn wsl_is_offered_only_on_windows_without_it() {
        assert!(offer_wsl(true, false));
        for (windows, installed) in [(true, true), (false, false), (false, true)] {
            assert!(!offer_wsl(windows, installed), "{windows} {installed}");
        }
    }
}
