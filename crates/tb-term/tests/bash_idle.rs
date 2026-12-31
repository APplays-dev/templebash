//! A bash that lost the marks while it ran a command.
// The bash 3.2 of macOS never turns bracketed paste on, which is the sign that it reads a line.
#![cfg(target_os = "linux")]

mod common;

use common::{Setup, Shell};

// Bug: the mark for "a command runs" stays the last one, so an idle shell is reported as busy:
// closing it asks, and the `/` menu stays shut (issue 141).
#[test]
fn a_shell_that_lost_the_marks_is_not_busy_at_its_prompt() {
    for line in ["source ~/.bashrc", "exec bash"] {
        let mut shell = Shell::start(Setup {
            // Unset first: where the system's files make it an array, an assignment keeps our hooks.
            files: &[(
                ".bashrc",
                "PS1='$ '\nunset PROMPT_COMMAND\nPROMPT_COMMAND='true'\n",
            )],
            ..Setup::default()
        });
        shell.wait_empty_prompt();
        shell.type_text(line);
        shell.wait_row(&format!("$ {line}"));
        shell.enter();
        shell.wait(&format!("idle prompt after {line}"), |s| {
            s.screen()[1] == "$" && !s.view.is_busy()
        });
    }
}
