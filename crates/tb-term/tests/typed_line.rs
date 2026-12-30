//! The typed line as real shells draw it.
#![cfg(unix)]

mod common;

use common::{Setup, Shell, plain};
use tb_core::geom::{CellPos, GridSize};
use tb_core::input::{Key, Modifiers};

#[track_caller]
fn typed(shell: &mut Shell, text: &str) {
    shell.wait(text, |s| {
        s.view.typed_line().is_some_and(|line| line.text == text)
    });
}

/// A wide character, a wrap, a right prompt and a new size.
#[track_caller]
fn reads_the_line(program: &str, right_prompt: &str) {
    let (file, prompt) = plain(program);
    let start = format!("{prompt}{right_prompt}\n");
    let mut shell = Shell::start(Setup {
        program,
        files: &[(file, &start)],
        cols: 40,
        rows: 10,
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    assert_eq!(shell.view.typed_line().unwrap().text, "");

    let short = "echo 漢字 ";
    shell.type_text(short);
    typed(&mut shell, short);
    let line = shell.view.typed_line().unwrap();
    assert_eq!(line.cursor, short.len());
    assert!(!line.cells_after, "{:#?}", shell.screen());
    assert_eq!(line.start, CellPos::new(2, 0));

    let long = format!("{short}{}", "abcdefghij".repeat(5));
    shell.type_text(&long[short.len()..]);
    typed(&mut shell, &long);

    shell.view.resize(GridSize::new(30, 10)).unwrap();
    typed(&mut shell, &long);
    shell.view.resize(GridSize::new(60, 10)).unwrap();
    typed(&mut shell, &long);

    shell.key(Key::Left, Modifiers::empty(), None);
    typed(&mut shell, &long[..long.len() - 1]);
    assert!(shell.view.typed_line().unwrap().cells_after);
    shell.key(Key::Right, Modifiers::empty(), None);
    typed(&mut shell, &long);
    shell.enter();
    shell.wait_empty_prompt();
    typed(&mut shell, "");
}

// Bugs: suggestions for a line with a right prompt in it, with cells of wide characters as spaces,
// or for nothing once the line wraps or the window changes size.
#[test]
fn bash_typed_line_is_read() {
    reads_the_line("bash", "");
}

#[test]
fn zsh_typed_line_is_read() {
    reads_the_line("zsh", "RPROMPT='right'");
}

#[test]
fn fish_typed_line_is_read() {
    reads_the_line("fish", "function fish_right_prompt; echo right; end");
}

// Bug (issue 119): with a full scrollback the start of a line that scrolls is not moved up, so the
// line is lost and `/` in the column where it began opens the menu.
#[test]
fn a_full_scrollback_keeps_the_start_of_a_line_that_scrolls() {
    let mut shell = Shell::start(Setup {
        files: &[plain("bash")],
        cols: 40,
        rows: 10,
        scrollback: 50,
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell.run("seq 100");
    assert_eq!(shell.view.typed_line().unwrap().start, CellPos::new(2, 9));

    // 38 fill the first row, so that the cursor is then in the column where the line began.
    let long = "x".repeat(40);
    shell.type_text(&long);
    typed(&mut shell, &long);
    assert_eq!(shell.view.typed_line().unwrap().start, CellPos::new(2, 8));
    assert!(!shell.view.at_empty_prompt());
}
