//! Servers pasted as JSON (BH-mcp-13, BR-mcp-14). Pure: nothing is read, run or kept.

use serde_json::{Map, Value};

use crate::{NewMcpTarget, WebTransport, is_server_address, is_server_name};

const MAX_BYTES: usize = 256 * 1024;
const MAX_SERVERS: usize = 50;
const ADDRESS_KEYS: [&str; 3] = ["url", "httpUrl", "serverUrl"];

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

/// A problem with what the JSON says, which has no one place in the text.
fn problem(why: &'static str) -> JsonProblem {
    JsonProblem {
        line: 0,
        column: 0,
        why,
    }
}

/// The servers of a paste.
pub fn parse_servers(text: &str) -> Result<Vec<PastedServer>, JsonProblem> {
    if text.len() > MAX_BYTES {
        return Err(problem("the paste is larger than 256 KiB"));
    }
    let json =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| JsonProblem {
            line: e.line(),
            column: e.column(),
            why: if e.is_eof() {
                "the JSON ends too early"
            } else {
                "this is not valid JSON"
            },
        })?;
    let Value::Object(mut top) = json else {
        return Err(problem("the JSON is not an object"));
    };
    let all = match (top.remove("mcpServers"), top.remove("servers")) {
        (Some(_), Some(_)) => return Err(problem("it holds both `mcpServers` and `servers`")),
        (Some(all), None) | (None, Some(all)) => all,
        (None, None) => return Ok(vec![server(None, top)?]),
    };
    let Value::Object(all) = all else {
        return Err(problem("the list of servers is not an object"));
    };
    if all.is_empty() {
        return Err(problem("the list of servers is empty"));
    }
    if all.len() > MAX_SERVERS {
        return Err(problem("it holds more than 50 servers"));
    }
    all.into_iter()
        .map(|(name, entry)| {
            if !is_server_name(&name) {
                return Err(problem(
                    "a server's name holds more than letters, numbers, - and _",
                ));
            }
            match entry {
                Value::Object(entry) => server(Some(name), entry),
                _ => Err(problem("a server is not an object")),
            }
        })
        .collect()
}

fn server(
    name: Option<String>,
    mut entry: Map<String, Value>,
) -> Result<PastedServer, JsonProblem> {
    let command = entry.remove("command");
    let addresses: Vec<Value> = ADDRESS_KEYS
        .iter()
        .filter_map(|key| entry.remove(*key))
        .collect();
    let kind = match entry.remove("type") {
        None => None,
        Some(Value::String(kind)) => Some(kind),
        Some(_) => return Err(problem("a server's `type` is not a text")),
    };
    let target = match (command, addresses.as_slice()) {
        (Some(command), []) => {
            if !matches!(kind.as_deref(), None | Some("stdio" | "local")) {
                return Err(problem("a server's `type` does not fit a command"));
            }
            let program = match command {
                Value::String(program) if !program.trim().is_empty() => program,
                _ => return Err(problem("a server's command is empty or not a text")),
            };
            let args = match entry.remove("args") {
                None => Vec::new(),
                Some(Value::Array(args)) => args
                    .into_iter()
                    .map(text)
                    .collect::<Option<_>>()
                    .ok_or_else(|| problem("an argument is not a text"))?,
                Some(_) => return Err(problem("a server's `args` is not a list")),
            };
            NewMcpTarget::Command {
                program,
                args,
                env: pairs(entry.remove("env"))?,
            }
        }
        (None, [Value::String(address)]) => {
            let transport = match kind.as_deref() {
                None | Some("http" | "streamable-http") => WebTransport::Http,
                Some("sse") => WebTransport::Sse,
                Some(_) => return Err(problem("a server's `type` is not http or sse")),
            };
            if !is_server_address(address) {
                return Err(problem(
                    "a web address must start with https:// or http:// and hold no spaces",
                ));
            }
            NewMcpTarget::Web {
                transport,
                address: address.clone(),
                headers: pairs(entry.remove("headers"))?,
            }
        }
        (None, []) => return Err(problem("a server needs a `command` or a `url`")),
        (None, [_]) => return Err(problem("a web address is not a text")),
        _ => return Err(problem("a server holds more than one command or address")),
    };
    Ok(PastedServer {
        name,
        target,
        ignored: entry.into_iter().map(|(key, _)| key).collect(),
    })
}

fn text(value: Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text),
        _ => None,
    }
}

/// Variables or headers, with names that pass the form's check.
fn pairs(value: Option<Value>) -> Result<Vec<(String, String)>, JsonProblem> {
    let all = match value {
        None => return Ok(Vec::new()),
        Some(Value::Object(all)) => all,
        Some(_) => return Err(problem("`env` or `headers` is not an object")),
    };
    all.into_iter()
        .map(|(name, value)| {
            let plain = !name.is_empty()
                && !name
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace() || "=:".contains(c));
            if !plain {
                return Err(problem(
                    "a variable or header name is empty or holds a space, = or :",
                ));
            }
            text(value)
                .map(|value| (name, value))
                .ok_or_else(|| problem("a variable or header value is not a text"))
        })
        .collect()
}
