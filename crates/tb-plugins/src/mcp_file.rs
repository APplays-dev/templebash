//! Servers kept in a JSON file. No agent is served until slice A4.
#![allow(dead_code)]

use std::path::PathBuf;

use crate::{McpAdapter, Tool};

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

/// The adapter of an agent whose servers are in a JSON file; `None` for any other agent.
pub(crate) fn adapter(
    _tool: Tool,
    _program: PathBuf,
    _folder: Option<PathBuf>,
) -> Option<Box<dyn McpAdapter>> {
    None
}
