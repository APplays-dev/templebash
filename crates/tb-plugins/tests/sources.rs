//! Credentials in an address or a marketplace source never reach a text a user sees.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use tb_plugins::{
    Claude, Codex, Limits, MarketplaceAction, Marketplaces, PluginAdapter, shown_address,
};

const SOURCE: &str = "https://user:SECRETpass@host.test/org/repo.git?key=SECRETquery";

/// Lists two sources, and fails every change while quoting what it knows.
const TOOL: &str = r#"#!/bin/sh
case "$*" in
  "plugin marketplace list --json")
    case "$0" in
      *codex) echo '{"marketplaces": [
        {"name": "a", "marketplaceSource": {"source": "https://SECRETtoken@host.test/org/repo"}},
        {"name": "b", "marketplaceSource": {"source": "git@host.test:org/repo"}}]}' ;;
      *) echo '[{"name": "a", "url": "https://user:SECRETpass@host.test/org/repo?key=SECRETquery"},
        {"name": "b", "repo": "owner/repo"}]' ;;
    esac ;;
  "plugin marketplace add"*)
    for last; do :; done
    printf '%s' "$last" > "$0.got"
    echo "fatal: cannot read $last as user with SECRETpass and SECRETquery" >&2
    exit 1 ;;
  *) echo "fatal: 'https://SECRETsaved@host.test/org/repo/' refused" >&2; exit 1 ;;
esac
"#;

fn sources(adapter: &dyn PluginAdapter) -> Vec<String> {
    let Marketplaces::Listed(all) = adapter.marketplaces().unwrap() else {
        panic!("unknown format")
    };
    all.into_iter().filter_map(|m| m.source).collect()
}

// Bug: a token in a marketplace source is shown in the list, or in the text of a failed change.
#[test]
fn a_marketplace_source_is_shown_without_its_credentials() {
    let dir = tempfile::tempdir().unwrap();
    // Written before anything is started, so that no child holds it open for writing.
    let [claude, codex] = ["claude", "codex"].map(|name| {
        let program = dir.path().join(name);
        fs::write(&program, TOOL).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    });
    let claude = Claude {
        program: claude,
        limits: Limits::default(),
    };
    let codex = Codex {
        program: codex,
        config: dir.path().join("config.toml"),
        limits: Limits::default(),
    };

    assert_eq!(
        sources(&claude),
        ["https://host.test/org/repo", "owner/repo"]
    );
    assert_eq!(
        sources(&codex),
        ["https://host.test/org/repo", "git@host.test:org/repo"]
    );

    let failed = |action| claude.run_marketplace(&action).unwrap_err().to_string();
    let added = failed(MarketplaceAction::Add(SOURCE.into()));
    let updated = failed(MarketplaceAction::Update("a".into()));
    // Refused before the tool is asked.
    let refused = failed(MarketplaceAction::Add(format!("{SOURCE}|x")));
    for text in [&added, &updated, &refused] {
        assert!(!text.contains("SECRET"), "{text}");
    }
    assert!(added.contains("fatal: cannot read https://"), "{added}");
    assert!(updated.contains("host.test/org/repo/"), "{updated}");
    let got = fs::read_to_string(dir.path().join("claude.got")).unwrap();
    assert_eq!(got, SOURCE);
}

// Bug: a numeric password with `/`, `?` or `#` in it is taken for a port and shown.
#[test]
fn no_part_of_a_password_passes_for_a_port() {
    for address in [
        "https://admin:123456/abc@host",
        "https://admin:123456?abc@host",
        "https://admin:123456#abc@host",
        "https://admin:12@3456/abc@host",
    ] {
        assert_eq!(shown_address(address), "https://[hidden]", "{address}");
    }
}
