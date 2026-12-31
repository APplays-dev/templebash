//! Tests of the open start screen while the settings change. Rows never move on Windows.

#![cfg(unix)]

use super::*;
use tb_core::geom::CellPos;
use tb_core::grid::CellColor;
use tb_core::id::TemplateId;
use tb_core::input::{CellSide, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::Settings;

fn settings(template: &str) -> Settings {
    Settings {
        template: TemplateId::new(template),
        ..Settings::default()
    }
}

// Bugs: a template chosen in Settings leaves the open start screen as it was until the next window
// (BH-set-08); drawing it again drops the line being typed; turning it off wipes it.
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

// Bugs: another theme wipes the open start screen once it is turned off, or leaves it in the old
// colours; turned on again, it keeps the art of the old theme.
#[test]
fn a_start_screen_turned_off_outlives_another_theme() {
    let opened = |settings: &Settings| {
        let mut window = Window::open();
        window.terminal.resize(GridSize::new(112, 40));
        window.terminal.show_start_screen(settings);
        window
    };
    let themes = tb_core::builtin::themes();
    let mut chosen = settings("side-left");
    chosen.theme = themes[1].id.clone();
    let mut window = opened(&chosen);
    let first = window.view_text();

    chosen.start_screen = false;
    window.terminal.follow_start_screen(&chosen);
    chosen.theme = themes[4].id.clone();
    window.terminal.follow_start_screen(&chosen);
    assert_eq!(window.view_text(), first);
    let grid = window.terminal.view().expect("a view").snapshot();
    let faint = CellColor::Rgb(themes[4].colors.faint);
    assert!(grid.cells().iter().any(|c| c.fg == faint));

    chosen.start_screen = true;
    window.terminal.follow_start_screen(&chosen);
    let fresh = opened(&chosen).view_text();
    assert_ne!(fresh, first);
    assert_eq!(window.view_text(), fresh);
}

// Bug: a change that the open start screen does not show, such as another name for its template,
// drops the selection.
#[test]
fn a_change_that_does_not_show_keeps_the_selection() {
    let mut chosen = settings("side-left");
    let mut own = chosen.find_template(&chosen.template).unwrap().clone();
    own.id = TemplateId::new("mine");
    chosen.template = own.id.clone();
    chosen.own_templates = vec![own];
    let mut window = Window::open();
    window.terminal.resize(GridSize::new(112, 40));
    window.terminal.show_start_screen(&chosen);

    let seen = window.view_text();
    let mut rows = seen.lines().zip(0..);
    let found = rows.find_map(|(text, row)| Some((text.find("templebash")?, row)));
    let (col, row) = found.expect("the name of the app");
    let view = window.terminal.view_mut().expect("a view");
    let double_click = MouseEvent {
        kind: MouseKind::Press(MouseButton::Left),
        pos: CellPos::new(col as u16, row),
        side: CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 2,
    };
    view.send_mouse(&double_click).unwrap();
    assert_eq!(view.selection_text().as_deref(), Some("templebash"));

    chosen.own_templates[0].name = "Renamed".into();
    window.terminal.follow_start_screen(&chosen);
    let view = window.terminal.view().expect("a view");
    assert_eq!(view.selection_text().as_deref(), Some("templebash"));
}

// Bug: once a command has run, a chosen template does not show (BH-set-08), or drawing it loses or
// repeats the output below.
#[cfg(target_os = "linux")]
#[test]
fn a_template_chosen_after_a_command_shows_above_its_output() {
    let mut window = Window::open();
    let mut bash = window.terminal.spawner.command.clone();
    bash.program = "/bin/bash".into();
    // No startup files of the user's.
    bash.env = vec![("HOME".into(), "/nonexistent".into())];
    bash.cwd = Some("/".into());
    window.terminal.set_shell(bash);
    window.act(Action::NewTab);
    window.act(Action::SelectTab(1));
    window.act(Action::CloseView);
    window.terminal.resize(GridSize::new(112, 60));
    window.terminal.show_start_screen(&settings("side-left"));
    let ready = |w: &Window| {
        w.view_text()
            .lines()
            .any(|r| r.trim_end().ends_with(['$', '#']))
    };
    window.wait("a prompt", ready);
    window.run("echo ran-$((1+1))");
    window.wait("the output", |w| {
        w.view_text().contains("\nran-2") && ready(w)
    });

    window.terminal.follow_start_screen(&settings("sym-boxes"));
    let seen = window.view_text();
    let boxes = seen
        .find("Software")
        .unwrap_or_else(|| panic!("no boxes:\n{seen}"));
    assert!(seen.find("\nran-2").is_some_and(|at| at > boxes), "{seen}");
    assert_eq!(seen.matches("\nran-2").count(), 1, "{seen}");
    assert_eq!(seen.matches("echo ran-").count(), 1, "{seen}");
}
