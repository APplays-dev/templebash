//! The Window section in a narrow window.

use tb_core::settings::Settings;
use tb_settings::egui::{self, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Section, SettingsUi};

// Bug: a slider that does not give way makes every box wider than the view, and their right
// borders are off the window.
#[test]
fn the_window_section_fits_340_pixels() {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Window);
    let mut nodes = Vec::new();
    // The first frames measure.
    for time in 0..5 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(340.0, 560.0))),
            time: Some(f64::from(time)),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |root| {
            ui.show(root, &Settings::default(), History::default());
        });
        output.textures_delta.clear();
        nodes = output.platform_output.accesskit_update.unwrap().nodes;
    }
    let controls: Vec<_> = nodes
        .iter()
        .filter(|(_, node)| {
            use egui::accesskit::Role;
            matches!(node.role(), Role::SpinButton | Role::Slider)
        })
        .filter_map(|(_, node)| node.bounds())
        .collect();
    assert!(!controls.is_empty());
    for bounds in controls {
        // The box's padding, its border and the scroll bar stand to the right.
        assert!(bounds.x1 <= 310.0, "{bounds:?}");
    }
}
