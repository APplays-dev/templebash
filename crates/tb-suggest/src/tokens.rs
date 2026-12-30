//! Just enough of a shell's grammar to know the word at the cursor and the
//! command it belongs to.

use std::iter::Peekable;
use std::str::CharIndices;

use crate::HistoryKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialect {
    Posix,
    Fish,
    PowerShell,
    Cmd,
}

impl Dialect {
    pub(crate) fn of(kind: HistoryKind) -> Dialect {
        match kind {
            HistoryKind::Bash | HistoryKind::Zsh => Dialect::Posix,
            HistoryKind::Fish => Dialect::Fish,
            HistoryKind::PowerShell => Dialect::PowerShell,
            HistoryKind::None if cfg!(windows) => Dialect::Cmd,
            HistoryKind::None => Dialect::Posix,
        }
    }

    fn escape(self) -> char {
        match self {
            Dialect::Posix | Dialect::Fish => '\\',
            Dialect::PowerShell => '`',
            Dialect::Cmd => '^',
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Word {
    /// Without its quotes and escapes.
    pub value: String,
    /// Byte offset of its first character in the line.
    pub start: usize,
    /// The quote that is still open.
    pub quote: Option<char>,
    /// Holds something the shell replaces, so `value` is not what it means.
    pub expands: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Command,
    Argument,
    Redirect,
    Comment,
}

#[derive(Debug)]
pub(crate) struct Context {
    /// The command's name and the words between it and the cursor's.
    pub before: Vec<String>,
    pub word: Word,
    pub place: Place,
}

/// One command being read; substitutions nest.
#[derive(Default)]
struct Frame {
    words: Vec<String>,
    word: Option<Word>,
    redirect: bool,
    quote: Option<char>,
    closer: Option<char>,
}

impl Frame {
    fn word(&mut self, at: usize) -> &mut Word {
        self.word.get_or_insert_with(|| Word {
            start: at,
            ..Word::default()
        })
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take() {
            // The target of a redirection is not one of the command's words.
            if !std::mem::take(&mut self.redirect) {
                self.words.push(word.value);
            }
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.words.clear();
        self.redirect = false;
    }
}

struct Scanner<'a> {
    dialect: Dialect,
    chars: Peekable<CharIndices<'a>>,
    outer: Vec<Frame>,
    frame: Frame,
}

fn single_quote(c: char, dialect: Dialect) -> bool {
    // PowerShell takes the typographic quotes for plain ones.
    c == '\'' || dialect == Dialect::PowerShell && matches!(c, '‘' | '’' | '‚' | '‛')
}

fn double_quote(c: char, dialect: Dialect) -> bool {
    c == '"' || dialect == Dialect::PowerShell && matches!(c, '“' | '”' | '„')
}

impl Scanner<'_> {
    fn next_if(&mut self, wanted: impl Fn(char) -> bool) -> Option<char> {
        self.chars.next_if(|&(_, c)| wanted(c)).map(|(_, c)| c)
    }

    fn push(&mut self, at: usize, c: char) {
        let dialect = self.dialect;
        let word = self.frame.word(at);
        word.expands |= match dialect {
            Dialect::Cmd => c == '%',
            _ => c == '$',
        };
        word.value.push(c);
    }

    fn enter(&mut self, at: usize, closer: char) {
        self.frame.word(at).expands = true;
        let inner = Frame {
            closer: Some(closer),
            ..Frame::default()
        };
        self.outer.push(std::mem::replace(&mut self.frame, inner));
    }

    /// Opens or closes a substitution, if `c` does that.
    fn substitution(&mut self, at: usize, c: char) -> bool {
        if c == '`' && self.dialect == Dialect::Posix {
            if self.frame.closer == Some('`') {
                self.leave();
            } else {
                self.enter(at, '`');
            }
        } else if c == '$' && self.dialect != Dialect::Cmd && self.next_if(|n| n == '(').is_some() {
            self.enter(at, ')');
        } else {
            return false;
        }
        true
    }

    fn leave(&mut self) {
        match self.outer.pop() {
            Some(outer) => self.frame = outer,
            None => self.frame.end_command(),
        }
    }

    fn single_quoted(&mut self, at: usize, c: char) {
        let dialect = self.dialect;
        if single_quote(c, dialect) {
            let doubled = dialect == Dialect::PowerShell
                && self.next_if(|n| single_quote(n, dialect)).is_some();
            if doubled {
                self.frame.word(at).value.push('\'');
            } else {
                self.frame.quote = None;
            }
        } else if c == '\\' && dialect == Dialect::Fish {
            let next = self.next_if(|n| matches!(n, '\'' | '\\'));
            self.frame.word(at).value.push(next.unwrap_or(c));
        } else {
            self.frame.word(at).value.push(c);
        }
    }

    fn double_quoted(&mut self, at: usize, c: char) {
        let dialect = self.dialect;
        if double_quote(c, dialect) {
            let doubled = dialect == Dialect::PowerShell
                && self.next_if(|n| double_quote(n, dialect)).is_some();
            if doubled {
                self.frame.word(at).value.push('"');
            } else {
                self.frame.quote = None;
            }
        } else if c == dialect.escape() && dialect != Dialect::Cmd {
            let escapable =
                |n| dialect == Dialect::PowerShell || matches!(n, '"' | '\\' | '$' | '`');
            let next = self.next_if(escapable);
            self.frame.word(at).value.push(next.unwrap_or(c));
        } else if !self.substitution(at, c) {
            self.push(at, c);
        }
    }

    fn unquoted(&mut self, at: usize, c: char) {
        let dialect = self.dialect;
        if c == dialect.escape() {
            let next = self.chars.next();
            let word = self.frame.word(at);
            word.value.extend(next.map(|(_, c)| c));
        } else if double_quote(c, dialect) || single_quote(c, dialect) && dialect != Dialect::Cmd {
            self.frame.word(at);
            self.frame.quote = Some(if double_quote(c, dialect) { '"' } else { '\'' });
        } else if c == '&' && self.chars.peek().is_some_and(|&(_, n)| n == '>') {
            self.frame.end_word();
        } else if matches!(c, '<' | '>') {
            // In `2>file` the digits belong to the redirection.
            let descriptor = |w: &Word| w.value.bytes().all(|b| b.is_ascii_digit());
            if self.frame.word.as_ref().is_some_and(descriptor) {
                self.frame.word = None;
            }
            self.frame.end_word();
            while self
                .next_if(|n| matches!(n, '<' | '>' | '&' | '|'))
                .is_some()
            {}
            self.frame.redirect = true;
        } else if matches!(c, '|' | '&' | '\n') || c == ';' && dialect != Dialect::Cmd {
            self.frame.end_command();
        } else if c.is_whitespace() {
            self.frame.end_word();
        } else if c == '(' {
            self.enter(at, ')');
        } else if c == ')' {
            self.leave();
        } else if !self.substitution(at, c) {
            self.push(at, c);
        }
    }
}

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Words that are followed by another command.
fn leads_to_a_command(word: &str) -> bool {
    matches!(
        word,
        "sudo"
            | "doas"
            | "env"
            | "nohup"
            | "time"
            | "command"
            | "exec"
            | "then"
            | "do"
            | "else"
            | "if"
            | "elif"
            | "while"
            | "until"
            | "!"
    )
}

fn takes_a_value(wrapper: &str, flag: &str) -> bool {
    matches!(wrapper, "sudo" | "doas")
        && matches!(
            flag,
            "-u" | "-g" | "-h" | "-p" | "-C" | "-D" | "-r" | "-t" | "-U"
        )
}

/// How many of `words` come before the command that the cursor is in.
fn skipped(words: &[String], at_cursor: &str) -> usize {
    let mut start = 0;
    loop {
        while words.get(start).is_some_and(|w| assignment(w)) {
            start += 1;
        }
        let Some(wrapper) = words.get(start).filter(|w| leads_to_a_command(w)) else {
            return start;
        };
        let mut next = start + 1;
        while let Some(flag) = words.get(next).filter(|w| w.starts_with('-')) {
            next += if takes_a_value(wrapper, flag) { 2 } else { 1 };
        }
        // The cursor is at one of the wrapper's own flags or their values.
        if next > words.len() || next == words.len() && at_cursor.starts_with('-') {
            return start;
        }
        start = next;
    }
}

/// Reads the line up to the cursor.
pub(crate) fn context(typed: &str, dialect: Dialect) -> Context {
    let mut scanner = Scanner {
        dialect,
        chars: typed.char_indices().peekable(),
        outer: Vec::new(),
        frame: Frame::default(),
    };
    let mut comment = false;
    while let Some((at, c)) = scanner.chars.next() {
        match scanner.frame.quote {
            Some('\'') => scanner.single_quoted(at, c),
            Some(_) => scanner.double_quoted(at, c),
            None if c == '#' && scanner.frame.word.is_none() && dialect != Dialect::Cmd => {
                comment = true;
                break;
            }
            None => scanner.unquoted(at, c),
        }
    }
    let mut frame = scanner.frame;
    let mut word = frame.word.take().unwrap_or_else(|| Word {
        start: typed.len(),
        ..Word::default()
    });
    word.quote = frame.quote;
    let mut before = frame.words;
    before.drain(..skipped(&before, &word.value));
    let place = if comment {
        Place::Comment
    } else if frame.redirect {
        Place::Redirect
    } else if before.is_empty() {
        Place::Command
    } else {
        Place::Argument
    };
    Context {
        before,
        word,
        place,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(typed: &str) -> (Vec<String>, String, Place) {
        let found = context(typed, Dialect::Posix);
        (found.before, found.word.value, found.place)
    }

    fn is(typed: &str, before: &[&str], word: &str, place: Place) {
        let before = before.iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(read(typed), (before, word.to_owned(), place), "{typed}");
    }

    #[test]
    fn separators_start_a_new_command() {
        is("ls | gr", &[], "gr", Place::Command);
        is("make && git ", &["git"], "", Place::Argument);
        is("a; b || cargo b", &["cargo"], "b", Place::Argument);
        is("echo 'a | b' c", &["echo", "a | b"], "c", Place::Argument);
        is("echo a\\;b ", &["echo", "a;b"], "", Place::Argument);
    }

    #[test]
    fn quotes_and_escapes_make_one_word() {
        is("cat My\\ Fi", &["cat"], "My Fi", Place::Argument);
        is("cat \"a \\\"b", &["cat"], "a \"b", Place::Argument);
        is("cat 'it'\\''s", &["cat"], "it's", Place::Argument);
        let found = context("cat x \"My Fi", Dialect::Posix);
        assert_eq!((found.word.start, found.word.quote), (6, Some('"')));
    }

    #[test]
    fn substitutions_nest() {
        is("echo $(git br", &["git"], "br", Place::Argument);
        is("echo \"$(git br", &["git"], "br", Place::Argument);
        is("echo `whi", &[], "whi", Place::Command);
        is("echo $(date) fi", &["echo", ""], "fi", Place::Argument);
        is("echo \"$(date)\" fi", &["echo", ""], "fi", Place::Argument);
    }

    #[test]
    fn redirections_take_files_and_are_not_words() {
        is("sort < in", &["sort"], "in", Place::Redirect);
        is("make 2>err", &["make"], "err", Place::Redirect);
        is("make >out 2>&1 al", &["make"], "al", Place::Argument);
        is("make &> lo", &["make"], "lo", Place::Redirect);
    }

    #[test]
    fn assignments_and_wrappers_lead_to_the_command() {
        is("VAR=1 B='x y' gi", &[], "gi", Place::Command);
        is("sudo gi", &[], "gi", Place::Command);
        is("sudo -u root git ", &["git"], "", Place::Argument);
        is("FOO=1 sudo -E apt ins", &["apt"], "ins", Place::Argument);
        is("sudo -", &["sudo"], "-", Place::Argument);
    }

    #[test]
    fn a_comment_is_not_a_command() {
        is("ls # gi", &["ls"], "", Place::Comment);
        is("echo a#b", &["echo"], "a#b", Place::Argument);
    }

    #[test]
    fn expansions_are_flagged() {
        assert!(context("cat $HOME/fi", Dialect::Posix).word.expands);
        assert!(!context("cat '$HOME/fi", Dialect::Posix).word.expands);
    }

    #[test]
    fn backslashes_are_plain_in_powershell() {
        let found = context("cd .\\src\\a`\u{20}b", Dialect::PowerShell);
        assert_eq!(found.word.value, ".\\src\\a b");
    }
}
