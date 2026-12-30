//! Files and folders for the word at the cursor.

use std::fs;
use std::path::{Path, PathBuf};

use crate::printable;
use crate::tokens::{Dialect, Word};

/// Reading stops here, so a huge folder cannot hold the thread for long.
const ENTRY_LIMIT: usize = 5000;

pub(crate) struct Found {
    /// The typed folder part and the name, a folder ending in a separator.
    pub value: String,
    pub label: String,
    pub folder: bool,
    pub path: PathBuf,
    /// The name only holds the typed text and does not start with it.
    pub inside: bool,
}

/// Where the typed folder part points.
fn resolve(typed: &str, tilde: bool, cwd: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if typed.starts_with('~') {
        let rest = typed.strip_prefix("~/").filter(|_| tilde)?;
        return Some(home?.join(rest));
    }
    let typed = Path::new(typed);
    if typed.is_absolute() {
        return Some(typed.to_path_buf());
    }
    Some(cwd?.join(typed))
}

/// `tilde` says the word starts with an unquoted `~`.
pub(crate) fn matching(
    word: &Word,
    tilde: bool,
    dialect: Dialect,
    cwd: Option<&Path>,
    home: Option<&Path>,
) -> Vec<Found> {
    if word.expands || !printable(&word.value) {
        return Vec::new();
    }
    let value = word.value.as_str();
    // Of an option, only the value after `=` can be a path.
    let flag = if value.starts_with('-') {
        match value.find('=') {
            Some(at) => at + 1,
            None => return Vec::new(),
        }
    } else {
        0
    };
    let (flag, path) = value.split_at(flag);
    let windows = matches!(dialect, Dialect::PowerShell | Dialect::Cmd);
    let separator = |c| c == '/' || windows && c == '\\';
    let split = path.rfind(separator).map_or(0, |at| at + 1);
    let (parent, start) = path.split_at(split);
    let Some(folder) = resolve(parent, tilde, cwd, home) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let slash = if windows && parent.ends_with('\\') {
        '\\'
    } else {
        '/'
    };
    let start = start.to_lowercase();
    let hidden = start.starts_with('.');
    let mut found = Vec::new();
    for entry in entries.take(ENTRY_LIMIT).flatten() {
        let Ok(mut name) = entry.file_name().into_string() else {
            continue;
        };
        let lower = name.to_lowercase();
        if !printable(&name) || !lower.contains(&start) || name.starts_with('.') && !hidden {
            continue;
        }
        let is_folder = entry
            .file_type()
            .is_ok_and(|kind| kind.is_dir() || kind.is_symlink() && entry.path().is_dir());
        if is_folder {
            name.push(slash);
        }
        // A name like `-rf` must not be read as an option.
        let dashed = flag.is_empty() && parent.is_empty() && name.starts_with('-');
        let guard = if dashed { "./" } else { "" };
        found.push(Found {
            value: format!("{flag}{guard}{parent}{name}"),
            inside: !lower.starts_with(&start),
            path: entry.path(),
            folder: is_folder,
            label: name,
        });
    }
    found.sort_by_cached_key(|f| (f.inside, !f.folder, f.label.to_lowercase()));
    found
}
