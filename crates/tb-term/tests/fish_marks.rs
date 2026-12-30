//! What a real fish gets from templebash.
#![cfg(unix)]

mod common;

use common::{Setup, Shell};

/// Autoloaded, as `funcsave` leaves it. It ends with a line break, which fish does not show.
const PROMPT: &str = "function fish_prompt\n    echo \"[$pipestatus]\"\n    echo '$ '\nend\n";

// Bugs: a fish that marks nothing, as fish 3 or with `no-mark-prompt`, gets no `/` menu and no
// folder; the user's prompt loses its status, gains a line, or is lost when redefined; the start
// screen goes with the first prompt.
#[test]
fn a_fish_without_marks_of_its_own_gets_them_and_keeps_its_prompt() {
    let mut shell = Shell::start(Setup {
        program: "fish",
        files: &[
            (".config/fish/functions/fish_prompt.fish", PROMPT),
            (".config/fish/config.fish", "set -g fish_greeting\n"),
            ("sub/x", ""),
        ],
        env: &[("fish_features", "no-mark-prompt")],
        ..Setup::default()
    });
    shell.view.open_with(|_| b"BLOCK\r\n".to_vec());
    shell.wait_empty_prompt();
    assert_eq!(shell.screen()[..3], ["BLOCK", "[0]", "$"]);
    assert!(shell.view.has_opening());

    shell.run("false | true");
    assert_eq!(
        shell.screen()[..5],
        ["BLOCK", "[0]", "$ false | true", "[1 0]", "$"]
    );

    shell.run("cd sub");
    let sub = shell.path("sub").canonicalize().unwrap();
    assert_eq!(shell.view.cwd(), Some(sub.as_path()));

    shell.run("function fish_prompt; echo -n \"$status new> \"; end");
    shell.run("false");
    shell.wait_row("1 new>");
    assert!(!shell.view.is_busy());
}
