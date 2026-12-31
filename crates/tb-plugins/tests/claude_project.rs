//! What a project's `.mcp.json` may hold without hiding the other servers.

use std::fs;

use tb_plugins::{ClaudeMcp, Limits, McpAdapter, McpListing};

// Bugs: one bad entry in a project's file, or a byte order mark before it, hides every server.
#[test]
fn a_bad_entry_or_a_byte_order_mark_hides_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("project");
    fs::create_dir(&folder).unwrap();
    let settings = dir.path().join("settings.json");
    fs::write(&settings, r#"{"mcpServers": {"mine": {"command": "a"}}}"#).unwrap();
    let shared = r#"{"mcpServers": {"ok": {"command": "true"}, "empty": {},
        "num": {"command": "true", "env": {"PORT": 3000}},
        "arg": {"command": "true", "args": ["-p", 3000]}}}"#;
    fs::write(folder.join(".mcp.json"), format!("\u{feff}{shared}")).unwrap();
    let program = dir.path().join("claude");
    fs::write(&program, "").unwrap();
    let claude = ClaudeMcp {
        program,
        settings,
        folder: Some(folder),
        limits: Limits::default(),
    };

    let listed = claude.servers().unwrap();
    let McpListing::Servers(all) = listed else {
        panic!("{listed:?}");
    };
    let names: Vec<_> = all.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["mine", "ok"]);
}
