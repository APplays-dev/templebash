//! One entry put into or taken out of a JSON text. Only the text of that entry is written or cut,
//! so everything else stays byte for byte (BR-mcp-16).

use std::ops::Range;

use serde::Serialize;
use serde::de::IgnoredAny;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};

use crate::JsonProblem;

struct Member {
    name: String,
    key: Range<usize>,
    value: Range<usize>,
}

/// Where an object's braces and members are.
struct Object {
    open: usize,
    close: usize,
    members: Vec<Member>,
}

impl Object {
    /// The member `name`. Refused when it is written twice: which one counts is not ours to say.
    fn find(&self, text: &str, name: &str) -> Result<Option<usize>, JsonProblem> {
        let mut found = self
            .members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.name == name);
        let first = found.next().map(|(i, _)| i);
        match found.next() {
            Some((_, m)) => Err(problem(text, m.key.start, "a name is written twice")),
            None => Ok(first),
        }
    }
}

/// `text` with `entry` as `name` under `root`. An entry of this name is not overwritten.
pub(crate) fn put(
    text: &str,
    root: &str,
    name: &str,
    entry: &Value,
) -> Result<String, JsonProblem> {
    let text = if text.trim().is_empty() { "{}\n" } else { text };
    let top = top(text)?;
    let Some(at) = top.find(text, root)? else {
        let all = Value::Object(Map::from_iter([(name.to_owned(), entry.clone())]));
        return Ok(insert(text, &top, root, &all));
    };
    let entries = object(text, top.members[at].value.start)?;
    if let Some(there) = entries.find(text, name)? {
        let at = entries.members[there].key.start;
        return Err(problem(text, at, "an entry of this name is already there"));
    }
    Ok(insert(text, &entries, name, entry))
}

/// `text` without the entry `name` under `root`.
pub(crate) fn take(text: &str, root: &str, name: &str) -> Result<String, JsonProblem> {
    let top = top(text)?;
    let missing = || problem(text, top.open, "the entry is not there");
    let at = top.find(text, root)?.ok_or_else(missing)?;
    let entries = object(text, top.members[at].value.start)?;
    let at = entries.find(text, name)?.ok_or_else(missing)?;
    let all = &entries.members;
    // The entry with one comma and the space that goes with it.
    let cut = if all.len() == 1 {
        entries.open + 1..entries.close
    } else if at + 1 < all.len() {
        all[at].key.start..all[at + 1].key.start
    } else {
        all[at - 1].value.end..all[at].value.end
    };
    Ok(format!("{}{}", &text[..cut.start], &text[cut.end..]))
}

/// `text` with a member added at the end of `object`, laid out like the members before it.
fn insert(text: &str, object: &Object, name: &str, value: &Value) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let unit = text
        .lines()
        .find_map(|line| {
            let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
            (indent > 0).then(|| &line[..indent])
        })
        .unwrap_or("  ");
    let key = Value::from(name).to_string();
    let (at, new) = match object.members.last() {
        Some(last) => {
            let before = &text[..last.key.start];
            let space = &before[before.trim_end().len()..];
            let colon = &text[last.key.end..last.value.start];
            let value = match space.rsplit_once('\n') {
                Some((_, indent)) => pretty(value, unit, indent, newline),
                None => value.to_string(),
            };
            let new = format!(",{space}{key}{colon}{value}");
            (last.value.end..last.value.end, new)
        }
        None => {
            let one_line = !text.trim().contains('\n') && text.trim() != "{}";
            let new = if one_line {
                format!("{key}:{value}")
            } else {
                let line = text[..object.open].rsplit('\n').next().unwrap_or_default();
                let outer = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
                let inner = format!("{outer}{unit}");
                let value = pretty(value, unit, &inner, newline);
                format!("{newline}{inner}{key}: {value}{newline}{outer}")
            };
            (object.open + 1..object.close, new)
        }
    };
    format!("{}{new}{}", &text[..at.start], &text[at.end..])
}

/// `value` over several lines, the lines after the first one indented by `indent`.
fn pretty(value: &Value, unit: &str, indent: &str, newline: &str) -> String {
    let mut out = Vec::new();
    let formatter = PrettyFormatter::with_indent(unit.as_bytes());
    let written = value.serialize(&mut Serializer::with_formatter(&mut out, formatter));
    match (written, String::from_utf8(out)) {
        (Ok(()), Ok(text)) => text.replace('\n', &format!("{newline}{indent}")),
        // A `Value` in memory always serializes; on one line it is still right.
        _ => value.to_string(),
    }
}

fn problem(text: &str, at: usize, why: &'static str) -> JsonProblem {
    let before = &text[..at];
    JsonProblem {
        line: before.matches('\n').count() + 1,
        column: before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1,
        why,
    }
}

/// The object that is the whole of `text`. All of `text` is checked here, so that what reads
/// it below only meets valid JSON.
fn top(text: &str) -> Result<Object, JsonProblem> {
    serde_json::from_str::<IgnoredAny>(text).map_err(|e| JsonProblem {
        line: e.line(),
        column: e.column(),
        why: "this is not plain JSON; comments and trailing commas cannot be edited",
    })?;
    object(text, space(text, 0))
}

fn object(text: &str, open: usize) -> Result<Object, JsonProblem> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'{') {
        return Err(problem(text, open, "an object was expected here"));
    }
    let mut members = Vec::new();
    let mut at = space(text, open + 1);
    while bytes[at] != b'}' {
        let key = at..string_end(bytes, at);
        let name = serde_json::from_str(&text[key.clone()])
            .map_err(|_| problem(text, key.start, "a name cannot be read"))?;
        // Past the colon.
        let start = space(text, space(text, key.end) + 1);
        let value = start..value_end(bytes, start);
        at = space(text, value.end);
        if bytes[at] == b',' {
            at = space(text, at + 1);
        }
        members.push(Member { name, key, value });
    }
    Ok(Object {
        open,
        close: at,
        members,
    })
}

/// The first position from `at` that holds no white space.
fn space(text: &str, at: usize) -> usize {
    text.len() - text[at..].trim_start_matches([' ', '\t', '\r', '\n']).len()
}

/// The position after the string that opens at `at`.
fn string_end(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while bytes[i] != b'"' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}

/// The position after the value that starts at `at`.
fn value_end(bytes: &[u8], at: usize) -> usize {
    let mut i = at;
    let mut depth = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i = string_end(bytes, i);
                if depth == 0 {
                    return i;
                }
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            b'}' | b']' | b',' | b' ' | b'\t' | b'\r' | b'\n' if depth == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // Bug: an add or a remove breaks the file or changes text that is not the entry's.
    #[test]
    fn adding_then_removing_gives_back_every_byte() {
        let entry = json!({"command": "npx", "args": ["x"]});
        for before in [
            "{}",
            "{\"mcpServers\":{}}",
            "{\"mcpServers\":{\"a\":{\"command\":\"}\\\"{\"}},\"n\":[1,{}]}",
            "{\n  \"theme\": \"dark\"\n}\n",
            "{\r\n\t\"mcpServers\": {\r\n\t\t\"a\": {},\r\n\t\t\"b\": {}\r\n\t},\r\n\t\"z\": 1.50\r\n}",
        ] {
            let added = put(before, "mcpServers", "new", &entry).unwrap();
            let all: Value = serde_json::from_str(&added).expect(&added);
            assert_eq!(all["mcpServers"]["new"], entry, "{added}");
            let removed = take(&added, "mcpServers", "new").unwrap();
            // A list that was not there stays, empty.
            if before.contains("mcpServers") {
                assert_eq!(removed, before);
            }
        }
        let three = "{\"s\": {\"a\": 1, \"b\": 2, \"c\": 3}}";
        assert_eq!(
            take(three, "s", "a").unwrap(),
            "{\"s\": {\"b\": 2, \"c\": 3}}"
        );
        assert_eq!(
            take(three, "s", "b").unwrap(),
            "{\"s\": {\"a\": 1, \"c\": 3}}"
        );
        assert_eq!(
            take(three, "s", "c").unwrap(),
            "{\"s\": {\"a\": 1, \"b\": 2}}"
        );
    }
}
