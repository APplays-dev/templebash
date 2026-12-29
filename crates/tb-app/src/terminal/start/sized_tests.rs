use std::collections::HashMap;
use std::path::Path;

use tb_core::geom::GridSize;
use tb_core::settings::Settings;
use tb_core::template::{Arrangement, BoxLine, LineValue, Piece, PieceKind, TextBox};

use super::composer;

/// Bug: in a view too low for everything, the art and boxes were taken out of the wide size only,
/// so an own size stayed too tall.
#[test]
fn a_low_view_leaves_pieces_out_of_an_own_size() {
    let mut settings = Settings::default();
    let mut template = settings.find_template(&settings.template).unwrap().clone();
    template.id = tb_core::id::TemplateId::new("sized");
    let text = |id: &str, text: &str, y| Piece {
        id: tb_core::id::PieceId::new(id),
        visible: true,
        x: 0,
        y,
        width: 44,
        height: 0,
        kind: PieceKind::Text(TextBox {
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text(text.into()),
            }],
            ..TextBox::default()
        }),
    };
    template.small = Some(Arrangement {
        layout: template.layout,
        pieces: vec![text("top", "kept", 0), text("low", "dropped", 8)],
    });
    settings.template = template.id.clone();
    settings.own_templates.push(template);

    let size = GridSize::new(44, 4);
    let shown = composer(&settings, size, Path::new("sh"), &mut HashMap::new())(size);
    let shown = String::from_utf8(shown).unwrap();
    assert!(
        shown.contains("kept") && !shown.contains("dropped"),
        "{shown:?}"
    );
}
