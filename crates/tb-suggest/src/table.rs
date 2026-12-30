//! What the best known commands take next, from `commands.json`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Node {
    pub about: String,
    pub options: BTreeMap<String, String>,
    pub commands: BTreeMap<String, Node>,
}

static TABLE: LazyLock<BTreeMap<String, Node>> =
    LazyLock::new(|| serde_json::from_str(include_str!("commands.json")).unwrap_or_default());

/// `/usr/bin/python3.12` and `git.exe` are looked up as `python` and `git`.
pub(crate) fn command(name: &str) -> Option<&'static Node> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    let unversioned = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    TABLE.get(name).or_else(|| TABLE.get(unversioned))
}

pub(crate) struct Next {
    /// The deepest subcommand that the words reach.
    pub node: &'static Node,
    /// No argument came yet, so a subcommand can still follow.
    pub subcommand: bool,
}

/// Follows the words after a command's name. An option may take the word after
/// it as its value.
pub(crate) fn next(words: &[String]) -> Option<Next> {
    let (name, rest) = words.split_first()?;
    let mut node = command(name)?;
    let mut subcommand = true;
    let mut after_option = false;
    for word in rest {
        if word.starts_with('-') {
            after_option = true;
            continue;
        }
        match node.commands.get(word).filter(|_| subcommand) {
            Some(deeper) => node = deeper,
            None if !after_option => subcommand = false,
            None => {}
        }
        after_option = false;
    }
    Some(Next { node, subcommand })
}
