//! A real shell in a view, with a stand-in home folder.
#![allow(dead_code)]

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_term::{ShellCommand, View, ViewOptions};

/// Generous: a shared runner is slow to start a shell.
const DEADLINE: Duration = Duration::from_secs(30);

pub struct Shell {
    pub view: View,
    pub home: tempfile::TempDir,
}

/// What a shell is started with. `files` are written under the home folder first.
pub struct Setup<'a> {
    pub program: &'a str,
    pub files: &'a [(&'a str, &'a str)],
    pub env: &'a [(&'a str, &'a str)],
    pub cols: u16,
    pub rows: u16,
    pub scrollback: usize,
    /// Leaves `ZDOTDIR` as the test program has it.
    pub inherit_zdotdir: bool,
}

impl Default for Setup<'_> {
    fn default() -> Self {
        Self {
            program: "bash",
            files: &[],
            env: &[],
            cols: 80,
            rows: 24,
            scrollback: 1000,
            inherit_zdotdir: false,
        }
    }
}

/// A start file that makes each shell's prompt `$ ` and nothing else.
pub fn plain(program: &str) -> (&'static str, &'static str) {
    match program {
        "bash" => (".bashrc", "PS1='$ '\n"),
        "zsh" => (".zshrc", "PS1='$ '\n"),
        "fish" => (
            ".config/fish/config.fish",
            "set -g fish_greeting\nfunction fish_prompt; echo -n '$ '; end\n",
        ),
        other => panic!("no plain prompt for {other}"),
    }
}

impl Shell {
    pub fn start(setup: Setup) -> Self {
        let home = tempfile::tempdir().unwrap();
        for (name, text) in setup.files {
            let file = home.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let under = |name: &str| home.path().join(name).into_os_string();
        let mut env = vec![
            ("HOME".into(), home.path().as_os_str().to_owned()),
            ("XDG_CONFIG_HOME".into(), under(".config")),
            ("XDG_DATA_HOME".into(), under(".local/share")),
            // Never the history of whoever runs the tests.
            ("HISTFILE".into(), under(".history")),
        ];
        if !setup.inherit_zdotdir {
            env.push(("ZDOTDIR".into(), "".into()));
        }
        let utf8 = if cfg!(target_os = "macos") {
            "en_US.UTF-8"
        } else {
            "C.UTF-8"
        };
        env.push(("LC_ALL".into(), utf8.into()));
        env.extend(setup.env.iter().map(|&(k, v)| (k.into(), v.into())));
        let command = ShellCommand {
            program: setup.program.into(),
            args: Vec::new(),
            env,
            cwd: Some(home.path().to_owned()),
        };
        let options = ViewOptions {
            command,
            size: GridSize::new(setup.cols, setup.rows),
            scrollback_lines: setup.scrollback,
        };
        let view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
        Self { view, home }
    }

    /// A shell at its first empty prompt, `$ `.
    pub fn plain(program: &str) -> Self {
        let mut shell = Self::start(Setup {
            program,
            files: &[plain(program)],
            ..Setup::default()
        });
        shell.wait_empty_prompt();
        shell
    }

    pub fn path(&self, name: &str) -> std::path::PathBuf {
        self.home.path().join(name)
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    pub fn screen(&self) -> Vec<String> {
        let grid = self.view.snapshot();
        grid.cells()
            .chunks(usize::from(grid.size().cols))
            .map(|row| {
                let text: String = row.iter().map(|c| c.ch).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    #[track_caller]
    pub fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.view.poll_events();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < end,
                "no {what}: screen {:#?}",
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[track_caller]
    pub fn wait_empty_prompt(&mut self) {
        self.wait("empty prompt", |s| s.view.at_empty_prompt());
    }

    /// Waits for a row that is `text`.
    #[track_caller]
    pub fn wait_row(&mut self, text: &str) {
        self.wait(text, |s| s.screen().iter().any(|r| r == text));
    }

    pub fn key(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
        let event = KeyEvent {
            key,
            mods,
            text: text.map(Into::into),
            repeat: false,
        };
        self.view.send_key(&event).unwrap();
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
        }
    }

    pub fn enter(&mut self) {
        self.key(Key::Enter, Modifiers::empty(), None);
    }

    /// Types a command, runs it and waits for the next empty prompt.
    #[track_caller]
    pub fn run(&mut self, command: &str) {
        self.type_text(command);
        self.wait("echo of the command", |s| !s.view.at_empty_prompt());
        self.enter();
        self.wait_empty_prompt();
    }
}
