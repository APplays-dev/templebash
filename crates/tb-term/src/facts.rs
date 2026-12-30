//! What bash, zsh and fish tell about themselves at their first prompt. They write it to a file in
//! the folder of their startup files: in an escape sequence, any output could forge it.

use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

use crate::{ShellKind, View};

/// The name of the file.
pub(crate) const FILE: &str = "facts";
const ALIASES_MAX: usize = 2000;
/// Of names and values together.
const ALIAS_BYTES_MAX: usize = 256 * 1024;
/// The most that is read: the aliases that are kept and what stands around them.
const READ_MAX: usize = 2 * ALIAS_BYTES_MAX;
/// What the shell writes last.
const END: &[u8] = b"\x01\0";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellFacts {
    pub kind: ShellKind,
    /// `None` when the shell keeps none, or has not told.
    pub history_file: Option<PathBuf>,
    pub aliases: Vec<(String, String)>,
    /// The shell shows suggestions of its own as they are typed.
    pub own_ghost: bool,
}

impl View {
    /// Only the kind until the shell has told the rest, which it does before its first prompt.
    pub fn shell_facts(&self) -> ShellFacts {
        if let Some(facts) = self.facts.get() {
            return facts.clone();
        }
        let none = ShellFacts {
            kind: self.shell,
            ..ShellFacts::default()
        };
        let Some(dir) = &self._integration else {
            return none;
        };
        let mut data = Vec::new();
        let read = File::open(dir.path().join(FILE))
            .and_then(|file| file.take(READ_MAX as u64).read_to_end(&mut data));
        if read.is_err() || !(data.ends_with(END) || data.len() == READ_MAX) {
            return none;
        }
        self.facts.get_or_init(|| parse(self.shell, &data)).clone()
    }
}

/// Fields that each end with NUL: the history file, `1` for suggestions of the shell's own, each
/// alias's name and value, then [`END`].
fn parse(kind: ShellKind, data: &[u8]) -> ShellFacts {
    // A field that the read limit cut has no NUL and is left out.
    let mut fields = data
        .split_inclusive(|&b| b == 0)
        .filter_map(|f| f.strip_suffix(&[0]));
    let history_file = fields.next().map(path).filter(|p| p.is_absolute());
    let own_ghost = fields.next() == Some(b"1");
    let mut aliases = Vec::new();
    let mut bytes = 0;
    while aliases.len() < ALIASES_MAX
        && let Some(name) = fields.next()
        && name != &END[..1]
        && let Some(value) = fields.next()
    {
        bytes += name.len() + value.len();
        if bytes > ALIAS_BYTES_MAX {
            break;
        }
        let text = |b| String::from_utf8_lossy(b).into_owned();
        aliases.push((text(name), text(value)));
    }
    ShellFacts {
        kind,
        history_file,
        aliases,
        own_ghost,
    }
}

#[cfg(unix)]
fn path(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(bytes).into()
}

#[cfg(windows)]
fn path(bytes: &[u8]) -> PathBuf {
    String::from_utf8_lossy(bytes).into_owned().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: a shell with thousands of aliases, or huge ones, fills the memory.
    #[test]
    fn aliases_are_capped() {
        let file =
            |alias: String, count| [b"\x000\0", alias.repeat(count).as_bytes(), END].concat();
        let many = parse(ShellKind::Bash, &file("a\0b\0".into(), 2100));
        assert_eq!(many.aliases.len(), 2000);
        let value = "v".repeat(1023);
        let big = parse(ShellKind::Bash, &file(format!("a\0{value}\0"), 300));
        assert_eq!(big.aliases.len(), 256);
    }
}
