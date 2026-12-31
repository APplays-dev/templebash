//! The command that Enter runs when the cursor was moved back into the line.
#![cfg(unix)]

mod common;

use common::{Setup, Shell, plain};
use tb_core::input::{Key, Modifiers};

/// Types `command` at a bash prompt, moves to its start and returns what would be remembered.
#[track_caller]
fn from_the_start(prompt: &str, cols: u16, command: &str) -> Option<String> {
    let rc = format!("{prompt}\n");
    let mut shell = Shell::start(Setup {
        files: &[(".bashrc", &rc)],
        cols,
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell.type_text(command);
    shell.wait(command, |s| {
        s.view.typed_line().is_some_and(|line| line.text == command)
    });
    shell.key(Key::Home, Modifiers::empty(), None);
    shell.wait("the cursor at the start", |s| {
        s.view.typed_line().is_some_and(|line| line.text.is_empty())
    });
    shell.view.line_to_run()
}

// Bug (issue 178): two blanks in a command are taken for the gap before a right prompt, and the
// command is remembered cut off.
#[test]
fn a_command_with_two_blanks_is_remembered_whole() {
    let command = ": zulu \"a  b\" end";
    let got = from_the_start(plain("bash").1, 80, command);
    assert_eq!(got.as_deref(), Some(command));
}

// Bug: with a right prompt, what it says is remembered as part of the command.
#[test]
fn a_right_prompt_is_not_part_of_the_command() {
    let command = ": zulu \"a  b\" end";
    // Draws `12  ok` against the right edge and comes back.
    let prompt = "PS1='\\[\\e7\\e[75G12  ok\\e8\\]$ '";
    let got = from_the_start(prompt, 80, command);
    assert_eq!(got.as_deref(), Some(command));
}

// Bug (issue 178): a command that reaches the right edge is cut at its two blanks, as nothing tells
// that the end of it is no right prompt.
#[test]
fn a_command_up_to_the_right_edge_is_not_cut_off() {
    let got = from_the_start(plain("bash").1, 20, ": zulu \"a  b\" end");
    assert!(
        got.as_deref().is_none_or(|got| got.ends_with("end")),
        "{got:?}"
    );
}
