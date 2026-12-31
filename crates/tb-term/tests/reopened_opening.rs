//! Another block chosen for a view that has run commands (BH-set-08, BR-start-16).

// Rows never move on Windows, and the bash of macOS cannot say when a command starts.
#![cfg(target_os = "linux")]

mod common;

use common::{Setup, Shell, plain};
use tb_term::Space;

/// A block of `tall` rows that differs each time it is composed.
fn block(name: &'static str, tall: u16) -> impl FnMut(Space) -> Vec<u8> + Send {
    let mut frame = 0;
    move |space| {
        frame += 1;
        let rows = 0..tall.min(space.rows);
        let rows = rows.map(|row| format!("{name} {row} {frame}\r\n"));
        rows.collect::<String>().into_bytes()
    }
}

/// Bash at its first prompt, under a block A of 5 rows.
fn bash() -> Shell {
    let full = "printf '\\033[?1049hfull'; read -r line; printf '\\033[?1049l'\n";
    let mut shell = Shell::start(Setup {
        files: &[plain("bash"), ("full", full)],
        ..Setup::default()
    });
    shell.view.open_with(block("A", 5));
    shell.wait_empty_prompt();
    shell
}

// Bugs: a choice made while the block is out of view changes the output or the scroll position, or
// the next frame of moving art draws the new block over the old one in the scrollback.
#[test]
fn a_block_out_of_view_stays_as_it_is() {
    let mut shell = bash();
    shell.run("seq 60");
    let bottom = shell.view.snapshot();
    shell.view.scroll(1000);
    let top = shell.view.snapshot();

    shell.view.reopen_with(block("B", 5));
    assert_eq!(shell.view.play_opening(), None);
    assert!(shell.view.snapshot() == top, "{:#?}", shell.screen());
    shell.view.scroll_to_bottom();
    assert!(shell.view.snapshot() == bottom, "{:#?}", shell.screen());
}

// Bugs: the block is drawn over a full-screen program; after it the old block stays, or output is
// lost, doubled or swapped.
#[test]
fn a_block_chosen_under_a_full_screen_program_shows_at_the_next_prompt() {
    let mut shell = bash();
    shell.run("seq 3");
    shell.type_text("sh ./full");
    shell.enter();
    shell.wait_row("full");
    let full = shell.view.snapshot();

    shell.view.reopen_with(block("B", 7));
    assert!(shell.view.snapshot() == full, "{:#?}", shell.screen());

    shell.enter();
    shell.wait("new block", |s| s.screen()[0].starts_with("B 0"));
    let screen = shell.screen();
    assert!(screen[6].starts_with("B 6"), "{screen:#?}");
    assert_eq!(
        screen[7..].join("\n").trim_end(),
        "$ seq 3\n1\n2\n3\n$ sh ./full\n$"
    );
}
