//! Which agent can hold which server.

use tb_plugins::{
    CodexMcp, Limits, McpAction, McpAdapter, McpScope, NewMcpServer, NewMcpTarget, Tool,
    WebTransport, agent, holds,
};

fn web(transport: WebTransport, headers: &[(&str, &str)]) -> NewMcpTarget {
    NewMcpTarget::Web {
        transport,
        address: "https://host.test/mcp".into(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

// Bugs: a server that 0.5.0 added to Claude Code or Codex is refused; an SSE server is taken and
// then written as an HTTP one; headers are taken and then dropped.
#[test]
fn holds_only_what_the_agent_is_known_to_take() {
    let command = NewMcpTarget::Command {
        program: "npx".into(),
        args: vec!["server".into()],
        env: vec![("TOKEN".into(), "x".into())],
    };
    let headers = [("Authorization", "Bearer x")];
    for tool in [Tool::Claude, Tool::Codex] {
        assert_eq!(holds(agent(tool), &command), Ok(()));
        assert_eq!(
            holds(agent(tool), &web(WebTransport::Http, &headers)),
            Ok(())
        );
        assert!(holds(agent(tool), &web(WebTransport::Sse, &[])).is_err());
    }
    let gemini = agent(Tool::Gemini);
    assert_eq!(holds(gemini, &web(WebTransport::Sse, &[])), Ok(()));
    assert!(holds(gemini, &web(WebTransport::Http, &headers)).is_err());
    let cursor = agent(Tool::Cursor);
    assert_eq!(holds(cursor, &command), Ok(()));
    assert!(holds(cursor, &web(WebTransport::Http, &headers)).is_err());
}

// Bug: an adapter takes an SSE server and saves it as an HTTP one.
#[test]
fn a_codex_server_over_sse_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("codex");
    std::fs::write(&program, "").unwrap();
    let codex = CodexMcp {
        program,
        config: dir.path().join("config.toml"),
        folder: None,
        limits: Limits::default(),
    };
    let add = McpAction::Add(NewMcpServer {
        name: "docs".into(),
        scope: McpScope::User,
        target: web(WebTransport::Sse, &[]),
    });
    assert!(codex.run(&add).is_err());
    assert!(!codex.config.exists());
}
