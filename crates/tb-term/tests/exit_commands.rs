//! What a shell still does when its view is closed.
#![cfg(unix)]

mod common;

use common::{Setup, Shell};

// Bug (issue 109): closing a view kills the shell 0.2 seconds after the hangup, so that its exit
// commands are cut off.
#[test]
fn a_closed_shell_finishes_its_exit_commands() {
    let rc = "PS1='$ '\ntrap 'sleep 0.6; echo ok > \"$HOME/saved\"' EXIT\n";
    let mut shell = Shell::start(Setup {
        files: &[(".bashrc", rc)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    let Shell { view, home } = shell;

    drop(view);

    let saved = std::fs::read_to_string(home.path().join("saved"));
    assert_eq!(saved.ok().as_deref(), Some("ok\n"));
}
