//! A project's Codex file that sets only part of a server.

use std::fs;

use tb_plugins::{CodexMcp, Limits, McpAction, McpAdapter, McpListing, McpScope, McpTarget};

fn listed(codex: &CodexMcp) -> Vec<(McpScope, McpTarget, Option<bool>)> {
    match codex.servers().unwrap() {
        McpListing::Servers(all) => all
            .into_iter()
            .map(|s| (s.scope, s.target, s.enabled))
            .collect(),
        McpListing::Unknown => panic!("unknown format"),
    }
}

// Bugs: a project that only turns a server off makes every Codex server unknown and unchangeable;
// removing the user's server leaves that switch behind and does it again.
#[test]
fn a_project_may_set_only_part_of_a_server() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("project");
    fs::create_dir_all(folder.join(".codex")).unwrap();
    let project = folder.join(".codex/config.toml");
    fs::write(&project, "[mcp_servers.docs]\nenabled = false\n").unwrap();
    let config = dir.path().join("config.toml");
    fs::write(&config, "[mcp_servers.docs]\ncommand = \"docs-server\"\n").unwrap();
    let program = dir.path().join("codex");
    fs::write(&program, "").unwrap();
    let codex = CodexMcp {
        program,
        config,
        folder: Some(folder),
        limits: Limits::default(),
    };
    let target = McpTarget::Command {
        program: "docs-server".into(),
        argument_count: 0,
    };
    use McpScope::{Project, User};
    assert_eq!(
        listed(&codex),
        [
            (User, target.clone(), Some(true)),
            (Project, target, Some(false))
        ]
    );

    codex
        .run(&McpAction::Enable {
            name: "docs".into(),
            scope: Project,
        })
        .unwrap();
    codex
        .run(&McpAction::Remove {
            name: "docs".into(),
            scope: User,
        })
        .unwrap();
    assert_eq!(listed(&codex), []);
}
