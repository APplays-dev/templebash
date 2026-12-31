//! `claude mcp`, and the files where Claude Code keeps its servers.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::mcp::{Raw, Read, Saved, change, checked, keys_of, listing, physical, read};
use crate::process::{Call, run_with};
use crate::{
    Cancel, Limits, McpAction, McpAdapter, McpCheck, McpChecks, McpListing, McpScope, McpState,
    NewMcpServer, NewMcpTarget, PluginError, Tool, agent, holds, safe_name,
};

pub struct ClaudeMcp {
    /// An empty path, or one with no file, answers [`PluginError::NotInstalled`].
    pub program: PathBuf,
    /// `~/.claude.json`: the user's servers, and each folder's local ones.
    pub settings: PathBuf,
    /// The view's folder: where its local and project servers belong.
    pub folder: Option<PathBuf>,
    pub limits: Limits,
}

/// A saved file. Each of its servers is read by itself.
#[derive(Deserialize)]
struct File {
    #[serde(default, rename = "mcpServers")]
    servers: BTreeMap<String, Value>,
    #[serde(default)]
    projects: BTreeMap<String, Value>,
}

/// A folder's entry. It and each of its servers are read by themselves.
#[derive(Deserialize)]
struct Project {
    #[serde(default, rename = "mcpServers")]
    servers: BTreeMap<String, Value>,
}

/// One server. Fields this version does not know are ignored.
#[derive(Deserialize)]
struct Entry {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    url: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

/// `None` when the file is there and cannot be understood.
fn parse(path: &Path) -> Result<Option<File>, PluginError> {
    let text = match read(path) {
        Ok(Some(text)) => text,
        Ok(None) => "{}".to_owned(),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    // As Windows PowerShell 5 writes it, and Claude Code accepts it.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    // serde would also take a list for this struct, and find no servers in it.
    if !text.trim_start().starts_with('{') {
        return Ok(None);
    }
    Ok(serde_json::from_str(text).ok())
}

/// The names Claude Code may have saved this folder's local servers under: the folder, and the
/// top of its git checkout.
fn project_keys(folder: &Path) -> Vec<String> {
    let mut folders = vec![folder.to_owned()];
    // On Windows this would give a `\\?\` path, which Claude Code does not use.
    if cfg!(unix) {
        folders.extend(folder.canonicalize());
    }
    folders.extend(
        folder
            .ancestors()
            .find(|a| a.join(".git").exists())
            .map(Path::to_owned),
    );
    let mut keys = Vec::new();
    for folder in folders {
        let text = folder.to_string_lossy().into_owned();
        if cfg!(windows) {
            keys.push(text.replace('\\', "/"));
        }
        keys.push(text);
    }
    keys
}

/// Every text under `value`, whatever it was meant to be.
fn texts(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Number(number) => out.push(number.to_string()),
        Value::Array(all) => all.iter().for_each(|v| texts(v, out)),
        Value::Object(all) => all.values().for_each(|v| texts(v, out)),
        Value::Null | Value::Bool(_) => {}
    }
}

/// The keys of a server, also of one that cannot be listed.
fn keys_in(server: &Value) -> Vec<String> {
    let (mut args, mut values) = (Vec::new(), Vec::new());
    texts(&server["args"], &mut args);
    texts(&server["env"], &mut values);
    texts(&server["headers"], &mut values);
    let values: Vec<_> = values.into_iter().map(|v| (String::new(), v)).collect();
    keys_of(&args, server["url"].as_str(), &values)
}

/// Adds the server, unless its name is already listed for this scope. `file` is the project's
/// file it is in. `None` when it cannot be understood. `hide` gets its keys either way.
fn take(
    all: &mut Vec<Saved>,
    hide: &mut Vec<String>,
    scope: McpScope,
    name: &str,
    server: Value,
    file: Option<&Path>,
) -> Option<()> {
    hide.extend(keys_in(&server));
    if all
        .iter()
        .any(|s| s.server.scope == scope && s.server.name == name)
    {
        return Some(());
    }
    let entry: Entry = serde_json::from_value(server).ok()?;
    let raw = Raw {
        command: entry.command,
        args: entry.args,
        url: entry.url,
        values: entry.env.into_iter().chain(entry.headers).collect(),
        names: Vec::new(),
    };
    let mut saved = Saved::new(name, scope, None, raw)?;
    saved.file = file.map(Path::to_owned);
    all.push(saved);
    Some(())
}

/// What `claude mcp add-json` takes.
fn definition(new: &NewMcpServer) -> String {
    let map = |pairs: &[(String, String)]| {
        pairs
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    match &new.target {
        NewMcpTarget::Command { program, args, env } => {
            json!({"type": "stdio", "command": program, "args": args, "env": map(env)})
        }
        // `run` has refused SSE, which is not offered for Claude Code.
        NewMcpTarget::Web {
            address, headers, ..
        } => {
            json!({"type": "http", "url": address, "headers": map(headers)})
        }
    }
    .to_string()
}

/// The lines of `claude mcp list`: `name: target - mark status`. The target is dropped, as it
/// can hold a key.
fn parse_checks(text: &str) -> McpChecks {
    let results: Vec<McpCheck> = text
        .lines()
        .filter_map(|line| {
            let (server, status) = line.trim().rsplit_once(" - ")?;
            let status = status.strip_prefix(['✔', '✓', '✘', '✗', '!', '⚠', '⏸'])?;
            let status = status.trim_start_matches('\u{fe0f}').trim();
            let (name, _) = server.split_once(": ")?;
            let state = if status.starts_with("Connected") {
                McpState::Connected
            } else if status.starts_with("Needs authentication") {
                McpState::NeedsSignIn
            } else if status.starts_with("Failed") {
                McpState::Failed
            } else {
                McpState::Other
            };
            Some(McpCheck {
                name: name.to_owned(),
                state,
            })
        })
        .collect();
    if results.is_empty() && !text.contains("No MCP servers configured") {
        McpChecks::Unknown
    } else {
        McpChecks::Results(results)
    }
}

impl ClaudeMcp {
    fn saved(&self) -> Read {
        self.read_all(&mut Vec::new())
    }

    /// The listed servers. `hide` gets the keys of every entry read, listed or left out.
    fn read_all(&self, hide: &mut Vec<String>) -> Read {
        let Some(mut file) = parse(&self.settings)? else {
            return Ok(None);
        };
        let mut all = Vec::new();
        for (name, server) in file.servers {
            if take(&mut all, hide, McpScope::User, &name, server, None).is_none() {
                return Ok(None);
            }
        }
        if let Some(folder) = &self.folder {
            for key in project_keys(folder) {
                let project = file.projects.remove(&key);
                let project = project.and_then(|p| serde_json::from_value::<Project>(p).ok());
                for (name, server) in project.into_iter().flat_map(|p| p.servers) {
                    // One that cannot be understood is left out, and the others are listed.
                    take(&mut all, hide, McpScope::Local, &name, server, None);
                }
            }
            // Claude Code reads the `.mcp.json` of the folder and of each one above it, and the
            // nearest has the last word.
            for above in physical(folder).ancestors() {
                let file = above.join(".mcp.json");
                let Some(shared) = parse(&file)? else {
                    return Ok(None);
                };
                for (name, server) in shared.servers {
                    // Left out like a local one, as Claude Code does.
                    take(
                        &mut all,
                        hide,
                        McpScope::Project,
                        &name,
                        server,
                        Some(&file),
                    );
                }
            }
        }
        Ok(Some(all))
    }

    fn installed(&self) -> Result<(), PluginError> {
        if self.program.is_file() {
            Ok(())
        } else {
            Err(PluginError::NotInstalled(Tool::Claude))
        }
    }

    /// The folder a change in `scope` is made from: `None` is the home folder.
    fn folder_of(&self, scope: McpScope) -> Result<Option<&Path>, PluginError> {
        match (scope, &self.folder) {
            (McpScope::User, _) => Ok(None),
            (_, Some(folder)) => Ok(Some(folder)),
            (_, None) => Err(PluginError::Failed(
                "the folder of this view is not known".to_owned(),
            )),
        }
    }
}

impl McpAdapter for ClaudeMcp {
    fn tool(&self) -> Tool {
        Tool::Claude
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn servers(&self) -> Result<McpListing, PluginError> {
        self.installed()?;
        listing(self.saved())
    }

    fn check(&self) -> Result<McpChecks, PluginError> {
        let mut hide = Vec::new();
        let saved = self.read_all(&mut hide);
        checked(saved, |keys| {
            hide.extend_from_slice(keys);
            let call = Call {
                folder: self.folder.as_deref(),
                hide: &hide,
                private_output: true,
                ..Call::default()
            };
            let args = &["mcp", "list"];
            run_with(Tool::Claude, &self.program, args, &self.limits, call)
        })
        .map(|text| parse_checks(&text))
    }

    fn run(&self, action: &McpAction) -> Result<(), PluginError> {
        if matches!(action, McpAction::Enable { .. } | McpAction::Disable { .. }) {
            return Err(PluginError::Unsupported(Tool::Claude));
        }
        self.installed()?;
        if let McpAction::Add(new) = action {
            holds(agent(Tool::Claude), &new.target).map_err(PluginError::Failed)?;
        }
        let hide = RefCell::new(Vec::new());
        change(
            || self.read_all(&mut hide.borrow_mut()),
            &self.limits.cancel,
            action,
            |scope, file, keys| {
                let word = scope.as_str();
                let (args, input) = match action {
                    McpAction::Add(new) => (
                        vec!["mcp", "add-json", "-s", word, &new.name, "-"],
                        Some(definition(new)),
                    ),
                    McpAction::Remove { name, .. } if safe_name(name) => {
                        (vec!["mcp", "remove", name, "-s", word], None)
                    }
                    McpAction::Remove { name, .. } => {
                        return Err(PluginError::Failed(format!(
                            "{name:?} is not a server name"
                        )));
                    }
                    McpAction::Enable { .. } | McpAction::Disable { .. } => {
                        return Err(PluginError::Unsupported(Tool::Claude));
                    }
                };
                // `claude mcp remove` changes only the file of the folder it is run in.
                let folder = match file.and_then(Path::parent) {
                    Some(folder) => Some(folder),
                    None => self.folder_of(scope)?,
                };
                let call = Call {
                    folder,
                    input,
                    hide: &[keys, &hide.borrow()].concat(),
                    ..Call::default()
                };
                run_with(Tool::Claude, &self.program, &args, &self.limits, call).map(drop)
            },
        )
    }
}
