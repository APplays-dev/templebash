//! A server's command written as one line, typed or pasted. A variable written in front of it is
//! not the program, and its value is not shown (BR-mcp-06).

use tb_plugins::NewMcpTarget;

use super::view::MASK;

#[derive(Debug, Default)]
pub(super) struct CommandLine {
    /// The `NAME=value` words in front.
    pub vars: Vec<(String, String)>,
    /// The program and its arguments.
    pub words: Vec<String>,
    /// Where in the line the program starts.
    at: Option<usize>,
}

impl CommandLine {
    /// Quotes keep spaces; a backslash is itself, as in Windows paths.
    pub fn read(line: &str) -> Self {
        let mut read = Self::default();
        let mut word: Option<(usize, String)> = None;
        let mut quote = None;
        for (at, c) in line.char_indices() {
            match quote {
                Some(q) if c == q => quote = None,
                None if c == '"' || c == '\'' => {
                    quote = Some(c);
                    word.get_or_insert((at, String::new()));
                }
                None if c.is_whitespace() => read.take(word.take()),
                _ => word.get_or_insert((at, String::new())).1.push(c),
            }
        }
        read.take(word);
        read
    }

    fn take(&mut self, word: Option<(usize, String)>) {
        let Some((at, word)) = word else {
            return;
        };
        match assignment(&word).filter(|_| self.words.is_empty()) {
            Some((name, value)) => self.vars.push((name.to_owned(), value.to_owned())),
            None => {
                self.at.get_or_insert(at);
                self.words.push(word);
            }
        }
    }
}

fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let starts = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let named = starts && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    named.then_some((name, value))
}

/// The variables of a server: those written in front of its command, then those entered one by
/// one, which count where both name one.
pub(super) fn variables(
    front: Vec<(String, String)>,
    entered: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    for (name, value) in front.into_iter().chain(entered) {
        all.retain(|(had, _)| *had != name);
        all.push((name, value));
    }
    all
}

/// The command field as it is shown.
pub(super) fn shown_command(line: &str) -> String {
    let read = CommandLine::read(line);
    if read.vars.is_empty() {
        return line.to_owned();
    }
    let hidden = |(name, value): &(String, String)| {
        let dots = if value.is_empty() { "" } else { MASK };
        format!("{name}={dots}")
    };
    let mut shown: Vec<String> = read.vars.iter().map(hidden).collect();
    match read.at {
        Some(at) => shown.push(line[at..].to_owned()),
        None if line.ends_with(char::is_whitespace) => shown.push(String::new()),
        None => {}
    }
    shown.join(" ")
}

/// Splits a pasted `command` that holds its arguments or variables too, when it has no `args`.
/// A path with spaces in it stays one program.
pub(super) fn split_pasted(target: &mut NewMcpTarget) {
    let NewMcpTarget::Command { program, args, env } = target else {
        return;
    };
    if !args.is_empty() {
        return;
    }
    let read = CommandLine::read(program);
    let Some((first, rest)) = read.words.split_first() else {
        return;
    };
    let path = first.contains(['/', '\\']) && !rest.iter().any(|w| w.starts_with('-'));
    if path && read.vars.is_empty() {
        return;
    }
    *env = variables(read.vars, std::mem::take(env));
    *args = rest.to_vec();
    *program = first.clone();
}
