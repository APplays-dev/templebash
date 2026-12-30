#![cfg(unix)]

mod common;

use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;

use tb_suggest::Sources;

// Bug: in a `PATH` folder as full as a large `/usr/bin`, some installed programs are never offered.
#[test]
fn every_program_of_a_large_path_folder_is_offered() {
    let folder = tempfile::tempdir().unwrap();
    for n in 0..10_000 {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .mode(0o755)
            .open(folder.path().join(format!("tool{n:05}x")))
            .unwrap();
    }
    let session = common::Session::new(Sources {
        path: Some(folder.path().into()),
        ..Sources::default()
    });
    for n in (0..10_000).step_by(500) {
        let name = format!("tool{n:05}x");
        let answer = session.ask(&name[..name.len() - 1], None);
        assert!(answer.items.iter().any(|i| i.label == name), "{name}");
    }
}
