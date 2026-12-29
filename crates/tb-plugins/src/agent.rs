//! The coding agents templebash knows, and what each is known to support.
//!
//! Screens read this table. A fact that is not checked is not offered: it is
//! [`Support::Elsewhere`], or is left out of its list.

use std::path::PathBuf;

use crate::{McpScope, NewMcpTarget, Tool, WebTransport, find};

/// The agents of this computer: Claude Code always, so that it can be installed,
/// and the others when their program is found (BR-agent-02).
pub fn installed_agents(dirs: &[PathBuf]) -> Vec<Tool> {
    AGENTS
        .iter()
        .filter(|a| a.tool == Tool::Claude || a.program(dirs).is_some())
        .map(|a| a.tool)
        .collect()
}

/// Every agent, in the order screens show them.
pub fn agents() -> &'static [Agent] {
    &AGENTS
}

pub fn agent(tool: Tool) -> &'static Agent {
    // `Tool` is declared in the table's order.
    &AGENTS[tool as usize]
}

/// Why `agent` cannot hold the server, when it cannot.
pub fn holds(agent: &Agent, target: &NewMcpTarget) -> Result<(), String> {
    let name = agent.name;
    let mcp = match agent.mcp {
        Support::Here(mcp) => mcp,
        Support::Elsewhere(place) => return Err(format!("{name}: add the server {place}")),
    };
    let (kind, what, headers) = match target {
        NewMcpTarget::Command { .. } => (McpKind::Command, "a server run by a command", false),
        NewMcpTarget::Web {
            transport, headers, ..
        } => {
            let (kind, what) = match transport {
                WebTransport::Http => (McpKind::Http, "an HTTP server"),
                WebTransport::Sse => (McpKind::Sse, "an SSE server"),
            };
            (kind, what, !headers.is_empty())
        }
    };
    if !mcp.kinds.contains(&kind) {
        Err(format!("{name}: {what} cannot be added from here"))
    } else if headers && !mcp.headers {
        Err(format!("{name}: headers cannot be added from here"))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agent {
    pub tool: Tool,
    pub name: &'static str,
    /// What follows `/mcp` and `/plugins`.
    pub word: &'static str,
    /// Empty when the program's name is not known: the agent is then never found.
    pub programs: &'static [&'static str],
    /// What to say when it is not installed.
    pub missing: &'static str,
    pub plugins: Support<PluginSupport>,
    pub mcp: Support<McpSupport>,
    pub skills: Support<SkillSupport>,
}

impl Agent {
    pub(crate) fn program(&self, dirs: &[PathBuf]) -> Option<PathBuf> {
        self.programs.iter().find_map(|name| find::find(name, dirs))
    }
}

/// Whether templebash offers something, or where to do it instead (BR-agent-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support<T = ()> {
    Here(T),
    Elsewhere(&'static str),
}

impl<T> Support<T> {
    pub fn here(&self) -> Option<&T> {
        match self {
            Self::Here(what) => Some(what),
            Self::Elsewhere(_) => None,
        }
    }

    pub fn elsewhere(&self) -> Option<&'static str> {
        match self {
            Self::Here(_) => None,
            Self::Elsewhere(place) => Some(place),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginSupport {
    pub add: Support,
    pub remove: Support,
    pub update: Support,
    pub on_off: Support,
    pub marketplaces: Support,
    /// Adding from a git address or a folder, with
    /// [`PluginAdapter::add_from`](crate::PluginAdapter::add_from).
    pub address: Support,
    /// Some plugins belong to an account that is signed in to.
    pub account: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpSupport {
    pub kinds: &'static [McpKind],
    pub headers: bool,
    /// The scopes a server can be added with from the library.
    pub scopes: &'static [McpScope],
    /// Where to do it instead reads after "To turn a server on or off, ".
    pub on_off: Support,
    pub check: Support,
    pub sign_in: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpKind {
    Command,
    Http,
    Sse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSupport {
    /// Under the home folder.
    pub folder: Option<&'static str>,
    pub reads_shared: bool,
}

const YES: Support = Support::Here(());

/// The servers of an agent added in 0.6.0: the user's own settings, changed in its file.
macro_rules! user_mcp {
    ($name:literal, $kinds:expr) => {
        user_mcp!($name, $kinds, headers: false)
    };
    ($name:literal, $kinds:expr, headers: $headers:literal) => {
        Support::Here(McpSupport {
            kinds: $kinds,
            headers: $headers,
            scopes: &[McpScope::User],
            on_off: Support::Elsewhere(concat!("do it in ", $name)),
            check: Support::Elsewhere(concat!("in ", $name)),
            sign_in: Support::Elsewhere(concat!("in ", $name)),
        })
    };
}

/// The plugins of an agent added in 0.6.0, changed with its own command. None of their
/// marketplace commands is known.
macro_rules! own_plugins {
    ($name:literal) => {
        PluginSupport {
            add: YES,
            remove: YES,
            update: YES,
            on_off: YES,
            marketplaces: Support::Elsewhere(concat!("in ", $name)),
            address: YES,
            account: false,
        }
    };
}

/// The skills of an agent added in 0.6.0: its folder under home. Each reads the shared folder.
const fn own_skills(folder: &'static str) -> Support<SkillSupport> {
    Support::Here(SkillSupport {
        folder: Some(folder),
        reads_shared: true,
    })
}

macro_rules! missing {
    ($name:literal) => {
        concat!(
            $name,
            " is not installed. Install it, then open this screen again."
        )
    };
}

// MCP checked on the real programs on 2026-12-30: `grok` 2.0.15 and `cursor-agent` 2026.12.04.
// Plugins and skills of the agents added in 0.6.0 follow docs/session/agent-facts.md.
static AGENTS: [Agent; 8] = [
    Agent {
        tool: Tool::Claude,
        name: "Claude",
        word: "claude",
        programs: &["claude"],
        missing: "Claude Code is not installed. Run /setup to install it.",
        plugins: Support::Here(PluginSupport {
            add: YES,
            remove: YES,
            update: YES,
            on_off: YES,
            marketplaces: YES,
            address: Support::Elsewhere("as a marketplace"),
            account: true,
        }),
        mcp: Support::Here(McpSupport {
            kinds: &[McpKind::Command, McpKind::Http],
            headers: true,
            scopes: &[McpScope::Local, McpScope::User, McpScope::Project],
            on_off: Support::Elsewhere("use /mcp inside Claude Code"),
            check: YES,
            sign_in: YES,
        }),
        skills: Support::Here(SkillSupport {
            folder: Some(".claude/skills"),
            reads_shared: false,
        }),
    },
    Agent {
        tool: Tool::Codex,
        name: "Codex",
        word: "codex",
        programs: &["codex"],
        missing: missing!("Codex"),
        plugins: Support::Here(PluginSupport {
            add: YES,
            remove: YES,
            update: Support::Elsewhere("in Codex"),
            on_off: YES,
            marketplaces: YES,
            address: Support::Elsewhere("as a marketplace"),
            account: false,
        }),
        mcp: Support::Here(McpSupport {
            kinds: &[McpKind::Command, McpKind::Http],
            headers: true,
            scopes: &[McpScope::User],
            on_off: YES,
            check: YES,
            sign_in: YES,
        }),
        skills: Support::Elsewhere("in Codex"),
    },
    Agent {
        tool: Tool::Grok,
        name: "Grok",
        word: "grok",
        programs: &["grok"],
        missing: missing!("Grok"),
        plugins: Support::Elsewhere("in Grok"),
        mcp: user_mcp!(
            "Grok",
            &[McpKind::Command, McpKind::Http, McpKind::Sse],
            headers: true
        ),
        skills: own_skills(".grok/skills"),
    },
    Agent {
        tool: Tool::Gemini,
        name: "Gemini CLI",
        word: "gemini",
        programs: &["gemini"],
        missing: missing!("Gemini CLI"),
        plugins: Support::Here(own_plugins!("Gemini CLI")),
        mcp: user_mcp!(
            "Gemini CLI",
            &[McpKind::Command, McpKind::Http, McpKind::Sse]
        ),
        skills: own_skills(".gemini/skills"),
    },
    Agent {
        tool: Tool::Antigravity,
        name: "Antigravity",
        word: "antigravity",
        programs: &["agy"],
        missing: missing!("Antigravity"),
        plugins: Support::Here(PluginSupport {
            update: Support::Elsewhere("in Antigravity"),
            ..own_plugins!("Antigravity")
        }),
        mcp: user_mcp!("Antigravity", &[McpKind::Command, McpKind::Http]),
        skills: own_skills(".gemini/config/skills"),
    },
    Agent {
        tool: Tool::Copilot,
        name: "Copilot CLI",
        word: "copilot",
        programs: &["copilot"],
        missing: missing!("Copilot CLI"),
        plugins: Support::Here(own_plugins!("Copilot CLI")),
        mcp: user_mcp!(
            "Copilot CLI",
            &[McpKind::Command, McpKind::Http, McpKind::Sse]
        ),
        skills: own_skills(".copilot/skills"),
    },
    Agent {
        tool: Tool::Devin,
        name: "Devin",
        word: "devin",
        programs: &["devin"],
        missing: missing!("Devin"),
        // Its list of plugins has no format that can be read, so what is installed is unknown.
        plugins: Support::Elsewhere("in Devin"),
        mcp: user_mcp!("Devin", &[McpKind::Command]),
        skills: own_skills(".config/devin/skills"),
    },
    Agent {
        tool: Tool::Cursor,
        name: "Cursor",
        word: "cursor",
        programs: &["cursor-agent"],
        missing: missing!("Cursor"),
        plugins: Support::Elsewhere("in Cursor"),
        mcp: user_mcp!("Cursor", &[McpKind::Command, McpKind::Http]),
        skills: Support::Elsewhere("in Cursor"),
    },
];
