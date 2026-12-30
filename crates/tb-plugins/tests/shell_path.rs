//! The user's shell is asked for its `PATH`, with a stand-in home folder.

#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tb_plugins::{Tool, installed_in, shell_path};

fn ask(home: &Path, limit: Duration) -> Option<Vec<PathBuf>> {
    let home = [("HOME", OsStr::new(home))];
    shell_path(Path::new("/bin/bash"), &home, limit)
}

// Bug: a tool that only the shell's startup file puts on the `PATH`, as nvm does, is not found.
// What that file prints must not be read as the answer.
#[test]
fn a_tool_on_the_path_of_the_shells_rc_file_is_found_and_started() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join(".nvm/versions/node/v22.0.0/bin");
    fs::create_dir_all(&bin).unwrap();
    for (name, text) in [
        ("stand-in-node", "#!/bin/sh\necho '{\"installed\":[]}'\n"),
        ("codex", "#!/usr/bin/env stand-in-node\n"),
    ] {
        fs::write(bin.join(name), text).unwrap();
        fs::set_permissions(bin.join(name), PermissionsExt::from_mode(0o755)).unwrap();
    }
    let rc = "echo PATH=/noise\n\
              export PATH=\"$HOME/.nvm/versions/node/v22.0.0/bin:$PATH\"\n";
    fs::write(home.path().join(".bashrc"), rc).unwrap();

    let dirs = ask(home.path(), Duration::from_secs(20)).unwrap();
    assert!(!dirs.contains(&PathBuf::from("/noise")), "{dirs:?}");
    let all = installed_in(&dirs, home.path().join("config.toml"));
    let codex = all.iter().find(|a| a.tool() == Tool::Codex).unwrap();
    let listed = codex.list();
    assert!(listed.is_ok(), "{listed:?}");
}

// Bug: a startup file that waits for something leaves templebash waiting with it.
#[test]
fn a_shell_that_hangs_is_given_up_on() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".bashrc"), "echo hello\nsleep 60\n").unwrap();
    let asked = Instant::now();
    assert_eq!(ask(home.path(), Duration::from_secs(2)), None);
    assert!(asked.elapsed() < Duration::from_secs(20));
}
