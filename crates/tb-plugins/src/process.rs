//! Runs a tool's command: no shell, a time limit, and a way to cancel.

use std::io::{self, Write};
#[cfg(unix)]
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
#[cfg(unix)]
use std::sync::mpsc::{Receiver, TryRecvError, channel};
#[cfg(unix)]
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::catalog::without_credentials;
use crate::{Limits, PluginError, Tool, path_for};

const POLL: Duration = Duration::from_millis(20);
/// How long the pipes may stay open once the tool has ended, before what holds them is stopped.
const LEFTOVER: Duration = Duration::from_secs(1);
/// The error text kept from a failing tool.
const ERROR_CHARS: usize = 2000;

/// What a command needs beyond its arguments.
#[derive(Default)]
pub(crate) struct Call<'a> {
    /// The working folder. The home folder when `None`.
    pub folder: Option<&'a Path>,
    /// Written to the tool's standard input.
    pub input: Option<String>,
    /// Keys that must not show in an error text.
    pub hide: &'a [String],
    /// What the tool printed can hold keys, so only its error stream is quoted.
    pub private_output: bool,
    /// Variables set for the program, beside the ones it inherits.
    pub env: &'a [(&'a str, &'a str)],
}

/// Runs `program` and returns what it printed.
pub(crate) fn run(
    tool: Tool,
    program: &Path,
    args: &[&str],
    limits: &Limits,
) -> Result<String, PluginError> {
    run_with(tool, program, args, limits, Call::default())
}

/// As [`run`], with what `call` adds. `tool` is `None` for a program that is not an agent.
pub(crate) fn run_with(
    tool: impl Into<Option<Tool>>,
    program: &Path,
    args: &[&str],
    limits: &Limits,
    call: Call,
) -> Result<String, PluginError> {
    if limits.cancel.stops() {
        return Err(PluginError::Cancelled);
    }
    if !program.is_file() {
        return Err(match tool.into() {
            Some(tool) => PluginError::NotInstalled(tool),
            None => io::Error::from(io::ErrorKind::NotFound).into(),
        });
    }
    let mut command = Command::new(program);
    command.args(args).envs(call.env.iter().copied());
    if let Some(path) = path_for(program) {
        command.env("PATH", path);
    }
    command.stdin(if call.input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    // A project's own settings must not decide what is listed or changed, unless it was asked for.
    if let Some(folder) = call.folder {
        command.current_dir(folder);
    } else if let Some(home) = std::env::home_dir().filter(|h| h.is_dir()) {
        command.current_dir(home);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // Without this a console window opens for every call.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);

    let deadline = Instant::now() + limits.timeout;
    let (mut child, [stdout, stderr]) = start(&mut command)?;
    if let (Some(input), Some(mut stdin)) = (call.input, child.stdin.take()) {
        // On its own thread: a tool that does not read must still meet the time limit. A tool
        // that ends without reading says why itself.
        thread::spawn(move || stdin.write_all(input.as_bytes()));
    }

    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if limits.cancel.stops() {
            match kill_tree(&mut child) {
                // It ended by itself before it could be stopped.
                Some(status) if status.success() => break status,
                _ => return Err(PluginError::Cancelled),
            }
        }
        if Instant::now() >= deadline {
            kill_tree(&mut child);
            return Err(PluginError::TimedOut(limits.timeout));
        }
        thread::sleep(POLL);
    };
    // A process the tool left behind can hold the pipes open. The tool has said how it went, so
    // that process is stopped and what arrived is read; a Cancel only ends the wait sooner.
    let over = Instant::now() + LEFTOVER;
    while !(stdout.closed() && stderr.closed()) {
        if limits.cancel.stops() || Instant::now() >= over {
            kill_tree(&mut child);
            break;
        }
        thread::sleep(POLL);
    }
    let (out, err) = (stdout.text()?, stderr.text()?);
    if status.success() {
        return Ok(out);
    }
    let quoted = if call.private_output { "" } else { out.trim() };
    let said = [err.trim(), quoted]
        .into_iter()
        .find(|text| !text.is_empty())
        .map_or_else(|| status.to_string(), str::to_owned);
    // Hidden before it is cut short, or the cut could leave half of a key.
    let said = without_credentials(&hidden(said, call.hide));
    Err(PluginError::Failed(
        said.chars().take(ERROR_CHARS).collect(),
    ))
}

/// `text` without any of `keys`, as written or as JSON writes them.
fn hidden(mut text: String, keys: &[String]) -> String {
    let mut forms: Vec<String> = keys
        .iter()
        .flat_map(|key| {
            let json = serde_json::Value::from(key.as_str()).to_string();
            [key.clone(), json[1..json.len() - 1].to_owned()]
        })
        // Nothing this short is a key, and hiding it would garble the text.
        .filter(|form| form.len() >= 4)
        .collect();
    // Longest first, so that no key is left in halves.
    forms.sort_by_key(|form| std::cmp::Reverse(form.len()));
    for form in forms {
        text = text.replace(&form, "[hidden]");
    }
    text
}

#[cfg(unix)]
fn start(command: &mut Command) -> std::io::Result<(Child, [Pipe; 2])> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = read_in_background(child.stdout.take());
    let stderr = read_in_background(child.stderr.take());
    Ok((child, [stdout, stderr]))
}

/// Windows cannot stop what an ended tool left behind. That would hold a pipe, and the thread
/// that reads it, for as long as it lives; a file holds nothing up.
#[cfg(windows)]
fn start(command: &mut Command) -> std::io::Result<(Child, [Saved; 2])> {
    use std::os::windows::fs::OpenOptionsExt;
    // Random names in the user's own temporary folder. Windows also removes such a file when its
    // handles close, so it goes even when this program ends in the middle of a call.
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let new = || {
        tempfile::Builder::new()
            .make(|path| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .custom_flags(DELETE_ON_CLOSE)
                    .open(path)
            })
            .map(Saved)
    };
    let (stdout, stderr) = (new()?, new()?);
    command
        .stdout(stdout.0.reopen()?)
        .stderr(stderr.0.reopen()?);
    Ok((command.spawn()?, [stdout, stderr]))
}

#[cfg(windows)]
struct Saved(tempfile::NamedTempFile);

#[cfg(windows)]
impl Saved {
    fn closed(&self) -> bool {
        true
    }

    fn text(&self) -> std::io::Result<String> {
        read_saved(self.0.path())
    }
}

/// What a pipe has given so far. Its thread hangs up `end` when the pipe closes.
#[cfg(unix)]
pub(crate) struct Pipe {
    bytes: Arc<Mutex<Vec<u8>>>,
    end: Receiver<()>,
}

#[cfg(unix)]
impl Pipe {
    pub(crate) fn closed(&self) -> bool {
        self.end.try_recv() == Err(TryRecvError::Disconnected)
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        let bytes = self.bytes.lock().unwrap_or_else(PoisonError::into_inner);
        bytes.clone()
    }

    /// Never fails: what was read before an error is kept.
    fn text(&self) -> std::io::Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes()).into_owned())
    }
}

#[cfg(unix)]
pub(crate) fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> Pipe {
    let (open, end) = channel();
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let theirs = Arc::clone(&bytes);
    thread::spawn(move || {
        let _open = open;
        let Some(mut pipe) = pipe else {
            return;
        };
        let mut chunk = [0; 4096];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => theirs
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // What was read before an error is still worth showing.
                Err(_) => break,
            }
        }
    });
    Pipe { bytes, end }
}

/// What a tool wrote to the file it was given as its output.
#[cfg(any(windows, test))]
fn read_saved(path: &Path) -> std::io::Result<String> {
    std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Stops the tool and everything it started: the npm and Windows launchers run the real
/// program as a child, which would otherwise carry on with the change. Returns how the tool ended.
pub(crate) fn kill_tree(child: &mut Child) -> Option<ExitStatus> {
    // Windows finds a tree from a living process. Once the tool has ended there is none, and its
    // id is nobody's to stop.
    #[cfg(windows)]
    if let Ok(Some(status)) = child.try_wait() {
        return Some(status);
    }
    #[cfg(unix)]
    let mut killer = {
        let mut c = Command::new("/bin/kill");
        c.args(["-s", "KILL", "--", &format!("-{}", child.id())]);
        c
    };
    #[cfg(windows)]
    let mut killer = {
        let mut c = Command::new("taskkill");
        c.args(["/T", "/F", "/PID", &child.id().to_string()]);
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c
    };
    let _ = killer.stdout(Stdio::null()).stderr(Stdio::null()).status();
    // The child may have ended already, which is what was wanted.
    let _ = child.kill();
    child.wait().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: output that cannot be read is taken for no output (only Windows saves it to a file).
    #[test]
    fn output_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let read = read_saved(&dir.path().join("gone"));
        assert!(read.is_err(), "{read:?}");
    }
}
