//! What the user's shell has on its `PATH`, which an app started from the desktop does not get.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
#[cfg(unix)]
use std::{
    env,
    ffi::{OsStr, OsString},
    io::Read,
    os::unix::ffi::OsStrExt,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
use crate::find;
#[cfg(unix)]
use crate::process::{kill_tree, read_in_background};

/// How long a shell's startup files may take.
#[cfg(unix)]
const LIMIT: Duration = Duration::from_secs(5);
/// How long what an ended shell had written is given to arrive.
#[cfg(unix)]
const DRAIN: Duration = Duration::from_secs(1);
/// The most that is read of what a shell prints.
#[cfg(unix)]
const OUTPUT: u64 = 1 << 20;

static LEARNED: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// The folders [`learn_shell_path`] found. Empty before it has, and when it could not.
pub(crate) fn learned() -> &'static [PathBuf] {
    LEARNED.get().map_or(&[], Vec::as_slice)
}

/// Asks `chosen`, or else the shell of `SHELL`, for its `PATH`, which is then searched and given to
/// the tools. Asks once; later calls change nothing. Blocks for as long as the shell takes to
/// start, so call it off the UI thread. Windows has nothing to ask.
pub fn learn_shell_path(chosen: Option<&Path>) {
    LEARNED.get_or_init(|| asked(chosen).unwrap_or_default());
}

#[cfg(not(unix))]
fn asked(_: Option<&Path>) -> Option<Vec<PathBuf>> {
    None
}

#[cfg(unix)]
fn asked(chosen: Option<&Path>) -> Option<Vec<PathBuf>> {
    let shell = chosen
        .map(Path::to_owned)
        .or_else(|| env::var_os("SHELL").map(PathBuf::from))?;
    shell_path(&shell, &[], LIMIT)
}

/// The absolute folders on the `PATH` of `shell`, started as a login and interactive shell with
/// `variables` added to the environment. `None` for a shell that is not known, one that fails, and
/// one that has not answered within `limit`.
#[cfg(unix)]
pub fn shell_path(
    shell: &Path,
    variables: &[(&str, &OsStr)],
    limit: Duration,
) -> Option<Vec<PathBuf>> {
    let mark = format!("__templebash_path_{}__", std::process::id());
    // `printenv` and not `$PATH`, which fish holds as a list.
    let print = format!("echo {mark}; /usr/bin/env printenv PATH; echo {mark}");
    let mut command = in_own_session(shell)?;
    match shell.file_name()?.to_str()? {
        // A login bash does not read `.bashrc`, so a second one is started from it.
        "bash" => command
            .args(["-l", "-i", "-c", r#"exec "$0" -i -c "$1""#])
            .arg(shell)
            .arg(&print),
        "zsh" | "fish" | "ksh" | "sh" | "dash" => command.args(["-l", "-i", "-c", &print]),
        _ => return None,
    };
    command
        .envs(variables.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(home) = env::home_dir().filter(|h| h.is_dir()) {
        command.current_dir(home);
    }

    let mut deadline = Instant::now() + limit;
    let mut child = command.spawn().ok()?;
    let output = read_in_background(child.stdout.take().map(|pipe| pipe.take(OUTPUT)));
    let mark = format!("{mark}\n");
    let mut ended = false;
    let path = loop {
        // Read before the rest is looked at, so that nothing written meanwhile is missed.
        let over = output.closed() || Instant::now() >= deadline;
        let path = between(&output.bytes(), mark.as_bytes());
        if path.is_some() || over {
            break path;
        }
        // What the startup files left running can hold the pipe open: once the shell has ended,
        // only what it wrote is waited for.
        if !ended && matches!(child.try_wait(), Ok(Some(_))) {
            ended = true;
            deadline = deadline.min(Instant::now() + DRAIN);
        }
        thread::sleep(Duration::from_millis(20));
    };
    kill_tree(&mut child);
    path
}

/// A command that runs `program` in a session of its own: an interactive shell then has no
/// terminal to take over or to be stopped by. The standard library cannot start one without
/// unsafe code, so `setsid` does it, or `perl` where there is none, as on macOS.
#[cfg(unix)]
fn in_own_session(program: &Path) -> Option<Command> {
    const SETSID: &str = "use POSIX (); POSIX::setsid(); exec { $ARGV[0] } @ARGV; exit 127";
    let dirs = crate::search_dirs();
    let mut command = match find::find("setsid", &dirs) {
        Some(setsid) => Command::new(setsid),
        None => {
            let mut perl = Command::new(find::find("perl", &dirs)?);
            perl.args([OsString::from("-e"), SETSID.into()]);
            perl
        }
    };
    command.arg(program);
    Some(command)
}

/// The `PATH` that `printenv` wrote between the two marks. What is outside them is the shell's own.
#[cfg(unix)]
fn between(output: &[u8], mark: &[u8]) -> Option<Vec<PathBuf>> {
    let find = |text: &[u8]| text.windows(mark.len()).position(|part| part == mark);
    let rest = &output[find(output)? + mark.len()..];
    let inside = &rest[..find(rest)?];
    let path = inside.strip_suffix(b"\n")?;
    let dirs: Vec<PathBuf> = env::split_paths(OsStr::from_bytes(path))
        .filter(|dir| dir.is_absolute())
        .collect();
    (!dirs.is_empty()).then_some(dirs)
}
