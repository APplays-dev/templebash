//! Settings for suggestions, clearing and shell banners.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::settings::{ListStyle, Settings, Suggestions};
use tb_core::template::PerSize;
use tb_store::{LoadProblem, Store};

fn open(path: &Path) -> (Store, Option<LoadProblem>) {
    Store::open(path.to_owned(), Arc::new(ManualClock::default()))
}

fn loaded(json: &str) -> Arc<Settings> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, json).unwrap();
    let (store, problem) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    store.snapshot()
}

/// Bug: a file of 1.0.0-beta.1 is called damaged, or gets the new features off.
#[test]
fn a_file_without_the_new_settings_gets_the_defaults() {
    let settings = loaded(r#"{"version": 1, "font_size": 18, "start_motion": false}"#);
    assert_eq!(settings.font_size, 18);
    assert_eq!(
        settings.suggestions,
        Suggestions {
            ghost: true,
            list: PerSize {
                wide: ListStyle::Popover,
                medium: ListStyle::Popover,
                small: ListStyle::Strip,
            },
        }
    );
    assert!(settings.clear_keeps_start_screen && settings.hide_startup_output);
}

/// Bug: a size that the file leaves out gets the popover, not its own default.
#[test]
fn a_size_left_out_keeps_its_own_default() {
    let settings = loaded(r#"{"suggestions": {"list": {"wide": "off"}}}"#);
    assert_eq!(settings.suggestions.list.wide, ListStyle::Off);
    assert_eq!(settings.suggestions.list.small, ListStyle::Strip);
}

/// Bug: one list style from a later version makes the whole file damaged, or is lost on save.
#[test]
fn an_unknown_list_style_is_skipped_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(
        &path,
        r#"{"font_size": 18, "suggestions": {"list": {"small": "sidebar"}}}"#,
    )
    .unwrap();
    let (mut store, problem) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(store.snapshot().font_size, 18);
    assert_eq!(store.snapshot().suggestions.list.small, ListStyle::Strip);

    store.apply(Change::SetFontSize(16)).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["suggestions"]["list"]["small"], "sidebar");
}

/// Bug: a change is not saved, or undo puts back more than the last one.
#[test]
fn the_changes_survive_a_restart_and_are_undone_one_by_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _) = open(&path);
    let mut suggestions = Suggestions {
        ghost: false,
        ..Suggestions::default()
    };
    suggestions.list.medium = ListStyle::Strip;
    store.apply(Change::SetSuggestions(suggestions)).unwrap();
    store
        .apply(Change::SetClearKeepsStartScreen(false))
        .unwrap();
    store.apply(Change::SetHideStartupOutput(false)).unwrap();

    let (restarted, problem) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    let saved = restarted.snapshot();
    assert_eq!(saved.suggestions, suggestions);
    assert!(!saved.clear_keeps_start_screen && !saved.hide_startup_output);

    store.undo().unwrap();
    let after = store.snapshot();
    assert!(after.hide_startup_output && !after.clear_keeps_start_screen);
    store.undo().unwrap();
    store.undo().unwrap();
    assert_eq!(store.snapshot().suggestions, Suggestions::default());
}
