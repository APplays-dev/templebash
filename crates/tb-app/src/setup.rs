//! First-run setup: when it shows, what it finds on this computer, and what it installs.

mod installs;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tb_core::change::Change;
use tb_settings::{Claude, Found, Install, InstallRow, Request};
use tb_store::Store;
use tb_term::ShellCommand;

use crate::platform::{self, succeeds};
use crate::terminal::Report;
use crate::window::Window;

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

/// The last line of Git's tab. An installer's error does not say that Git is missing.
const GIT_REPORT: Report = Report::Says {
    done: "Git is installed. Press Enter to close.",
    failed: "The install ended with an error. If Git is missing: /setup. Enter closes.",
};

const GIT_MISSING: &str = if cfg!(windows) {
    "Git is needed and is not on this computer. It is installed when you go on, also with \"Skip \
     this step\". Windows' package installer runs in a new tab: answer what it asks there."
} else if cfg!(target_os = "macos") {
    "Git is needed and is not on this computer. It is installed when you go on, also with \"Skip \
     this step\": follow the window that macOS opens."
} else {
    "Git is needed and is not on this computer. It is installed when you go on, also with \"Skip \
     this step\". Your package manager runs in a new tab: type your password there if it asks."
};

/// Windows' package of Git, as git-scm.com gives the command. The user answers winget's own terms.
const WINGET_GIT: [&str; 7] = [
    "winget", "install", "--id", "Git.Git", "-e", "--source", "winget",
];

/// True when setup has still to show by itself: nobody has used templebash here, as there is no
/// settings file, or setup has not opened since. A file that cannot be looked at is taken to be
/// there, so that an existing user is never interrupted.
pub fn is_first_start(settings_file: &Path) -> bool {
    let owed = owed_mark(settings_file);
    if matches!(owed.try_exists(), Ok(true)) {
        return true;
    }
    let first = matches!(settings_file.try_exists(), Ok(false));
    if first {
        // Other settings can be saved before setup opens, and make the file. Where this cannot
        // be written, neither can they.
        let _ = settings_file.parent().map(fs::create_dir_all);
        let _ = fs::write(owed, "");
    }
    first
}

/// The file beside the settings that says setup has not opened yet.
fn owed_mark(settings_file: &Path) -> PathBuf {
    settings_file.with_file_name("setup-owed")
}

/// Saves that setup has opened: it does not show by itself again.
pub fn shown(store: &mut Store) {
    // Where nothing can be saved, setup shows again next time.
    if store.apply(Change::SetSetupDone(true)).is_ok() {
        let _ = fs::remove_file(owed_mark(store.path()));
    }
}

/// The full path of the program `name`, looked for where the plugin screen looks too.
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
        let just_installed = ["ProgramFiles", "LOCALAPPDATA"].iter().any(|root| {
            std::env::var_os(root).is_some_and(|root| {
                let root = PathBuf::from(root);
                ["Git", r"Programs\Git"]
                    .iter()
                    .any(|git| root.join(git).join(r"cmd\git.exe").is_file())
            })
        });
        let bash_found = !ShellCommand::system_default_is_command_prompt();
        just_installed || program(&["git.exe"]).is_some() || bash_found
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
            if platform::open_url(POLICIES_PAGE).is_err() {
                // The text of a message can be selected and copied.
                let why = format!("The page could not be opened. Its address: {POLICIES_PAGE}");
                window.settings.ui.say(why, true);
            }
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

/// The install command of the package manager that is there. `has` says whether a program is, and
/// `root` whether this is root.
fn package_command(has: impl Fn(&str) -> bool, root: bool) -> Option<Vec<&'static str>> {
    let managers: [&[&str]; 5] = [
        &["apt-get", "install", "git"],
        &["dnf", "install", "git"],
        &["pacman", "-S", "--needed", "git"],
        &["zypper", "install", "git"],
        &["apk", "add", "git"],
    ];
    let manager = managers.into_iter().find(|command| has(command[0]))?;
    // Either asks for the password itself, in the tab. Root needs neither.
    match ["sudo", "doas"].into_iter().find(|name| has(name)) {
        Some(raise) => Some([&[raise], manager].concat()),
        None => root.then(|| manager.to_vec()),
    }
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

/// Windows and Linux: the installer asks the user, to accept winget's terms or for a password, so
/// it runs in a tab where they can answer.
fn git_in_a_tab(window: &mut Window) {
    if shared().busy(Install::Git) {
        return;
    }
    let (line, shell, status) = if cfg!(windows) {
        // Through `cmd`, which finds `winget` as a typed command does.
        let run = [["/d", "/c"].as_slice(), &WINGET_GIT].concat();
        (WINGET_GIT.join(" "), command("cmd.exe", &run), None)
    } else {
        let root = succeeds("sh", &["-c", r#"[ "$(id -u)" -eq 0 ]"#]);
        let Some(run) = package_command(|name| program(&[name]).is_some(), root) else {
            let why = "Setup knows no package manager here. Install Git by hand.";
            return shared().fail(Install::Git, why);
        };
        let status = beside_settings("install-git.status");
        if let Some(status) = &status {
            // Left over from before, it would be read as this run's.
            let _ = fs::remove_file(status);
            let _ = status.parent().map(fs::create_dir_all);
        }
        (run.join(" "), reporting(&run, status.as_deref()), status)
    };
    let intro = format!("$ {line}\r\n");
    let tab = window.terminal.run_in_new_tab(shell, &intro, GIT_REPORT);
    shared().watch(Install::Git, status, Box::new(git_there), tab);
}

pub fn rows() -> Vec<InstallRow> {
    shared().rows()
}

/// Runs a program of the system with nothing shown. True when it succeeded.
fn quietly(program: &str, argument: &str) -> bool {
    succeeds(program, &[argument])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tb_core::clock::SystemClock;

    use super::*;

    // Bug: closed while setup waits for the shell's PATH, a new user never sees setup: what was
    // saved meanwhile made the settings file.
    #[test]
    fn setup_that_never_opened_is_still_owed_at_the_next_start() {
        let dir = std::env::temp_dir().join(format!("tb-app-{}-owed", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("templebash/settings.toml");
        let open = || Store::open(file.clone(), Arc::new(SystemClock::default())).0;
        assert!(is_first_start(&file));
        open().apply(Change::SetFontSize(20)).unwrap();
        assert!(
            is_first_start(&file),
            "owed after another setting was saved"
        );
        shown(&mut open());
        assert!(!is_first_start(&file), "owed after setup opened");
    }
}
