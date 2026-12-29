//! Servers added to several agents. Each test is one way they could fail the user.

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{McpAction, McpScope, NewMcpTarget, Tool};

use super::{Change, ChangeName, Job, Library, Page, Update};

fn press(library: &mut Library, key: Key) {
    library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    shown(library);
}

fn type_in(library: &mut Library, text: &str) {
    for c in text.chars() {
        library.key(&KeyEvent {
            key: Key::Char(c),
            mods: Modifiers::empty(),
            text: Some(c.to_string().into()),
            repeat: false,
        });
    }
}

fn shown(library: &mut Library) -> String {
    let grid = library.draw(GridSize::new(100, 30));
    grid.cells().iter().map(|c| c.ch).collect()
}

/// The form on Codex's screen, with these agents installed.
fn form(agents: &[Tool]) -> Library {
    let mut library = Library::new(Page::Mcp, Some(Tool::Codex), agents.to_vec());
    library.take_jobs();
    press(&mut library, Key::Tab);
    library
}

/// The one server a job adds, and to which agents.
fn added(library: &mut Library) -> (String, NewMcpTarget, Vec<Tool>) {
    let jobs = library.take_jobs();
    let [
        Job::Change {
            change: Change::Server(McpAction::Add(new)),
            tools,
        },
    ] = jobs.as_slice()
    else {
        panic!("{jobs:?}");
    };
    (new.name.clone(), new.target.clone(), tools.clone())
}

fn done(library: &mut Library, results: Vec<(Tool, Result<(), String>)>) {
    library.update(Update::Done {
        change: ChangeName::Server,
        results,
    });
    library.take_jobs();
}

// Bugs: the server goes only to the agent of the screen; an agent that cannot hold it is sent it
// or is not named; after one agent failed, a second try goes to the others again.
#[test]
fn a_server_goes_to_each_ticked_agent_that_can_hold_it() {
    let mut library = form(&[Tool::Codex, Tool::Grok, Tool::Devin]);
    let agents = shown(&mut library);
    assert!(
        agents.contains("[x] Codex") && agents.contains("[ ] Grok"),
        "{agents}"
    );
    for _ in 0..2 {
        press(&mut library, Key::Down);
        press(&mut library, Key::Char(' '));
    }
    press(&mut library, Key::Enter);
    type_in(&mut library, "docs");
    press(&mut library, Key::Enter);
    press(&mut library, Key::Down);
    press(&mut library, Key::Enter);
    type_in(&mut library, "https://host.test/mcp");
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    let review = shown(&mut library);
    assert!(review.contains("Devin: an HTTP server cannot"), "{review}");
    press(&mut library, Key::Enter);
    let (_, _, tools) = added(&mut library);
    assert_eq!(tools, [Tool::Codex, Tool::Grok]);

    let results = vec![
        (Tool::Codex, Ok(())),
        (Tool::Grok, Err("read only".to_owned())),
    ];
    done(&mut library, results);
    let screen = shown(&mut library);
    assert!(
        screen.contains("Done.") && screen.contains("read only"),
        "{screen}"
    );
    press(&mut library, Key::Escape);
    press(&mut library, Key::Enter);
    assert_eq!(added(&mut library).2, [Tool::Grok]);
}

// Bug: an agent that only knows one scope refuses the server because another agent asked for a
// folder.
#[test]
fn each_agent_gets_a_scope_it_has() {
    use super::state::scope_in;
    assert_eq!(scope_in(Tool::Claude, McpScope::Local), McpScope::Local);
    assert_eq!(scope_in(Tool::Codex, McpScope::Local), McpScope::User);
}
