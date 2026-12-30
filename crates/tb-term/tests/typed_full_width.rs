//! The typed line after a prompt that fills the view's width exactly.
#![cfg(unix)]

mod common;

use common::{Setup, Shell};

#[track_caller]
fn typed(shell: &mut Shell, text: &str) {
    shell.wait(text, |s| {
        s.view.typed_line().is_some_and(|line| line.text == text)
    });
}

#[track_caller]
fn reads_after_a_full_prompt(program: &str, file: &str, start: &str) {
    let mut shell = Shell::start(Setup {
        program,
        files: &[(file, start)],
        cols: 40,
        rows: 10,
        ..Setup::default()
    });
    // The prompt ends where the next row starts, which is not an empty prompt to the view.
    typed(&mut shell, "");
    shell.type_text("echo");
    typed(&mut shell, "echo");
}

// Bug: the suggestions are asked for `$echo`, or ` echo`, and find nothing.
#[test]
fn bash_line_after_a_prompt_as_wide_as_the_view() {
    let start = format!("PS1='{}$ '\n", "x".repeat(38));
    reads_after_a_full_prompt("bash", ".bashrc", &start);
}

#[test]
fn zsh_line_after_a_prompt_as_wide_as_the_view() {
    let start = format!("PS1='{}$ '\n", "x".repeat(38));
    reads_after_a_full_prompt("zsh", ".zshrc", &start);
}
