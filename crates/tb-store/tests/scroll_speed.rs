//! The scroll speed in the settings file.

use std::fs;
use std::sync::Arc;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::settings::{MAX_SCROLL_SPEED, MIN_SCROLL_SPEED};
use tb_store::Store;

/// Bug: a speed outside the range, typed into the file, makes scrolling leap or stand still
/// (BH-set-13).
#[test]
fn a_speed_outside_the_range_is_held_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    for (written, held) in [("0", MIN_SCROLL_SPEED), ("90", MAX_SCROLL_SPEED)] {
        fs::write(
            &path,
            format!(r#"{{"version":1,"scroll_speed":{written}}}"#),
        )
        .unwrap();
        let (mut store, problem) = Store::open(path.clone(), Arc::new(ManualClock::default()));
        assert!(problem.is_none(), "{problem:?}");
        assert_eq!(store.snapshot().scroll_speed, held);

        store.apply(Change::SetScrollSpeed(2.0)).unwrap();
        let (mut again, _) = Store::open(path.clone(), Arc::new(ManualClock::default()));
        assert_eq!(again.snapshot().scroll_speed, 2.0);
    }
}
