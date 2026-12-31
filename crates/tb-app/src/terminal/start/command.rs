//! A value from a command of the user (BH-start-39): the first line it prints, as plain text.

// Not on the start screen yet.
#![allow(dead_code)]

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::str::Chars;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::chrome::drawable;
use crate::platform::home;

/// How long a command may run (BR-start-41).
const LIMIT: Duration = Duration::from_secs(2);
/// The most that is ever read of what a command prints.
const MOST_BYTES: usize = 4096;
/// How often a running command is looked at.
const TICK: Duration = Duration::from_millis(10);
/// How long output may still arrive once everything is stopped.
const LAST_OUTPUT: Duration = Duration::from_millis(100);

/// The text of a command that the user has allowed. Only [`Allowed::check`] makes one, so that no
/// command is run without asking by accident (BR-start-40).
#[derive(Debug, Clone)]
pub(in crate::terminal) struct Allowed(String);

impl Allowed {
    /// `allowed` is the permission check. It is asked about exactly the text that will run.
    pub(in crate::terminal) fn check(
        text: &str,
        allowed: impl FnOnce(&str) -> bool,
    ) -> Option<Self> {
        allowed(text).then(|| Self(text.to_owned()))
    }
}

/// Runs the command in the home folder, outside the view's shell, and gives the first line it
/// prints. `None` when it fails, prints nothing, takes longer than [`LIMIT`] or `stop` is set.
/// Nothing that it started runs on. Blocks, so it is not for the thread of the window.
fn run(allowed: &Allowed, stop: &AtomicBool) -> Option<String> {
    let mut command = shell(&allowed.0);
    command
        .current_dir(home()?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let until = Instant::now() + LIMIT;
    let mut child = command.spawn().ok()?;
    let chunks = read(child.stdout.take()?);
    let mut output = Vec::new();
    let mut cut_short = false;
    while output.len() < MOST_BYTES && !exited(&mut child) {
        if stop.load(Ordering::Acquire) || Instant::now() >= until {
            cut_short = true;
            break;
        }
        match chunks.recv_timeout(TICK) {
            Ok(chunk) => output.extend(chunk),
            Err(RecvTimeoutError::Timeout) => {}
            // The output is closed, but the command has not ended.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(TICK),
        }
    }
    // Before the wait: until then the number of the group cannot go to another process.
    stop_all(&mut child);
    let status = child.wait().ok()?;
    if cut_short {
        return None;
    }
    let last = Instant::now() + LAST_OUTPUT;
    while let Ok(chunk) = chunks.recv_timeout(last.saturating_duration_since(Instant::now())) {
        output.extend(chunk);
    }
    // One that printed all that is read was stopped for that, so how it ended does not count.
    let enough = output.len() >= MOST_BYTES;
    plain_first_line(&output).filter(|_| enough || status.success())
}

/// Reads on a thread of its own, so that a program that keeps the output open holds nobody up.
fn read(from: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (send, chunks) = mpsc::channel();
    thread::spawn(move || {
        let mut from = from.take(MOST_BYTES as u64);
        let mut chunk = [0; 1024];
        while let Ok(read @ 1..) = from.read(&mut chunk) {
            if send.send(chunk[..read].to_vec()).is_err() {
                break;
            }
        }
    });
    chunks
}

/// The system's plain shell with `text`, in a process group of its own.
#[cfg(unix)]
fn shell(text: &str) -> Command {
    use std::os::unix::process::CommandExt;

    let mut command = Command::new("/bin/sh");
    command.args(["-c", text]).process_group(0);
    command
}

#[cfg(windows)]
fn shell(text: &str) -> Command {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("cmd");
    // As written: quoted by the rules of other programs, `cmd` would read it differently.
    command.raw_arg(format!("/D /S /C \"{text}\""));
    crate::platform::no_window(&mut command);
    command
}

/// Whether the shell has ended. It is not waited for, which [`stop_all`] relies on.
#[cfg(unix)]
fn exited(child: &mut Child) -> bool {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};

    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    !matches!(
        waitid(WaitId::Pid(Pid::from_child(child)), options),
        Ok(None)
    )
}

#[cfg(not(unix))]
fn exited(child: &mut Child) -> bool {
    !matches!(child.try_wait(), Ok(None))
}

/// Kills the group of the command, which [`shell`] made, and nothing else.
#[cfg(unix)]
fn stop_all(child: &mut Child) {
    use rustix::process::{Pid, Signal, kill_process_group};

    // There is nothing to do about a group that has already ended.
    let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
}

/// Kills the shell and the programs below it, while it still runs. A program that the shell started
/// and did not wait for is not found once the shell has ended: that needs a job object.
#[cfg(not(unix))]
fn stop_all(child: &mut Child) {
    if exited(child) {
        return;
    }
    let mut kill = Command::new("taskkill");
    kill.args(["/T", "/F", "/PID", &child.id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = crate::platform::no_window(&mut kill).status();
    let _ = child.kill();
}

/// The first line of `output` without what is not text (BR-start-41). `None` when nothing is left.
fn plain_first_line(output: &[u8]) -> Option<String> {
    let line = output.split(|&b| b == b'\n' || b == b'\r').next()?;
    let line = String::from_utf8_lossy(line);
    let mut chars = line.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => skip_escape(&mut chars),
            // The one-character forms of `ESC [` and of the sequences that carry a string.
            '\u{9b}' => skip_control(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => skip_string(&mut chars),
            '\t' => text.push(' '),
            // The last two turn the direction and mark the byte order, and cannot be seen.
            c if drawable(c) && !matches!(c, '\u{61c}' | '\u{feff}') => text.push(c),
            _ => {}
        }
    }
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Takes what follows an escape character.
fn skip_escape(chars: &mut Chars) {
    match chars.next() {
        Some('[') => skip_control(chars),
        Some(']' | 'P' | 'X' | '^' | '_') => skip_string(chars),
        // Such as `ESC ( B`: more of these, then the last character.
        Some(' '..='/') => {
            chars.find(|c| !matches!(c, ' '..='/'));
        }
        _ => {}
    }
}

/// Parameters up to the letter or sign that ends them.
fn skip_control(chars: &mut Chars) {
    chars.find(|c| matches!(c, '@'..='~'));
}

/// A string, such as a window title, up to the bell or `ESC \` that ends it.
fn skip_string(chars: &mut Chars) {
    if chars.find(|c| matches!(c, '\x07' | '\u{9c}' | '\x1b')) == Some('\x1b') {
        chars.next();
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
