//! An installed Claude plugin describes itself in its manifest; a stand-in `claude` lists them.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use tb_plugins::{Claude, Limits, Listing, PluginAdapter};

fn manifest(folder: &Path, text: &str) {
    fs::create_dir_all(folder.join(".claude-plugin")).unwrap();
    fs::write(folder.join(".claude-plugin/plugin.json"), text).unwrap();
}

// Bug: a damaged, huge or missing manifest takes the whole list with it, or is read without end.
#[test]
fn a_bad_manifest_costs_only_its_own_description() {
    let dir = std::env::temp_dir().join(format!("tb-plugins-{}-about", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    manifest(&dir.join("good"), r#"{"description":"Formats SQL"}"#);
    manifest(&dir.join("damaged"), "{\"description\":");
    let huge = format!(r#"{{"description":"{}"}}"#, "a".repeat(70 * 1024));
    manifest(&dir.join("huge"), &huge);

    let entries: Vec<String> = ["good", "damaged", "huge", "missing"]
        .iter()
        .map(|name| {
            let path = dir.join(name);
            format!(
                r#"{{"id":"{name}@shop","enabled":true,"installPath":"{}"}}"#,
                path.display()
            )
        })
        .collect();
    fs::write(dir.join("list"), format!("[{}]", entries.join(","))).unwrap();
    let program = dir.join("claude");
    let script = format!("#!/bin/sh\ncat '{}'\n", dir.join("list").display());
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", &script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let limits = Limits::default();
    let listed = Claude { program, limits }.list().unwrap();
    let Listing::Plugins(all) = listed else {
        panic!("{listed:?}");
    };
    let about: Vec<_> = all.iter().map(|p| p.description.as_deref()).collect();
    assert_eq!(about, [Some("Formats SQL"), None, None, None]);
}
