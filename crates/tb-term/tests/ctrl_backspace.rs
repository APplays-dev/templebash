//! Ctrl+Backspace in real shells (BH-term-17).
#![cfg(unix)]

mod common;

use common::{Setup, Shell, plain};
use tb_core::input::{Key, Modifiers};

#[track_caller]
fn deletes_the_last_word(program: &str, extra: &str) {
    let (file, prompt) = plain(program);
    let start = format!("{prompt}{extra}\n");
    let mut shell = Shell::start(Setup {
        program,
        files: &[(file, &start)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell.type_text("echo one two three");
    shell.wait_row("$ echo one two three");
    shell.key(Key::Backspace, Modifiers::CTRL, None);
    shell.enter();
    shell.wait_row("one two");
}

// Bug: Ctrl+Backspace deletes one character in bash, zsh or fish.
#[test]
fn bash_deletes_the_previous_word() {
    deletes_the_last_word("bash", "");
}

#[test]
fn zsh_deletes_the_previous_word() {
    deletes_the_last_word("zsh", "bindkey -e");
}

#[test]
fn fish_deletes_the_previous_word() {
    deletes_the_last_word("fish", "");
}

// Bug: in vi mode, which zsh takes from `$EDITOR`, the key leaves insert mode and deletes nothing.
#[test]
fn bash_in_vi_mode_deletes_the_previous_word() {
    deletes_the_last_word("bash", "set -o vi");
}

#[test]
fn zsh_in_vi_mode_deletes_the_previous_word() {
    deletes_the_last_word("zsh", "bindkey -v");
}
