//! A file on `PATH` that becomes a program after its folder was read.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::Duration;

use common::Session;
use tb_suggest::Sources;

/// Bug (#173): `chmod` does not change the folder's time, so a script made executable after the
/// folder was read is never suggested (BH-sug-14: within 5 seconds).
#[test]
fn a_script_made_executable_later_is_suggested() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("zzfresh");
    fs::write(&file, "#!/bin/sh\n").unwrap();
    let session = Session::new(Sources {
        path: Some(folder.path().into()),
        ..Sources::default()
    });
    let offered = || {
        let answer = session.ask("zzfr", None);
        answer.items.iter().any(|item| item.label == "zzfresh")
    };
    assert!(!offered());

    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    // The folders are looked at again by the first question after two seconds.
    thread::sleep(Duration::from_millis(2100));
    assert!(offered());
}
