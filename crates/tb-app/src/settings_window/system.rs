//! What Settings and setup ask the system, on a thread of its own: some of it runs programs, and
//! the window must not wait for them.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use tb_core::settings::ShellChoice;
use tb_settings::ShellEntry;

#[derive(Debug, Default)]
pub struct Seen {
    pub offer_wsl: bool,
    /// The shells that were found.
    pub shells: Vec<ShellEntry>,
}

pub type Look = Receiver<Seen>;

pub fn look() -> Look {
    let (answer, look) = mpsc::channel();
    thread::spawn(move || {
        let wsl = cfg!(windows) && wsl_installed();
        let mut shells: Vec<ShellEntry> = programs().into_iter().map(entry).collect();
        if wsl {
            shells.extend(
                distributions(&wsl_list())
                    .into_iter()
                    .map(|name| ShellEntry {
                        name: format!("WSL: {name}"),
                        choice: ShellChoice::Wsl(name),
                    }),
            );
        }
        // Fails when the window is gone.
        let _ = answer.send(Seen {
            offer_wsl: offer_wsl(cfg!(windows), wsl),
            shells,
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

fn entry((name, path): (String, PathBuf)) -> ShellEntry {
    ShellEntry {
        name,
        choice: ShellChoice::Program(path),
    }
}

/// The shells the system lists in `/etc/shells`, each once.
#[cfg(unix)]
fn programs() -> Vec<(String, PathBuf)> {
    let text = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for path in text.lines().map(str::trim).map(PathBuf::from) {
        // A comment or an empty line is not a full path.
        if !path.is_absolute() || !path.is_file() {
            continue;
        }
        let file = path.file_name().map(ToOwned::to_owned);
        // These only turn a login away.
        let shell = !["nologin", "false", "true", "git-shell"]
            .iter()
            .any(|no| file.as_deref().is_some_and(|file| file == *no));
        // `/bin` and `/usr/bin` are often one folder.
        let same = (std::fs::canonicalize(&path).ok(), file);
        if shell && !seen.contains(&same) {
            seen.push(same);
            found.push((path.display().to_string(), path));
        }
    }
    found
}

/// Git Bash, PowerShell and Command Prompt.
#[cfg(windows)]
fn programs() -> Vec<(String, PathBuf)> {
    use tb_term::ShellCommand;

    let git_bash = (!ShellCommand::system_default_is_command_prompt())
        .then(|| ShellCommand::system_default().program);
    let new_powershell = tb_plugins::search_dirs()
        .into_iter()
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("pwsh.exe"))
        .find(|path| path.is_file());
    let powershell = new_powershell.or_else(|| {
        let root = std::env::var_os("SystemRoot")?;
        Some(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
    });
    [
        ("Git Bash", git_bash),
        ("PowerShell", powershell),
        (
            "Command Prompt",
            std::env::var_os("ComSpec").map(PathBuf::from),
        ),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some((name.to_owned(), path.filter(|p| p.is_file())?)))
    .collect()
}

/// What `wsl -l -q` wrote, empty when it failed.
fn wsl_list() -> Vec<u8> {
    let mut command = Command::new("wsl.exe");
    command
        .args(["-l", "-q"])
        // With it set, the answer comes in another encoding.
        .env_remove("WSL_UTF8")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.output() {
        Ok(out) if out.status.success() => out.stdout,
        _ => Vec::new(),
    }
}

/// The names in the list, one a line.
fn distributions(list: &[u8]) -> Vec<String> {
    crate::setup::decode(list)
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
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

    // Bug: `wsl` writes UTF-16, and the names come out garbled or with a mark in front.
    #[test]
    fn distribution_names_are_read_from_utf_16() {
        let written = "\u{feff}Ubuntu-24.04\r\nD\u{e9}bian\r\n\r\n";
        let bytes: Vec<u8> = written.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(distributions(&bytes), ["Ubuntu-24.04", "D\u{e9}bian"]);
    }
}
