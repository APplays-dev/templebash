//! One entry put into or taken out of a JSON text. Not supported until slice A3.
#![allow(dead_code)]

use crate::JsonProblem;

const NOT_YET: JsonProblem = JsonProblem {
    line: 0,
    column: 0,
    why: "changing a JSON file is not supported yet",
};

/// `text` with `entry` as `name` under `root`.
pub(crate) fn put(
    _text: &str,
    _root: &str,
    _name: &str,
    _entry: &serde_json::Value,
) -> Result<String, JsonProblem> {
    Err(NOT_YET)
}

/// `text` without the entry `name` under `root`.
pub(crate) fn take(_text: &str, _root: &str, _name: &str) -> Result<String, JsonProblem> {
    Err(NOT_YET)
}
