//! What a selection made with the mouse copies.
#![cfg(unix)]

mod common;

use common::Shell;
use tb_core::geom::CellPos;
use tb_core::input::{CellSide, Modifiers, MouseButton, MouseEvent, MouseKind};

/// A shell's view with `text` alone on its screen.
fn showing(text: &str) -> Shell {
    let mut shell = Shell::plain("bash");
    shell
        .view
        .feed_output(format!("\x1b[2J\x1b[H{text}").as_bytes());
    shell
}

/// Presses on the left half of column `from`, releases at column `to` and returns the copy.
fn drag(shell: &mut Shell, row: u16, from: u16, to: u16, side: CellSide) -> Option<String> {
    let left = MouseButton::Left;
    for (kind, col, side) in [
        (MouseKind::Press(left), from, CellSide::Left),
        (MouseKind::Release(left), to, side),
    ] {
        let event = MouseEvent {
            kind,
            pos: CellPos::new(col, row),
            side,
            mods: Modifiers::empty(),
            clicks: 1,
        };
        shell.view.send_mouse(&event).unwrap();
    }
    shell.view.selection_text()
}

// Bug (issue 108): a selection that ends on the cell a wide character left empty when it wrapped
// copies a character of the row above too.
#[test]
fn a_selection_up_to_a_wrapped_wide_character_copies_only_itself() {
    let mut shell = showing(&format!("Q\r\n{}日本", "a".repeat(79)));
    let text = drag(&mut shell, 1, 70, 79, CellSide::Right);
    assert_eq!(text.as_deref(), Some("aaaaaaaaa"));
}

// Bug (issue 111): a drag past the right edge leaves out the last character when the pointer is in
// the left half of its cell there.
#[test]
fn a_drag_past_the_right_edge_takes_the_last_character() {
    let mut shell = showing(&format!("{}Z", "x".repeat(79)));
    let text = drag(&mut shell, 0, 70, 80, CellSide::Left);
    assert_eq!(text.as_deref(), Some("xxxxxxxxxZ"));
}
