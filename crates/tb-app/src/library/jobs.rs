//! Runs a screen's jobs on a thread of their own, in order, so that the window never waits for a
//! tool. The only part of the library with a thread.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Cancel, McpAdapter, PluginAdapter, PluginError, Tool};

use super::{Job, Update};

/// The longest that closing waits for a stopped job to end.
pub const STOP_WAIT: Duration = Duration::from_secs(1);

type Plugins = Vec<Box<dyn PluginAdapter>>;
type Mcp = Vec<Box<dyn McpAdapter>>;

/// The tools of this computer, or stand-ins for them. A cancelled adapter stays cancelled, so
/// new ones are made to go on.
#[derive(Clone)]
pub struct Tools {
    pub plugins: Arc<dyn Fn() -> Plugins + Send + Sync>,
    /// Takes the folder of the view, for the servers saved in it.
    pub mcp: Arc<dyn Fn(Option<PathBuf>) -> Mcp + Send + Sync>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            plugins: Arc::new(tb_plugins::installed),
            mcp: Arc::new(tb_plugins::installed_mcp),
        }
    }
}

impl Tools {
    /// Whether Codex is offered (BR-plug-02, BR-mcp-03). It only looks for the program.
    pub fn codex(&self) -> bool {
        (self.plugins)().iter().any(|a| a.tool() == Tool::Codex)
    }
}

#[derive(Default)]
struct Stopped {
    asked: bool,
    ended: bool,
    cancels: Vec<Cancel>,
}

/// Stops the jobs handed over with it, also those whose adapters are not made yet.
#[derive(Clone, Default)]
struct Stop(Arc<Mutex<Stopped>>);

impl Stop {
    fn lock(&self) -> std::sync::MutexGuard<'_, Stopped> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, cancel: Cancel) {
        let mut inner = self.lock();
        if inner.ended {
            cancel.end();
        } else if inner.asked {
            cancel.cancel();
        }
        inner.cancels.push(cancel);
    }

    fn stop(&self) {
        let mut inner = self.lock();
        inner.asked = true;
        inner.cancels.iter().for_each(Cancel::cancel);
    }

    /// Stops for good, the list that confirms a change included.
    fn end(&self) {
        let mut inner = self.lock();
        inner.ended = true;
        inner.cancels.iter().for_each(Cancel::end);
    }
}

pub struct Runner {
    /// `None` once no more is to run.
    send: Option<Sender<(Job, Stop)>>,
    got: Receiver<Update>,
    /// One for the jobs before each cancel; the last is for the jobs to come.
    stops: Vec<Stop>,
    finished: bool,
}

impl Runner {
    /// `folder` is the view's. `wake` is called from the thread after each answer.
    pub fn new(
        tools: Tools,
        folder: Option<PathBuf>,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (send, jobs) = mpsc::channel();
        let (answer, got) = mpsc::channel();
        thread::Builder::new()
            .name("plugins".into())
            .spawn(move || work(&tools, folder.as_deref(), &jobs, &answer, &wake))?;
        Ok(Self {
            send: Some(send),
            got,
            stops: vec![Stop::default()],
            finished: false,
        })
    }

    /// Runs `job` after those before it. [`Job::Cancel`] stops them now; each still answers.
    /// What only the window can do, such as opening a tab, is not for here.
    pub fn push(&mut self, job: Job) {
        if job == Job::Cancel {
            self.stops.iter().for_each(Stop::stop);
            self.stops.push(Stop::default());
        } else if let (Some(send), Some(stop)) = (&self.send, self.stops.last()) {
            // Fails only if the thread is gone, and then nothing answers.
            let _ = send.send((job, stop.clone()));
        }
    }

    /// What has answered since the last call.
    pub fn answers(&mut self) -> Vec<Update> {
        let mut all = Vec::new();
        loop {
            match self.got.try_recv() {
                Ok(update) => all.push(update),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finished = true;
                    break;
                }
            }
        }
        all
    }

    /// Ends everything that runs or waits, without waiting for it. Nothing more is run.
    pub fn close(&mut self) {
        self.send = None;
        self.stops.iter().for_each(Stop::end);
    }

    /// Whether [`Runner::close`] was called.
    pub fn closed(&self) -> bool {
        self.send.is_none()
    }

    /// The thread has ended, as [`Runner::answers`] found.
    pub fn finished(&self) -> bool {
        self.finished
    }
}

/// A command must not outlive its window, least of all templebash: nothing would limit its time
/// or could cancel it.
impl Drop for Runner {
    fn drop(&mut self) {
        self.close();
        let deadline = Instant::now() + STOP_WAIT;
        // The thread hangs up when it ends, which is after it has killed the command.
        while self
            .got
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_ok()
        {}
    }
}

/// The adapters of one stop, made when first needed.
#[derive(Default)]
struct Made {
    stop: Stop,
    plugins: Option<Plugins>,
    mcp: Option<Mcp>,
}

impl Made {
    fn plugin(&mut self, tools: &Tools, tool: Tool) -> Result<&dyn PluginAdapter, PluginError> {
        let stop = &self.stop;
        let all = self.plugins.get_or_insert_with(|| {
            let made = (tools.plugins)();
            made.iter().for_each(|a| stop.add(a.canceller()));
            made
        });
        let found = all.iter().find(|a| a.tool() == tool);
        found
            .map(Box::as_ref)
            .ok_or(PluginError::NotInstalled(tool))
    }

    fn mcp(
        &mut self,
        tools: &Tools,
        folder: Option<&std::path::Path>,
        tool: Tool,
    ) -> Result<&dyn McpAdapter, PluginError> {
        let stop = &self.stop;
        let all = self.mcp.get_or_insert_with(|| {
            let made = (tools.mcp)(folder.map(Into::into));
            made.iter().for_each(|a| stop.add(a.canceller()));
            made
        });
        let found = all.iter().find(|a| a.tool() == tool);
        found
            .map(Box::as_ref)
            .ok_or(PluginError::NotInstalled(tool))
    }
}

fn work(
    tools: &Tools,
    folder: Option<&std::path::Path>,
    jobs: &Receiver<(Job, Stop)>,
    answer: &Sender<Update>,
    wake: &dyn Fn(),
) {
    let mut made = Made::default();
    for (job, stop) in jobs {
        if !Arc::ptr_eq(&made.stop.0, &stop.0) {
            made = Made {
                stop,
                ..Made::default()
            };
        }
        let Some(update) = carry_out(&mut made, tools, folder, job) else {
            continue;
        };
        // Fails only when nobody listens any more.
        if answer.send(update).is_err() {
            break;
        }
        wake();
    }
}

fn carry_out(
    made: &mut Made,
    tools: &Tools,
    folder: Option<&std::path::Path>,
    job: Job,
) -> Option<Update> {
    Some(match job {
        Job::ListPlugins(tool) => {
            Update::Installed(tool, made.plugin(tools, tool).and_then(|a| a.list()))
        }
        Job::ListCatalog(tool) => {
            Update::Catalog(tool, made.plugin(tools, tool).and_then(|a| a.available()))
        }
        Job::ListMarketplaces(tool) => Update::Marketplaces(
            tool,
            made.plugin(tools, tool).and_then(|a| a.marketplaces()),
        ),
        Job::ListServers(tool) => Update::Servers(
            tool,
            made.mcp(tools, folder, tool).and_then(|a| a.servers()),
        ),
        Job::Check(tool) => {
            Update::Checks(tool, made.mcp(tools, folder, tool).and_then(|a| a.check()))
        }
        Job::Plugin(tool, action) => {
            Update::Done(made.plugin(tools, tool).and_then(|a| a.run(&action)))
        }
        Job::Marketplace(tool, action) => Update::Done(
            made.plugin(tools, tool)
                .and_then(|a| a.run_marketplace(&action)),
        ),
        Job::Mcp(tool, action) => {
            Update::Done(made.mcp(tools, folder, tool).and_then(|a| a.run(&action)))
        }
        Job::Open(_) | Job::SignIn | Job::McpSignIn(..) | Job::Cancel => return None,
    })
}
