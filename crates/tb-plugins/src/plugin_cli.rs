//! Plugins changed with an agent's own command. No agent is served until slice A6.

use std::path::PathBuf;

use crate::{PluginAdapter, Tool};

/// The adapter of an agent served here; `None` for any other agent.
pub(crate) fn adapter(_tool: Tool, _program: PathBuf) -> Option<Box<dyn PluginAdapter>> {
    None
}
