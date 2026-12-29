//! Shells that mark their prompt and not the start of a command: Command Prompt and PowerShell.
//! Linux has neither, so there a script named `cmd` stands for the first. Windows runs the real ones.

use std::ffi::OsString;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_term::{ShellCommand, View, ViewOptions};

/// Generous: PowerShell on a shared runner is slow to start.
const DEADLINE: Duration = Duration::from_secs(60);
const LINES: &str = "one\ntwo";

struct Shell(View);

impl Shell {
    fn start(program: impl Into<OsString>, args: &[&str], env: &[(&str, &str)]) -> Self {
        let command = ShellCommand {
            program: program.into().into(),
            args: args.iter().map(OsString::from).collect(),
            env: env.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
            cwd: None,
        };
        let options = ViewOptions {
            command,
            size: GridSize::new(80, 24),
            scrollback_lines: 1000,
        };
        Self(View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap())
    }

    fn screen(&self) -> Vec<String> {
        let grid = self.0.snapshot();
        grid.cells()
            .chunks(usize::from(grid.size().cols))
            .map(|row| {
                let text: String = row.iter().map(|c| c.ch).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.0.poll_events();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < end,
                "no {what}: busy {}, screen {:#?}",
                self.0.is_busy(),
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[track_caller]
    fn wait_empty_prompt(&mut self) {
        self.wait("empty prompt", |s| s.0.at_empty_prompt());
    }

    /// Waits for a row that holds `text`.
    #[track_caller]
    fn wait_text(&mut self, text: &str) {
        self.wait(text, |s| s.screen().iter().any(|r| r.contains(text)));
    }

    fn key(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
        let event = KeyEvent {
            key,
            mods,
            text: text.map(Into::into),
            repeat: false,
        };
        self.0.send_key(&event).unwrap();
    }

    fn enter(&mut self) {
        self.key(Key::Enter, Modifiers::empty(), None);
    }

    fn line(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
        }
        self.enter();
    }
}

// Bugs: a running built-in looks idle, so closing does not ask; the user's prompt is lost; the paste
// question stays off at the next prompt after a program left bracketed paste on.
#[cfg(unix)]
#[test]
fn enter_at_a_marked_prompt_runs_until_the_next_prompt() {
    use std::os::unix::fs::PermissionsExt;

    // Its commands are built-ins: the system sees no other program.
    let script = r#"#!/bin/sh
esc=$(printf '\033')
prompt=$(printf %s "$PROMPT" | sed "s/\$e/$esc/g; s/\$G/>/g")
while :; do
  printf %s "$prompt"
  read -r line || exit
  case $line in
    pause) echo waiting; read -r line ;;
    broken) printf '\033[?2004h'; echo left on ;;
  esac
done
"#;
    let dir = tempfile::tempdir().unwrap();
    let cmd = dir.path().join("cmd");
    std::fs::write(&cmd, script).unwrap();
    std::fs::set_permissions(&cmd, std::fs::Permissions::from_mode(0o700)).unwrap();

    let mut shell = Shell::start(cmd, &[], &[("PROMPT", "mine$G")]);
    shell.wait_empty_prompt();
    assert!(shell.screen().iter().any(|r| r == "mine>"));
    assert!(!shell.0.is_busy());

    shell.line("pause");
    shell.wait_text("waiting");
    assert!(shell.0.is_busy());
    assert!(!shell.0.at_empty_prompt());
    shell.enter();
    shell.wait_empty_prompt();
    assert!(!shell.0.is_busy());

    shell.line("broken");
    shell.wait_text("left on");
    shell.wait_empty_prompt();
    assert!(shell.0.paste_needs_confirmation(LINES));
}

// Bugs: `pause` looks idle; the user's `PROMPT` is lost; the paste question stays off.
#[cfg(windows)]
#[test]
fn command_prompt_is_busy_while_a_builtin_runs() {
    let cmd = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
    let mut shell = Shell::start(cmd, &[], &[("PROMPT", "mine$G")]);
    shell.wait_empty_prompt();
    assert!(shell.screen().iter().any(|r| r == "mine>"));
    assert!(!shell.0.is_busy());

    shell.line("pause");
    shell.wait_text("Press any key");
    assert!(shell.0.is_busy());
    assert!(!shell.0.at_empty_prompt());
    shell.enter();
    shell.wait_empty_prompt();
    assert!(!shell.0.is_busy());

    shell.0.feed_output(b"\x1b[?2004h");
    assert!(!shell.0.paste_needs_confirmation(LINES));
    shell.enter();
    shell.wait("paste question", |s| s.0.paste_needs_confirmation(LINES));
}

// Bugs: `Start-Sleep` looks idle; the marks do not load, or PowerShell ends after loading them.
#[cfg(windows)]
#[test]
fn powershell_is_busy_while_a_builtin_runs() {
    let mut shell = Shell::start("powershell.exe", &["-NoLogo", "-NoProfile"], &[]);
    shell.wait_empty_prompt();
    assert!(shell.screen().iter().any(|r| r.starts_with("PS ")));
    assert!(!shell.0.is_busy());

    shell.line("Write-Output started; Start-Sleep 30");
    shell.wait("output", |s| s.screen().iter().any(|r| r == "started"));
    assert!(shell.0.is_busy());
    assert!(!shell.0.at_empty_prompt());
    shell.key(Key::Char('c'), Modifiers::CTRL, None);
    shell.wait_empty_prompt();
    assert!(!shell.0.is_busy());
}

// Bug: the new prompt turns off the bracketed paste that Git Bash itself turned on, so a paste that
// Bash protects asks first, and its lines then run one by one.
#[cfg(windows)]
#[test]
fn git_bash_keeps_its_paste_protection_at_the_prompt() {
    let home = tempfile::tempdir().unwrap();
    let inputrc = home.path().join("inputrc");
    std::fs::write(&inputrc, "set enable-bracketed-paste on\n").unwrap();
    std::fs::write(home.path().join(".bashrc"), "").unwrap();
    let at = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
    let mut shell = Shell::start(
        ShellCommand::system_default().program,
        &[],
        &[("HOME", &at(home.path())), ("INPUTRC", &at(&inputrc))],
    );
    shell.wait_empty_prompt();
    assert!(!shell.0.paste_needs_confirmation(LINES));
    shell.line("true");
    shell.wait_empty_prompt();
    assert!(!shell.0.paste_needs_confirmation(LINES));
}
