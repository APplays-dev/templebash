//! The New Year template and its picture.

use std::collections::HashMap;

use tb_core::art;
use tb_core::builtin;
use tb_core::id::{ArtId, TemplateId};
use tb_core::start::{Screen, compose};
use tb_core::template::Field;

/// What an ordinary computer says of itself on New Year's night.
fn values() -> HashMap<Field, String> {
    [
        (Field::Greeting, "Late night, alex"),
        (Field::Date, "Friday 1 January 2027 · 00:00"),
        (Field::Host, "studio"),
        (Field::Os, "Arch Linux x86_64"),
        (Field::Kernel, "6.12.4-arch1-1"),
        (Field::Shell, "bash 5.2.37"),
        (Field::Cpu, "AMD Ryzen 7 5800X"),
        (Field::Gpu, "Radeon RX 6700 XT"),
        (Field::Memory, "6.2 / 31.3 GiB"),
        (Field::Disk, "212 / 931 GiB"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into()
}

/// BH-start-35, BH-start-05. Bugs: a size names a picture that is not there; the picture gives way
/// to a smaller one or a box lands on it, as when a narrow wide window wraps a value and the screen
/// grows too tall.
#[test]
fn the_picture_stands_whole_over_its_boxes_in_every_size() {
    let template = builtin::templates()
        .iter()
        .find(|t| t.id == TemplateId::new("new-year"))
        .expect("the New Year template");
    let values = values();
    // The window, the picture it has room for and the column the picture starts in.
    for (columns, rows, piece, left) in [
        (112, 34, "new-year", 0),
        (100, 34, "new-year", 0),
        (76, 34, "new-year-large", 0),
        (44, 26, "new-year-small", 4),
    ] {
        let screen = compose(&Screen {
            template,
            columns,
            rows,
            cell_width: 8.4,
            theme_art: &builtin::default_theme().art,
            own_art: &[],
            values: &values,
            time_ms: 0,
        });
        let shown: Vec<String> = screen
            .rows()
            .iter()
            .map(|row| row.iter().map(|cell| cell.ch).collect())
            .collect();
        let art = art::find(&ArtId::new(piece)).expect("a built-in piece");
        for (y, line) in art.lines.iter().enumerate() {
            let at: String = shown[y]
                .chars()
                .skip(left)
                .take(usize::from(art.columns))
                .collect();
            assert_eq!(&at, line, "{columns} columns, row {y}");
        }
        let all = shown.join("\n");
        for said in ["Late night, alex", "Arch Linux x86_64"] {
            assert!(all.contains(said), "{columns} columns: {said}\n{all}");
        }
        // The line before the prompt and the prompt.
        assert!(shown.len() + 2 <= usize::from(rows), "{columns} columns");
    }
}

/// BH-start-33. Bug: the first frame, which is all there is with motion off, catches the drones on
/// their way, so that the year or the words cannot be read.
#[test]
fn the_first_frame_holds_all_of_the_text() {
    for id in ["new-year", "new-year-large", "new-year-small"] {
        let art = art::find(&ArtId::new(id)).expect("a built-in piece");
        let lights = |lines: &[String]| {
            lines
                .iter()
                .flat_map(|l| l.chars())
                .filter(|&c| c == '●')
                .count()
        };
        let most = art.frames.iter().map(|f| lights(&f.lines)).max();
        assert!(lights(&art.lines) > 0, "{id}");
        assert!(Some(lights(&art.lines)) >= most, "{id}: not all of 2027");
    }
    let small = art::find(&ArtId::new("new-year-small")).expect("a built-in piece");
    let words = "M A K E.  B R E A K.  S H I P.";
    assert!(small.lines.iter().any(|line| line.contains(words)));
}
