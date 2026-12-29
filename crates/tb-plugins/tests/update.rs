//! Updating a marketplace, against a fake tool.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{Claude, Codex, Limits, MarketplaceAction, PluginAdapter, PluginError};

// Bug: an update that did not happen is shown as done.
#[test]
fn a_marketplace_update_is_done_only_without_errors() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = dir
        .path()
        .join(format!("tool{}", std::env::consts::EXE_SUFFIX));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake_catalog.rs");
    let built = Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .arg(&program)
        .arg(source)
        .status()
        .unwrap();
    assert!(built.success());
    let codex = Codex {
        config: dir.path().join("config.toml"),
        program: program.clone(),
        limits: Limits::default(),
    };
    let claude = Claude {
        program,
        limits: Limits::default(),
    };
    let set = |name: &str, text: &str| fs::write(dir.path().join(name), text).unwrap();
    let ran = || fs::read_to_string(dir.path().join("calls")).unwrap();
    let update = MarketplaceAction::Update("tmk".into());
    let failed = |result: Result<(), PluginError>| match result {
        Err(PluginError::Failed(text)) => text,
        other => panic!("expected a failure, got {other:?}"),
    };

    set(
        "plugin-marketplace-list",
        r#"{"marketplaces": [{"name": "tmk"}]}"#,
    );
    let answer = "plugin-marketplace-upgrade-tmk";
    set(answer, r#"{"errors": [{"message": "no network"}]}"#);
    assert_eq!(failed(codex.run_marketplace(&update)), "no network");
    set(answer, r#"{"errors": []}"#);
    codex.run_marketplace(&update).unwrap();

    set("plugin-marketplace-list", r#"[{"name": "tmk"}]"#);
    set("plugin-marketplace-update-tmk", "Updating...");
    failed(claude.run_marketplace(&update));
    set("plugin-marketplace-update-tmk", "Updating...\n{}");
    claude.run_marketplace(&update).unwrap();

    failed(claude.run_marketplace(&MarketplaceAction::Update("gone".into())));
    assert!(!ran().contains("update gone"), "{}", ran());
}
