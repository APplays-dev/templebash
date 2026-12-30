//! What another terminal left in the environment does not reach the shell (BR-shell-15). This
//! program runs itself again with that environment, because a test cannot change its own.
#![cfg(unix)]

mod common;

use std::fs;
use std::process::Command;

use common::{Setup, Shell};

const INSIDE: &str = "TB_TEST_INSIDE_ANOTHER_TERMINAL";

// Bugs: a shell takes itself to run in kitty, tmux or VS Code; the user's settings for them are
// lost; zsh reads a terminal's shell integration in place of the user's files.
#[test]
fn the_shell_does_not_see_the_terminal_that_started_templebash() {
    if std::env::var_os(INSIDE).is_some() {
        inside();
        return;
    }
    let gone = [
        ("KITTY_WINDOW_ID", "1"),
        ("WEZTERM_PANE", "0"),
        ("GHOSTTY_RESOURCES_DIR", "/usr/share/ghostty"),
        ("VSCODE_INJECTION", "1"),
        ("ZELLIJ", "0"),
        ("VTE_VERSION", "7600"),
        ("TMUX", "/tmp/tmux-1/default,1,0"),
        ("STY", "1.pts"),
        ("TERMINFO", "/usr/lib/kitty/terminfo"),
    ];
    let kept = [
        ("STARSHIP_CONFIG", "/home/u/starship.toml"),
        ("KITTY_CONFIG_DIRECTORY", "/home/u/kitty"),
        ("WEZTERM_CONFIG_FILE", "/home/u/wezterm.lua"),
        ("ZELLIJ_CONFIG_DIR", "/home/u/zellij"),
        ("TMUX_TMPDIR", "/home/u/tmux"),
    ];
    let name = "the_shell_does_not_see_the_terminal_that_started_templebash";
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(INSIDE, "1")
        .envs(gone)
        .envs(kept)
        .env("TERM_PROGRAM_VERSION", "3.4")
        .env("ZDOTDIR", "/nowhere/kitty/shell-integration/zsh")
        .output()
        .unwrap();
    let shown = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{shown}");
    let env = shown.lines().filter_map(|l| l.strip_prefix("child:"));
    let env: std::collections::HashMap<_, _> = env.filter_map(|l| l.split_once('=')).collect();
    for (name, _) in gone {
        assert_eq!(env.get(name), None, "{name}");
    }
    for (name, value) in kept {
        assert_eq!(env.get(name), Some(&value), "{name}");
    }
    assert_eq!(env.get("ZDOTDIR"), None);
    assert_eq!(
        env.get("TERM_PROGRAM_VERSION"),
        Some(&env!("CARGO_PKG_VERSION"))
    );
    assert!(shown.contains("zshrc: the user's"), "{shown}");
}

/// Prints what a program and a zsh get from a view.
fn inside() {
    let mut zsh = Shell::start(Setup {
        program: "zsh",
        files: &[(".zshrc", "PS1='$ '\nmine=\"the user's\"\n")],
        inherit_zdotdir: true,
        ..Setup::default()
    });
    zsh.wait_empty_prompt();
    let file = zsh.path("env");
    zsh.run(&format!(
        "env > {}; print -r -- $mine > mine",
        file.display()
    ));
    for line in fs::read_to_string(&file).unwrap().lines() {
        println!("child:{line}");
    }
    let mine = fs::read_to_string(zsh.path("mine")).unwrap();
    println!("zshrc: {}", mine.trim_end());
}
