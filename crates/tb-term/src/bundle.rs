//! The folder of bash and GNU tools that a release can put beside the program (BR-shell-02). It is
//! used where it is, through the environment of a view only (BR-shell-04). Linux has its own
//! tools and never looks (BR-shell-01).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::ShellCommand;

/// The longest the bundled bash may take to start and stop. The window waits for it, so it is
/// short: a start that a virus scanner holds up for longer is tried again for the next view.
const PROBE_PATIENCE: Duration = Duration::from_secs(3);

/// The bundled bash did not answer in time. It may the next time, so nobody remembers this.
#[derive(Debug)]
struct Unanswered;

/// Which system's folder is looked for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Layout {
    /// `sh` beside `templebash.exe`: a trimmed Git for Windows.
    Windows,
    /// `Contents/Resources/sh` in the app, where the app's signature seals it.
    MacOs,
}

impl Layout {
    fn root(self, exe: &Path) -> Option<PathBuf> {
        let dir = exe.parent()?;
        Some(match self {
            Self::Windows => dir.join("sh"),
            Self::MacOs => {
                let contents = dir.parent()?;
                let in_app = dir.file_name()? == "MacOS"
                    && contents.file_name()? == "Contents"
                    && contents.parent()?.extension()? == "app";
                in_app.then(|| contents.join("Resources").join("sh"))?
            }
        })
    }

    /// Without any of these the folder is only partly there.
    fn needed(self) -> &'static [&'static str] {
        match self {
            Self::Windows => &[
                "usr/bin/bash.exe",
                "usr/bin/msys-2.0.dll",
                "usr/bin/ls.exe",
                "usr/bin/grep.exe",
                "usr/bin/sed.exe",
                "usr/bin/gawk.exe",
                "usr/bin/find.exe",
                "ucrt64/bin/git.exe",
                "etc/profile",
            ],
            Self::MacOs => &[
                "bin/bash", "bin/ls", "bin/grep", "bin/sed", "bin/awk", "bin/find",
            ],
        }
    }
}

/// `relative`, written with `/`, under `root` with the system's own separators.
fn under(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |dir, part| dir.join(part))
}

/// The shell of the folder that goes with the program at `exe`, with its tools in front of
/// `path`. `None` when there is no folder, part of it is missing or its bash does not run: the
/// view then gets the shell it would have had.
fn find(
    layout: Layout,
    exe: &Path,
    path: Option<OsString>,
) -> Result<Option<ShellCommand>, Unanswered> {
    let whole = |root: &PathBuf| layout.needed().iter().all(|f| under(root, f).is_file());
    let Some(root) = layout.root(exe).filter(whole) else {
        return Ok(None);
    };
    let (bash, args, dirs): (_, &[&str], &[&str]) = match layout {
        Layout::Windows => (
            "usr/bin/bash.exe",
            &["--login", "-i"],
            &["ucrt64/bin", "usr/bin"],
        ),
        Layout::MacOs => ("bin/bash", &["-l"], &["bin"]),
    };
    // Fails for a folder that PATH cannot hold, one with a `:` on macOS.
    let Ok(mut joined) = std::env::join_paths(dirs.iter().map(|d| under(&root, d))) else {
        return Ok(None);
    };
    // What the startup file puts back in front after `/etc/profile`, as that bash writes paths.
    let inside: OsString = match layout {
        Layout::Windows => "/ucrt64/bin:/usr/bin".into(),
        Layout::MacOs => joined.clone(),
    };
    if let Some(path) = path.filter(|p| !p.is_empty()) {
        joined.push(if cfg!(windows) { ";" } else { ":" });
        joined.push(path);
    }
    let mut env: Vec<(OsString, OsString)> =
        vec![("PATH".into(), joined), ("TB_BUNDLE_PATH".into(), inside)];
    if matches!(layout, Layout::Windows) {
        // Without it `/etc/profile` of Git for Windows leaves its git off the PATH.
        env.push(("MSYSTEM".into(), "UCRT64".into()));
    }
    let program = under(&root, bash);
    Ok(runs(&program, &env)?.then(|| ShellCommand {
        program,
        args: args.iter().map(Into::into).collect(),
        env,
        cwd: None,
    }))
}

/// [`find`], with a bash that has not answered counted as none.
#[cfg(test)]
fn shell(layout: Layout, exe: &Path, path: Option<OsString>) -> Option<ShellCommand> {
    find(layout, exe, path).unwrap_or(None)
}

/// A folder that is whole on disk can still hold a bash that does not start: a cut-off copy,
/// another processor's, or one the system blocks.
fn runs(bash: &Path, env: &[(OsString, OsString)]) -> Result<bool, Unanswered> {
    let mut command = Command::new(bash);
    command
        .args(["--norc", "--noprofile", "-c", ":"])
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(mut child) = command.spawn() else {
        return Ok(false);
    };
    let deadline = Instant::now() + PROBE_PATIENCE;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Unanswered);
            }
        }
    }
}

/// The bundled shell of this installed program, looked for until there is an answer.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn installed() -> Option<ShellCommand> {
    static FOUND: std::sync::OnceLock<Option<ShellCommand>> = std::sync::OnceLock::new();
    let layout = if cfg!(windows) {
        Layout::Windows
    } else {
        Layout::MacOs
    };
    if let Some(found) = FOUND.get() {
        return found.clone();
    }
    let exe = std::env::current_exe().ok()?;
    // A link to the program stands somewhere else. Not on Windows, where the resolved form of a
    // path (`\\?\`) is one that bash cannot read.
    #[cfg(unix)]
    let exe = exe.canonicalize().ok()?;
    let found = find(layout, &exe, std::env::var_os("PATH")).ok()?;
    FOUND.get_or_init(|| found).clone()
}

/// What a command line prints in a view that runs `command`, startup files and all.
#[cfg(test)]
fn in_view(command: &ShellCommand, home: &Path, line: &str) -> String {
    use std::io::Write;

    let (command, _files) = crate::integration::inject(command).unwrap();
    let mut child = Command::new(&command.program)
        .args(&command.args)
        .envs(command.env.iter().map(|(k, v)| (k, v)))
        .env("HOME", home)
        .env("HISTFILE", home.join("history"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{line}").unwrap();
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).into_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use tempfile::TempDir;

    use super::*;

    const MAC: &[&str] = &[
        "bin/bash", "bin/ls", "bin/grep", "bin/sed", "bin/awk", "bin/find",
    ];
    const WINDOWS: &[&str] = &[
        "usr/bin/bash.exe",
        "usr/bin/msys-2.0.dll",
        "usr/bin/ls.exe",
        "usr/bin/grep.exe",
        "usr/bin/sed.exe",
        "usr/bin/gawk.exe",
        "usr/bin/find.exe",
        "ucrt64/bin/git.exe",
        "etc/profile",
    ];

    /// The system's bash stands for the bundled one.
    fn put(root: &Path, file: &str) {
        let target = if file.contains("bash") {
            "/bin/bash"
        } else {
            "/bin/sh"
        };
        let file = root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        symlink(target, file).unwrap();
    }

    /// An installed program with a bundle, in a folder with spaces.
    fn installed_at(layout: Layout) -> (TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let app = dir
            .path()
            .canonicalize()
            .unwrap()
            .join("with space/Temple Bash.app");
        let (exe, root, files) = match layout {
            Layout::Windows => (app.join("templebash.exe"), app.join("sh"), WINDOWS),
            Layout::MacOs => (
                app.join("Contents/MacOS/templebash"),
                app.join("Contents/Resources/sh"),
                MAC,
            ),
        };
        files.iter().for_each(|file| put(&root, file));
        (dir, exe, root)
    }

    // Bugs: a folder that a copy or an update left half there, or whose bash does not start, is
    // used all the same, and no view gets a shell.
    #[test]
    fn a_broken_folder_is_left_alone() {
        for (layout, files) in [(Layout::Windows, WINDOWS), (Layout::MacOs, MAC)] {
            let (_dir, exe, root) = installed_at(layout);
            assert!(shell(layout, &exe, None).is_some(), "{layout:?}");
            for file in files {
                fs::remove_file(root.join(file)).unwrap();
                assert!(shell(layout, &exe, None).is_none(), "without {file}");
                put(&root, file);
            }
            let bash = root.join(files[0]);
            fs::remove_file(&bash).unwrap();
            fs::write(&bash, "#!/bin/sh\nexit 1\n").unwrap();
            fs::set_permissions(&bash, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(
                shell(layout, &exe, None).is_none(),
                "{layout:?}: bash fails"
            );
        }
    }

    // Bug: a program that is not in an app takes the `Resources/sh` two folders up as the user's
    // shell, as `~/bin/templebash` does with `~/Resources/sh`.
    #[test]
    fn a_program_outside_an_app_takes_no_mac_folder() {
        for program in [
            "bin/templebash",
            "Temple Bash/Contents/MacOS/templebash",
            "t.app/Contents/bin/templebash",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let exe = dir.path().join(program);
            let root = exe.parent().unwrap().parent().unwrap().join("Resources/sh");
            MAC.iter().for_each(|file| put(&root, file));
            assert!(shell(Layout::MacOs, &exe, None).is_none(), "{program}");
        }
    }

    // Bugs: the system's profile puts the system's tools before the bundled ones, as macOS does;
    // the bundled tools are all a view can reach, so the user's Git is gone.
    #[test]
    fn the_bundled_tools_come_first_and_the_rest_stays() {
        let (dir, exe, root) = installed_at(Layout::MacOs);
        let inherited = "/opt/their git/bin:/usr/bin:/bin";
        let mut command = shell(Layout::MacOs, &exe, Some(inherited.into())).unwrap();
        let path = &command.env.iter().find(|(k, _)| k == "PATH").unwrap().1;
        assert_eq!(
            path.to_str().unwrap(),
            format!("{}:{inherited}", root.join("bin").display())
        );
        // As a profile that moves the system's folders to the front leaves it.
        command.env.push(("PATH".into(), "/usr/bin:/bin".into()));
        let shown = in_view(
            &command,
            dir.path(),
            r#"echo "<$(command -v ls)><${TB_BUNDLE_PATH-unset}>""#,
        );
        let want = format!("<{}><unset>", root.join("bin/ls").display());
        assert!(shown.contains(&want), "{shown:?}");
    }
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod built_bundle {
    use super::*;

    // Bugs that only the real folder on its own system shows: its profile hides the tools, or git
    // is not on the PATH. `TB_BUNDLE_DIR` is a built bundle at the place it has when installed.
    #[test]
    #[ignore = "needs a built bundle in TB_BUNDLE_DIR"]
    fn a_view_of_the_built_bundle_runs_its_own_tools() {
        let root = PathBuf::from(std::env::var_os("TB_BUNDLE_DIR").unwrap());
        let app = root.parent().unwrap();
        let (layout, exe) = if cfg!(windows) {
            (Layout::Windows, app.join("templebash.exe"))
        } else {
            let exe = app.parent().unwrap().join("MacOS").join("templebash");
            (Layout::MacOs, exe)
        };
        assert_eq!(layout.root(&exe).unwrap(), root);
        let command = shell(layout, &exe, std::env::var_os("PATH")).expect("not usable");
        let home = tempfile::tempdir().unwrap();
        let shown = in_view(
            &command,
            home.path(),
            r#"echo "<$(command -v ls)><$(command -v git)>""#,
        );
        let want = if cfg!(windows) {
            "</usr/bin/ls></ucrt64/bin/git>".to_owned()
        } else {
            // macOS has no bundled git: the installed one (BR-shell-05).
            format!("<{}></", root.join("bin/ls").display())
        };
        assert!(shown.contains(&want), "{shown:?}");
    }
}
