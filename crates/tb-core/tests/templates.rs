//! The built-in templates at the three sizes' design widths.

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::geom::CellPos;
use tb_core::layout;
use tb_core::start::{Screen, compose};
use tb_core::template::{Field, LayoutMode, PieceKind, SizeClass};

/// BH-start-17. Bugs: a hand-made size is too tight, so that the arranging pushes a box out of its
/// place, a value wraps, or a piece is wider than the window.
#[test]
fn every_own_size_stands_as_it_was_placed_at_its_design_width() {
    let values: HashMap<Field, String> = [
        (Field::App, "0.6.0"),
        (Field::Os, "Arch Linux x86_64"),
        (Field::Shell, "bash 5.2.26"),
        (Field::TerminalSize, "112×35"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into();
    for template in builtin::templates() {
        for size in [SizeClass::Medium, SizeClass::Small] {
            let own = template.at(size);
            let at = format!("{} {size:?}", template.name);
            assert!(!own.automatic, "{at}");
            let columns = own.design_columns;
            let placed = layout::arrange(template, columns);
            for piece in own.pieces {
                let found = placed.iter().find(|p| p.piece == piece.id).unwrap();
                let rect = found.rect;
                assert!(rect.origin.col + rect.size.cols <= columns, "{at} {rect:?}");
                let text = matches!(piece.kind, PieceKind::Text(_));
                if text && own.layout.mode != LayoutMode::Stacked {
                    assert_eq!(rect.origin, CellPos::new(piece.x, piece.y), "{at}");
                }
            }
            // A value that wraps makes the screen taller than the same with no values to wrap.
            let rows = |values| {
                let screen = Screen {
                    template,
                    columns,
                    rows: 200,
                    cell_width: 8.4,
                    theme_art: &builtin::default_theme().art,
                    own_art: &[],
                    values,
                    time_ms: 0,
                };
                compose(&screen).rows().len()
            };
            let short = values.keys().map(|&f| (f, "x".to_owned())).collect();
            assert_eq!(rows(&values), rows(&short), "{at}");
        }
    }
}
