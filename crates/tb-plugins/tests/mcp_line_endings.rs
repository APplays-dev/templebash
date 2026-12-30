//! Removing a server from a `config.toml` keeps the text that is not about it, whatever its line
//! endings are.

use std::fs;

use tb_plugins::{CodexMcp, Limits, McpAction, McpAdapter, McpScope};

/// The file after `a` was removed.
fn without_a(before: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("codex");
    fs::write(&program, "").unwrap();
    let codex = CodexMcp {
        program,
        config: dir.path().join("config.toml"),
        folder: None,
        limits: Limits::default(),
    };
    fs::write(&codex.config, before).unwrap();
    codex
        .run(&McpAction::Remove {
            name: "a".to_owned(),
            scope: McpScope::User,
        })
        .unwrap();
    fs::read_to_string(&codex.config).unwrap()
}

const BEFORE: &str = "model = \"x\"\n\n# my notes\n\n# about a\n[mcp_servers.a]\ncommand = \"x\"\n\n\
                      [z]\nq = 1\n";
const AFTER: &str = "model = \"x\"\n\n# my notes\n\n[z]\nq = 1\n";

// Bug: with Windows line endings the user's own comments go with the server.
#[test]
fn removing_keeps_comments_with_windows_line_endings() {
    let windows = |text: &str| text.replace('\n', "\r\n");
    assert_eq!(without_a(&windows(BEFORE)), windows(AFTER));
    // The last table of the file, whose comments go to the end.
    let last = BEFORE.trim_end_matches("[z]\nq = 1\n");
    assert!(without_a(last).contains("# my notes"));
    assert_eq!(without_a(&windows(last)), windows(&without_a(last)));
}

// Bug: a blank line that holds spaces does not count, and the comments above it go.
#[test]
fn a_line_of_spaces_sets_comments_apart() {
    let spaced = |text: &str| text.replace("# my notes\n\n", "# my notes\n \t\n");
    assert_eq!(without_a(&spaced(BEFORE)), spaced(AFTER));
}
