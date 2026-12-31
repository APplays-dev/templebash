//! Entries of a saved file that are left out of the list, against a fake tool.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{
    ClaudeMcp, Limits, McpAction, McpAdapter, McpScope, NewMcpServer, NewMcpTarget, PluginError,
};

// Bug: a server that cannot be listed still holds keys, and the tool's error shows them.
#[test]
fn a_left_out_entry_has_no_key_in_an_error() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = dir
        .path()
        .join(format!("tool{}", std::env::consts::EXE_SUFFIX));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake_mcp.rs");
    let built = Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .arg(&program)
        .arg(source)
        .status()
        .unwrap();
    assert!(built.success());

    let folder = dir.path().join("project");
    fs::create_dir(&folder).unwrap();
    fs::write(
        folder.join(".mcp.json"),
        r#"{"mcpServers": {
            "number": {"command": "x", "env": {"PIN": 1, "K": "SECRET-env"}},
            "nowhere": {"headers": {"Authorization": "Bearer SECRET-header"}},
            "flags": {"command": "x", "args": ["--key=SECRET-arg", 2]}
        }}"#,
    )
    .unwrap();
    let at = serde_json::Value::from(folder.to_string_lossy().replace('\\', "/")).to_string();
    let local = r#"{"url": 5, "env": {"K": "SECRET-local"}}"#;
    let settings = dir.path().join("settings.json");
    fs::write(
        &settings,
        format!(r#"{{"projects": {{{at}: {{"mcpServers": {{"bad": {local}}}}}}}}}"#),
    )
    .unwrap();
    let said = "no: SECRET-env SECRET-header SECRET-arg SECRET-local";
    fs::write(dir.path().join("fail"), said).unwrap();

    let claude = ClaudeMcp {
        program,
        settings,
        folder: Some(folder),
        limits: Limits::default(),
    };
    let add = NewMcpServer {
        name: "new".into(),
        scope: McpScope::User,
        target: NewMcpTarget::Command {
            program: "x".into(),
            args: Vec::new(),
            env: Vec::new(),
        },
    };
    for failed in [claude.check().map(drop), claude.run(&McpAction::Add(add))] {
        let Err(PluginError::Failed(text)) = failed else {
            panic!("expected a failure, got {failed:?}");
        };
        assert!(text.contains("no:"), "{text}");
        assert!(!text.contains("SECRET"), "{text}");
    }
}
