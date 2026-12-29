//! Servers pasted as JSON. Not supported until slice A7.

use crate::NewMcpTarget;

/// One server of a paste. Its values are keys, so [`std::fmt::Debug`] shows only their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastedServer {
    pub name: Option<String>,
    pub target: NewMcpTarget,
    /// The names of the keys that were left out.
    pub ignored: Vec<String>,
}

/// Why a JSON text cannot be read. It never holds text of that JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonProblem {
    pub line: usize,
    pub column: usize,
    pub why: &'static str,
}

/// The servers of a paste.
pub fn parse_servers(_text: &str) -> Result<Vec<PastedServer>, JsonProblem> {
    Err(JsonProblem {
        line: 0,
        column: 0,
        why: "pasting JSON is not supported yet",
    })
}
