//! Tests of the open start screen while the settings change.

use super::*;
use tb_core::id::TemplateId;
use tb_core::settings::Settings;

fn settings(template: &str) -> Settings {
    Settings {
        template: TemplateId::new(template),
        ..Settings::default()
    }
}

// Bugs: a template chosen in Settings leaves the open start screen as it was until the next window
// (BH-set-08); drawing it again drops the line being typed; turning it off wipes it.
#[cfg(unix)]
#[test]
fn a_template_chosen_in_settings_shows_on_the_open_start_screen() {
    let mut window = Window::open();
    window.terminal.resize(GridSize::new(112, 40));
    let boxes = settings("sym-boxes");
    window.terminal.show_start_screen(&boxes);
    for c in "echo half".chars() {
        window.press(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
    }
    window.shows("echo half");
    assert!(
        window.view_text().contains("Software"),
        "{}",
        window.screen()
    );

    let mut chosen = settings("side-left");
    window.terminal.follow_start_screen(&chosen);
    let seen = window.view_text();
    assert!(!seen.contains("Software"), "{seen}");
    assert!(seen.contains("templebash"), "{seen}");
    assert_eq!(seen.matches("echo half").count(), 1, "{seen}");

    chosen.start_screen = false;
    window.terminal.follow_start_screen(&chosen);
    assert_eq!(window.view_text(), seen);
}
