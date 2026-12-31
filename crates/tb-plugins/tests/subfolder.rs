//! A project's servers, seen and changed from a folder inside it.
#![cfg(unix)]

use std::fs;
use std::path::Path;

use tb_plugins::{ClaudeMcp, CodexMcp, Limits, McpAction, McpAdapter, McpListing, McpScope};

fn names(adapter: &dyn McpAdapter) -> Vec<String> {
    match adapter.servers().unwrap() {
        McpListing::Servers(all) => all.into_iter().map(|s| s.name).collect(),
        McpListing::Unknown => panic!("unknown format"),
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

// Bugs: in a subfolder the project's servers are missing; a change goes to a new file there, or
// runs where Claude Code does not find the server; uncovering the same name higher up is a failure.
#[test]
fn a_subfolder_has_the_projects_servers() {
    let dir = tempfile::tempdir().unwrap();
    let top = dir.path().join("project");
    let folder = top.join("sub");
    fs::create_dir_all(top.join(".git")).unwrap();
    fs::create_dir(&folder).unwrap();
    // Claude Code reads every `.mcp.json` above; Codex stops at the top of the git checkout.
    write(
        &dir.path().join(".mcp.json"),
        r#"{"mcpServers": {"far": {"command": "a"}, "ok": {"command": "far"}}}"#,
    );
    write(
        &dir.path().join(".codex/config.toml"),
        "[mcp_servers.above]\ncommand = \"a\"\n",
    );
    write(
        &top.join(".mcp.json"),
        r#"{"mcpServers": {"ok": {"command": "true"}}}"#,
    );
    let project = top.join(".codex/config.toml");
    write(&project, "[mcp_servers.pj]\ncommand = \"true\"\n");
    // `sh mcp remove …` runs the script `mcp` of the folder it is started in, as claude.
    write(&top.join("mcp"), "echo '{}' > .mcp.json\n");

    let claude = ClaudeMcp {
        program: "/bin/sh".into(),
        settings: dir.path().join("settings.json"),
        folder: Some(folder.clone()),
        limits: Limits::default(),
    };
    let codex = CodexMcp {
        program: "/bin/sh".into(),
        config: dir.path().join("config.toml"),
        folder: Some(folder.clone()),
        limits: Limits::default(),
    };
    assert_eq!(names(&claude), ["ok", "far"]);
    assert_eq!(names(&codex), ["pj"]);

    codex
        .run(&McpAction::Disable {
            name: "pj".into(),
            scope: McpScope::Project,
        })
        .unwrap();
    let written = fs::read_to_string(&project).unwrap();
    assert!(written.contains("enabled = false"), "{written}");
    claude
        .run(&McpAction::Remove {
            name: "ok".into(),
            scope: McpScope::Project,
        })
        .unwrap();
    assert_eq!(fs::read_to_string(top.join(".mcp.json")).unwrap(), "{}\n");
    codex
        .run(&McpAction::Remove {
            name: "pj".into(),
            scope: McpScope::Project,
        })
        .unwrap();
    assert_eq!(names(&codex), Vec::<String>::new());
    assert!(!folder.join(".codex").exists());
}
