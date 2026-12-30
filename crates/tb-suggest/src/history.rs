//! What was run before, from the shell's history file. The file is only read.

mod parse;

use std::cmp::Reverse;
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

pub(crate) struct Line {
    pub text: String,
    lower: String,
    in_file: u32,
    here: Option<Here>,
    /// Its place among all runs; higher is newer.
    used: u64,
    pub time: Option<u64>,
}

/// The runs of one line in this session. Nothing of it is written anywhere.
#[derive(Clone, Default)]
struct Here {
    count: u32,
    last: u64,
    time: u64,
    folders: Vec<(PathBuf, u64)>,
}

/// Lines run in this folder during the session come before all others.
type Rank = (Option<u64>, u64);

impl Line {
    /// The shell may already have written the session's runs to the file.
    pub(crate) fn count(&self) -> u32 {
        let here = self.here.as_ref().map_or(0, |here| here.count);
        self.in_file.max(here)
    }

    /// After the folder: recency, where each further use is worth twenty
    /// commands.
    fn rank(&self, cwd: Option<&Path>) -> Rank {
        let in_folder = self.here.as_ref().zip(cwd).and_then(|(here, cwd)| {
            let folder = here.folders.iter().find(|(folder, _)| folder == cwd)?;
            Some(folder.1)
        });
        let score = self.used + 20 * u64::from((self.count() - 1).min(50));
        (in_folder, score)
    }
}

/// A line worth keeping, as it is kept.
fn offered(line: &str) -> Option<&str> {
    let line = line.trim_end();
    let kept =
        !line.is_empty() && !line.starts_with(' ') && line.len() <= LINE_LIMIT && printable(line);
    kept.then_some(line)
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
    in_file: u64,
    session: HashMap<String, Here>,
    runs: u64,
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
            in_file: 0,
            session: HashMap::new(),
            runs: 0,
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
        self.in_file = 0;
        let read = self.file.as_deref().filter(|_| stamp.is_some()).map(tail);
        if let Some(Ok((bytes, cut))) = read {
            for used in parse::parse(self.kind, &bytes, cut) {
                self.add(&used.line, used.time);
            }
        }
        let session = std::mem::take(&mut self.session);
        for (text, here) in &session {
            self.apply(text, here.clone());
        }
        self.session = session;
    }

    fn line(&mut self, text: &str) -> &mut Line {
        let at = match self.index.get(text) {
            Some(&at) => at,
            None => {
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
        };
        &mut self.lines[at]
    }

    fn add(&mut self, text: &str, time: Option<u64>) {
        let Some(text) = offered(text) else { return };
        self.in_file += 1;
        let used = self.in_file;
        let line = self.line(text);
        line.in_file = line.in_file.saturating_add(1);
        line.used = used;
        line.time = time.or(line.time);
    }

    fn apply(&mut self, text: &str, here: Here) {
        let used = self.in_file + here.last;
        let line = self.line(text);
        line.used = used;
        line.time = Some(here.time);
        line.here = Some(here);
    }

    pub(crate) fn ran(&mut self, text: &str, cwd: Option<&Path>, now: u64) {
        let Some(text) = offered(text) else { return };
        self.runs += 1;
        let here = self.session.entry(text.to_owned()).or_default();
        here.count = here.count.saturating_add(1);
        here.last = self.runs;
        here.time = now;
        if let Some(cwd) = cwd {
            here.folders.retain(|(folder, _)| folder != cwd);
            here.folders.push((cwd.to_path_buf(), self.runs));
        }
        let here = here.clone();
        self.apply(text, here);
    }

    /// The best lines that hold every typed word, those that start like
    /// `typed` first. Case does not count.
    pub(crate) fn matching(&self, typed: &str, cwd: Option<&Path>, limit: usize) -> Vec<&Line> {
        let typed_lower = typed.to_lowercase();
        let words: Vec<&str> = typed_lower.split_whitespace().collect();
        let mut found: Vec<(bool, Reverse<Rank>, usize)> = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.text != typed)
            .filter(|(_, line)| words.iter().all(|word| line.lower.contains(word)))
            .map(|(at, line)| {
                let inside = !line.lower.starts_with(&typed_lower);
                (inside, Reverse(line.rank(cwd)), at)
            })
            .collect();
        if found.len() > limit {
            found.select_nth_unstable(limit);
            found.truncate(limit);
        }
        found.sort_unstable();
        found.iter().map(|&(_, _, at)| &self.lines[at]).collect()
    }

    /// The rest of the best line that starts with `typed`.
    pub(crate) fn ghost(&self, typed: &str, cwd: Option<&Path>) -> Option<String> {
        self.lines
            .iter()
            .filter(|line| line.text.len() > typed.len() && line.text.starts_with(typed))
            .max_by_key(|line| line.rank(cwd))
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
        assert_eq!(history.ghost("make ", None), Some("newer".into()));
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
        assert_eq!(history.ghost("early", None), None);
        assert_eq!(history.ghost("cut", None), None);
        assert_eq!(history.ghost("her", None), None);
        assert_eq!(history.ghost("last", None), Some("-command".into()));
    }
}
