//! The shell that the start screen of the first view names.

use super::*;
use tb_core::id::TemplateId;
use tb_core::settings::Settings;

// Bug: a shell picked in Settings is named by the start screen drawn again, although the first view
// still runs the old one.
#[cfg(unix)]
#[test]
fn a_start_screen_drawn_again_names_the_shell_its_view_runs() {
    let mut window = Window::open();
    window.terminal.resize(GridSize::new(112, 40));
    let mut settings = Settings {
        start_screen: false,
        template: TemplateId::new("sym-boxes"),
        ..Settings::default()
    };
    window.terminal.show_start_screen(&settings);

    let mut picked = window.terminal.spawner.command.clone();
    picked.program = "/nonexistent/tb-picked".into();
    window.terminal.set_shell(picked);
    settings.start_screen = true;
    window.terminal.redraw_start_screen(&settings);

    let seen = window.view_text();
    let named = seen.lines().find(|row| row.contains("Shell"));
    assert!(named.is_some_and(|row| row.contains(" sh ")), "{seen}");
}
