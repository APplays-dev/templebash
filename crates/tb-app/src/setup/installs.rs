//! The installs setup started: one list for the whole program, worked through one at a time on a
//! thread of its own. An installer writes to a file and not to a pipe, so that it goes on when
//! templebash is closed.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use tb_settings::{Install, InstallRow, InstallState};
use tb_term::ShellCommand;

use crate::platform::{decode, no_window};

/// How often a running install is looked at.
const LOOK: Duration = Duration::from_millis(200);
/// How much of the end of what an installer wrote is read, and how many lines of it are shown.
const TAIL: u64 = 4096;
const LINES: usize = 4;
/// Windows' own code for "done, restart to finish".
const RESTART_REQUIRED: i32 = 3010;

/// Whether the program that was to be installed is really there.
pub type There = Box<dyn Fn() -> bool + Send>;

/// What the end of the installer's command means.
pub enum Then {
    /// It has installed, or failed to.
    Ends,
    /// It may need the system restarted before the program is there.
    Restarts,
    /// It opened the system's own window, which goes on for this long at most.
    Waits(Duration),
}

pub struct Task {
    pub what: Install,
    pub command: ShellCommand,
    /// Where what the installer says is written.
    pub log: Option<PathBuf>,
    pub there: There,
    pub then: Then,
}

#[derive(Default)]
struct Board {
    rows: Vec<InstallRow>,
    queue: VecDeque<Task>,
    working: bool,
}

#[derive(Clone, Default)]
pub struct Installs(Arc<Mutex<Board>>);

/// The program's list: every window's setup sees the same, and nothing is started twice.
pub fn shared() -> &'static Installs {
    static SHARED: LazyLock<Installs> = LazyLock::new(Installs::default);
    &SHARED
}

impl Installs {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn rows(&self) -> Vec<InstallRow> {
        self.board().rows.clone()
    }

    /// Waiting or running.
    pub fn busy(&self, what: Install) -> bool {
        self.board().rows.iter().any(|row| {
            row.what == what && matches!(row.state, InstallState::Waiting | InstallState::Running)
        })
    }

    fn put(&self, what: Install, state: InstallState, text: impl Into<String>) {
        let row = InstallRow {
            what,
            state,
            text: text.into(),
        };
        let mut board = self.board();
        match board.rows.iter_mut().find(|r| r.what == what) {
            Some(there) => *there = row,
            None => board.rows.push(row),
        }
    }

    pub fn fail(&self, what: Install, why: impl Into<String>) {
        self.put(what, InstallState::Failed, why);
    }

    /// Puts `task` in the line, unless that one is in it already.
    pub fn start(&self, task: Task) {
        if self.busy(task.what) {
            return;
        }
        self.put(task.what, InstallState::Waiting, "");
        let mut board = self.board();
        board.queue.push_back(task);
        if !std::mem::replace(&mut board.working, true) {
            let installs = self.clone();
            thread::spawn(move || installs.work());
        }
    }

    fn work(&self) {
        loop {
            let task = {
                let mut board = self.board();
                let next = board.queue.pop_front();
                board.working = next.is_some();
                next
            };
            match task {
                Some(task) => self.run(task),
                None => return,
            }
        }
    }

    fn run(&self, task: Task) {
        let what = task.what;
        self.put(what, InstallState::Running, "");
        let log = task.log.as_deref();
        let mut child = match spawn(&task.command, log) {
            Ok(child) => child,
            Err(error) => {
                let program = task.command.program.display();
                return self.fail(what, format!("Could not start {program}: {error}."));
            }
        };
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) => {
                    thread::sleep(LOOK);
                    self.put(what, InstallState::Running, tail(log));
                }
                Err(_) => break None,
            }
        };
        let said = tail(log);
        match task.then {
            Then::Ends => self.end(what, code, (task.there)(), said),
            Then::Restarts if matches!(code, Some(0 | RESTART_REQUIRED)) => {
                if code == Some(0) && (task.there)() {
                    self.put(what, InstallState::Done, said);
                } else {
                    let text = lines(said, "Restart Windows to finish.");
                    self.put(what, InstallState::RestartNeeded, text);
                }
            }
            Then::Restarts if (task.there)() => self.put(what, InstallState::Done, said),
            Then::Restarts => self.end(what, code, false, said),
            Then::Waits(limit) => {
                if (task.there)() {
                    self.put(what, InstallState::Done, said);
                } else if code == Some(0) {
                    let text = lines(said, "Follow the window that your system opened.");
                    self.put(what, InstallState::Running, text);
                    // On a thread of its own, so that the next install does not wait for it.
                    let installs = self.clone();
                    thread::spawn(move || installs.wait_for(what, task.there, limit));
                } else {
                    self.end(what, code, false, said);
                }
            }
        }
    }

    /// Done only when the command succeeded and the program is there.
    fn end(&self, what: Install, code: Option<i32>, there: bool, said: String) {
        if code == Some(0) && there {
            return self.put(what, InstallState::Done, said);
        }
        let why = match code {
            Some(0) => "It ended, but the program is not there.".to_owned(),
            Some(code) => format!("It ended with code {code}."),
            None => "It was stopped.".to_owned(),
        };
        self.not_installed(what, lines(said, &why));
    }

    /// Fails with a plain sentence on what to try, then what happened.
    fn not_installed(&self, what: Install, happened: impl std::fmt::Display) {
        let plain =
            "It did not install. Check your internet connection, then run /setup to try again.";
        self.fail(what, format!("{plain}\n{happened}"));
    }

    fn wait_for(&self, what: Install, there: There, limit: Duration) {
        let started = Instant::now();
        while !there() {
            if started.elapsed() > limit {
                return self.fail(what, "It did not finish. To try again: /setup.");
            }
            thread::sleep(LOOK * 10);
        }
        self.put(what, InstallState::Done, "");
    }

    /// Follows an install that runs in a tab of its own. `status` is the file the tab writes the
    /// exit code to when its command ends, and `tab` is gone once its program has ended, with or
    /// without that file. The program being there then counts as done, whatever the code.
    pub fn watch(&self, what: Install, status: Option<PathBuf>, there: There, tab: Weak<()>) {
        let text = "Running in its own tab. Finish setup, then answer what it asks there.";
        self.put(what, InstallState::Running, text);
        let installs = self.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(LOOK);
                // Asked before the file is read, so that what was written before the end is seen.
                let over = tab.strong_count() == 0;
                let written = status.as_deref().and_then(|f| fs::read_to_string(f).ok());
                let code = written.and_then(|text| text.trim().parse().ok());
                if !over && code.is_none() {
                    continue;
                }
                return match code {
                    _ if there() => installs.put(what, InstallState::Done, ""),
                    Some(_) => installs.end(what, code, false, "See its tab.".into()),
                    None => {
                        installs.not_installed(what, "Its tab ended and the program is not there.")
                    }
                };
            }
        });
    }
}

fn lines(said: String, more: &str) -> String {
    if said.is_empty() {
        more.to_owned()
    } else {
        format!("{said}\n{more}")
    }
}

fn spawn(command: &ShellCommand, log: Option<&Path>) -> std::io::Result<Child> {
    let mut run = Command::new(&command.program);
    run.args(&command.args)
        .envs(command.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(folder) = &command.cwd {
        run.current_dir(folder);
    }
    // Without a file the install still runs; only its own text is missing.
    let file = log.and_then(|path| {
        fs::create_dir_all(path.parent()?).ok()?;
        let out = File::create(path).ok()?;
        Some((out.try_clone().ok()?, out))
    });
    if let Some((out, errors)) = file {
        run.stdout(out).stderr(errors);
    }
    no_window(&mut run).spawn()
}

/// The last lines of what an installer wrote.
fn tail(log: Option<&Path>) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = File::open(log.ok_or(std::io::ErrorKind::NotFound)?)?;
        // An even place, so that two-byte characters stay whole.
        let from = file.metadata()?.len().saturating_sub(TAIL) & !1;
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        file.take(TAIL * 2).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let text = plain(&decode(&read().unwrap_or_default()));
    let mut last: Vec<&str> = text
        .split(['\n', '\r'])
        .map(str::trim)
        // A single character is a spinner.
        .filter(|line| line.chars().count() > 1)
        .rev()
        .take(LINES)
        .collect();
    last.reverse();
    last.join("\n")
}

/// Without the colour and cursor codes, which only a terminal reads.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next() == Some('[') {
            // A code ends at its first letter or sign from `@` on.
            chars.find(|c| ('@'..='~').contains(c));
        }
    }
    out
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc;

    use tb_core::geom::GridSize;

    use super::*;
    use crate::terminal::{Report, Spawner, Terminal};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tb-app-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sh(script: &str) -> ShellCommand {
        ShellCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: Vec::new(),
            cwd: None,
        }
    }

    fn ended(installs: &Installs) -> InstallRow {
        let started = Instant::now();
        loop {
            let row = installs.rows().pop().unwrap();
            if !matches!(row.state, InstallState::Waiting | InstallState::Running) {
                return row;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "{row:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn run(command: ShellCommand, there: bool, then: Then, name: &str) -> InstallRow {
        let installs = Installs::default();
        installs.start(Task {
            what: Install::Claude,
            command,
            log: Some(folder(name).join("log")),
            there: Box::new(move || there),
            then,
        });
        ended(&installs)
    }

    // Bug: a failed install is shown as done.
    #[test]
    fn done_needs_a_successful_command_and_the_program() {
        use InstallState::{Done, Failed, RestartNeeded};
        let failed = run(sh("echo no network >&2; exit 6"), true, Then::Ends, "exit");
        assert_eq!(failed.state, Failed);
        assert!(failed.text.contains("no network"), "{}", failed.text);
        assert_eq!(run(sh("true"), false, Then::Ends, "gone").state, Failed);
        assert_eq!(run(sh("true"), true, Then::Ends, "there").state, Done);
        let wsl = run(sh("true"), false, Then::Restarts, "restart");
        assert_eq!(wsl.state, RestartNeeded);
        assert_eq!(run(sh("exit 1"), false, Then::Restarts, "no").state, Failed);
    }

    // Bug: offline, `curl | bash` runs an empty script and reports success.
    #[test]
    fn a_download_that_fails_is_a_failed_install() {
        let dir = folder("no-curl");
        let curl = dir.join("curl");
        fs::write(&curl, "#!/bin/sh\necho no network >&2; exit 6\n").unwrap();
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
        let mut installer = super::super::installer();
        let path = format!("{}:/usr/bin:/bin", dir.display());
        installer.env.push(("PATH".into(), path.into()));
        installer.cwd = Some(dir);
        let row = run(installer, true, Then::Ends, "offline");
        assert_eq!(row.state, InstallState::Failed);
        assert!(row.text.contains("no network"), "{}", row.text);
    }

    // Bug: the package manager fails in its tab and setup says Git is installed.
    #[test]
    fn a_failure_in_a_tab_is_a_failed_install() {
        let status = folder("tab").join("status");
        let shell = super::super::reporting(&["false"], Some(&status));
        let done = Command::new(&shell.program).args(&shell.args).status();
        assert_eq!(done.unwrap().code(), Some(1));
        let installs = Installs::default();
        installs.watch(Install::Git, Some(status), Box::new(|| false), Weak::new());
        assert_eq!(ended(&installs).state, InstallState::Failed);
    }

    // Bug: a Git tab that is closed, or killed before it writes its exit code, leaves the row on
    // "Running" for ever, and /setup cannot start Git again.
    #[test]
    fn a_tab_that_ends_without_a_word_is_a_failed_install() {
        for (script, closed) in [("kill -9 $$", false), ("sleep 60", true)] {
            let (wake, woken) = mpsc::channel();
            let spawner = Spawner {
                command: sh("sleep 60"),
                ids: Arc::new(AtomicU64::new(1)),
                wake: Arc::new(move |id| {
                    let _ = wake.send(id);
                }),
                home: None,
            };
            let mut terminal = Terminal::new(spawner, GridSize::new(80, 24), Vec::new());
            let report = Report::Says {
                done: "done",
                failed: "failed",
            };
            let tab = terminal.run_in_new_tab(sh(script), "", report);
            let installs = Installs::default();
            let status = folder("silent").join("never-written");
            installs.watch(Install::Git, Some(status), Box::new(|| false), tab);
            if closed {
                for shell in terminal.shut_down() {
                    shell.join().unwrap();
                }
            }
            let started = Instant::now();
            while installs.busy(Install::Git) {
                assert!(started.elapsed() < Duration::from_secs(20), "{script}");
                if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                    terminal.poll(id);
                }
            }
            assert_eq!(ended(&installs).state, InstallState::Failed, "{script}");
        }
    }

    // Bug: the installer ends with an error for a Git that is there, as `winget` does for one
    // already installed, and setup says it failed.
    #[test]
    fn git_that_is_there_is_installed_whatever_the_exit_code() {
        let status = folder("there").join("status");
        fs::write(&status, "1\n").unwrap();
        let installs = Installs::default();
        installs.watch(Install::Git, Some(status), Box::new(|| true), Weak::new());
        assert_eq!(ended(&installs).state, InstallState::Done);
    }
}
