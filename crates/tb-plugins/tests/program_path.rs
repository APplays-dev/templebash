//! A program kept in a folder with a space in its name.

use std::fs;

use tb_plugins::shown_program;

// Bug: a program such as `C:\Program Files\nodejs\node.exe` is listed and reviewed as
// `C:\Program …`, so it cannot be told what will run.
#[test]
fn only_the_path_of_a_file_is_shown_past_a_space() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let folder = dir.path().join("Program Files");
    fs::create_dir(&folder).unwrap();
    let program = folder.join("node.exe");
    fs::write(&program, "").unwrap();
    let program = program.to_str().unwrap();

    assert_eq!(shown_program(program), program);

    // A key can follow a program that exists, and a folder is not a program.
    let line = format!("{program} --api-key SECRET");
    let folder = folder.to_str().unwrap();
    for text in [line.as_str(), folder] {
        let shown = shown_program(text);
        assert!(shown.ends_with('…') && !shown.contains("SECRET"), "{shown}");
    }
}
