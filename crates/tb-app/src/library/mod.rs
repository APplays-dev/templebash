//! The plugin and MCP screen drawn over one view (BH-plug-09 to BH-plug-14, rules/mcp.md): a
//! state machine that takes keys, paste, the mouse and what jobs answered, and draws cells. It
//! runs nothing itself: [`Library::take_jobs`] says what to run.

mod draw;
mod input;
mod jobs;
#[cfg(all(test, unix))]
mod jobs_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod screen_tests;
mod state;
#[cfg(test)]
mod tests;
mod view;

use jobs::CANCELLED;
pub use jobs::{Changes, Runner, Tools};
use tb_core::geom::GridSize;
use tb_plugins::{
    Catalog, Listing, MarketplaceAction, Marketplaces, McpAction, McpChecks, McpListing,
    PluginAction, PluginError, Tool,
};

use state::{Busy, Cursor, Form, Hit, Input, Screen, Side};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Plugins,
    Mcp,
}

/// What a key or a click leaves to do with the screen itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    /// Show the shell again.
    Close,
}

/// Work for the caller. Run them in the order given. The comment names the answer to hand back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// `PluginAdapter::list` → [`Update::Installed`].
    ListPlugins(Tool),
    /// `PluginAdapter::available` → [`Update::Catalog`].
    ListCatalog(Tool),
    /// `PluginAdapter::marketplaces` → [`Update::Marketplaces`].
    ListMarketplaces(Tool),
    /// `McpAdapter::servers` → [`Update::Servers`].
    ListServers(Tool),
    /// `McpAdapter::check` → [`Update::Checks`].
    Check(Tool),
    /// The change, for one agent after the other → [`Update::Done`].
    Change { change: Change, tools: Vec<Tool> },
    /// Open this address in the browser.
    Open(&'static str),
    /// Run `claude auth login` in a new tab (BR-plug-05).
    SignIn,
    /// Run `mcp_login(tool, name)` in a new tab (BH-mcp-08).
    McpSignIn(Tool, String),
    /// Stop what is running. What was cancelled still answers.
    Cancel,
}

/// What is changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `PluginAdapter::run`.
    Plugin(PluginAction),
    /// `PluginAdapter::run_marketplace`.
    Marketplace(MarketplaceAction),
    /// `McpAdapter::run`.
    Server(McpAction),
}

impl Change {
    fn name(&self) -> ChangeName {
        match self {
            Self::Plugin(_) => ChangeName::Plugin,
            Self::Marketplace(_) => ChangeName::Marketplace,
            Self::Server(_) => ChangeName::Server,
        }
    }
}

/// The kind of a change, without what was typed for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeName {
    Plugin,
    Marketplace,
    Server,
}

/// What a job answered.
#[derive(Debug)]
pub enum Update {
    Installed(Tool, Result<Listing, PluginError>),
    Catalog(Tool, Result<Catalog, PluginError>),
    Marketplaces(Tool, Result<Marketplaces, PluginError>),
    Servers(Tool, Result<McpListing, PluginError>),
    Checks(Tool, Result<McpChecks, PluginError>),
    /// How a change went for each agent (BR-plug-07, BR-plug-20, BR-mcp-10).
    Done {
        change: ChangeName,
        results: Vec<(Tool, Result<(), String>)>,
    },
}

/// The screen of one view.
#[derive(Debug)]
pub struct Library {
    page: Page,
    sides: Vec<Side>,
    tab: usize,
    /// Where the list of each tab was left.
    tabs: [Cursor; 3],
    /// What is open over the list, the way back last.
    stack: Vec<(Screen, Cursor)>,
    query: Input,
    form: Form,
    busy: Option<Busy>,
    /// Where leave for a change comes from.
    changes: Changes,
    /// One line about the last thing done, until the next key or click.
    note: Option<String>,
    /// Why what was typed into the form will not do, until the next key or click.
    refusal: Option<&'static str>,
    jobs: Vec<Job>,
    /// What can be clicked, as last drawn.
    hits: Vec<Hit>,
    /// The size last drawn, and the lines of it the list had.
    size: GridSize,
    page_rows: usize,
    /// The highlighted row is scrolled out of sight.
    hidden: bool,
}

impl Library {
    /// `tools` are the ones to show: one for `/plugins claude`, both for `/plugins`.
    pub fn new(page: Page, tools: Vec<Tool>) -> Self {
        let mut library = Self {
            page,
            sides: tools.into_iter().map(Side::new).collect(),
            tab: 0,
            tabs: Default::default(),
            stack: Vec::new(),
            query: Input::default(),
            form: Form::default(),
            busy: None,
            changes: Changes::default(),
            note: None,
            refusal: None,
            jobs: Vec::new(),
            hits: Vec::new(),
            size: GridSize::default(),
            page_rows: 1,
            hidden: false,
        };
        library.form.restart(&library.sides);
        library.refresh();
        library
    }

    /// Makes this screen take turns with all who hold `changes`.
    pub fn share_changes(&mut self, changes: Changes) {
        self.changes = changes;
    }

    /// What to run now, each only once.
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    /// The change that is running, in words: closing the window now would cut it off.
    pub fn running(&self) -> Option<String> {
        self.busy.as_ref()?.change()
    }

    /// Lists everything again.
    pub fn refresh(&mut self) {
        for tool in self.sides.iter().map(|side| side.tool).collect::<Vec<_>>() {
            self.list(tool);
        }
    }

    /// One line about something done for the screen, until the next key or click.
    pub fn say(&mut self, line: String) {
        self.note = Some(line);
    }

    /// Takes what a job answered.
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Installed(tool, result) => self.installed(tool, result),
            Update::Catalog(tool, result) => self.catalog(tool, result),
            Update::Marketplaces(tool, result) => self.marketplaces(tool, result),
            Update::Servers(tool, result) => self.servers(tool, result),
            Update::Checks(tool, result) => self.checked(tool, result),
            Update::Done { change, results } => self.done(change, results),
        }
        self.prune();
    }

    /// The tab with the form that adds a server is chosen.
    fn on_form(&self) -> bool {
        self.page == Page::Mcp && self.tab == 1
    }

    fn list(&mut self, tool: Tool) {
        match self.page {
            Page::Plugins => self.jobs.extend([
                Job::ListPlugins(tool),
                Job::ListCatalog(tool),
                Job::ListMarketplaces(tool),
            ]),
            Page::Mcp => self.jobs.push(Job::ListServers(tool)),
        }
    }
}
