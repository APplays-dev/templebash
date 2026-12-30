#![allow(dead_code)]

use std::cell::Cell;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use tb_suggest::{Answer, Engine, Question, Sources};

/// An engine that tests can ask and wait on.
pub struct Session {
    pub engine: Engine,
    woken: mpsc::Receiver<()>,
    id: Cell<u64>,
}

impl Session {
    pub fn new(sources: Sources) -> Session {
        let (wake, woken) = mpsc::channel();
        let engine = Engine::new(
            sources,
            Box::new(move || {
                let _ = wake.send(());
            }),
        );
        Session {
            engine,
            woken,
            id: Cell::new(0),
        }
    }

    /// Asks with the cursor at the end of `line`.
    pub fn ask(&self, line: &str, cwd: Option<&Path>) -> Answer {
        self.ask_at(line, line.len(), cwd)
    }

    pub fn ask_at(&self, line: &str, cursor: usize, cwd: Option<&Path>) -> Answer {
        self.id.set(self.id.get() + 1);
        self.engine.ask(Question {
            id: self.id.get(),
            line: line.to_owned(),
            cursor,
            cwd: cwd.map(Path::to_path_buf),
        });
        self.woken.recv_timeout(Duration::from_secs(30)).unwrap();
        self.engine.poll().unwrap()
    }
}
