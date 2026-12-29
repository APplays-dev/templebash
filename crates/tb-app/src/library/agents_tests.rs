//! Screens that cover several agents. Each test is one way they could fail their user.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{
    AvailablePlugin, Cancel, Catalog, Listing, MarketplaceAction, Marketplaces, McpListing,
    McpScope, McpServer, McpTarget, PluginAction, PluginAdapter, PluginError, Tool,
};

use super::{Change, ChangeName, Job, Library, Outcome, Page, Runner, Tools, Update};

const SIZE: GridSize = GridSize::new(70, 20);
const BOTH: [Tool; 2] = [Tool::Claude, Tool::Codex];

fn press(library: &mut Library, key: Key) -> Outcome {
    let outcome = library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    library.draw(SIZE);
    outcome
}

fn shown(library: &mut Library) -> String {
    let grid = library.draw(SIZE);
    grid.cells().iter().map(|c| c.ch).collect()
}

// Bug: a plugin is added before the user has ticked an agent, only to one of those ticked, or one
// agent's failure hides how the other's went.
#[test]
fn a_plugin_goes_to_the_ticked_agents_and_each_result_is_shown() {
    let mut library = Library::new(Page::Plugins, None, BOTH.to_vec());
    for tool in BOTH {
        library.update(Update::Installed(tool, Ok(Listing::Plugins(Vec::new()))));
        let offer = AvailablePlugin {
            tool,
            id: "notes@shop".into(),
            name: "notes".into(),
            description: None,
            version: None,
            marketplace: "shop".into(),
        };
        library.update(Update::Catalog(tool, Ok(Catalog::Plugins(vec![offer]))));
    }
    library.take_jobs();
    press(&mut library, Key::Tab);
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    assert_eq!(library.take_jobs(), vec![]);
    press(&mut library, Key::Char(' '));
    press(&mut library, Key::Down);
    press(&mut library, Key::Char(' '));
    press(&mut library, Key::Enter);
    let change = Change::Plugin(PluginAction::Add("notes@shop".into()));
    let tools = BOTH.to_vec();
    assert_eq!(library.take_jobs(), vec![Job::Change { change, tools }]);
    library.update(Update::Done {
        change: ChangeName::Plugin,
        results: vec![
            (Tool::Claude, Err("no network".into())),
            (Tool::Codex, Ok(())),
        ],
    });
    let screen = shown(&mut library);
    for part in ["Claude", "no network", "Codex", "Done."] {
        assert!(screen.contains(part), "{part}: {screen}");
    }
}

/// Its change runs until cancelled, and says that it has started.
struct Stuck {
    tool: Tool,
    ran: Arc<AtomicBool>,
    cancel: Cancel,
}

impl PluginAdapter for Stuck {
    fn tool(&self) -> Tool {
        self.tool
    }
    fn canceller(&self) -> Cancel {
        self.cancel.clone()
    }
    fn run(&self, _: &PluginAction) -> Result<(), PluginError> {
        self.ran.store(true, Ordering::Relaxed);
        while !self.cancel.is_cancelled() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(PluginError::Cancelled)
    }
    fn list(&self) -> Result<Listing, PluginError> {
        Ok(Listing::Plugins(Vec::new()))
    }
    fn available(&self) -> Result<Catalog, PluginError> {
        Ok(Catalog::Plugins(Vec::new()))
    }
    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        Ok(Marketplaces::Listed(Vec::new()))
    }
    fn run_marketplace(&self, _: &MarketplaceAction) -> Result<(), PluginError> {
        Ok(())
    }
}

// Bug: cancel stops one agent's change and the next agent's is made all the same.
#[test]
fn cancel_leaves_the_agents_after_the_running_one_alone() {
    let ran = BOTH.map(|_| Arc::new(AtomicBool::new(false)));
    let theirs = ran.clone();
    let tools = Tools {
        plugins: Arc::new(move || {
            let made = BOTH.iter().zip(&theirs).map(|(&tool, ran)| {
                Box::new(Stuck {
                    tool,
                    ran: Arc::clone(ran),
                    cancel: Cancel::default(),
                }) as Box<dyn PluginAdapter>
            });
            made.collect()
        }),
        mcp: Arc::new(|_| Vec::new()),
        agents: Arc::new(Vec::new),
        skills: Arc::new(Vec::new),
    };
    let mut runner = Runner::new(tools, None, || {}).unwrap();
    runner.push(Job::Change {
        change: Change::Plugin(PluginAction::Add("notes@shop".into())),
        tools: BOTH.to_vec(),
    });
    let began = Instant::now();
    while !ran[0].load(Ordering::Relaxed) {
        assert!(began.elapsed() < Duration::from_secs(10), "not started");
        thread::sleep(Duration::from_millis(5));
    }
    runner.push(Job::Cancel);
    let mut answers = Vec::new();
    while answers.is_empty() {
        assert!(began.elapsed() < Duration::from_secs(10), "no answer");
        thread::sleep(Duration::from_millis(5));
        answers = runner.answers();
    }
    let [Update::Done { results, .. }] = &answers[..] else {
        panic!("{answers:?}");
    };
    assert_eq!(results[1], (Tool::Codex, Err("Not started.".into())));
    assert!(!ran[1].load(Ordering::Relaxed));
}

// Bug: `/mcp` mixes the servers of two agents, or Esc from one agent closes instead of going back.
#[test]
fn mcp_shows_one_agents_servers_at_a_time() {
    let mut library = Library::new(Page::Mcp, None, BOTH.to_vec());
    for (tool, name) in BOTH.into_iter().zip(["alpha-server", "beta-server"]) {
        let server = McpServer {
            name: name.into(),
            scope: McpScope::User,
            target: McpTarget::Web {
                address: "https://example.test/mcp".into(),
            },
            secret_names: Vec::new(),
            enabled: None,
        };
        let listing = McpListing::Servers(vec![server]);
        library.update(Update::Servers(tool, Ok(listing)));
    }
    let list = shown(&mut library);
    assert!(
        list.contains("1 server") && !list.contains("-server"),
        "{list}"
    );
    press(&mut library, Key::Down);
    press(&mut library, Key::Enter);
    let codex = shown(&mut library);
    assert!(
        codex.contains("beta-server") && !codex.contains("alpha-server"),
        "{codex}"
    );
    assert_eq!(press(&mut library, Key::Escape), Outcome::Stay);
    assert!(shown(&mut library).contains("Whose"));
    assert_eq!(press(&mut library, Key::Escape), Outcome::Close);
}
