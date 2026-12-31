//! MCP servers, against temporary files and a fake tool.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use tb_plugins::{
    ClaudeMcp, CodexMcp, Limits, McpAction, McpAdapter, McpCheck, McpChecks, McpListing, McpScope,
    McpServer, McpState, McpTarget, NewMcpServer, NewMcpTarget, PluginError, WebTransport,
};
use tempfile::TempDir;

/// A folder with the fake tool in it, and a project folder under it.
struct Fake(TempDir);

impl Fake {
    fn new() -> Self {
        static BUILT: OnceLock<PathBuf> = OnceLock::new();
        let built = BUILT.get_or_init(|| {
            let out = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("fake-mcp-{}", std::process::id()))
                .with_extension(std::env::consts::EXE_EXTENSION);
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake_mcp.rs");
            let status = Command::new("rustc")
                .args(["--edition", "2024", "-o"])
                .arg(&out)
                .arg(source)
                .status()
                .unwrap();
            assert!(status.success());
            out
        });
        let fake = Self(tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap());
        // A link, not a copy: running a file just written can fail on Linux.
        fs::hard_link(built, fake.program()).unwrap();
        fs::create_dir(fake.folder()).unwrap();
        fake
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn program(&self) -> PathBuf {
        self.path(&format!("tool{}", std::env::consts::EXE_SUFFIX))
    }

    fn folder(&self) -> PathBuf {
        self.path("project")
    }

    fn set(&self, name: &str, text: &str) {
        fs::write(self.path(name), text).unwrap();
    }

    fn get(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    fn claude(&self) -> ClaudeMcp {
        ClaudeMcp {
            program: self.program(),
            settings: self.path("settings.json"),
            folder: Some(self.folder()),
            limits: Limits::default(),
        }
    }

    fn codex(&self) -> CodexMcp {
        CodexMcp {
            program: self.program(),
            config: self.path("config.toml"),
            folder: Some(self.folder()),
            limits: Limits::default(),
        }
    }

    /// The folder as a JSON key.
    fn key(&self) -> String {
        let folder = self.folder().to_string_lossy().replace('\\', "/");
        serde_json::Value::from(folder).to_string()
    }
}

fn failed_text(result: Result<(), PluginError>) -> String {
    match result {
        Err(PluginError::Failed(text)) => text,
        other => panic!("expected a failure, got {other:?}"),
    }
}

fn servers(adapter: &dyn McpAdapter) -> Vec<McpServer> {
    match adapter.servers().unwrap() {
        McpListing::Servers(all) => all,
        McpListing::Unknown => panic!("unknown format"),
    }
}

fn web(address: &str) -> McpTarget {
    McpTarget::Web {
        address: address.into(),
    }
}

fn command(program: &str, argument_count: usize) -> McpTarget {
    McpTarget::Command {
        program: program.into(),
        argument_count,
    }
}

fn new_server(name: &str, scope: McpScope) -> NewMcpServer {
    NewMcpServer {
        name: name.into(),
        scope,
        target: NewMcpTarget::Command {
            program: "npx".into(),
            args: vec!["--key=SECRET-arg".into()],
            env: vec![("TOKEN".into(), "SECRET-env \"quoted\"".into())],
        },
    }
}

// Bugs: listing starts the tool; a key reaches the listing.
#[test]
fn servers_are_read_from_the_files_without_any_key() {
    let fake = Fake::new();
    let key = fake.key();
    fake.set(
        "settings.json",
        &format!(
            r#"{{"other": 1, "mcpServers": {{
                "u": {{"type": "http", "headers": {{"Authorization": "Bearer SECRET-h"}},
                       "url": "https://me:SECRET-p@host.test:8/s/SECRET-path/mcp?key=SECRET-q#SECRET-f"}},
                "slash": {{"url": "https://me:SECRET/p@host.test/mcp"}},
                "six": {{"url": "http://[::1]/mcp"}}}},
              "projects": {{{key}: {{"mcpServers": {{
                "l": {{"command": "npx", "args": ["-y", "SECRET-arg"],
                       "env": {{"TOKEN": "SECRET-env"}}}}}}}},
                "/elsewhere": {{"mcpServers": {{"no": {{"command": "no"}}}}}}}}}}"#
        ),
    );
    fs::write(
        fake.folder().join(".mcp.json"),
        r#"{"mcpServers": {"p": {"command": "run"}}}"#,
    )
    .unwrap();
    let claude = servers(&fake.claude());
    assert!(!format!("{claude:?}").contains("SECRET"), "{claude:?}");
    let seen: Vec<_> = claude
        .iter()
        .map(|s| (s.name.as_str(), s.scope, s.target.clone()))
        .collect();
    use McpScope::{Local, Project, User};
    assert_eq!(
        seen,
        [
            ("six", User, web("http://[::1]/…")),
            ("slash", User, web("https://[hidden]")),
            ("u", User, web("https://host.test:8/…")),
            ("l", Local, command("npx", 2)),
            ("p", Project, command("run", 0)),
        ]
    );
    assert_eq!(claude[2].secret_names, ["Authorization"]);
    assert_eq!(claude[3].secret_names, ["TOKEN"]);

    fake.set(
        "config.toml",
        "[mcp_servers.c]\ncommand = \"a\"\nargs = [\"SECRET-arg\"]\nenv = { TOKEN = \"SECRET-env\" }\n\
         env_vars = [\"HOME\"]\n\n[mcp_servers.w]\nurl = \"https://host.test/SECRET-path?k=SECRET-q\"\nenabled = false\n\
         bearer_token_env_var = \"sk-SECRET\"\n[mcp_servers.w.http_headers]\nX-Key = \"SECRET-h\"\n",
    );
    let codex = servers(&fake.codex());
    assert!(!format!("{codex:?}").contains("SECRET"), "{codex:?}");
    assert_eq!(codex[0].secret_names, ["TOKEN", "HOME"]);
    assert_eq!(codex[1].secret_names, ["X-Key", "bearer_token_env_var"]);
    assert_eq!(
        (codex[0].enabled, codex[1].enabled),
        (Some(true), Some(false))
    );
    assert_eq!(codex[1].target, web("https://host.test/…"));

    assert_eq!(fake.get("calls"), "", "listing started the tool");
}

// Bug: a damaged or unknown file is shown as an empty list, or changed.
#[test]
fn a_file_that_cannot_be_understood_is_not_an_empty_list() {
    let fake = Fake::new();
    assert_eq!(servers(&fake.claude()), []);
    assert_eq!(servers(&fake.codex()), []);
    for text in [
        "",
        "[]",
        "{\"mcpServers\": [",
        r#"{"mcpServers": {"a": {}}}"#,
    ] {
        fake.set("settings.json", text);
        assert_eq!(
            fake.claude().servers().unwrap(),
            McpListing::Unknown,
            "{text:?}"
        );
    }
    failed_text(
        fake.claude()
            .run(&McpAction::Add(new_server("a", McpScope::User))),
    );
    assert_eq!(fake.get("calls"), "");

    for text in [
        "mcp_servers = 1",
        "[mcp_servers.a]\nargs = []",
        "token = \"SECRET",
    ] {
        fake.set("config.toml", text);
        assert_eq!(
            fake.codex().servers().unwrap(),
            McpListing::Unknown,
            "{text:?}"
        );
        failed_text(
            fake.codex()
                .run(&McpAction::Add(new_server("b", McpScope::User))),
        );
        assert_eq!(fake.get("config.toml"), text);
    }
}

// Bugs: a key is passed as an argument or printed by Debug; a local server is added from the
// wrong folder.
#[test]
fn claude_gets_a_new_server_on_standard_input_from_the_views_folder() {
    let fake = Fake::new();
    let key = fake.key();
    let next =
        format!(r#"{{"projects": {{{key}: {{"mcpServers": {{"a": {{"command": "npx"}}}}}}}}}}"#);
    fake.set("next", &next);
    let add = McpAction::Add(new_server("a", McpScope::Local));
    assert!(!format!("{add:?}").contains("SECRET"), "{add:?}");

    fake.claude().run(&add).unwrap();
    assert_eq!(fake.get("calls"), "mcp add-json -s local a -\n");
    let sent: serde_json::Value = serde_json::from_str(&fake.get("input")).unwrap();
    assert_eq!(sent["env"]["TOKEN"], "SECRET-env \"quoted\"");
    assert_eq!(sent["args"][0], "--key=SECRET-arg");
    assert_eq!(
        Path::new(&fake.get("folder")).canonicalize().unwrap(),
        fake.folder().canonicalize().unwrap()
    );
}

// Bugs: a failed add is shown as done; the tool's error text carries a key.
#[test]
fn a_failed_add_is_not_done_and_its_error_holds_no_key() {
    let fake = Fake::new();
    let add = McpAction::Add(new_server("a", McpScope::User));
    // The tool says all is well and saves nothing.
    failed_text(fake.claude().run(&add));

    fake.set(
        "fail",
        "bad entry {\"TOKEN\":\"SECRET-env \\\"quoted\\\"\"} --key=SECRET-arg (SECRET-arg)",
    );
    let text = failed_text(fake.claude().run(&add));
    assert!(text.contains("bad entry"), "{text}");
    assert!(!text.contains("SECRET"), "{text}");

    // The path of an address can be the key itself.
    let mut add = new_server("w", McpScope::User);
    add.target = NewMcpTarget::Web {
        transport: WebTransport::Http,
        address: "https://host.test/s/SECRET-path-token/mcp".into(),
        headers: Vec::new(),
    };
    let add = McpAction::Add(add);
    assert!(!format!("{add:?}").contains("SECRET"), "{add:?}");
    fake.set(
        "fail",
        "no route /s/SECRET-path-token/mcp (SECRET-path-token)",
    );
    let text = failed_text(fake.claude().run(&add));
    assert!(text.contains("no route"), "{text}");
    assert!(!text.contains("SECRET"), "{text}");
}

// Bug: a name is read by the tool as an option.
#[test]
fn a_name_that_is_an_option_never_reaches_the_tool() {
    let fake = Fake::new();
    failed_text(
        fake.claude()
            .run(&McpAction::Add(new_server("-s", McpScope::User))),
    );
    fake.set(
        "settings.json",
        r#"{"mcpServers": {"-s": {"command": "a"}}}"#,
    );
    failed_text(fake.claude().run(&McpAction::Remove {
        name: "-s".into(),
        scope: McpScope::User,
    }));
    assert_eq!(fake.get("calls"), "");
}

// Bug: a change to config.toml loses what it did not name.
#[test]
fn codex_changes_keep_the_rest_of_the_config() {
    let fake = Fake::new();
    let before = "# my settings\n\n# about a\n[mcp_servers.a]\ncommand = \"a\"\n\n\
                  # about plugins\n[plugins.\"x@y\"]\nenabled = true # why\n";
    fake.set("config.toml", before);
    let codex = fake.codex();
    codex
        .run(&McpAction::Add(new_server("b", McpScope::User)))
        .unwrap();
    let added = fake.get("config.toml");
    for part in before.split("\n\n") {
        assert!(added.contains(part.trim_end()), "{part:?} lost:\n{added}");
    }
    assert!(added.contains("[mcp_servers.b]"), "{added}");

    codex
        .run(&McpAction::Disable {
            name: "b".into(),
            scope: McpScope::User,
        })
        .unwrap();
    assert_eq!(servers(&codex)[1].enabled, Some(false));
    codex
        .run(&McpAction::Enable {
            name: "b".into(),
            scope: McpScope::User,
        })
        .unwrap();
    assert_eq!(servers(&codex)[1].enabled, Some(true));

    codex
        .run(&McpAction::Remove {
            name: "a".into(),
            scope: McpScope::User,
        })
        .unwrap();
    let left = fake.get("config.toml");
    assert!(!left.contains("mcp_servers.a]"), "{left}");
    for kept in ["# my settings", "# about plugins", "enabled = true # why"] {
        assert!(left.contains(kept), "{kept:?} lost:\n{left}");
    }
    assert_eq!(servers(&codex).len(), 1);

    codex
        .run(&McpAction::Add(new_server("p", McpScope::Project)))
        .unwrap();
    assert_eq!(servers(&codex)[1].scope, McpScope::Project);
    assert_eq!(fake.get("config.toml"), left);
    assert_eq!(fake.get("calls"), "");
}

// Bugs: a check's answer is misread; an unknown answer is shown as no servers; a failed check
// quotes what it listed.
#[test]
fn a_check_gives_each_servers_state_and_nothing_else() {
    let fake = Fake::new();
    fake.set(
        "out",
        "Checking MCP server health…\n\n\
         claude.ai Drive: https://x.test/mcp?k=SECRET - ✔ Connected\n\
         plugin:a:b: npx - y - ! Needs authentication\n\
         c: run SECRET - ✘ Failed to connect\n\
         d: run - ⏸ Pending approval\n",
    );
    let result = |name: &str, state| McpCheck {
        name: name.into(),
        state,
    };
    assert_eq!(
        fake.claude().check().unwrap(),
        McpChecks::Results(vec![
            result("claude.ai Drive", McpState::Connected),
            result("plugin:a:b", McpState::NeedsSignIn),
            result("c", McpState::Failed),
            result("d", McpState::Other),
        ])
    );
    fake.set("out", "something new");
    assert_eq!(fake.claude().check().unwrap(), McpChecks::Unknown);

    fake.set(
        "out",
        r#"[{"name": "a", "auth_status": "not_logged_in"}, {"name": "b"}]"#,
    );
    assert_eq!(
        fake.codex().check().unwrap(),
        McpChecks::Results(vec![
            result("a", McpState::NeedsSignIn),
            result("b", McpState::Other),
        ])
    );

    fake.set("out", "x: SECRET-listed");
    fake.set("fail", "");
    let failed = fake.claude().check().unwrap_err().to_string();
    assert!(!failed.contains("SECRET"), "{failed}");
}
