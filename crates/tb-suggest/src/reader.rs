//! A thread for what may be slow to read. It keeps only the newest request of
//! each kind, so a slow folder cannot make requests pile up.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use crate::files::{self, Listing};
use crate::history::{History, Source};
use crate::lock;
use crate::programs::{Program, Scanner};

pub(crate) enum Loaded {
    History(History),
    Folder(PathBuf, Listing),
    Programs(Vec<Program>),
}

#[derive(Default)]
struct Wanted {
    /// The folder, and when it had changed as of the listing already held.
    folder: Option<(PathBuf, Option<Option<SystemTime>>)>,
    history: bool,
    programs: bool,
    closed: bool,
}

#[derive(Default)]
struct Requests {
    wanted: Mutex<Wanted>,
    asked: Condvar,
}

/// Its thread ends when this is dropped.
pub(crate) struct Reader(Arc<Requests>);

impl Reader {
    /// Starts with a first look at the programs.
    pub(crate) fn new(
        source: Source,
        scanner: Scanner,
        post: Box<dyn Fn(Loaded) + Send>,
    ) -> Reader {
        let requests = Arc::new(Requests::default());
        lock(&requests.wanted).programs = true;
        let theirs = Arc::clone(&requests);
        // Without a thread nothing is read again, and what is held still serves.
        let _ = thread::Builder::new()
            .name("tb-suggest-read".into())
            .spawn(move || run(&theirs, source, scanner, &*post));
        Reader(requests)
    }

    fn want(&self, change: impl FnOnce(&mut Wanted)) {
        change(&mut lock(&self.0.wanted));
        self.0.asked.notify_one();
    }

    /// Reads the folder unless it has not changed since `held`.
    pub(crate) fn folder(&self, folder: &Path, held: Option<Option<SystemTime>>) {
        self.want(|wanted| wanted.folder = Some((folder.to_path_buf(), held)));
    }

    pub(crate) fn history(&self) {
        self.want(|wanted| wanted.history = true);
    }

    pub(crate) fn programs(&self) {
        self.want(|wanted| wanted.programs = true);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.want(|wanted| wanted.closed = true);
    }
}

fn run(requests: &Requests, mut source: Source, mut scanner: Scanner, post: &dyn Fn(Loaded)) {
    loop {
        let (folder, history, programs) = {
            let mut wanted = lock(&requests.wanted);
            while !wanted.closed && wanted.folder.is_none() && !wanted.history && !wanted.programs {
                wanted = requests
                    .asked
                    .wait(wanted)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            if wanted.closed {
                return;
            }
            (
                wanted.folder.take(),
                std::mem::take(&mut wanted.history),
                std::mem::take(&mut wanted.programs),
            )
        };
        if let Some((folder, held)) = folder {
            let changed = files::changed(&folder);
            if held != Some(changed) {
                let listing = files::read(&folder, changed);
                post(Loaded::Folder(folder, listing));
            }
        }
        if history && let Some(read) = source.changed() {
            post(Loaded::History(read));
        }
        if programs && let Some(found) = scanner.changed() {
            post(Loaded::Programs(found));
        }
    }
}
