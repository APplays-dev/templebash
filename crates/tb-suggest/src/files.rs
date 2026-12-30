//! Files and folders for the word at the cursor.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::printable;
use crate::tokens::{Dialect, Word};

/// Reading stops here, so a huge folder cannot hold the thread for long.
const ENTRY_LIMIT: usize = 5000;

struct Entry {
    name: String,
    lower: String,
    folder: bool,
}

pub(crate) struct Listing {
    /// When the folder had last changed as it was read.
    pub changed: Option<SystemTime>,
    entries: Vec<Entry>,
}

pub(crate) fn changed(folder: &Path) -> Option<SystemTime> {
    fs::metadata(folder).and_then(|about| about.modified()).ok()
}

/// A folder that cannot be read lists as empty.
pub(crate) fn read(folder: &Path, changed: Option<SystemTime>) -> Listing {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let mut entries: Vec<Entry> = entries
        .take(ENTRY_LIMIT)
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let folder = entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir() || kind.is_symlink() && entry.path().is_dir());
            printable(&name).then(|| Entry {
                lower: name.to_lowercase(),
                name,
                folder,
            })
        })
        .collect();
    // Sorted here once, so that matching only has to pick.
    entries.sort_by(|a, b| (!a.folder, &a.lower).cmp(&(!b.folder, &b.lower)));
    Listing { changed, entries }
}

/// The folder to list and what to look for in it.
pub(crate) struct Aim {
    pub folder: PathBuf,
    /// The `--name=` before a path.
    flag: String,
    /// The folder part as typed, with its last separator.
    parent: String,
    /// The typed start of the name, in lower case.
    start: String,
    slash: char,
}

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
pub(crate) fn aim(
    word: &Word,
    tilde: bool,
    dialect: Dialect,
    cwd: Option<&Path>,
    home: Option<&Path>,
) -> Option<Aim> {
    if word.expands || !printable(&word.value) {
        return None;
    }
    let value = word.value.as_str();
    // Of an option, only the value after `=` can be a path.
    let flag = if value.starts_with('-') {
        value.find('=')? + 1
    } else {
        0
    };
    let (flag, path) = value.split_at(flag);
    let windows = matches!(dialect, Dialect::PowerShell | Dialect::Cmd);
    let separator = |c| c == '/' || windows && c == '\\';
    let (parent, start) = path.split_at(path.rfind(separator).map_or(0, |at| at + 1));
    let slash = if windows && parent.ends_with('\\') {
        '\\'
    } else {
        '/'
    };
    Some(Aim {
        folder: resolve(parent, tilde, cwd, home)?,
        flag: flag.to_owned(),
        parent: parent.to_owned(),
        start: start.to_lowercase(),
        slash,
    })
}

impl Aim {
    fn found(&self, entry: &Entry) -> Found {
        let mut name = entry.name.clone();
        if entry.folder {
            name.push(self.slash);
        }
        // A name like `-rf` must not be read as an option.
        let dashed = self.flag.is_empty() && self.parent.is_empty() && name.starts_with('-');
        let guard = if dashed { "./" } else { "" };
        Found {
            value: format!("{}{guard}{}{name}", self.flag, self.parent),
            inside: !entry.lower.starts_with(&self.start),
            path: self.folder.join(&entry.name),
            folder: entry.folder,
            label: name,
        }
    }
}

/// Names that start like the typed one before the rest, folders before files.
pub(crate) fn matching<'a>(aim: &'a Aim, listing: &'a Listing) -> impl Iterator<Item = Found> + 'a {
    let hidden = aim.start.starts_with('.');
    let shown = listing
        .entries
        .iter()
        .filter(move |entry| hidden || !entry.name.starts_with('.'));
    let starts = shown
        .clone()
        .filter(|entry| entry.lower.starts_with(&aim.start));
    let holds = shown
        .filter(|entry| !entry.lower.starts_with(&aim.start) && entry.lower.contains(&aim.start));
    starts.chain(holds).map(|entry| aim.found(entry))
}
