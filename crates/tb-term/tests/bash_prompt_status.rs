//! What the user's `PROMPT_COMMAND` and traps learn about the last command line in bash.
#![cfg(unix)]

mod common;

use common::{Setup, Shell};

/// Without the `PROMPT_COMMAND` of the system's files: bash itself keeps `PIPESTATUS` between the
/// elements of an array, and some systems make it one.
fn bash(bashrc: &str) -> Shell {
    let bashrc = format!("unset PROMPT_COMMAND\n{bashrc}");
    let mut shell = Shell::start(Setup {
        files: &[(".bashrc", &bashrc)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell
}

// Bug: a prompt that shows the status of each part of a pipe gets one value, which hides a failure
// inside the pipe (issue 143).
#[test]
fn prompt_command_sees_the_status_of_each_part_of_a_pipe() {
    let mut shell =
        bash("PS1='$ '\nPROMPT_COMMAND='st=\"${PIPESTATUS[*]} is $?\"; echo \"pipe: $st\"'\n");
    for (line, shown) in [
        ("true | false | true", "pipe: 0 1 0 is 0"),
        ("false | true | false", "pipe: 1 0 1 is 1"),
        ("(exit 3)", "pipe: 3 is 3"),
        // `!` turns the status round and not the parts.
        ("! false | true", "pipe: 1 0 is 1"),
    ] {
        shell.run(line);
        shell.wait_row(shown);
    }
}
