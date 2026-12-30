//! Turns a half-typed command line into a ghost text and a ranked list.

mod answer;
mod files;
mod history;
mod programs;
mod quote;
mod reader;
mod session;
mod table;
mod tokens;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use answer::Answerer;
use reader::Loaded;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HistoryKind {
    Bash,
    Zsh,
    Fish,
    PowerShell,
    #[default]
    None,
}

#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// `None` reads the shell's usual file under `home`.
    pub history_file: Option<PathBuf>,
    pub history_kind: HistoryKind,
    pub path: Option<OsString>,
    pub aliases: Vec<(String, String)>,
    pub home: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct Question {
    pub id: u64,
    pub line: String,
    /// Byte offset into `line`.
    pub cursor: usize,
    pub cwd: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub id: u64,
    /// Only the rest after the line.
    pub ghost: Option<String>,
    /// Best first.
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    /// Characters to delete before the cursor.
    pub replace: usize,
    /// Already quoted for the shell.
    pub insert: String,
    pub kind: ItemKind,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    History,
    Command,
    Alias,
    Subcommand,
    Option,
    Folder,
    File,
}

/// Answers on its own thread, which ends when this is dropped.
pub struct Engine {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    inbox: Mutex<Inbox>,
    arrived: Condvar,
    answer: Mutex<Option<Answer>>,
}

#[derive(Default)]
struct Inbox {
    question: Option<Question>,
    loaded: Vec<Loaded>,
    closed: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// `wake` is called from the worker thread when an answer is ready. An
    /// answer may come again under the same id once a slow read is done.
    pub fn new(sources: Sources, wake: Box<dyn Fn() + Send>) -> Engine {
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        // Without a thread there are no suggestions, which is all that is lost.
        let _ = thread::Builder::new()
            .name("tb-suggest".into())
            .spawn(move || work(worker, sources, &*wake));
        Engine { shared }
    }

    /// A newer question replaces one that is still waiting.
    pub fn ask(&self, question: Question) {
        lock(&self.shared.inbox).question = Some(question);
        self.shared.arrived.notify_one();
    }

    pub fn poll(&self) -> Option<Answer> {
        lock(&self.shared.answer).take()
    }

    /// Remembers a line the user ran, for every engine of this process and
    /// until it ends.
    pub fn ran(&self, line: &str, cwd: Option<&Path>) {
        session::ran(line, cwd);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        lock(&self.shared.inbox).closed = true;
        self.shared.arrived.notify_one();
    }
}

/// Names and history lines with these in them are never offered.
fn printable(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

fn work(shared: Arc<Shared>, sources: Sources, wake: &dyn Fn()) {
    let mut answerer = Answerer::new(Arc::clone(&shared), sources);
    let mut asked: Option<Question> = None;
    let mut sent = Answer::default();
    loop {
        let (question, loaded) = {
            let mut inbox = lock(&shared.inbox);
            while !inbox.closed && inbox.question.is_none() && inbox.loaded.is_empty() {
                inbox = shared
                    .arrived
                    .wait(inbox)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            if inbox.closed {
                return;
            }
            (inbox.question.take(), std::mem::take(&mut inbox.loaded))
        };
        answerer.take_in(loaded);
        let new = question.is_some();
        asked = question.or(asked);
        let Some(question) = &asked else { continue };
        let answer = answerer.answer(question, new);
        // What was read late is only news if it changes the answer.
        if new || answer != sent {
            sent = answer.clone();
            *lock(&shared.answer) = Some(answer);
            wake();
        }
    }
}
