//! Servers kept as `[mcp_servers]` in a TOML file: Codex's, with its `codex mcp list`, and
//! Grok's. One code reads and writes both; what differs is in [`Dialect`].

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, Value, value};

use crate::codex::{edit, implicit_table, parse_config, put_enabled};
use crate::mcp::{Raw, Read, Saved, change, checked, keys_of, listing, physical, read};
use crate::process::{Call, run_with};
use crate::{
    Cancel, Limits, McpAction, McpAdapter, McpCheck, McpChecks, McpListing, McpScope, McpState,
    NewMcpTarget, PluginError, Tool, WebTransport, agent, holds,
};

pub struct CodexMcp {
    pub program: PathBuf,
    /// `~/.codex/config.toml`: the user's servers.
    pub config: PathBuf,
    /// The view's folder, whose `.codex/config.toml` holds the project's servers.
    pub folder: Option<PathBuf>,
    pub limits: Limits,
}

/// What differs between the agents that keep `[mcp_servers]`.
#[derive(Clone, Copy)]
struct Dialect {
    tool: Tool,
    /// The key of a web server's headers.
    headers: &'static str,
    /// The value of `type` on an SSE server; `None` when it is not offered.
    sse: Option<&'static str>,
    /// Whether templebash turns its servers on and off.
    on_off: bool,
    /// A list at the top of the file that also turns servers off, by name.
    off_list: Option<&'static str>,
}

const CODEX: Dialect = Dialect {
    tool: Tool::Codex,
    headers: "http_headers",
    sse: None,
    on_off: true,
    off_list: None,
};

/// Checked with `grok` 2.0.15.
const GROK: Dialect = Dialect {
    tool: Tool::Grok,
    headers: "headers",
    sse: Some("sse"),
    on_off: false,
    off_list: Some("disabled_mcp_servers"),
};

/// Grok, which is offered the user's own servers only.
struct GrokMcp {
    program: PathBuf,
    /// `~/.grok/config.toml`.
    config: PathBuf,
    limits: Limits,
}

/// One agent's files.
struct Files<'a> {
    dialect: Dialect,
    program: &'a Path,
    config: &'a Path,
    folder: Option<&'a Path>,
    limits: &'a Limits,
}

/// The adapter of an agent whose servers are in a TOML file; `None` for any other agent.
pub(crate) fn adapter(
    tool: Tool,
    program: PathBuf,
    codex_config: &Path,
    folder: Option<PathBuf>,
) -> Option<Box<dyn McpAdapter>> {
    match tool {
        Tool::Codex => Some(Box::new(CodexMcp {
            program,
            config: codex_config.to_owned(),
            folder,
            limits: Limits::default(),
        })),
        Tool::Grok => Some(Box::new(GrokMcp {
            program,
            config: grok_config()?,
            limits: Limits::default(),
        })),
        _ => None,
    }
}

/// Grok's `config.toml`, in `GROK_HOME` when that is set, as Grok does it.
fn grok_config() -> Option<PathBuf> {
    env::var_os("GROK_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".grok")))
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join("config.toml"))
}

/// `None` for anything but text.
fn text(item: &Item) -> Option<String> {
    item.as_str().map(str::to_owned)
}

fn pairs(item: Option<&Item>) -> Option<Vec<(String, String)>> {
    let Some(item) = item else {
        return Some(Vec::new());
    };
    item.as_table_like()?
        .iter()
        .map(|(name, v)| Some((name.to_owned(), text(v)?)))
        .collect()
}

/// A variable's name. Anything else written there could be the token itself.
fn variable(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `None` when the entry cannot be understood.
fn entry(dialect: Dialect, name: &str, scope: McpScope, table: &dyn TableLike) -> Option<Saved> {
    let optional = |key| match table.get(key) {
        Some(item) => text(item).map(Some),
        None => Some(None),
    };
    let args = match table.get("args") {
        Some(item) => item
            .as_array()?
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?,
        None => Vec::new(),
    };
    let mut values = pairs(table.get("env"))?;
    values.extend(pairs(table.get(dialect.headers))?);
    // These take their values from the environment: the file holds names only.
    let mut names: Vec<String> = pairs(table.get("env_http_headers"))?
        .into_iter()
        .map(|(header, _)| header)
        .collect();
    if let Some(passed) = table.get("env_vars").and_then(Item::as_array) {
        names.extend(
            passed
                .iter()
                .filter_map(Value::as_str)
                .filter(|n| variable(n))
                .map(str::to_owned),
        );
    }
    if let Some(token) = optional("bearer_token_env_var")? {
        names.push(if variable(&token) {
            token
        } else {
            "bearer_token_env_var".to_owned()
        });
    }
    let enabled = match table.get("enabled") {
        Some(item) => item.as_bool()?,
        None => true,
    };
    let raw = Raw {
        command: optional("command")?,
        args,
        url: optional("url")?,
        values,
        names,
    };
    // Screens offer to turn on or off whatever has a state here.
    Saved::new(name, scope, dialect.on_off.then_some(enabled), raw)
}

/// `over` laid on `under`, table by table, as Codex lays a project's file on the user's.
fn join(under: &dyn TableLike, over: &dyn TableLike) -> Table {
    let mut joined = Table::new();
    for (key, item) in under.iter() {
        joined.insert(key, item.clone());
    }
    for (key, item) in over.iter() {
        let below = joined.get(key).and_then(Item::as_table_like);
        let item = match below.zip(item.as_table_like()) {
            Some((below, above)) => Item::Table(join(below, above)),
            None => item.clone(),
        };
        joined.insert(key, item);
    }
    joined
}

/// The file's servers, each one a table. `None` when the file cannot be understood.
fn servers_in(path: &Path) -> Result<Option<Table>, PluginError> {
    let text = match read(path) {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(Some(Table::new())),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let Ok(document) = parse_config(&text) else {
        return Ok(None);
    };
    let Some(servers) = document.get("mcp_servers") else {
        return Ok(Some(Table::new()));
    };
    let Some(servers) = servers.as_table_like() else {
        return Ok(None);
    };
    let tables = servers
        .iter()
        .all(|(_, server)| server.as_table_like().is_some());
    Ok(tables.then(|| join(&Table::new(), servers)))
}

fn strings(pairs: &[(String, String)]) -> Item {
    let table: InlineTable = pairs
        .iter()
        .map(|(name, v)| (name.as_str(), Value::from(v.as_str())))
        .collect();
    value(table)
}

/// The new server's own table.
fn definition(dialect: Dialect, target: &NewMcpTarget) -> Table {
    let mut table = Table::new();
    match target {
        NewMcpTarget::Command { program, args, env } => {
            table.insert("command", value(program.as_str()));
            if !args.is_empty() {
                table.insert("args", value(args.iter().collect::<Array>()));
            }
            if !env.is_empty() {
                table.insert("env", strings(env));
            }
        }
        // `run` has refused SSE where it is not offered.
        NewMcpTarget::Web {
            transport,
            address,
            headers,
        } => {
            table.insert("url", value(address.as_str()));
            if *transport == WebTransport::Sse
                && let Some(kind) = dialect.sse
            {
                table.insert("type", value(kind));
            }
            if !headers.is_empty() {
                table.insert(dialect.headers, strings(headers));
            }
        }
    }
    table
}

/// The position of the first table printed after `position`.
fn next_after(table: &Table, position: isize) -> Option<isize> {
    table
        .iter()
        .filter_map(|(_, item)| item.as_table())
        .flat_map(|t| {
            let own = t.position().filter(|p| *p > position && !t.is_implicit());
            [own, next_after(t, position)]
        })
        .flatten()
        .min()
}

/// Puts `text` above the table at `position`.
fn put_above(table: &mut Table, position: isize, text: &str) -> bool {
    for (_, item) in table.iter_mut() {
        let Some(t) = item.as_table_mut() else {
            continue;
        };
        if t.position() == Some(position) && !t.is_implicit() {
            let prefix = t.decor().prefix().and_then(|p| p.as_str()).unwrap_or("\n");
            let prefix = format!("{text}{}", prefix.trim_start_matches(['\r', '\n']));
            t.decor_mut().set_prefix(prefix);
            return true;
        }
        if put_above(t, position, text) {
            return true;
        }
    }
    false
}

/// The length of `text` up to the end of its last blank line, one that holds at most spaces and
/// tabs before its line ending. 0 without one.
fn through_last_blank(text: &str) -> usize {
    let mut end = 0;
    let mut kept = 0;
    for line in text.split_inclusive('\n') {
        end += line.len();
        if line.ends_with('\n') && line.trim().is_empty() {
            kept = end;
        }
    }
    kept
}

/// Takes a server out. A comment that a blank line sets apart from its section is not about it,
/// and stays.
fn remove(document: &mut DocumentMut, name: &str) -> Result<(), &'static str> {
    let removed = document
        .get_mut("mcp_servers")
        .and_then(Item::as_table_like_mut)
        .ok_or("`mcp_servers` is not a table")?
        .remove(name);
    let Some(Item::Table(removed)) = removed else {
        return Ok(());
    };
    let prefix = removed.decor().prefix().and_then(|p| p.as_str());
    let prefix = prefix.unwrap_or_default();
    let above = &prefix[..through_last_blank(prefix)];
    if !above.contains('#') {
        return Ok(());
    }
    let next = removed
        .position()
        .and_then(|p| next_after(document.as_table(), p));
    if !next.is_some_and(|next| put_above(document.as_table_mut(), next, above)) {
        let rest = document.trailing().as_str().unwrap_or_default();
        let line_end = if above.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let rest = format!("{line_end}{above}{rest}");
        document.set_trailing(rest);
    }
    Ok(())
}

/// Takes `name` out of the list that turns servers off, so that a server added under it is on.
fn forget_off(document: &mut DocumentMut, list: &str, name: &str) {
    let Some(off) = document.get_mut(list).and_then(Item::as_array_mut) else {
        return;
    };
    let named = |off: &Array| off.iter().position(|v| v.as_str() == Some(name));
    let mut found = named(off);
    while let Some(at) = found {
        let gone = off.remove(at);
        // The new first one takes the old one's spacing.
        if at == 0
            && let Some(first) = off.get_mut(0)
        {
            *first.decor_mut() = gone.decor().clone();
        }
        found = named(off);
    }
}

/// What one server of `codex mcp list --json` says about itself.
#[derive(Deserialize)]
struct Listed {
    name: String,
    auth_status: Option<String>,
}

/// Codex does not say whether a server connects, only whether it needs a sign-in.
fn parse_checks(text: &str) -> McpChecks {
    let Ok(all) = serde_json::from_str::<Vec<Listed>>(text) else {
        return McpChecks::Unknown;
    };
    McpChecks::Results(
        all.into_iter()
            .map(|s| McpCheck {
                name: s.name,
                state: match s.auth_status.as_deref() {
                    Some("not_logged_in") => McpState::NeedsSignIn,
                    _ => McpState::Other,
                },
            })
            .collect(),
    )
}

impl Files<'_> {
    /// The project's file in `folder`. `None` when it is the user's own file.
    fn config_in(&self, folder: &Path) -> Option<PathBuf> {
        let path = folder.join(".codex").join("config.toml");
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
        (real(&path) != real(self.config)).then_some(path)
    }

    /// The project's files that Codex reads in the view's folder: from the top of the git
    /// checkout down to the folder, each one over those before.
    fn project_configs(&self) -> Vec<PathBuf> {
        let Some(folder) = self.folder.map(physical) else {
            return Vec::new();
        };
        let top = folder.ancestors().position(|a| a.join(".git").exists());
        let mut files: Vec<PathBuf> = folder
            .ancestors()
            .take(top.unwrap_or(0) + 1)
            .filter_map(|above| self.config_in(above))
            .collect();
        files.reverse();
        files
    }

    fn saved(&self) -> Read {
        self.read_all(&mut Vec::new())
    }

    /// The listed servers. `hide` gets the keys of the entries left out.
    fn read_all(&self, hide: &mut Vec<String>) -> Read {
        let dialect = self.dialect;
        let Some(user) = servers_in(self.config)? else {
            return Ok(None);
        };
        let mut all = Vec::new();
        for (name, server) in user.iter() {
            let server = server.as_table_like();
            let Some(saved) = server.and_then(|t| entry(dialect, name, McpScope::User, t)) else {
                return Ok(None);
            };
            all.push(saved);
        }
        let mut project = Table::new();
        // The nearest file that names each server.
        let mut files = BTreeMap::new();
        for file in self.project_configs() {
            let Some(servers) = servers_in(&file)? else {
                return Ok(None);
            };
            project = join(&project, &servers);
            files.extend(
                servers
                    .iter()
                    .map(|(name, _)| (name.to_owned(), file.clone())),
            );
        }
        for (name, server) in project.iter() {
            let Some(table) = server.as_table_like() else {
                return Ok(None);
            };
            // A project may set only part of a server, such as `enabled = false`.
            let part = !table.contains_key("command") && !table.contains_key("url");
            let scope = McpScope::Project;
            let saved = match user.get(name).and_then(Item::as_table_like) {
                Some(base) if part => entry(dialect, name, scope, &join(base, table)),
                // Nothing to lay it on: no server. Its arguments can still be quoted in an error.
                None if part
                    && !table.contains_key("env")
                    && !table.contains_key(dialect.headers) =>
                {
                    let args = table.get("args").and_then(Item::as_array);
                    let args = args.into_iter().flat_map(Array::iter);
                    let args: Vec<String> = args
                        .filter_map(|arg| arg.as_str().map(str::to_owned))
                        .collect();
                    hide.extend(keys_of(&args, None, &[]));
                    continue;
                }
                _ => entry(dialect, name, scope, table),
            };
            let Some(mut saved) = saved else {
                return Ok(None);
            };
            saved.file = files.remove(name);
            all.push(saved);
        }
        Ok(Some(all))
    }

    fn installed(&self) -> Result<(), PluginError> {
        if self.program.is_file() {
            Ok(())
        } else {
            Err(PluginError::NotInstalled(self.dialect.tool))
        }
    }

    fn file_of(&self, scope: McpScope) -> Result<PathBuf, PluginError> {
        match scope {
            McpScope::User => Ok(self.config.to_owned()),
            McpScope::Project => self
                .folder
                .and_then(|folder| self.config_in(folder))
                .ok_or_else(|| {
                    PluginError::Failed("this folder has no project settings of its own".to_owned())
                }),
            McpScope::Local => Err(PluginError::Unsupported(self.dialect.tool)),
        }
    }

    fn run(&self, action: &McpAction) -> Result<(), PluginError> {
        self.installed()?;
        let dialect = self.dialect;
        // Neither has a local scope.
        match action {
            McpAction::Add(new) => {
                holds(agent(dialect.tool), &new.target).map_err(PluginError::Failed)?;
                self.file_of(new.scope)?;
            }
            McpAction::Remove { .. } => {}
            McpAction::Enable { .. } | McpAction::Disable { .. } if !dialect.on_off => {
                return Err(PluginError::Unsupported(dialect.tool));
            }
            McpAction::Enable { .. } | McpAction::Disable { .. } => {}
        }
        change(
            || self.saved(),
            &self.limits.cancel,
            action,
            |scope, found, _| {
                // The file that has the server; a new one goes where `file_of` says.
                let file = match found {
                    Some(file) => file.to_owned(),
                    None => self.file_of(scope)?,
                };
                if self.limits.cancel.stops() {
                    return Err(PluginError::Cancelled);
                }
                if let Some(folder) = file.parent() {
                    fs::create_dir_all(folder)?;
                }
                edit(&file, |document| {
                    if let Some(list) = dialect.off_list {
                        match action {
                            McpAction::Add(new) => forget_off(document, list, &new.name),
                            McpAction::Remove { name, .. } => forget_off(document, list, name),
                            McpAction::Enable { .. } | McpAction::Disable { .. } => {}
                        }
                    }
                    let (name, enabled) = match action {
                        McpAction::Add(new) => {
                            document
                                .entry("mcp_servers")
                                .or_insert_with(implicit_table)
                                .as_table_like_mut()
                                .ok_or("`mcp_servers` is not a table")?
                                .insert(&new.name, Item::Table(definition(dialect, &new.target)));
                            return Ok(());
                        }
                        McpAction::Remove { name, .. } => return remove(document, name),
                        McpAction::Enable { name, .. } => (name, true),
                        McpAction::Disable { name, .. } => (name, false),
                    };
                    let server = document
                        .get_mut("mcp_servers")
                        .and_then(|all| all.as_table_like_mut()?.get_mut(name))
                        .and_then(Item::as_table_like_mut)
                        .ok_or("the server's entry is not a table")?;
                    put_enabled(server, enabled);
                    Ok(())
                })
            },
        )
    }
}

impl CodexMcp {
    fn files(&self) -> Files<'_> {
        Files {
            dialect: CODEX,
            program: &self.program,
            config: &self.config,
            folder: self.folder.as_deref(),
            limits: &self.limits,
        }
    }
}

impl McpAdapter for CodexMcp {
    fn tool(&self) -> Tool {
        Tool::Codex
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn servers(&self) -> Result<McpListing, PluginError> {
        let files = self.files();
        files.installed()?;
        listing(files.saved())
    }

    fn check(&self) -> Result<McpChecks, PluginError> {
        let mut hide = Vec::new();
        let saved = self.files().read_all(&mut hide);
        checked(saved, |keys| {
            hide.extend_from_slice(keys);
            let call = Call {
                folder: self.folder.as_deref(),
                hide: &hide,
                private_output: true,
                ..Call::default()
            };
            let args = &["mcp", "list", "--json"];
            run_with(Tool::Codex, &self.program, args, &self.limits, call)
        })
        .map(|text| parse_checks(&text))
    }

    fn run(&self, action: &McpAction) -> Result<(), PluginError> {
        self.files().run(action)
    }
}

impl GrokMcp {
    fn files(&self) -> Files<'_> {
        Files {
            dialect: GROK,
            program: &self.program,
            config: &self.config,
            folder: None,
            limits: &self.limits,
        }
    }
}

impl McpAdapter for GrokMcp {
    fn tool(&self) -> Tool {
        Tool::Grok
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn servers(&self) -> Result<McpListing, PluginError> {
        let files = self.files();
        files.installed()?;
        listing(files.saved())
    }

    fn check(&self) -> Result<McpChecks, PluginError> {
        Err(PluginError::Unsupported(Tool::Grok))
    }

    fn run(&self, action: &McpAction) -> Result<(), PluginError> {
        self.files().run(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{McpServer, NewMcpServer};

    fn servers(adapter: &dyn McpAdapter) -> Vec<McpServer> {
        match adapter.servers().unwrap() {
            McpListing::Servers(all) => all,
            McpListing::Unknown => panic!("unknown"),
        }
    }

    // Bugs: a Grok server is written as Codex would; one added under a name that Grok has turned
    // off stays off; other text changes; a button to turn it off is offered.
    #[test]
    fn grok_adds_and_removes_in_its_own_form() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("grok");
        fs::write(&program, "").unwrap();
        let grok = GrokMcp {
            program,
            config: dir.path().join("config.toml"),
            limits: Limits::default(),
        };
        let before = "# mine\nmodel = \"x\"\ndisabled_mcp_servers = [\"web\", \"other\"]\n\n\
            [mcp_servers.old]\ncommand = \"run\"\n\n[mcp_servers.old.env]\nKEY = \"secret-old\"\n";
        fs::write(&grok.config, before).unwrap();
        grok.run(&McpAction::Add(NewMcpServer {
            name: "web".to_owned(),
            scope: McpScope::User,
            target: NewMcpTarget::Web {
                transport: WebTransport::Sse,
                address: "https://host.test/sse".to_owned(),
                headers: vec![("X-Key".to_owned(), "secret-new".to_owned())],
            },
        }))
        .unwrap();
        let kept = before.replace("\"web\", ", "");
        let added = "\n[mcp_servers.web]\nurl = \"https://host.test/sse\"\ntype = \"sse\"\n\
            headers = { X-Key = \"secret-new\" }\n";
        assert_eq!(
            fs::read_to_string(&grok.config).unwrap(),
            kept.clone() + added
        );
        let listed = servers(&grok);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|s| s.enabled.is_none()));
        assert!(!format!("{listed:?}").contains("secret-"), "{listed:?}");
        let off = McpAction::Disable {
            name: "web".to_owned(),
            scope: McpScope::User,
        };
        assert!(grok.run(&off).is_err());

        grok.run(&McpAction::Remove {
            name: "web".to_owned(),
            scope: McpScope::User,
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&grok.config).unwrap(), kept);
    }

    // Bug: a change turns every Windows line ending of the file into a Unix one.
    #[test]
    fn a_config_with_windows_line_endings_keeps_them() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("codex");
        fs::write(&program, "").unwrap();
        let codex = CodexMcp {
            program,
            config: dir.path().join("config.toml"),
            folder: None,
            limits: Limits::default(),
        };
        let before = "model = \"x\"\r\n\r\n[mcp_servers.old]\r\ncommand = \"run\"\r\n";
        fs::write(&codex.config, before).unwrap();
        let off = McpAction::Disable {
            name: "old".to_owned(),
            scope: McpScope::User,
        };
        codex.run(&off).unwrap();
        let after = fs::read_to_string(&codex.config).unwrap();
        assert_eq!(after, format!("{before}enabled = false\r\n"));
    }
}
