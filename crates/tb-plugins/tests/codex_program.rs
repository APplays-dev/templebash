//! A server saved with a whole line where its program goes, against a fake tool.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{CodexMcp, Limits, McpAdapter, PluginError};

// Bug: a key written with the program is shown in the list of servers, and in a tool's error
// (#134).
#[test]
fn a_key_where_the_program_goes_is_not_shown() {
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

    let config = dir.path().join("config.toml");
    let saved = "[mcp_servers.one]\ncommand = \"API_KEY=SECRET-one\"\n\n\
                 [mcp_servers.two]\ncommand = \"npx -y server --api-key SECRET-two\"\n";
    fs::write(&config, saved).unwrap();
    let said = "no: API_KEY=SECRET-one SECRET-two";
    fs::write(dir.path().join("fail"), said).unwrap();
    let codex = CodexMcp {
        program,
        config,
        folder: None,
        limits: Limits::default(),
    };

    let listed = format!("{:?}", codex.servers().unwrap());
    assert!(
        listed.contains("npx") && !listed.contains("SECRET"),
        "{listed}"
    );
    let failed = codex.check();
    let Err(PluginError::Failed(text)) = failed else {
        panic!("expected a failure, got {failed:?}");
    };
    assert!(text.contains("no:"), "{text}");
    assert!(!text.contains("SECRET"), "{text}");
}
