use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::history::History;
use crate::quote::quote;
use crate::tokens::{self, Context, Dialect, Place};
use crate::{Answer, Item, ItemKind, Question, Sources, files, printable};

const ITEMS: usize = 50;
/// Places the list keeps for history when the words would fill it.
const HISTORY_ITEMS: usize = 10;

/// A suggestion for the word at the cursor, and whether it only holds the
/// typed text without starting with it.
type Candidate = (bool, Item);

pub(crate) struct Answerer {
    history: History,
    dialect: Dialect,
    home: Option<PathBuf>,
}

impl Answerer {
    pub(crate) fn new(sources: Sources) -> Answerer {
        Answerer {
            history: History::new(
                sources.history_kind,
                sources.history_file,
                sources.home.as_deref(),
            ),
            dialect: Dialect::of(sources.history_kind),
            home: sources.home,
        }
    }

    pub(crate) fn ran(&mut self, line: &str, cwd: Option<&Path>) {
        self.history.ran(line, cwd, now());
    }

    pub(crate) fn answer(&mut self, question: &Question) -> Answer {
        self.history.refresh();
        let cursor = question.line.floor_char_boundary(question.cursor);
        let typed = &question.line[..cursor];
        let at_end = cursor == question.line.len();
        let ghost = (at_end && !typed.trim().is_empty())
            .then(|| self.history.ghost(typed, question.cwd.as_deref()))
            .flatten();
        let items = if typed.trim().is_empty() {
            Vec::new()
        } else {
            self.items(typed, at_end, question.cwd.as_deref())
        };
        Answer {
            id: question.id,
            ghost,
            items,
        }
    }

    /// The words that can come next, then lines from history, none twice.
    fn items(&self, typed: &str, at_end: bool, cwd: Option<&Path>) -> Vec<Item> {
        let context = tokens::context(typed, self.dialect);
        let replaced = typed.len() - context.word.start;
        let mut words = self.words(typed, &context, cwd);
        words.sort_by_key(|(inside, _)| *inside);
        // Two items that leave the same line behind are one suggestion.
        let mut seen = HashSet::from([typed.to_owned()]);
        let mut items: Vec<Item> = words
            .into_iter()
            .map(|(_, item)| item)
            .filter(|item| {
                seen.insert(format!(
                    "{}{}",
                    &typed[..typed.len() - replaced],
                    item.insert
                ))
            })
            .collect();
        let past: Vec<Item> = if at_end {
            self.past_lines(typed, cwd, ITEMS)
                .into_iter()
                .filter(|item| seen.insert(item.insert.clone()))
                .collect()
        } else {
            Vec::new()
        };
        items.truncate(ITEMS - past.len().min(HISTORY_ITEMS));
        items.extend(past);
        items.truncate(ITEMS);
        items
    }

    fn words(&self, typed: &str, context: &Context, cwd: Option<&Path>) -> Vec<Candidate> {
        let word = &context.word;
        let pathlike = word.value.starts_with(['.', '~']) || word.value.contains(['/', '\\']);
        match context.place {
            Place::Comment => Vec::new(),
            Place::Command if pathlike => self.paths(typed, context, cwd, false),
            Place::Command => Vec::new(),
            Place::Redirect => self.paths(typed, context, cwd, false),
            Place::Argument => {
                let folders_only = matches!(context.before[0].as_str(), "cd" | "pushd" | "rmdir");
                self.paths(typed, context, cwd, folders_only)
            }
        }
    }

    fn paths(
        &self,
        typed: &str,
        context: &Context,
        cwd: Option<&Path>,
        folders_only: bool,
    ) -> Vec<Candidate> {
        let word = &context.word;
        let raw = &typed[word.start..];
        let tilde = raw.starts_with('~');
        let home = self.home.as_deref();
        files::matching(word, tilde, self.dialect, cwd, home)
            .into_iter()
            .filter(|found| found.folder || !folders_only)
            .filter_map(|found| {
                let mut insert = match found.value.strip_prefix("~/") {
                    // Quoted, the shell would not expand the `~`.
                    Some("") if tilde => "~/".to_owned(),
                    Some(rest) if tilde => {
                        format!("~/{}", quote(rest, self.dialect, word.quote)?)
                    }
                    _ => quote(&found.value, self.dialect, word.quote)?,
                };
                // PowerShell prints a quoted path instead of running it.
                let quoted_command = context.place == Place::Command
                    && self.dialect == Dialect::PowerShell
                    && insert.starts_with(['\'', '"']);
                if quoted_command {
                    insert.insert_str(0, "& ");
                }
                let kind = if found.folder {
                    ItemKind::Folder
                } else {
                    ItemKind::File
                };
                let item = Item {
                    label: found.label,
                    replace: raw.chars().count(),
                    insert,
                    kind,
                    detail: self.shown(&found.path),
                };
                Some((found.inside, item))
            })
            .collect()
    }

    /// A path for reading, with `~` for the home folder.
    fn shown(&self, path: &Path) -> String {
        let under_home = self.home.as_deref().and_then(|h| path.strip_prefix(h).ok());
        let mut shown = match under_home {
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        };
        shown.retain(|c| printable(c.encode_utf8(&mut [0; 4])));
        shown
    }

    /// Whole lines from history, which replace all that was typed.
    fn past_lines(&self, typed: &str, cwd: Option<&Path>, limit: usize) -> Vec<Item> {
        let now = now();
        self.history
            .matching(typed, cwd, limit)
            .into_iter()
            .map(|line| Item {
                label: line.text.clone(),
                replace: typed.chars().count(),
                insert: line.text.clone(),
                kind: ItemKind::History,
                detail: used(line.count(), line.time.map(|then| now.saturating_sub(then))),
            })
            .collect()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// `used 12 times, 2 days ago`
fn used(count: u32, seconds_ago: Option<u64>) -> String {
    let times = match count {
        1 => "used once".to_owned(),
        count => format!("used {count} times"),
    };
    let Some(seconds) = seconds_ago else {
        return times;
    };
    let ago = [
        (365 * 86_400, "year"),
        (30 * 86_400, "month"),
        (86_400, "day"),
        (3600, "hour"),
        (60, "minute"),
    ]
    .into_iter()
    .find(|&(length, _)| seconds >= length);
    match ago {
        None => format!("{times}, just now"),
        Some((length, unit)) => {
            let n = seconds / length;
            let s = if n == 1 { "" } else { "s" };
            format!("{times}, {n} {unit}{s} ago")
        }
    }
}
