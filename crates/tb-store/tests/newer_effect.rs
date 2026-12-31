//! A cursor effect that only a later templebash knows.

use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::settings::CursorEffect;
use tb_store::Store;

/// Bug (#199): one new cursor effect makes this version call the whole file damaged and start
/// with defaults.
#[test]
fn an_unknown_cursor_effect_is_skipped_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let written = r#"{"version":1,"font_size":18,"cursor":{"effect":"water"}}"#;
    fs::write(&path, written).unwrap();

    let (mut store, problem) = Store::open(path.clone(), Arc::new(ManualClock::default()));
    assert!(problem.is_none(), "{problem:?}");
    let s = store.snapshot();
    assert_eq!(
        (s.font_size, s.cursor.effect),
        (18, CursorEffect::default())
    );

    store.apply(Change::SetStartScreen(false)).unwrap();
    let file: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(file["cursor"]["effect"], json!("water"));
}
