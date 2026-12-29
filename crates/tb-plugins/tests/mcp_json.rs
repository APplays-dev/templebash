//! Pasted servers (BH-mcp-13, BR-mcp-14).

use tb_plugins::{NewMcpTarget, WebTransport, parse_servers};

// Bug: one of the three forms is not read, or a key shows in what is printed or said.
#[test]
fn three_forms_are_read_and_no_value_is_shown() {
    let all = parse_servers(
        r#"{"mcpServers": {"a": {"command": "npx", "args": ["SECRET1"], "env": {"K": "SECRET2"},
            "disabled": true}}}"#,
    )
    .unwrap();
    assert_eq!(all[0].name.as_deref(), Some("a"));
    assert_eq!(all[0].ignored, ["disabled"]);
    assert!(!format!("{all:?}").contains("SECRET"), "{all:?}");

    let web =
        r#"{"servers": {"b": {"type": "sse", "url": "https://x.test/SECRET", "headers": {}}}}"#;
    let all = parse_servers(web).unwrap();
    assert!(matches!(
        all[0].target,
        NewMcpTarget::Web {
            transport: WebTransport::Sse,
            ..
        }
    ));
    assert!(!format!("{all:?}").contains("SECRET"), "{all:?}");

    let one = parse_servers(r#"{"httpUrl": "https://x.test"}"#).unwrap();
    assert_eq!(one[0].name, None);

    for bad in [
        r#"{"mcpServers": {"a": {"command": "x"}, "b": {"env": {"K": "SECRET"}}}}"#,
        r#"{"command": "x", "env": {"K": SECRET}}"#,
        r#"{"command": "x", "env": {"K": 1}, "SECRET": 2}"#,
    ] {
        let problem = parse_servers(bad).unwrap_err();
        assert!(!format!("{problem:?}").contains("SECRET"), "{problem:?}");
    }
}
