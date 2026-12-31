//! An entry of a project's Codex file that is left out of the list, against a fake tool.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{CodexMcp, Limits, McpAdapter, PluginError};

// Bug: a project's entry that sets only arguments is left out of the list, and the tool's error
// shows what they hold.
#[test]
fn a_left_out_codex_entry_has_no_key_in_an_error() {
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
    fs::create_dir_all(folder.join(".codex")).unwrap();
    let entry = "[mcp_servers.flags]\nargs = [\"--key=SECRET-arg\"]\n";
    fs::write(folder.join(".codex/config.toml"), entry).unwrap();
    fs::write(dir.path().join("fail"), "no: SECRET-arg").unwrap();

    let codex = CodexMcp {
        program,
        config: dir.path().join("config.toml"),
        folder: Some(folder),
        limits: Limits::default(),
    };
    let failed = codex.check();
    let Err(PluginError::Failed(text)) = failed else {
        panic!("expected a failure, got {failed:?}");
    };
    assert!(text.contains("no:"), "{text}");
    assert!(!text.contains("SECRET"), "{text}");
}
