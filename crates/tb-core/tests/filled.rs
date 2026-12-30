//! The filled templates in a common window.

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::id::TemplateId;
use tb_core::start::{Canvas, Screen, compose};
use tb_core::template::Field;

/// BH-start-26, BR-start-03. Bug: a filled template is a row taller than the view has room for, so
/// that its large picture silently gives way to the small one.
#[test]
fn a_filled_template_keeps_its_large_picture_in_a_common_window() {
    // What a usual Linux machine says.
    let values: HashMap<Field, String> = [
        (Field::Greeting, "Good afternoon, someone"),
        (Field::User, "someone"),
        (Field::Host, "workstation"),
        (Field::Os, "Ubuntu 24.04.4 LTS x86_64"),
        (Field::Kernel, "6.8.0-45-generic"),
        (Field::Shell, "bash 5.2"),
        (
            Field::Cpu,
            "AMD Ryzen 7 7840U w/ Radeon 780M Graphics, 16 cores",
        ),
        (
            Field::Gpu,
            "Advanced Micro Devices, Inc. [AMD/ATI] Phoenix1",
        ),
        (Field::Memory, "7.2 / 31.2 GiB (23%)"),
        (Field::Disk, "214 / 931 GiB (23%)"),
        (Field::Uptime, "12 days, 23 hours"),
        (Field::Load, "0.52 0.48 0.40"),
        (Field::Processes, "412"),
        (Field::TerminalSize, "112×36"),
        (Field::ThemeName, "Midnight"),
        (Field::Date, "Wednesday 30 September 2026 · 14:05"),
        (Field::Tip, "Type / for commands"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into();
    for id in ["panorama", "control-room", "magazine", "gallery"] {
        let wanted = TemplateId::new(id);
        let template = builtin::templates().iter().find(|t| t.id == wanted);
        let draw = |columns, rows| -> Canvas {
            compose(&Screen {
                template: template.expect(id),
                columns,
                rows,
                cell_width: 8.4,
                theme_art: &builtin::default_theme().art,
                own_art: &[],
                values: &values,
                time_ms: 0,
            })
        };
        for columns in [76, 112] {
            // In a view of any height nothing gives way.
            assert_eq!(draw(columns, 36), draw(columns, 200), "{id} {columns}");
        }
    }
}
