//! Servers kept in a JSON file: the user's own settings of the agents added in 0.6.0. Their own
//! `mcp add` is never run, because it takes values as arguments, which other programs can read.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::mcp::{Raw, Read, Saved, change, listing, read};
use crate::{
    Cancel, Limits, McpAction, McpAdapter, McpChecks, McpListing, McpScope, NewMcpTarget,
    PluginError, Tool, WebTransport, agent, holds, json_edit, saved_file,
};

/// How one agent writes its servers.
pub(crate) struct Shape {
    pub root: &'static str,
    /// The value of `type` on a server run by a command.
    pub command_type: Option<&'static str>,
    pub http: Option<WebKeys>,
    pub sse: Option<WebKeys>,
}

pub(crate) struct WebKeys {
    pub address: &'static str,
    /// The value of `type`.
    pub kind: Option<&'static str>,
    pub headers: Option<&'static str>,
}

const fn web(address: &'static str, kind: Option<&'static str>) -> Option<WebKeys> {
    Some(WebKeys {
        address,
        kind,
        headers: None,
    })
}

const fn shape(
    command_type: Option<&'static str>,
    http: Option<WebKeys>,
    sse: Option<WebKeys>,
) -> Shape {
    Shape {
        root: "mcpServers",
        command_type,
        http,
        sse,
    }
}

/// Each agent's file under the home folder, and its form. Cursor's was checked with
/// `cursor-agent` 2026.12.04; the others are from their documents.
static PLACES: [(Tool, &str, Shape); 5] = [
    (
        Tool::Gemini,
        ".gemini/settings.json",
        shape(None, web("httpUrl", None), web("url", None)),
    ),
    (
        Tool::Antigravity,
        ".gemini/config/mcp_config.json",
        shape(None, web("serverUrl", None), None),
    ),
    (
        Tool::Copilot,
        ".copilot/mcp-config.json",
        shape(
            Some("local"),
            web("url", Some("http")),
            web("url", Some("sse")),
        ),
    ),
    (
        Tool::Devin,
        ".config/devin/mcp_config.json",
        shape(None, None, None),
    ),
    (
        Tool::Cursor,
        ".cursor/mcp.json",
        shape(None, web("url", None), None),
    ),
];

struct FileMcp {
    tool: Tool,
    shape: &'static Shape,
    file: PathBuf,
    program: PathBuf,
    limits: Limits,
}

/// The adapter of an agent whose servers are in a JSON file; `None` for any other agent. These
/// agents are offered the user's own servers only, so the view's folder is not looked at.
pub(crate) fn adapter(
    tool: Tool,
    program: PathBuf,
    _folder: Option<PathBuf>,
) -> Option<Box<dyn McpAdapter>> {
    let home = env::home_dir().filter(|home| home.is_absolute())?;
    let adapter = in_home(tool, program, &home)?;
    Some(Box::new(adapter))
}

fn in_home(tool: Tool, program: PathBuf, home: &Path) -> Option<FileMcp> {
    let (_, file, shape) = PLACES.iter().find(|(of, ..)| *of == tool)?;
    Some(FileMcp {
        tool,
        shape,
        file: home.join(file),
        program,
        limits: Limits::default(),
    })
}

/// `None` when the entry cannot be understood.
fn entry(name: &str, value: &Value) -> Option<Saved> {
    let table = value.as_object()?;
    let text = |key: &str| match table.get(key) {
        Some(value) => value.as_str().map(|text| Some(text.to_owned())),
        None => Some(None),
    };
    let args = match table.get("args") {
        Some(args) => args
            .as_array()?
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?,
        None => Vec::new(),
    };
    let mut values = Vec::new();
    for key in ["env", "headers"] {
        let Some(pairs) = table.get(key) else {
            continue;
        };
        for (name, value) in pairs.as_object()? {
            // A number written by hand is as secret as a text.
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            values.push((name.clone(), value));
        }
    }
    let raw = Raw {
        command: text("command")?,
        args,
        url: text("httpUrl")?.or(text("serverUrl")?).or(text("url")?),
        values,
        names: Vec::new(),
    };
    Saved::new(name, McpScope::User, None, raw)
}

fn object(pairs: &[(String, String)]) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(name, v)| (name.clone(), Value::from(v.as_str())))
            .collect::<Map<_, _>>(),
    )
}

/// The new server's own object; `None` for a kind this form has no place for.
fn definition(shape: &Shape, target: &NewMcpTarget) -> Option<Value> {
    let mut entry = Map::new();
    let kind = match target {
        NewMcpTarget::Command { program, args, env } => {
            entry.insert("command".to_owned(), json!(program));
            entry.insert("args".to_owned(), json!(args));
            if !env.is_empty() {
                entry.insert("env".to_owned(), object(env));
            }
            shape.command_type
        }
        NewMcpTarget::Web {
            transport,
            address,
            headers,
        } => {
            let keys = match transport {
                WebTransport::Http => shape.http.as_ref()?,
                WebTransport::Sse => shape.sse.as_ref()?,
            };
            entry.insert(keys.address.to_owned(), json!(address));
            if !headers.is_empty() {
                entry.insert(keys.headers?.to_owned(), object(headers));
            }
            keys.kind
        }
    };
    if let Some(kind) = kind {
        entry.insert("type".to_owned(), json!(kind));
    }
    Some(Value::Object(entry))
}

impl FileMcp {
    fn saved(&self) -> Read {
        let text = match read(&self.file) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(Some(Vec::new())),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if text.trim().is_empty() {
            return Ok(Some(Vec::new()));
        }
        let Ok(Value::Object(top)) = serde_json::from_str(&text) else {
            return Ok(None);
        };
        Ok(match top.get(self.shape.root) {
            None => Some(Vec::new()),
            Some(all) => all
                .as_object()
                .and_then(|all| all.iter().map(|(name, v)| entry(name, v)).collect()),
        })
    }

    fn installed(&self) -> Result<(), PluginError> {
        if self.program.is_file() {
            Ok(())
        } else {
            Err(PluginError::NotInstalled(self.tool))
        }
    }
}

impl McpAdapter for FileMcp {
    fn tool(&self) -> Tool {
        self.tool
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn servers(&self) -> Result<McpListing, PluginError> {
        self.installed()?;
        listing(self.saved())
    }

    fn check(&self) -> Result<McpChecks, PluginError> {
        Err(PluginError::Unsupported(self.tool))
    }

    fn run(&self, action: &McpAction) -> Result<(), PluginError> {
        self.installed()?;
        let unsupported = || PluginError::Unsupported(self.tool);
        match action {
            McpAction::Add(new) => {
                holds(agent(self.tool), &new.target).map_err(PluginError::Failed)?;
                if new.scope != McpScope::User {
                    return Err(unsupported());
                }
            }
            McpAction::Remove { .. } => {}
            McpAction::Enable { .. } | McpAction::Disable { .. } => return Err(unsupported()),
        }
        change(
            || self.saved(),
            &self.limits.cancel,
            action,
            |_, _, _| {
                if self.limits.cancel.stops() {
                    return Err(PluginError::Cancelled);
                }
                if let Some(folder) = self.file.parent() {
                    fs::create_dir_all(folder)?;
                }
                let root = self.shape.root;
                saved_file::edit(&self.file, |text| {
                    let new = match action {
                        McpAction::Add(new) => {
                            let entry =
                                definition(self.shape, &new.target).ok_or_else(unsupported)?;
                            json_edit::put(text, root, &new.name, &entry)
                        }
                        McpAction::Remove { name, .. } => json_edit::take(text, root, name),
                        McpAction::Enable { .. } | McpAction::Disable { .. } => {
                            return Err(unsupported());
                        }
                    };
                    new.map_err(|e| {
                        let why = format!("line {}, column {}: {}", e.line, e.column, e.why);
                        saved_file::refused(&self.file, &why)
                    })
                })
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{McpServer, McpTarget, NewMcpServer};

    const SAMPLE: &str = "{\n    \"theme\": \"dark\",\n    \"mcpServers\": {\n        \
        \"old\": { \"command\": \"run\", \"env\": { \"KEY\": \"secret-old-value\" } }\n    },\n    \
        \"last\": [1, 2]\n}\n";

    fn adapter_in(home: &Path, tool: Tool) -> FileMcp {
        let program = home.join("program");
        fs::write(&program, "").unwrap();
        in_home(tool, program, home).unwrap()
    }

    fn servers(adapter: &FileMcp) -> Vec<McpServer> {
        match adapter.servers().unwrap() {
            McpListing::Servers(all) => all,
            McpListing::Unknown => panic!("unknown"),
        }
    }

    fn add(target: NewMcpTarget) -> McpAction {
        McpAction::Add(NewMcpServer {
            name: "docs".to_owned(),
            scope: McpScope::User,
            target,
        })
    }

    fn web(transport: WebTransport) -> NewMcpTarget {
        NewMcpTarget::Web {
            transport,
            address: "https://host.test/mcp".to_owned(),
            headers: Vec::new(),
        }
    }

    fn command() -> NewMcpTarget {
        NewMcpTarget::Command {
            program: "npx".to_owned(),
            args: vec!["server".to_owned()],
            env: vec![("TOKEN".to_owned(), "secret-new-value".to_owned())],
        }
    }

    // Bugs: a server is written under a key the agent does not read, into the wrong file, or
    // the rest of the user's settings changes; a value is listed.
    #[test]
    fn each_agent_lists_adds_and_removes_in_its_own_form() {
        let command_entry = json!({
            "command": "npx", "args": ["server"], "env": {"TOKEN": "secret-new-value"}
        });
        let mut copilot = command_entry.clone();
        copilot["type"] = json!("local");
        let url = "https://host.test/mcp";
        let cases = [
            (Tool::Gemini, command(), command_entry.clone()),
            (
                Tool::Gemini,
                web(WebTransport::Http),
                json!({"httpUrl": url}),
            ),
            (Tool::Gemini, web(WebTransport::Sse), json!({"url": url})),
            (
                Tool::Antigravity,
                web(WebTransport::Http),
                json!({"serverUrl": url}),
            ),
            (Tool::Copilot, command(), copilot),
            (
                Tool::Copilot,
                web(WebTransport::Sse),
                json!({"url": url, "type": "sse"}),
            ),
            (Tool::Devin, command(), command_entry.clone()),
            (Tool::Cursor, command(), command_entry),
            (Tool::Cursor, web(WebTransport::Http), json!({"url": url})),
        ];
        for (tool, target, expected) in cases {
            let home = tempfile::tempdir().unwrap();
            let adapter = adapter_in(home.path(), tool);
            fs::create_dir_all(adapter.file.parent().unwrap()).unwrap();
            fs::write(&adapter.file, SAMPLE).unwrap();
            let listed = servers(&adapter);
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].secret_names, ["KEY"]);
            assert!(!format!("{listed:?}").contains("secret-"), "{listed:?}");

            adapter.run(&add(target)).unwrap();
            let text = fs::read_to_string(&adapter.file).unwrap();
            let all: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(all["mcpServers"]["docs"], expected, "{tool:?}");
            let docs = &servers(&adapter)[0];
            assert_eq!(docs.name, "docs");
            assert_eq!(docs.enabled, None);
            assert_eq!(
                matches!(docs.target, McpTarget::Web { .. }),
                expected.get("command").is_none()
            );

            let remove = McpAction::Remove {
                name: "docs".to_owned(),
                scope: McpScope::User,
            };
            adapter.run(&remove).unwrap();
            assert_eq!(fs::read_to_string(&adapter.file).unwrap(), SAMPLE);
        }
    }

    // Bugs: a file with comments or a broken one is rewritten; the error quotes a key; a missing
    // file cannot be added to.
    #[test]
    fn a_damaged_file_stays_and_a_missing_one_is_made() {
        let home = tempfile::tempdir().unwrap();
        let adapter = adapter_in(home.path(), Tool::Cursor);
        adapter.run(&add(command())).unwrap();
        assert_eq!(servers(&adapter).len(), 1);

        for bad in [
            "{ // mine\n \"mcpServers\": {} }",
            "{\"mcpServers\": {\"a\": {\"env\": {\"K\": \"secret\"}}",
            "{\"mcpServers\": []}",
        ] {
            fs::write(&adapter.file, bad).unwrap();
            assert_eq!(adapter.servers().unwrap(), McpListing::Unknown, "{bad}");
            let error = adapter.run(&add(command())).unwrap_err().to_string();
            assert!(!error.contains("secret"), "{error}");
            assert_eq!(fs::read_to_string(&adapter.file).unwrap(), bad);
        }
    }
}
