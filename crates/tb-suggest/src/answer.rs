use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use crate::files::{self, Listing};
use crate::history::{History, Source};
use crate::programs::{Program, Scanner, builtins};
use crate::quote::quote;
use crate::reader::{Loaded, Reader};
use crate::session::now;
use crate::table;
use crate::tokens::{self, Context, Dialect, Place};
use crate::{Answer, Item, ItemKind, Question, Shared, Sources, lock, printable};

const ITEMS: usize = 50;
/// Places the list keeps for history when the words would fill it.
const HISTORY_ITEMS: usize = 10;
/// How long an answer waits for a first read before it goes out without it.
const PATIENCE: Duration = Duration::from_millis(8);
const RECHECK: Duration = Duration::from_secs(2);
const FOLDERS_HELD: usize = 32;

/// A suggestion for the word at the cursor, and whether it only holds the
/// typed text without starting with it.
type Candidate = (bool, Item);

pub(crate) struct Answerer {
    shared: Arc<Shared>,
    reader: Reader,
    history: History,
    /// When the reader was last asked about history and programs.
    checked: Instant,
    programs: Option<Vec<Program>>,
    aliases: Vec<(String, String)>,
    folders: HashMap<PathBuf, Listing>,
    /// Until when the answer being made waits for reads.
    deadline: Instant,
    /// The answer being made is the first to its question.
    first: bool,
    dialect: Dialect,
    home: Option<PathBuf>,
}

impl Answerer {
    pub(crate) fn new(shared: Arc<Shared>, sources: Sources) -> Answerer {
        let mut source = Source::new(
            sources.history_kind,
            sources.history_file,
            sources.home.as_deref(),
        );
        let history = source.load();
        let theirs = Arc::clone(&shared);
        let reader = Reader::new(
            source,
            Scanner::new(sources.path),
            Box::new(move |loaded| {
                lock(&theirs.inbox).loaded.push(loaded);
                theirs.arrived.notify_one();
            }),
        );
        Answerer {
            shared,
            reader,
            history,
            checked: Instant::now(),
            programs: None,
            aliases: sources.aliases,
            folders: HashMap::new(),
            deadline: Instant::now(),
            first: true,
            dialect: Dialect::of(sources.history_kind),
            home: sources.home,
        }
    }

    pub(crate) fn take_in(&mut self, loaded: Vec<Loaded>) {
        for loaded in loaded {
            match loaded {
                Loaded::History(history) => self.history = history,
                Loaded::Programs(programs) => self.programs = Some(programs),
                Loaded::Folder(folder, listing) => {
                    if self.folders.len() >= FOLDERS_HELD {
                        self.folders.clear();
                    }
                    self.folders.insert(folder, listing);
                }
            }
        }
    }

    /// Waits for the reader until the answer's deadline. `false` once that has
    /// passed.
    fn receive(&mut self) -> bool {
        let loaded = {
            let mut inbox = lock(&self.shared.inbox);
            while inbox.loaded.is_empty() {
                let left = self.deadline.saturating_duration_since(Instant::now());
                if left.is_zero() || inbox.closed {
                    return false;
                }
                inbox = self
                    .shared
                    .arrived
                    .wait_timeout(inbox, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
            std::mem::take(&mut inbox.loaded)
        };
        self.take_in(loaded);
        true
    }

    /// Asks the reader to check the folder's listing. A folder that none is
    /// held for yet is waited for.
    ///
    /// An answer made again does not ask for a check: in a folder that keeps
    /// changing, each check would bring the next answer.
    fn look_at(&mut self, folder: &Path) {
        let held = self.folders.get(folder).map(|listing| listing.changed);
        if self.first || held.is_none() {
            self.reader.folder(folder, held);
        }
        while !self.folders.contains_key(folder) && self.receive() {}
    }

    /// `first` is false when the same question is answered again.
    pub(crate) fn answer(&mut self, question: &Question, first: bool) -> Answer {
        self.first = first;
        self.deadline = Instant::now() + PATIENCE;
        if self.checked.elapsed() >= RECHECK {
            self.checked = Instant::now();
            self.reader.history();
            self.reader.programs();
        }
        self.history.sync();
        let cursor = question.line.floor_char_boundary(question.cursor);
        let typed = &question.line[..cursor];
        let at_end = cursor == question.line.len();
        let items = if typed.trim().is_empty() {
            Vec::new()
        } else {
            self.items(typed, at_end, question.cwd.as_deref())
        };
        // After the list, so that history read while it waited is in both.
        let ghost = (at_end && !typed.trim().is_empty())
            .then(|| self.history.ghost(typed, question.cwd.as_deref()))
            .flatten();
        Answer {
            id: question.id,
            ghost,
            items,
        }
    }

    /// The words that can come next, then lines from history, none twice.
    fn items(&mut self, typed: &str, at_end: bool, cwd: Option<&Path>) -> Vec<Item> {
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

    fn words(&mut self, typed: &str, context: &Context, cwd: Option<&Path>) -> Vec<Candidate> {
        let word = &context.word;
        let pathlike = word.value.starts_with(['.', '~']) || word.value.contains(['/', '\\']);
        match context.place {
            Place::Comment => Vec::new(),
            Place::Command if pathlike => self.paths(typed, context, cwd, false),
            Place::Command => self.commands(typed, context),
            Place::Redirect => self.paths(typed, context, cwd, false),
            Place::Argument => {
                let folders_only = matches!(context.before[0].as_str(), "cd" | "pushd" | "rmdir");
                let mut words = self.known_words(typed, context);
                words.extend(self.paths(typed, context, cwd, folders_only));
                words
            }
        }
    }

    /// Aliases, builtins and programs, those run most first.
    fn commands(&mut self, typed: &str, context: &Context) -> Vec<Candidate> {
        let word = &context.word;
        if word.expands {
            return Vec::new();
        }
        while self.programs.is_none() && self.receive() {}
        let wanted = word.value.to_lowercase();
        // The order here decides which of two same names is kept.
        let aliases = self
            .aliases
            .iter()
            .map(|(name, value)| (name.as_str(), ItemKind::Alias, Some(value.as_str()), None));
        let builtins = builtins(self.dialect)
            .map(|name| (name, ItemKind::Command, Some("shell builtin"), None));
        let programs = self
            .programs
            .iter()
            .flatten()
            .map(|p| (p.name.as_str(), ItemKind::Command, None, Some(&p.path)));
        let counts = self.history.command_counts();
        let mut found: Vec<_> = aliases
            .chain(builtins)
            .chain(programs)
            .filter_map(|(name, kind, about, path)| {
                let lower = name.to_lowercase();
                if !printable(name) || !lower.contains(&wanted) {
                    return None;
                }
                let used = counts.get(name).copied().unwrap_or(0);
                let order = (
                    !lower.starts_with(&wanted),
                    Reverse(used),
                    kind != ItemKind::Alias,
                );
                Some((order, name, kind, about, path))
            })
            .collect();
        found.sort_by_key(|&(order, name, ..)| (order, name.len(), name));
        let replace = typed[word.start..].chars().count();
        let mut names = HashSet::new();
        found
            .into_iter()
            .filter(|&(_, name, ..)| names.insert(name))
            .filter_map(|((inside, ..), name, kind, about, path)| {
                let mut insert = quote(name, self.dialect, word.quote)?;
                if self.dialect == Dialect::PowerShell && insert.starts_with(['\'', '"']) {
                    insert.insert_str(0, "& ");
                }
                let described = table::command(name).map(|node| node.about.as_str());
                let mut detail = match (about.or(described), path) {
                    (Some(about), _) => about.to_owned(),
                    (None, Some(path)) => self.shown(path),
                    (None, None) => String::new(),
                };
                detail.retain(|c| !c.is_control());
                let item = Item {
                    label: name.to_owned(),
                    replace,
                    insert,
                    kind,
                    detail,
                };
                Some((inside, item))
            })
            .take(ITEMS + 1)
            .collect()
    }

    /// Subcommands and options from the shipped table.
    fn known_words(&self, typed: &str, context: &Context) -> Vec<Candidate> {
        let word = &context.word;
        let Some(next) = table::next(&context.before).filter(|_| !word.expands) else {
            return Vec::new();
        };
        let option = word.value.starts_with('-') || word.value.starts_with('+');
        let subcommands = (next.subcommand && !option)
            .then(|| next.node.commands.iter())
            .into_iter()
            .flatten()
            .map(|(name, node)| (name, &node.about, ItemKind::Subcommand));
        let options = (option || word.value.is_empty())
            .then(|| next.node.options.iter())
            .into_iter()
            .flatten()
            .map(|(name, about)| (name, about, ItemKind::Option));
        let wanted = word.value.to_lowercase();
        let replace = typed[word.start..].chars().count();
        let mut found: Vec<Candidate> = subcommands
            .chain(options)
            .filter_map(|(name, about, kind)| {
                let lower = name.to_lowercase();
                if !lower.contains(&wanted) {
                    return None;
                }
                let item = Item {
                    label: name.clone(),
                    replace,
                    insert: quote(name, self.dialect, word.quote)?,
                    kind,
                    detail: about.clone(),
                };
                Some((!lower.starts_with(&wanted), item))
            })
            .collect();
        // `-r` and `-R` differ, so the typed case comes first.
        found.sort_by_key(|(_, item)| !item.label.starts_with(&word.value));
        found
    }

    fn paths(
        &mut self,
        typed: &str,
        context: &Context,
        cwd: Option<&Path>,
        folders_only: bool,
    ) -> Vec<Candidate> {
        let word = &context.word;
        let raw = &typed[word.start..];
        let tilde = raw.starts_with('~');
        let aim = files::aim(word, tilde, self.dialect, cwd, self.home.as_deref());
        let Some(aim) = aim else {
            return Vec::new();
        };
        self.look_at(&aim.folder);
        let found = self
            .folders
            .get(&aim.folder)
            .into_iter()
            .flat_map(|listing| files::matching(&aim, listing));
        found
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
            // The list holds no more, and one of them may repeat the line.
            .take(ITEMS + 1)
            .collect()
    }

    /// A path for reading, with `~` for the home folder.
    fn shown(&self, path: &Path) -> String {
        let under_home = self.home.as_deref().and_then(|h| path.strip_prefix(h).ok());
        let mut shown = match under_home {
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        };
        shown.retain(|c| !c.is_control());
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
