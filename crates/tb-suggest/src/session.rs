//! The lines run since templebash started. Every engine of the process shares
//! them, and nothing of them is written anywhere.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::history::offered;

#[derive(Clone, Default)]
pub(crate) struct Here {
    pub count: u32,
    /// The number of its newest run, over all lines.
    pub last: u64,
    pub time: u64,
    /// The folders it ran in, with the newest run in each.
    pub folders: Vec<(PathBuf, u64)>,
}

#[derive(Default)]
struct Session {
    lines: HashMap<String, Here>,
    runs: u64,
}

static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(Mutex::default);

fn session() -> MutexGuard<'static, Session> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub(crate) fn ran(line: &str, cwd: Option<&Path>) {
    let Some(line) = offered(line) else { return };
    let mut session = session();
    session.runs += 1;
    let run = session.runs;
    let here = session.lines.entry(line.to_owned()).or_default();
    here.count = here.count.saturating_add(1);
    here.last = run;
    here.time = now();
    if let Some(cwd) = cwd {
        here.folders.retain(|(folder, _)| folder != cwd);
        here.folders.push((cwd.to_path_buf(), run));
    }
}

/// The lines run after run number `seen`, and the number of the newest run.
pub(crate) fn since(seen: u64) -> (Vec<(String, Here)>, u64) {
    let session = session();
    if session.runs == seen {
        return (Vec::new(), seen);
    }
    let lines = session
        .lines
        .iter()
        .filter(|(_, here)| here.last > seen)
        .map(|(line, here)| (line.clone(), here.clone()))
        .collect();
    (lines, session.runs)
}
