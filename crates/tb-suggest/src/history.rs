//! What was run before, from the shell's history file. The file is only read.

mod parse;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::session::{self, Here};
use crate::{HistoryKind, printable};

/// Only the end of a longer file is read.
const READ_LIMIT: u64 = 8 * 1024 * 1024;
const LINE_LIMIT: usize = 4096;

pub(crate) struct Line {
    pub text: String,
    lower: String,
    in_file: u32,
    here: Option<Box<Here>>,
    /// Its place among all runs; higher is newer.
    used: u64,
    pub time: Option<u64>,
}

/// Lines run in this folder during the session come before all others.
type Rank = (Option<u64>, u64);

impl Line {
    /// The shell may already have written the session's runs to the file.
    pub(crate) fn count(&self) -> u32 {
        let here = self.here.as_ref().map_or(0, |here| here.count);
        self.in_file.max(here)
    }

    /// Recency, where each further use is worth twenty commands.
    fn score(&self) -> u64 {
        self.used + 20 * u64::from((self.count() - 1).min(50))
    }

    /// The folder first, then the score.
    fn rank(&self, cwd: Option<&Path>) -> Rank {
        let in_folder = self.here.as_ref().zip(cwd).and_then(|(here, cwd)| {
            let folder = here.folders.iter().find(|(folder, _)| folder == cwd)?;
            Some(folder.1)
        });
        (in_folder, self.score())
    }
}

/// A line worth keeping, as it is kept.
pub(crate) fn offered(line: &str) -> Option<&str> {
    let line = line.trim_end();
    let kept =
        !line.is_empty() && !line.starts_with(' ') && line.len() <= LINE_LIMIT && printable(line);
    kept.then_some(line)
}

type Stamp = (u64, Option<SystemTime>);

/// The history file, and how it looked when it was last read.
pub(crate) struct Source {
    file: Option<PathBuf>,
    kind: HistoryKind,
    stamp: Option<Stamp>,
}

#[derive(Default)]
pub(crate) struct History {
    /// First those of the file, the best in front, then those that only the
    /// session knows.
    lines: Vec<Line>,
    from_file: usize,
    /// Where the lines run in this session are.
    ran: Vec<usize>,
    index: HashMap<String, usize>,
    /// How often each first word was run, kept up to date as lines come in.
    commands: HashMap<String, u32>,
    in_file: u64,
    /// The newest run of the session that `lines` knows of.
    seen: u64,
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

impl Source {
    pub(crate) fn new(kind: HistoryKind, file: Option<PathBuf>, home: Option<&Path>) -> Source {
        Source {
            file: file.or_else(|| default_file(kind, home?)),
            kind,
            stamp: None,
        }
    }

    pub(crate) fn load(&mut self) -> History {
        self.stamp = self.file.as_deref().and_then(stamp);
        let mut history = History::default();
        let read = self
            .file
            .as_deref()
            .filter(|_| self.stamp.is_some())
            .map(tail);
        if let Some(Ok((bytes, cut))) = read {
            for used in parse::parse(self.kind, &bytes, cut) {
                history.add(&used.line, used.time);
            }
        }
        history.arrange();
        history.sync();
        history
    }

    /// The history again, if the file changed since it was last read.
    pub(crate) fn changed(&mut self) -> Option<History> {
        let now = self.file.as_deref().and_then(stamp);
        (now != self.stamp).then(|| self.load())
    }
}

impl History {
    /// Puts the file's lines best first, so that a search can stop early.
    fn arrange(&mut self) {
        self.lines
            .sort_unstable_by_key(|line| Reverse((line.score(), line.used)));
        for (at, line) in self.lines.iter().enumerate() {
            if let Some(known) = self.index.get_mut(&line.text) {
                *known = at;
            }
        }
        self.from_file = self.lines.len();
    }

    /// Every line, the best for this folder first.
    fn ranked<'a>(&'a self, cwd: Option<&'a Path>) -> impl Iterator<Item = &'a Line> {
        let mut ran: Vec<&Line> = self.ran.iter().map(|&at| &self.lines[at]).collect();
        ran.sort_by_key(|line| Reverse(line.rank(cwd)));
        let mut ran = ran.into_iter().peekable();
        let mut rest = self.lines[..self.from_file]
            .iter()
            .filter(|line| line.here.is_none())
            .peekable();
        std::iter::from_fn(move || match (ran.peek(), rest.peek()) {
            (Some(run), Some(other)) if run.rank(cwd) < other.rank(cwd) => rest.next(),
            (Some(_), _) => ran.next(),
            (None, _) => rest.next(),
        })
    }

    /// Takes in what was run since the last look, in any engine.
    pub(crate) fn sync(&mut self) {
        let (ran, newest) = session::since(self.seen);
        for (text, here) in ran {
            self.apply(&text, here);
        }
        self.seen = newest;
    }

    /// Where the line is, adding it if it is new.
    fn place(&mut self, text: &str) -> usize {
        if let Some(&at) = self.index.get(text) {
            return at;
        }
        self.index.insert(text.to_owned(), self.lines.len());
        self.lines.push(Line {
            text: text.to_owned(),
            lower: text.to_lowercase(),
            in_file: 0,
            here: None,
            used: 0,
            time: None,
        });
        self.lines.len() - 1
    }

    fn add(&mut self, text: &str, time: Option<u64>) {
        let Some(text) = offered(text) else { return };
        self.in_file += 1;
        let used = self.in_file;
        let at = self.place(text);
        let line = &mut self.lines[at];
        line.in_file = line.in_file.saturating_add(1);
        line.used = used;
        line.time = time.or(line.time);
        self.count_command(text, 1);
    }

    fn apply(&mut self, text: &str, here: Here) {
        let used = self.in_file + here.last;
        let at = self.place(text);
        let line = &mut self.lines[at];
        if line.here.is_none() {
            self.ran.push(at);
        }
        let before = line.count();
        line.used = used;
        line.time = Some(here.time);
        line.here = Some(Box::new(here));
        let more = line.count() - before;
        self.count_command(text, more);
    }

    fn count_command(&mut self, line: &str, more: u32) {
        let Some(command) = line.split_whitespace().next() else {
            return;
        };
        match self.commands.get_mut(command) {
            Some(count) => *count = count.saturating_add(more),
            None => {
                self.commands.insert(command.to_owned(), more);
            }
        }
    }

    pub(crate) fn command_counts(&self) -> &HashMap<String, u32> {
        &self.commands
    }

    /// The best lines that hold every typed word, those that start like
    /// `typed` first. Case does not count.
    pub(crate) fn matching<'a>(
        &'a self,
        typed: &str,
        cwd: Option<&'a Path>,
        limit: usize,
    ) -> Vec<&'a Line> {
        let typed_lower = typed.to_lowercase();
        let words: Vec<&str> = typed_lower.split_whitespace().collect();
        let mut starts = Vec::new();
        let mut holds = Vec::new();
        for line in self.ranked(cwd).filter(|line| line.text != typed) {
            if line.lower.starts_with(&typed_lower) {
                starts.push(line);
                if starts.len() == limit {
                    break;
                }
                continue;
            }
            // The last word typed is the likeliest to be missing.
            let has = |word: &&str| line.lower.contains(word);
            if holds.len() < limit && words.iter().rev().all(has) {
                holds.push(line);
            }
        }
        starts.extend(holds);
        starts.truncate(limit);
        starts
    }

    /// The rest of the best line that starts with `typed`.
    pub(crate) fn ghost(&self, typed: &str, cwd: Option<&Path>) -> Option<String> {
        self.ranked(cwd)
            .find(|line| line.text.len() > typed.len() && line.text.starts_with(typed))
            .map(|line| line.text[typed.len()..].to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(kind: HistoryKind, content: &[u8]) -> (tempfile::TempDir, Source, History) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("history");
        fs::write(&file, content).unwrap();
        let mut source = Source::new(kind, Some(file), None);
        let history = source.load();
        (folder, source, history)
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let (folder, mut source, _) = history(HistoryKind::Bash, b"make old\n");
        assert!(source.changed().is_none());
        fs::write(folder.path().join("history"), "make newer\n").unwrap();
        let again = source.changed().unwrap();
        assert_eq!(again.ghost("make ", None), Some("newer".into()));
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
        let (_folder, _, history) = history(HistoryKind::Bash, &content);
        assert_eq!(history.ghost("early", None), None);
        assert_eq!(history.ghost("cut", None), None);
        assert_eq!(history.ghost("her", None), None);
        assert_eq!(history.ghost("last", None), Some("-command".into()));
    }
}
