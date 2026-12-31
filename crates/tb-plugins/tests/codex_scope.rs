//! A server that both the user's and the project's Codex file name.

use std::fs;

use tb_plugins::{CodexMcp, Limits, McpAction, McpAdapter, McpScope};

// Bug: turning off the user's server writes into the project's shared file instead and says it
// worked, while the user's stays on (#98).
#[test]
fn turning_a_server_off_or_on_changes_the_file_of_the_row_that_was_picked() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("project");
    fs::create_dir_all(folder.join(".codex")).unwrap();
    let project = folder.join(".codex/config.toml");
    let shared = "[mcp_servers.docs]\ncommand = \"shared\"\n";
    fs::write(&project, shared).unwrap();
    let config = dir.path().join("config.toml");
    let own = "[mcp_servers.docs]\ncommand = \"own\"\n";
    fs::write(&config, own).unwrap();
    let program = dir.path().join("codex");
    fs::write(&program, "").unwrap();
    let codex = CodexMcp {
        program,
        config: config.clone(),
        folder: Some(folder),
        limits: Limits::default(),
    };
    let (name, scope) = ("docs".to_owned(), McpScope::User);

    codex
        .run(&McpAction::Disable {
            name: name.clone(),
            scope,
        })
        .unwrap();
    assert_eq!(fs::read_to_string(&project).unwrap(), shared);
    let off = format!("{own}enabled = false\n");
    assert_eq!(fs::read_to_string(&config).unwrap(), off);

    codex.run(&McpAction::Enable { name, scope }).unwrap();
    assert_eq!(fs::read_to_string(&project).unwrap(), shared);
    let on = fs::read_to_string(&config).unwrap();
    assert!(!on.contains("enabled = false"), "{on}");
}
