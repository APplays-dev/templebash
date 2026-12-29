//! Plugins of the new agents, against a fake `copilot`.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use tb_plugins::{PluginAction, PluginError, Tool, installed_in};

const SCRIPT: &str = r#"#!/bin/sh
dir=$(dirname "$0")
echo "$*" >> "$dir/calls"
if [ "$2" = list ]; then cat "$dir/list"; else cp "$dir/next" "$dir/list"; fi
"#;

// Bugs: a change is made although the list cannot be read; a known command is not run.
#[test]
fn a_known_list_allows_a_change_and_an_unknown_one_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    fs::write(file("copilot"), SCRIPT).unwrap();
    fs::set_permissions(file("copilot"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(file("list"), "Installed plugins:\n").unwrap();
    let next = r#"[{"name": "a", "marketplace": "b", "enabled": true}]"#;
    fs::write(file("next"), next).unwrap();

    let adapters = installed_in(&[dir.path().to_owned()], file("config.toml"));
    let copilot = adapters.iter().find(|a| a.tool() == Tool::Copilot).unwrap();
    let add = PluginAction::Add("a@b".to_owned());
    match copilot.run(&add) {
        Err(PluginError::Failed(why)) => assert!(why.contains("unknown format"), "{why}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(
        fs::read_to_string(file("calls")).unwrap(),
        "plugin list --json\n"
    );

    fs::write(file("list"), "[]").unwrap();
    copilot.run(&add).unwrap();
    let calls = fs::read_to_string(file("calls")).unwrap();
    assert!(calls.contains("plugin install a@b\n"), "{calls}");
}

// Bug: with the same plugin name in two marketplaces, removing one removes the other.
#[test]
fn a_name_in_two_marketplaces_is_not_changed() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    fs::write(file("copilot"), SCRIPT).unwrap();
    fs::set_permissions(file("copilot"), fs::Permissions::from_mode(0o755)).unwrap();
    let list = r#"[{"name": "a", "marketplace": "b", "enabled": true},
                   {"name": "a", "marketplace": "c", "enabled": true}]"#;
    fs::write(file("list"), list).unwrap();
    fs::write(file("next"), "[]").unwrap();

    let adapters = installed_in(&[dir.path().to_owned()], file("config.toml"));
    let copilot = adapters.iter().find(|a| a.tool() == Tool::Copilot).unwrap();
    match copilot.run(&PluginAction::Remove("a@c".to_owned())) {
        Err(PluginError::Failed(why)) => assert!(why.contains("more than one"), "{why}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    let calls = fs::read_to_string(file("calls")).unwrap();
    assert!(!calls.contains("uninstall"), "{calls}");
}
