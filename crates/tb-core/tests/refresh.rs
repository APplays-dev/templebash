//! A value that changes on a start screen already drawn (BR-start-38).

use std::collections::HashMap;

use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::start::{self, Canvas, Screen};
use tb_core::template::{
    BoxLine, Field, Layout, LineValue, Piece, PieceKind, Template, TextAlign, TextBox,
};

fn screen(align: TextAlign, laid: &str, now: &str) -> Vec<String> {
    let line = |label: &str, value| BoxLine {
        label: label.into(),
        value,
    };
    let text = TextBox {
        align,
        lines: vec![
            line("Memory", LineValue::Field(Field::Memory)),
            line("Below", LineValue::Text("stays".into())),
        ],
        ..TextBox::default()
    };
    let piece = Piece {
        id: PieceId::new("box"),
        visible: true,
        x: 0,
        y: 0,
        width: 20,
        height: 0,
        kind: PieceKind::Text(text),
    };
    let layout = Layout {
        stack_when_small: false,
        ..Layout::default()
    };
    let template = Template::new(TemplateId::new("t"), "t", layout, vec![piece]);
    let values = |value: &str| HashMap::from([(Field::Memory, value.to_owned())]);
    let (laid, now) = (values(laid), values(now));
    let theme_art = ArtId::new("midnight-moon");
    let screen = Screen {
        template: &template,
        columns: 112,
        rows: 40,
        cell_width: 8.4,
        theme_art: &theme_art,
        own_art: &[],
        values: &now,
        time_ms: 0,
    };
    rows(&start::compose_in_place(&screen, &laid))
}

fn rows(canvas: &Canvas) -> Vec<String> {
    let rows = canvas.rows().iter();
    rows.map(|row| {
        row.iter()
            .map(|c| c.ch)
            .collect::<String>()
            .trim_end()
            .to_owned()
    })
    .collect()
}

/// Bugs: a longer value wraps and pushes the rows below down; a shorter one lets them move up.
#[test]
fn a_changed_value_moves_no_row() {
    let longer = screen(TextAlign::Left, "9 GiB", "1000000 of 2000000 GiB");
    assert_eq!(longer, ["Memory 1000000 of…", "Below  stays"]);
    let shorter = screen(TextAlign::Left, "1000000 of 2000000 GiB", "9 GiB");
    assert_eq!(shorter.len(), 3, "{shorter:?}");
    assert_eq!(shorter[2], "Below  stays", "{shorter:?}");
}

/// Bug: in a right-aligned box a longer value shifts every label sideways.
#[test]
fn a_changed_value_moves_no_label() {
    let shown = screen(TextAlign::Right, "9 GiB", "12 GiB");
    assert_eq!(shown, ["        Memory 12 G…", "        Below  stays"]);
}
