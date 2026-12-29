//! First-run setup: when it shows, what it finds on this computer, and what it installs.

mod installs;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use tb_core::change::Change;
use tb_settings::{Claude, Found, Install, InstallRow, Request};
use tb_store::Store;
use tb_term::ShellCommand;

use crate::platform;
use crate::terminal::Report;
use crate::window::Window;

pub use installs::decode;
use installs::shared;
use installs::{Task, Then, There};

/// Anthropic's page on installing Claude Code. The commands below are the ones it gives under
/// "Install Claude Code", read on 2026-12-30.
const INSTALL_PAGE: &str = "https://code.claude.com/docs/en/setup";
/// Anthropic's page on the terms and policies of Claude Code (BR-shell-09).
const POLICIES_PAGE: &str = "https://code.claude.com/docs/en/legal-and-compliance";
const INSTALL: &str = if cfg!(windows) {
    "irm https://claude.ai/install.ps1 | iex"
} else {
    "curl -fsSL https://claude.ai/install.sh | bash"
};

/// How the tests run the installer in a tab.
#[cfg(test)]
const REPORT: Report = Report::Says {
    done: "Claude Code is installed. Press Enter to close.",
    failed: "Claude Code was not installed. To try again: /setup. Enter closes.",
};

const GIT_REPORT: Report = Report::Says {
    done: "Git is installed. Press Enter to close.",
    failed: "Git was not installed. To try again: /setup. Enter closes.",
};

const GIT_MISSING: &str = if cfg!(windows) {
    "Git is required and is not installed. Setup installs it with winget when you go on; Windows \
     may ask for permission."
} else if cfg!(target_os = "macos") {
    "Git is required and is not installed. Setup runs xcode-select --install when you go on; \
     follow the window that macOS opens."
} else {
    "Git is required and is not installed. Setup runs your package manager's install command in a \
     new tab when you go on; type your password there."
};

/// Windows' package of Git, as git-scm.com gives the command.
const WINGET_GIT: [&str; 7] = [
    "install",
    "--id",
    "Git.Git",
    "-e",
    "--source",
    "winget",
    "--disable-interactivity",
];

/// True when nobody has used templebash here: there is no settings file. One that cannot be looked
/// at is taken to be there, so that an existing user is never interrupted.
pub fn is_first_start(settings_file: &Path) -> bool {
    matches!(settings_file.try_exists(), Ok(false))
}

/// Shows setup by itself, once: saving that it was shown makes the settings file.
pub fn first_start(store: &mut Store, window: &mut Window) {
    // Where nothing can be saved, setup shows again next time.
    let _ = store.apply(Change::SetSetupDone(true));
    window.open_setup();
}

/// The full path of the program `name`, looked for where the Plugins section looks too.
fn program(names: &[&str]) -> Option<PathBuf> {
    tb_plugins::search_dirs()
        .iter()
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|path| path.is_file())
}

fn claude_there() -> bool {
    tb_plugins::claude_program().is_some()
}

fn git_there() -> bool {
    if cfg!(windows) {
        // Its bash is how tb-term finds it; the folders are for a Git installed a moment ago,
        // which is not on this program's PATH.
        let installed = ["ProgramFiles", "LOCALAPPDATA"].iter().any(|root| {
            std::env::var_os(root).is_some_and(|root| {
                let root = PathBuf::from(root);
                ["Git", r"Programs\Git"]
                    .iter()
                    .any(|git| root.join(git).join(r"cmd\git.exe").is_file())
            })
        });
        installed
            || program(&["git.exe"]).is_some()
            || !ShellCommand::system_default_is_command_prompt()
    } else if cfg!(target_os = "macos") {
        // `/usr/bin/git` only asks for Apple's tools until they are there.
        program(&["git"]).is_some_and(|git| git != Path::new("/usr/bin/git"))
            || quietly("xcode-select", "-p")
    } else {
        program(&["git"]).is_some()
    }
}

/// What setup needs to know about this computer.
pub fn found() -> Found {
    let claude = if claude_there() {
        Claude::Installed
    } else {
        Claude::Offer(INSTALL)
    };
    let git = (!git_there()).then_some(GIT_MISSING);
    Found { claude, git }
}

/// Anthropic's installer, unchanged. `pipefail` so that a download that fails, offline for one,
/// is a failure and not an empty script that succeeds.
fn installer() -> ShellCommand {
    let (program, args): (_, &[&str]) = if cfg!(windows) {
        ("powershell.exe", &["-NoProfile", "-Command", INSTALL])
    } else {
        ("bash", &["-o", "pipefail", "-c", INSTALL])
    };
    ShellCommand {
        program: program.into(),
        args: args.iter().map(Into::into).collect(),
        env: Vec::new(),
        cwd: platform::home(),
    }
}

/// Does what only the window can, and leaves the rest of `requests` for Settings.
pub fn carry_out(window: &mut Window, requests: &mut Vec<Request>) {
    requests.retain(|request| match request {
        Request::RunSetup => {
            window.open_setup();
            false
        }
        Request::Install(what) => {
            install(window, *what);
            false
        }
        Request::OpenInstallPage => {
            // The address is on screen too, for when nothing can open it.
            let _ = platform::open_url(INSTALL_PAGE);
            false
        }
        Request::OpenPolicies => {
            let _ = platform::open_url(POLICIES_PAGE);
            false
        }
        _ => true,
    });
}

fn command(program: &str, args: &[&str]) -> ShellCommand {
    ShellCommand {
        program: program.into(),
        args: args.iter().map(Into::into).collect(),
        env: Vec::new(),
        cwd: platform::home(),
    }
}

/// The file beside the settings where an install writes.
fn beside_settings(name: &str) -> Option<PathBuf> {
    platform::settings_path().map(|path| path.with_file_name(name))
}

/// Starts an install the user asked for in setup, or that Git's being required asks for.
fn install(window: &mut Window, what: Install) {
    let task = |command, name, there: There, then| Task {
        what,
        command,
        log: beside_settings(name),
        there,
        then,
    };
    let task = match what {
        Install::Claude => task(
            installer(),
            "install-claude.log",
            Box::new(claude_there),
            Then::Ends,
        ),
        Install::Git if cfg!(windows) => task(
            command("winget.exe", &WINGET_GIT),
            "install-git.log",
            Box::new(git_there),
            Then::Ends,
        ),
        Install::Git if cfg!(target_os = "macos") => task(
            command("xcode-select", &["--install"]),
            "install-git.log",
            Box::new(git_there),
            Then::Waits(Duration::from_secs(60 * 60)),
        ),
        Install::Git => return git_in_a_tab(window),
        // Windows' own, and only there.
        Install::Wsl if cfg!(windows) => task(
            command("wsl.exe", &["--install"]),
            "install-wsl.log",
            // It can run something in Linux.
            Box::new(|| succeeds("wsl.exe", &["-e", "true"])),
            Then::Restarts,
        ),
        Install::Wsl => return,
    };
    shared().start(task);
}

/// The install command of the package manager that is there. `has` says whether a program is.
fn package_command(has: impl Fn(&str) -> bool) -> Option<Vec<&'static str>> {
    let managers: [&[&str]; 5] = [
        &["apt-get", "install", "git"],
        &["dnf", "install", "git"],
        &["pacman", "-S", "--needed", "git"],
        &["zypper", "install", "git"],
        &["apk", "add", "git"],
    ];
    let manager = managers.into_iter().find(|command| has(command[0]))?;
    // Either asks for the password itself, in the tab.
    let raise = ["sudo", "doas"].into_iter().find(|name| has(name))?;
    Some([&[raise], manager].concat())
}

/// `run` in a shell that writes its exit code to `status` when it ends, however it ends.
fn reporting(run: &[&str], status: Option<&Path>) -> ShellCommand {
    let script =
        "trap 'echo $? > \"$0\"' EXIT; trap 'exit 129' HUP; trap 'exit 130' INT TERM; \"$@\"";
    let mut shell = command("sh", &["-c", script]);
    shell
        .args
        .push(status.unwrap_or(Path::new("/dev/null")).into());
    shell.args.extend(run.iter().map(Into::into));
    shell
}

/// Linux: the package manager needs the user's password, so it runs where they can type it.
fn git_in_a_tab(window: &mut Window) {
    if shared().busy(Install::Git) {
        return;
    }
    let Some(run) = package_command(|name| program(&[name]).is_some()) else {
        let why = "Setup knows no package manager here. Install Git by hand.";
        return shared().fail(Install::Git, why);
    };
    let status = beside_settings("install-git.status");
    if let Some(status) = &status {
        // Left over from before, it would be read as this run's.
        let _ = fs::remove_file(status);
        let _ = status.parent().map(fs::create_dir_all);
    }
    let intro = format!("$ {}\r\n", run.join(" "));
    let shell = reporting(&run, status.as_deref());
    window.terminal.run_in_new_tab(shell, &intro, GIT_REPORT);
    shared().watch(Install::Git, status, Box::new(git_there));
}

pub fn rows() -> Vec<InstallRow> {
    shared().rows()
}

pub fn succeeds(program: &str, arguments: &[&str]) -> bool {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.status().is_ok_and(|status| status.success())
}

/// Runs a program of the system with nothing shown. True when it succeeded.
fn quietly(program: &str, argument: &str) -> bool {
    succeeds(program, &[argument])
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    use tb_core::action::default_shortcuts;
    use tb_core::geom::GridSize;
    use tb_core::id::ViewId;

    use super::*;
    use crate::terminal::{Spawner, Terminal};

    fn screen(terminal: &Terminal) -> String {
        let panes = terminal.panes(true);
        let cells = panes.iter().flat_map(|p| p.grid.cells());
        cells.map(|c| c.ch).collect()
    }

    /// Runs the installer in a tab, with a `curl` of the test's own that does `curl_does`.
    fn run(name: &str, curl_does: &str) -> (Terminal, Receiver<ViewId>) {
        let dir = std::env::temp_dir().join(format!("tb-app-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let curl = dir.join("curl");
        fs::write(&curl, format!("#!/bin/sh\n{curl_does}\n")).unwrap();
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();

        let (sender, woken) = mpsc::channel();
        let spawner = Spawner {
            command: ShellCommand {
                program: "/bin/sh".into(),
                args: Vec::new(),
                env: Vec::new(),
                cwd: None,
            },
            ids: Arc::new(AtomicU64::new(1)),
            wake: Arc::new(move |id| {
                let _ = sender.send(id);
            }),
            home: None,
        };
        let mut terminal = Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts());
        let mut command = installer();
        let path = format!("{}:/usr/bin:/bin", dir.display());
        command.env.push(("PATH".into(), path.into()));
        command.cwd = Some(dir);
        terminal.run_in_new_tab(command, "", REPORT);
        (terminal, woken)
    }

    fn wait(terminal: &mut Terminal, woken: &Receiver<ViewId>, text: &str) {
        let started = Instant::now();
        while !screen(terminal).contains(text) {
            let seen = screen(terminal);
            assert!(started.elapsed() < Duration::from_secs(20), "{seen}");
            if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                terminal.poll(id);
            }
        }
    }

    // Bug: offline, `curl | bash` runs an empty script and reports success.
    #[test]
    fn a_download_that_fails_is_said() {
        let (mut terminal, woken) = run("offline", "echo no network >&2; exit 6");
        wait(&mut terminal, &woken, "was not installed");
        assert!(screen(&terminal).contains("no network"));
    }

    // Bugs: closing the window kills a running installer unasked; the tab goes away with the
    // installer and nobody sees what it said.
    #[test]
    fn the_installer_is_guarded_while_it_runs_and_stays_when_done() {
        // The stand-in installer: what this `curl` prints is what `bash` runs.
        let (mut terminal, woken) = run("standin", "echo 'sleep 3; echo stand-in ran'");
        assert!(terminal.request_close().is_empty());
        wait(&mut terminal, &woken, "Claude Code is installed");
        assert!(screen(&terminal).contains("stand-in ran"));
    }
}
