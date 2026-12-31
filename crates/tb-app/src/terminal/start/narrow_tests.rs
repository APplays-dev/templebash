use std::collections::HashMap;
use std::path::Path;

use tb_core::geom::GridSize;
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{BoxLine, LineStyle, LineValue, Piece, PieceKind, Template, TextBox};

use super::composer;

/// BH-start-44. Bug: the limit in Settings is kept but the open start screen is drawn with the
/// default one.
#[test]
fn the_start_screen_uses_the_set_narrowest_box() {
    let boxed = |id: &str, x| Piece {
        id: PieceId::new(id),
        visible: true,
        x,
        y: 0,
        width: 36,
        height: 0,
        kind: PieceKind::Text(TextBox {
            border: LineStyle::Thin,
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text(id.into()),
            }],
            ..TextBox::default()
        }),
    };
    let mut settings = Settings::default();
    let layout = settings.find_template(&settings.template).unwrap().layout;
    let pieces = vec![boxed("one", 0), boxed("two", 38), boxed("six", 76)];
    let template = Template::new(TemplateId::new("three"), "Three", layout, pieces);
    settings.template = template.id.clone();
    settings.own_templates.push(template);

    // Each box gets 23 columns of 72.
    let size = GridSize::new(72, 30);
    let rows = |settings: &Settings| {
        let shown = composer(settings, size, Path::new("sh"), &mut HashMap::new())(size);
        String::from_utf8(shown).unwrap().lines().count()
    };
    let default = rows(&settings);
    settings.narrowest_box = 20;
    assert!(rows(&settings) < default, "{default}");
}
