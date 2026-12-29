//! Plugins added by address, against fake programs.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use tb_plugins::{PluginAction, PluginError, Tool, installed_in};

/// Notes each argument on its own line, and whether its input was open.
const SCRIPT: &str = r#"#!/bin/sh
dir=$(dirname "$0")
name=$(basename "$0")
printf '[%s]' "$@" >> "$dir/$name.calls"
if read -r line; then echo "input was open" >> "$dir/$name.calls"; fi
echo >> "$dir/$name.calls"
if [ "$2" = list ]; then cat "$dir/$name.list"; else cp "$dir/$name.next" "$dir/$name.list"; fi
"#;

// Bugs: an address with a key or an option reaches a program or the error text; an install is not
// one argument or lacks `--consent`; a plugin that Antigravity lists by name is reported failed.
#[test]
fn a_plugin_is_added_by_a_safe_address_only() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    for name in ["gemini", "agy"] {
        fs::write(file(name), SCRIPT).unwrap();
        fs::set_permissions(file(name), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(file(&format!("{name}.list")), "[]").unwrap();
    }
    // Each as its agent's list has it.
    let next = r#"[{"name": "a", "version": "1", "isActive": true}]"#;
    fs::write(file("gemini.next"), next).unwrap();
    let next = r#"[{"name": "a", "version": "1", "enabled": true}]"#;
    fs::write(file("agy.next"), next).unwrap();
    let adapters = installed_in(&[dir.path().to_owned()], file("config.toml"));
    let of = |tool: Tool| adapters.iter().find(|a| a.tool() == tool).unwrap();

    for source in [
        "--force",
        "https://sekret@github.com/o/r",
        "https://github.com/o/r?token=sekret",
        "git@github.com:o/r?token=sekret",
        "sekret:sekret@github.com:o/r",
        "owner/sekret",
    ] {
        match of(Tool::Gemini).add_from(source) {
            Err(PluginError::Failed(why)) => assert!(!why.contains("sekret"), "{why}"),
            other => panic!("{source}: expected a refusal, got {other:?}"),
        }
    }
    let elsewhere = of(Tool::Antigravity).add_from("https://host.test/o/r");
    assert!(
        matches!(elsewhere, Err(PluginError::Failed(_))),
        "{elsewhere:?}"
    );
    assert!(!file("gemini.calls").exists() && !file("agy.calls").exists());

    let folder = file("my plugin");
    fs::create_dir(&folder).unwrap();
    let folder = folder.to_str().unwrap();
    of(Tool::Gemini).add_from(folder).unwrap();
    let calls = fs::read_to_string(file("gemini.calls")).unwrap();
    let list = "[extensions][list][-o][json]\n";
    assert_eq!(
        calls,
        format!("{list}[extensions][install][{folder}][--consent]\n{list}")
    );

    let add = PluginAction::Add("a@antigravity-plugins-official".to_owned());
    of(Tool::Antigravity).run(&add).unwrap();
}
