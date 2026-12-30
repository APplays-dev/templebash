//! The next frame of a block that a view opened with, drawn where it stands.

#![cfg(unix)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tb_core::color::Rgb;
use tb_core::geom::GridSize;
use tb_core::grid::CellColor;
use tb_core::id::ViewId;
use tb_term::{ShellCommand, View, ViewOptions};

const COLUMNS: u16 = 12;

/// A view that opened with two rows, the first of which names the frame.
fn open(frame: &Arc<AtomicU64>) -> View {
    let options = ViewOptions {
        command: ShellCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "sleep 5".into()],
            env: Vec::new(),
            cwd: None,
        },
        size: GridSize::new(COLUMNS, 5),
        scrollback_lines: 100,
    };
    let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).expect("a shell");
    let frame = Arc::clone(frame);
    view.open_with(move |_| {
        let frame = frame.load(Ordering::Relaxed);
        format!("\x1b[38;2;1;2;3mframe {frame}\x1b[0m\r\nart\r\n").into_bytes()
    });
    view
}

fn rows(view: &View) -> Vec<String> {
    let grid = view.snapshot();
    let rows = grid.cells().chunks(usize::from(COLUMNS));
    let text = |row: &[tb_core::grid::Cell]| row.iter().map(|c| c.ch).collect::<String>();
    rows.map(|row| text(row).trim_end().to_owned()).collect()
}

/// Bugs: a frame pushes the prompt down, loses the line being typed or comes back in the old
/// theme's colours; art that a command wrote over, cleared or scrolled away is drawn again.
#[test]
fn a_frame_is_drawn_in_place_and_only_while_the_block_is_there() {
    let frame = Arc::new(AtomicU64::new(1));
    let mut view = open(&frame);
    view.feed_output(b"$ typed");
    assert_eq!(view.play_opening(), Some(false));

    let (old, new) = (Rgb { r: 1, g: 2, b: 3 }, Rgb { r: 9, g: 8, b: 7 });
    view.recolor_opening(&[(old, new)]);
    frame.store(2, Ordering::Relaxed);
    assert_eq!(view.play_opening(), Some(true));
    view.feed_output(b"!");
    assert_eq!(rows(&view), ["frame 2", "art", "$ typed!", "", ""]);
    let first = view.snapshot().cells()[0].clone();
    assert_eq!(first.fg, CellColor::Rgb(new));
    // Else the first cell of a row of blocks is drawn from the font, unlike the ones beside it.
    assert_eq!(first.combining, None);

    // A full-screen program has the view for itself.
    view.feed_output(b"\x1b[?1049h");
    frame.store(3, Ordering::Relaxed);
    assert_eq!(view.play_opening(), None);
    view.feed_output(b"\x1b[?1049l");
    assert_eq!(view.play_opening(), Some(true));

    view.feed_output(b"\r\n1\r\n2\r\n3\r\n4\r\n5");
    frame.store(4, Ordering::Relaxed);
    assert_eq!(view.play_opening(), None, "it is scrolled out of sight");

    let mut view = open(&frame);
    view.feed_output(b"\x1b[1;1Hvim");
    frame.store(5, Ordering::Relaxed);
    assert_eq!(view.play_opening(), None, "something wrote over it");
    assert_eq!(rows(&view)[0], "vimme 4");
}
