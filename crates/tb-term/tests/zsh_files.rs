//! Where zsh reads the user's files from, in a real zsh with a stand-in home folder.
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_term::{ShellCommand, View, ViewOptions};

const DEADLINE: Duration = Duration::from_secs(30);

#[track_caller]
fn wait(view: &mut View, what: &str, done: impl Fn(&View, &[String]) -> bool) -> Vec<String> {
    let end = Instant::now() + DEADLINE;
    loop {
        view.poll_events();
        let grid = view.snapshot();
        let rows: Vec<String> = grid
            .cells()
            .chunks(usize::from(grid.size().cols))
            .map(|row| {
                let text: String = row.iter().map(|c| c.ch).collect();
                text.trim_end().to_owned()
            })
            .collect();
        if done(view, &rows) {
            return rows;
        }
        assert!(Instant::now() < end, "no {what}: screen {rows:#?}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// What `hi` prints in a login zsh: an alias from `.zshrc`, with what `.zprofile` and `.zlogin` set
/// and the `ZDOTDIR` that is left. `had` is the `ZDOTDIR` the shell is started with, under the home
/// folder, and `rest` the folder those three files are in.
fn hi(had: Option<&str>, zshenv: &str, rest: &str) -> String {
    let home = tempfile::tempdir().unwrap();
    let write = |dir: &str, name: &str, text: &str| {
        let dir = home.path().join(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), text).unwrap();
    };
    write(had.unwrap_or_default(), ".zshenv", zshenv);
    write(rest, ".zprofile", "P=profile\n");
    write(
        rest,
        ".zshrc",
        "alias hi='print -r -- loaded $P $L ${ZDOTDIR/#$HOME/home}'\n",
    );
    write(rest, ".zlogin", "L=login\n");
    // An empty `ZDOTDIR` is none, whatever the tests themselves run with.
    let zdotdir = had.map(|dir| home.path().join(dir).into_os_string());
    let command = ShellCommand {
        program: "/bin/zsh".into(),
        args: vec!["-l".into()],
        env: vec![
            ("HOME".into(), home.path().into()),
            ("ZDOTDIR".into(), zdotdir.unwrap_or_default()),
        ],
        cwd: Some(home.path().into()),
    };
    let options = ViewOptions {
        command,
        size: GridSize::new(80, 24),
        scrollback_lines: 100,
    };
    let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
    wait(&mut view, "empty prompt", |v, _| v.at_empty_prompt());
    for (key, text) in [
        (Key::Char('h'), Some("h")),
        (Key::Char('i'), Some("i")),
        (Key::Enter, None),
    ] {
        let event = KeyEvent {
            key,
            mods: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        };
        view.send_key(&event).unwrap();
    }
    let answer = |r: &String| r.starts_with("loaded") || r.contains("not found");
    let rows = wait(&mut view, "answer", |_, rows| rows.iter().any(answer));
    rows.into_iter().find(answer).unwrap()
}

// Bugs: `~/.zshenv` sees a `ZDOTDIR` the user never had, so their other files are not read (issue
// 140); the one they did have is taken from them.
#[test]
fn zsh_reads_the_files_the_users_zshenv_points_to() {
    // Not every Linux has zsh; every Mac does, so there a missing one fails below.
    if cfg!(target_os = "linux") && !Path::new("/bin/zsh").exists() {
        return;
    }
    let default = "export ZDOTDIR=${ZDOTDIR:-$HOME/.config/zsh}\n";
    let if_empty = "[[ -z $ZDOTDIR ]] && export ZDOTDIR=$HOME/.config/zsh\n";
    for (had, zshenv, rest, left) in [
        (None, default, ".config/zsh", "home/.config/zsh"),
        (None, if_empty, ".config/zsh", "home/.config/zsh"),
        (Some("own"), default, "own", "home/own"),
    ] {
        let got = hi(had, zshenv, rest);
        assert_eq!(got, format!("loaded profile login {left}"), "{zshenv}");
    }
}
