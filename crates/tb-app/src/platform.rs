//! What differs between the three systems: the settings file, the shell, reduced motion.

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use tb_core::settings::ShellChoice;
use tb_term::ShellCommand;

fn folder(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

pub fn home() -> Option<PathBuf> {
    folder(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// `None` without a home folder: a shared place such as `/tmp` would let another user plant a
/// shell to run.
pub fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        folder("APPDATA")
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config")))
    };
    base.map(|base| base.join("templebash").join("settings.json"))
}

/// Opens `url` in the browser.
pub fn open_url(url: &str) -> io::Result<()> {
    let (program, first): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let mut child = Command::new(program)
        .args(first)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reaped on a thread of its own: some openers stay as long as the browser does.
    thread::spawn(move || child.wait());
    Ok(())
}

/// The command a new tab runs.
pub fn shell(choice: &ShellChoice) -> ShellCommand {
    let run = |program: PathBuf, args: Vec<OsString>| ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    };
    match choice {
        ShellChoice::Program(program) => run(program.clone(), as_default(program)),
        ShellChoice::Wsl(distribution) if cfg!(windows) => {
            run("wsl.exe".into(), vec!["-d".into(), distribution.into()])
        }
        ShellChoice::Default | ShellChoice::Wsl(_) => ShellCommand::system_default(),
    }
}

/// What a chosen shell is started with, so that it starts as the default one does: a login shell
/// on macOS, and for Git Bash on Windows.
fn as_default(program: &Path) -> Vec<OsString> {
    let name = program.file_stem().and_then(|n| n.to_str()).unwrap_or("");
    let args: &[&str] = if cfg!(windows) && name.eq_ignore_ascii_case("bash") {
        &["--login", "-i"]
    } else if cfg!(target_os = "macos")
        && ["bash", "zsh", "fish", "ksh", "tcsh", "csh", "sh", "dash"].contains(&name)
    {
        &["-l"]
    } else {
        &[]
    };
    args.iter().map(Into::into).collect()
}

/// Asks the system whether it wants less motion (BH-term-08). Runs a local program, so call it off
/// the UI thread. False when the system cannot be asked.
pub fn reduced_motion() -> bool {
    let (program, args, reduced): (_, &[&str], fn(&str) -> bool) = if cfg!(windows) {
        let key = r"HKCU\Control Panel\Desktop\WindowMetrics";
        ("reg", &["query", key, "/v", "MinAnimate"], |out| {
            out.trim_end().ends_with(" 0")
        })
    } else if cfg!(target_os = "macos") {
        let domain = "com.apple.universalaccess";
        ("defaults", &["read", domain, "reduceMotion"], |out| {
            out.trim() == "1"
        })
    } else {
        let schema = "org.gnome.desktop.interface";
        ("gsettings", &["get", schema, "enable-animations"], |out| {
            out.trim() == "false"
        })
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    no_window(&mut command)
        .output()
        .is_ok_and(|out| out.status.success() && reduced(&String::from_utf8_lossy(&out.stdout)))
}

/// Keeps Windows from opening a console window for a program that has nothing to show there.
pub fn no_window(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Runs a program of the system with nothing shown. True when it succeeded.
pub fn succeeds(program: &str, arguments: &[&str]) -> bool {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    no_window(&mut command)
        .status()
        .is_ok_and(|status| status.success())
}

/// Text as a program wrote it: Windows' own tools such as `wsl` write two bytes a character
/// (UTF-16), the rest UTF-8.
pub fn decode(bytes: &[u8]) -> String {
    let wide = bytes.starts_with(&[0xff, 0xfe]) || bytes.iter().skip(1).step_by(2).any(|&b| b == 0);
    if !wide {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let (pairs, _) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|&pair| u16::from_le_bytes(pair));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .filter(|&c| c != '\u{feff}')
        .collect()
}
