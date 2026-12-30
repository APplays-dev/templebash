//! A tool is started so that its npm launcher finds the interpreter beside it.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use tb_plugins::{Tool, installed_in};

// Bug: an npm launcher says `#!/usr/bin/env node`, and `node` is in a folder the app's `PATH` does
// not have.
#[test]
fn an_npm_tool_finds_its_interpreter() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("homebrew/bin");
    fs::create_dir_all(&bin).unwrap();
    for (name, text) in [
        ("stand-in-node", "#!/bin/sh\necho '{\"installed\":[]}'\n"),
        ("codex", "#!/usr/bin/env stand-in-node\n"),
    ] {
        fs::write(bin.join(name), text).unwrap();
        fs::set_permissions(bin.join(name), PermissionsExt::from_mode(0o755)).unwrap();
    }
    let all = installed_in(&[bin], dir.path().join("config.toml"));
    let codex = all.iter().find(|a| a.tool() == Tool::Codex).unwrap();
    let listed = codex.list();
    assert!(listed.is_ok(), "{listed:?}");
}
