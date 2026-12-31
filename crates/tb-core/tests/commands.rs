//! A text line that shows what a command of the user prints (BH-start-39, BR-start-40).

use std::collections::HashMap;

use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::start::{self, Canvas, CommandValues, Screen};
use tb_core::template::{BoxLine, Layout, LineValue, Piece, PieceKind, Template, TextBox};

/// The rows of a box with one command line, between two text lines.
fn screen(commands: &CommandValues) -> Vec<String> {
    let line = |value| BoxLine {
        label: String::new(),
        value,
    };
    let text = TextBox {
        lines: vec![
            line(LineValue::Text("above".into())),
            line(LineValue::Command("date +%A".into())),
            line(LineValue::Text("below".into())),
        ],
        ..TextBox::default()
    };
    let piece = Piece {
        id: PieceId::new("box"),
        visible: true,
        x: 0,
        y: 0,
        width: 30,
        height: 0,
        kind: PieceKind::Text(text),
    };
    let layout = Layout {
        stack_when_small: false,
        ..Layout::default()
    };
    let template = Template::new(TemplateId::new("t"), "t", layout, vec![piece]);
    let theme_art = ArtId::new("midnight-moon");
    let values = HashMap::new();
    let screen = Screen {
        template: &template,
        columns: 112,
        rows: 40,
        cell_width: 8.4,
        theme_art: &theme_art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    };
    rows(&start::compose_with(&screen, commands))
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

fn printed(output: Option<&str>) -> CommandValues {
    HashMap::from([("date +%A".to_owned(), output.map(str::to_owned))])
}

/// Bugs: a command that was not allowed leaves no trace; a value of one command shows for one
/// that differs from it by one character.
#[test]
fn a_command_without_a_value_of_its_own_says_it_is_not_allowed() {
    let other = HashMap::from([("date +%a".to_owned(), Some("Fri".to_owned()))]);
    for commands in [CommandValues::new(), other] {
        assert_eq!(screen(&commands), ["above", "command not allowed", "below"]);
    }
}

/// Bugs: more than the first line is shown; a printed escape reaches the terminal.
#[test]
fn a_command_shows_its_first_line_as_plain_text() {
    let shown = screen(&printed(Some("Fri\u{1b}day\r\nsecond")));
    assert_eq!(shown, ["above", "Friday", "below"]);
    assert_eq!(screen(&printed(None)), ["above", "below"]);
}
