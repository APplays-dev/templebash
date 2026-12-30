//! What was run before, from the shell's history file. The file is only read.

mod parse;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::{HistoryKind, printable};

/// Only the end of a longer file is read.
const READ_LIMIT: u64 = 8 * 1024 * 1024;
const LINE_LIMIT: usize = 4096;
const RECHECK: Duration = Duration::from_secs(3);

struct Line {
    text: String,
    count: u32,
    /// Its place among all runs; higher is newer.
    used: u64,
    time: Option<u64>,
}

impl Line {
    /// Recency, where each further use is worth twenty commands.
    fn score(&self) -> u64 {
        self.used + 20 * u64::from((self.count - 1).min(50))
    }
}

type Stamp = (u64, Option<SystemTime>);

pub(crate) struct History {
    file: Option<PathBuf>,
    kind: HistoryKind,
    recheck: Duration,
    checked: Instant,
    stamp: Option<Stamp>,
    lines: Vec<Line>,
    index: HashMap<String, usize>,
    uses: u64,
}

fn default_file(kind: HistoryKind, home: &Path) -> Option<PathBuf> {
    let file = match kind {
        HistoryKind::Bash => ".bash_history",
        HistoryKind::Zsh => ".zsh_history",
        HistoryKind::Fish => ".local/share/fish/fish_history",
        HistoryKind::PowerShell if cfg!(windows) => {
            "AppData/Roaming/Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt"
        }
        HistoryKind::PowerShell => ".local/share/powershell/PSReadLine/ConsoleHost_history.txt",
        HistoryKind::None => return None,
    };
    Some(home.join(file))
}

fn stamp(file: &Path) -> Option<Stamp> {
    let about = fs::metadata(file).ok()?;
    // Opening a pipe would wait for someone to write to it.
    about
        .is_file()
        .then(|| (about.len(), about.modified().ok()))
}

/// The last `READ_LIMIT` bytes, and whether anything came before them.
fn tail(file: &Path) -> io::Result<(Vec<u8>, bool)> {
    let mut open = File::open(file)?;
    // One byte more than the limit shows whether the cut falls between lines.
    let start = open.metadata()?.len().saturating_sub(READ_LIMIT + 1);
    open.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    open.take(READ_LIMIT + 1).read_to_end(&mut bytes)?;
    Ok((bytes, start > 0))
}

impl History {
    pub(crate) fn new(kind: HistoryKind, file: Option<PathBuf>, home: Option<&Path>) -> History {
        let file = file.or_else(|| default_file(kind, home?));
        let mut history = History {
            file,
            kind,
            recheck: RECHECK,
            checked: Instant::now(),
            stamp: None,
            lines: Vec::new(),
            index: HashMap::new(),
            uses: 0,
        };
        history.load(history.file.as_deref().and_then(stamp));
        history
    }

    /// Reads the file again if it changed, looking at most every few seconds.
    pub(crate) fn refresh(&mut self) {
        if self.checked.elapsed() < self.recheck {
            return;
        }
        self.checked = Instant::now();
        let now = self.file.as_deref().and_then(stamp);
        if now != self.stamp {
            self.load(now);
        }
    }

    fn load(&mut self, stamp: Option<Stamp>) {
        self.stamp = stamp;
        self.lines.clear();
        self.index.clear();
        self.uses = 0;
        let Some(file) = self.file.as_deref().filter(|_| stamp.is_some()) else {
            return;
        };
        let Ok((bytes, cut)) = tail(file) else {
            return;
        };
        for used in parse::parse(self.kind, &bytes, cut) {
            self.add(&used.line, used.time);
        }
    }

    fn add(&mut self, line: &str, time: Option<u64>) {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with(' ') || line.len() > LINE_LIMIT || !printable(line) {
            return;
        }
        self.uses += 1;
        let used = self.uses;
        if let Some(&at) = self.index.get(line) {
            let known = &mut self.lines[at];
            known.count = known.count.saturating_add(1);
            known.used = used;
            known.time = time.or(known.time);
            return;
        }
        self.index.insert(line.to_owned(), self.lines.len());
        self.lines.push(Line {
            text: line.to_owned(),
            count: 1,
            used,
            time,
        });
    }

    /// The rest of the best line that starts with `typed`.
    pub(crate) fn ghost(&self, typed: &str) -> Option<String> {
        self.lines
            .iter()
            .filter(|line| line.text.len() > typed.len() && line.text.starts_with(typed))
            .max_by_key(|line| line.score())
            .map(|line| line.text[typed.len()..].to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(kind: HistoryKind, content: &[u8]) -> (tempfile::TempDir, History) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("history");
        fs::write(&file, content).unwrap();
        let history = History::new(kind, Some(file), None);
        (folder, history)
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let (folder, mut history) = history(HistoryKind::Bash, b"make old\n");
        history.recheck = Duration::ZERO;
        fs::write(folder.path().join("history"), "make newer\n").unwrap();
        history.refresh();
        assert_eq!(history.ghost("make "), Some("newer".into()));
    }

    #[test]
    fn only_the_end_of_a_huge_file_is_read_and_the_cut_line_is_dropped() {
        let mut content = b"early-command\n".to_vec();
        // The limit falls inside this line, after "cut-".
        content.extend_from_slice(b"cut-here\n");
        let kept = READ_LIMIT as usize - "here\n".len();
        let last = "last-command\n";
        content.resize(content.len() + kept - last.len() - 1, b'#');
        content.push(b'\n');
        content.extend_from_slice(last.as_bytes());
        let (_folder, history) = history(HistoryKind::Bash, &content);
        assert_eq!(history.ghost("early"), None);
        assert_eq!(history.ghost("cut"), None);
        assert_eq!(history.ghost("her"), None);
        assert_eq!(history.ghost("last"), Some("-command".into()));
    }
}
