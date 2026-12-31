//! MCP servers: what the adapters share.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{
    Cancel, ClaudeMcp, Limits, PluginError, Tool, agent, agents, claude_settings, codex_config,
    find, mcp_file, mcp_toml, safe_name, search_dirs,
};

/// Where new servers can be found (BH-mcp-11). Opened in the browser, never contacted.
pub const MCP_REGISTRY_URL: &str = "https://registry.modelcontextprotocol.io/";

/// Where a server applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpScope {
    /// This folder, for this user only.
    Local,
    /// Every folder.
    User,
    /// This folder, in a file that is shared with the project.
    Project,
}

impl McpScope {
    /// `local`, `user` or `project`, as Claude Code's `-s` takes it and the screens say it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::User => "user",
            Self::Project => "project",
        }
    }
}

/// How a server is reached, without anything that can be a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpTarget {
    Command {
        program: String,
        argument_count: usize,
    },
    /// The scheme, host and port, then `/…` when there is a path: a path can hold a key.
    Web { address: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub name: String,
    pub scope: McpScope,
    pub target: McpTarget,
    /// The names of its variables and headers, never their values (BR-mcp-06).
    pub secret_names: Vec<String>,
    /// `None` when the tool cannot turn a server off.
    pub enabled: Option<bool>,
}

/// What to add. Its values are keys, so [`fmt::Debug`] shows only their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMcpServer {
    pub name: String,
    pub scope: McpScope,
    pub target: NewMcpTarget,
}

#[derive(Clone, PartialEq, Eq)]
pub enum NewMcpTarget {
    Command {
        program: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    Web {
        transport: WebTransport,
        address: String,
        headers: Vec<(String, String)>,
    },
}

/// How a web server is spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebTransport {
    Http,
    Sse,
}

fn names(pairs: &[(String, String)]) -> Vec<&str> {
    pairs.iter().map(|(name, _)| name.as_str()).collect()
}

impl fmt::Debug for NewMcpTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command { program, args, env } => f
                .debug_struct("Command")
                .field("program", &shown_program(program))
                .field("argument_count", &args.len())
                .field("env", &names(env))
                .finish(),
            Self::Web {
                transport,
                address,
                headers,
            } => f
                .debug_struct("Web")
                .field("transport", transport)
                .field("address", &shown_address(address))
                .field("headers", &names(headers))
                .finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpAction {
    Add(NewMcpServer),
    Remove {
        name: String,
        scope: McpScope,
    },
    /// Codex only.
    Enable {
        name: String,
        scope: McpScope,
    },
    /// Codex only.
    Disable {
        name: String,
        scope: McpScope,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpListing {
    Servers(Vec<McpServer>),
    /// A saved file this version cannot read. Change nothing. Its text is not kept: it could
    /// hold a key.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpState {
    Connected,
    NeedsSignIn,
    Failed,
    /// Anything else, or the tool does not say.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpCheck {
    pub name: String,
    pub state: McpState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpChecks {
    Results(Vec<McpCheck>),
    /// An answer in a format this version does not know.
    Unknown,
}

/// One tool's MCP servers.
pub trait McpAdapter: Send {
    fn tool(&self) -> Tool;
    fn canceller(&self) -> Cancel;
    /// Reads the tool's saved files and starts nothing (BR-mcp-04).
    fn servers(&self) -> Result<McpListing, PluginError>;
    /// Asks the tool about its servers, which starts them (BH-mcp-05).
    fn check(&self) -> Result<McpChecks, PluginError>;
    /// `Ok` only when the saved files show the change (BR-mcp-10).
    fn run(&self, action: &McpAction) -> Result<(), PluginError>;
}

/// The adapters of this computer's tools, for a view in `folder`.
pub fn installed_mcp(folder: Option<PathBuf>) -> Vec<Box<dyn McpAdapter>> {
    installed_mcp_in(&search_dirs(), claude_settings(), codex_config(), folder)
}

/// Claude is always there, and says `NotInstalled` when it is missing. The others are there only
/// when installed (BR-mcp-03).
pub fn installed_mcp_in(
    dirs: &[PathBuf],
    claude_settings: PathBuf,
    codex_config: PathBuf,
    folder: Option<PathBuf>,
) -> Vec<Box<dyn McpAdapter>> {
    // A relative folder would be read from wherever this program happens to run.
    let folder = folder.filter(|f| f.is_absolute());
    let mut adapters: Vec<Box<dyn McpAdapter>> = vec![Box::new(ClaudeMcp {
        program: find::find("claude", dirs).unwrap_or_default(),
        settings: claude_settings,
        folder: folder.clone(),
        limits: Limits::default(),
    })];
    for agent in agents() {
        if agent.tool == Tool::Claude {
            continue;
        }
        let Some(program) = agent.program(dirs) else {
            continue;
        };
        let toml = mcp_toml::adapter(agent.tool, program.clone(), &codex_config, folder.clone());
        adapters.extend(toml.or_else(|| mcp_file::adapter(agent.tool, program, folder.clone())));
    }
    adapters
}

/// The program and arguments that sign in to a server, to run in a view (BH-mcp-08).
pub fn mcp_login(tool: Tool, name: &str) -> Option<(PathBuf, Vec<String>)> {
    login_in(tool, name, &search_dirs())
}

fn login_in(tool: Tool, name: &str, dirs: &[PathBuf]) -> Option<(PathBuf, Vec<String>)> {
    if !safe_name(name) {
        return None;
    }
    let agent = agent(tool);
    agent.mcp.here()?.sign_in.here()?;
    let program = agent.program(dirs)?;
    Some((program, ["mcp", "login", name].map(str::to_owned).into()))
}

/// A server as a saved file has it.
#[derive(Default)]
pub(crate) struct Raw {
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    /// Variables and headers, with their values.
    pub values: Vec<(String, String)>,
    /// Names whose values are not in the file.
    pub names: Vec<String>,
}

/// A listed server, and the keys that no text may show.
pub(crate) struct Saved {
    pub server: McpServer,
    pub keys: Vec<String>,
    /// The project's file that has it, which need not be in the view's folder.
    pub file: Option<PathBuf>,
}

impl Saved {
    /// `None` for a server reached neither by command nor by address.
    pub(crate) fn new(
        name: &str,
        scope: McpScope,
        enabled: Option<bool>,
        raw: Raw,
    ) -> Option<Self> {
        let mut keys = keys_of(&raw.args, raw.url.as_deref(), &raw.values);
        keys.extend(raw.command.as_deref().map(program_keys).unwrap_or_default());
        let target = match (raw.url, raw.command) {
            (Some(url), _) => McpTarget::Web {
                address: shown_address(&url),
            },
            (None, Some(program)) => McpTarget::Command {
                program: shown_program(&program),
                argument_count: raw.args.len(),
            },
            (None, None) => return None,
        };
        keys.retain(|key| !key.is_empty());
        let mut secret_names: Vec<String> = raw.values.into_iter().map(|(n, _)| n).collect();
        secret_names.extend(raw.names);
        Some(Self {
            server: McpServer {
                name: name.to_owned(),
                scope,
                target,
                secret_names,
                enabled,
            },
            keys,
            file: None,
        })
    }
}

/// The folder as an agent started in it sees it: where its links lead.
pub(crate) fn physical(folder: &Path) -> PathBuf {
    // On Windows this would give a `\\?\` path.
    let real = cfg!(unix).then(|| folder.canonicalize().ok()).flatten();
    real.unwrap_or_else(|| folder.to_owned())
}

/// Every text in a server that can be a key, whole and in the parts a tool might quote.
pub(crate) fn keys_of(
    args: &[String],
    url: Option<&str>,
    values: &[(String, String)],
) -> Vec<String> {
    let mut keys = Vec::new();
    for text in args.iter().chain(values.iter().map(|(_, value)| value)) {
        keys.push(text.clone());
        // `Bearer <token>` and `--key=<token>`.
        keys.extend(
            text.split(|c: char| c.is_whitespace() || c == '=')
                .filter(|part| part.len() >= 8)
                .map(str::to_owned),
        );
    }
    if let Some(url) = url {
        if shown_address(url) != url {
            keys.push(url.to_owned());
        }
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let path = rest[end..].split(['?', '#']).next().unwrap_or_default();
        keys.push(path.to_owned());
        keys.extend(
            path.split('/')
                .filter(|part| part.len() >= 8)
                .map(str::to_owned),
        );
        if let Some((user, _)) = rest[..end].rsplit_once('@') {
            keys.push(user.to_owned());
            keys.extend(
                user.split_once(':')
                    .map(|(_, password)| password.to_owned()),
            );
        }
        if let Some((_, query)) = url.split_once(['?', '#']) {
            keys.push(query.to_owned());
            keys.extend(
                query
                    .split(['&', '#'])
                    .filter_map(|pair| pair.split_once('='))
                    .map(|(_, value)| value.to_owned()),
            );
        }
    }
    keys
}

/// A server's program as it can be shown. A whole line, or a variable, written where the program
/// goes can hold a key, so nothing after its first space or `=` is shown (BR-mcp-06), unless all
/// of it is the path of a file on this computer.
pub fn shown_program(program: &str) -> String {
    let after = |c: char| c.is_whitespace() || c == '=';
    let whole = Path::new(program.trim());
    if whole.is_absolute() && whole.is_file() {
        return program.trim().to_owned();
    }
    match program.trim().split_inclusive(after).next() {
        Some(first) if first.ends_with(after) => format!("{first}…"),
        first => first.unwrap_or_default().to_owned(),
    }
}

/// The keys of a program that is not shown whole, which a tool's error can quote.
fn program_keys(program: &str) -> Vec<String> {
    if shown_program(program) == program.trim() {
        return Vec::new();
    }
    let mut words: Vec<String> = program.split_whitespace().map(str::to_owned).collect();
    words.push(program.to_owned());
    keys_of(&words, None, &[])
}

/// A password holding `/`, `?` or `#` written plain ends the host early: what then stands where
/// the port should be is part of it, and the `@` comes later.
pub(crate) fn password_runs_on(authority: &str, tail: &str) -> bool {
    authority.contains(':') && tail.contains('@')
}

/// An address's scheme, host and port, and whether it has a path: all of it that is safe to show,
/// because a key can stand anywhere else (BR-mcp-06).
pub fn shown_address(url: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (format!("{scheme}://"), rest),
        None => (String::new(), url),
    };
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let path = tail.split(['?', '#']).next().unwrap_or_default();
    let path = if path.len() > 1 { "/…" } else { path };
    if password_runs_on(authority, tail) {
        return format!("{scheme}[hidden]");
    }
    let host = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => {
            // A password holding `/`, `?` or `#` ends the host early. What then stands where
            // the port should be is part of it.
            let after = authority.rsplit(']').next().unwrap_or_default();
            if let Some((_, port)) = after.split_once(':')
                && !port.bytes().all(|b| b.is_ascii_digit())
            {
                return format!("{scheme}[hidden]");
            }
            authority
        }
    };
    format!("{scheme}{host}{path}")
}

/// The text of a saved file: `None` when there is no such file.
pub(crate) fn read(path: &Path) -> io::Result<Option<String>> {
    // A pipe or a device would never end.
    let text = fs::metadata(path).and_then(|about| {
        if about.is_file() {
            fs::read_to_string(path)
        } else {
            let why = "not a regular file";
            Err(io::Error::new(io::ErrorKind::InvalidData, why))
        }
    });
    match text {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Every saved server, or `None` when a file cannot be understood.
pub(crate) type Read = Result<Option<Vec<Saved>>, PluginError>;

pub(crate) fn listing(read: Read) -> Result<McpListing, PluginError> {
    Ok(match read? {
        Some(all) => McpListing::Servers(all.into_iter().map(|s| s.server).collect()),
        None => McpListing::Unknown,
    })
}

/// Runs a tool's check, hiding the saved keys in its error. When a file cannot be read its keys
/// are unknown, so the error is not quoted.
pub(crate) fn checked(
    read: Read,
    run: impl FnOnce(&[String]) -> Result<String, PluginError>,
) -> Result<String, PluginError> {
    match read? {
        Some(all) => run(&all.into_iter().flat_map(|s| s.keys).collect::<Vec<_>>()),
        None => run(&[]).map_err(|error| match error {
            PluginError::Failed(_) => PluginError::Failed(
                "the check failed; a file of saved servers cannot be read to hide the keys in \
                 the tool's error, so it is not shown"
                    .to_owned(),
            ),
            other => other,
        }),
    }
}

/// Whether `name` can name a new server.
pub fn is_server_name(name: &str) -> bool {
    safe_name(name) && !name.contains('.')
}

/// Whether `address` can be a new server's web address.
pub fn is_server_address(address: &str) -> bool {
    (address.starts_with("https://") || address.starts_with("http://"))
        && !address.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Refuses what a tool would read as an option, or could not be what it says. The reason never
/// quotes a value.
fn refuse(new: &NewMcpServer) -> Result<(), PluginError> {
    let name = &new.name;
    let plain = |pairs: &[(String, String)]| {
        pairs.iter().all(|(n, _)| {
            !n.is_empty()
                && !n
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace() || "=:".contains(c))
        })
    };
    let why = if !is_server_name(name) {
        format!("{name:?} is not a server name: use letters, numbers, - and _")
    } else {
        match &new.target {
            NewMcpTarget::Command { program, .. } if program.trim().is_empty() => {
                "the command is empty".to_owned()
            }
            NewMcpTarget::Web { address, .. } if !is_server_address(address) => {
                "the web address must start with https:// or http:// and hold no spaces".to_owned()
            }
            NewMcpTarget::Command { env: pairs, .. } | NewMcpTarget::Web { headers: pairs, .. }
                if !plain(pairs) =>
            {
                "a variable or header name is empty or holds a space, = or :".to_owned()
            }
            _ => return Ok(()),
        }
    };
    Err(PluginError::Failed(why))
}

/// Checks the action against the saved files, performs it, and reads them again to confirm it.
/// `perform` gets the scope the change is made in, the project's file that has the server, and
/// the keys to keep out of its errors.
pub(crate) fn change(
    read: impl Fn() -> Read,
    cancel: &Cancel,
    action: &McpAction,
    perform: impl FnOnce(McpScope, Option<&Path>, &[String]) -> Result<(), PluginError>,
) -> Result<(), PluginError> {
    let all = || {
        read()?.ok_or_else(|| {
            PluginError::Failed(
                "a file of saved servers is in an unknown format, so nothing is changed".to_owned(),
            )
        })
    };
    let find = |all: &[Saved], name: &str, scope: McpScope| {
        all.iter()
            .find(|s| s.server.name == name && s.server.scope == scope)
            .map(|s| (s.server.enabled, s.file.clone()))
    };

    if let McpAction::Add(new) = action {
        refuse(new)?;
    }
    let before = all()?;
    let (name, scope) = match action {
        McpAction::Add(new) => (&new.name, new.scope),
        McpAction::Remove { name, scope }
        | McpAction::Enable { name, scope }
        | McpAction::Disable { name, scope } => (name, *scope),
    };
    let found = find(&before, name, scope);
    let there = found.is_some();
    if matches!(action, McpAction::Add(_)) {
        if there {
            return Err(PluginError::Failed(format!("{name} is already there")));
        }
    } else if !there {
        return Err(PluginError::Failed(format!("{name} is not a server here")));
    }

    let file = found.and_then(|(_, file)| file);
    let mut keys: Vec<String> = before.into_iter().flat_map(|s| s.keys).collect();
    if let McpAction::Add(new) = action {
        keys.extend(match &new.target {
            NewMcpTarget::Command { program, args, env } => {
                [keys_of(args, None, env), program_keys(program)].concat()
            }
            NewMcpTarget::Web {
                address, headers, ..
            } => keys_of(&[], Some(address), headers),
        });
    }
    perform(scope, file.as_deref(), &keys)?;

    // The change is made: a Cancel from here on must not keep it from being confirmed.
    let _held = cancel.hold();
    let after = find(&all()?, name, scope);
    let confirmed = match action {
        McpAction::Add(_) => after.is_some(),
        // Gone, or the same name in a file further up has come to light.
        McpAction::Remove { .. } => after.is_none_or(|(_, now)| now != file),
        McpAction::Enable { .. } => after.is_some_and(|(on, _)| on == Some(true)),
        McpAction::Disable { .. } => after.is_some_and(|(on, _)| on == Some(false)),
    };
    if confirmed {
        Ok(())
    } else {
        Err(PluginError::Failed(format!(
            "no error was reported, but the saved settings do not show the change to {name}"
        )))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    // Bug: a server's name is read by the tool as an option.
    #[test]
    fn a_name_that_is_an_option_gets_no_sign_in_command() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("claude");
        fs::write(&program, "").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let dirs = [dir.path().to_owned()];
        assert!(login_in(Tool::Claude, "docs", &dirs).is_some());
        assert_eq!(login_in(Tool::Claude, "--help", &dirs), None);
    }
}
