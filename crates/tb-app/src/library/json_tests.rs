//! Servers for several agents, typed and pasted. Each test is one way they could fail the user.

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{McpAction, McpScope, NewMcpTarget, Tool, WebTransport};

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

/// The JSON step of the form on Codex's screen.
fn json(agents: &[Tool]) -> Library {
    let mut library = Library::new(Page::Mcp, Some(Tool::Codex), agents.to_vec());
    library.take_jobs();
    press(&mut library, Key::Down);
    press(&mut library, Key::Enter);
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

// Bugs: a value or an argument of the paste can be read off the screen or out of a log; SSE, or an
// argument with spaces, is lost; the second server is dropped or saved without a review.
#[test]
fn pasted_servers_are_reviewed_one_by_one_and_stay_hidden() {
    let mut library = json(&[Tool::Codex, Tool::Grok]);
    // Only Grok can hold SSE.
    press(&mut library, Key::Down);
    press(&mut library, Key::Char(' '));
    press(&mut library, Key::Enter);
    library.paste(
        "{\r\n\"mcpServers\": {\r\n\t\"one\": {\"command\": \"npx\", \"args\": [\"-k\", \"hunter2 x\"],\
         \"env\": {\"KEY\": \"hunter2\"}, \"timeout\": 5},\n\"two\": {\"type\": \"sse\", \"url\": \
         \"https://host.test/hunter2\"}}}",
    );
    let first = shown(&mut library);
    for part in ["1 of 2", "Add one?", "KEY: ••", "timeout"] {
        assert!(first.contains(part), "{part}: {first}");
    }
    press(&mut library, Key::Enter);
    let running = format!("{library:?}");
    let (name, target, tools) = added(&mut library);
    assert_eq!((name.as_str(), tools.len()), ("one", 2));
    let expected = NewMcpTarget::Command {
        program: "npx".into(),
        args: vec!["-k".into(), "hunter2 x".into()],
        env: vec![("KEY".into(), "hunter2".into())],
    };
    assert_eq!(target, expected);

    done(
        &mut library,
        vec![(Tool::Codex, Ok(())), (Tool::Grok, Ok(()))],
    );
    let result = shown(&mut library);
    press(&mut library, Key::Escape);
    let second = shown(&mut library);
    assert!(
        second.contains("2 of 2") && second.contains("Add two?"),
        "{second}"
    );
    assert!(second.contains("Codex: an SSE server cannot"), "{second}");
    press(&mut library, Key::Enter);
    let (_, target, tools) = added(&mut library);
    assert!(
        matches!(target, NewMcpTarget::Web { transport, .. } if transport == WebTransport::Sse)
    );
    assert_eq!(tools, [Tool::Grok]);
    let last = format!("{library:?}");
    for text in [first, running, result, second, last] {
        assert!(!text.contains("hunter2"), "{text}");
    }
}

// Bugs: JSON that cannot be read changes the form, or its text or place is not told right; a
// server without a name is added without one.
#[test]
fn broken_json_says_where_and_a_nameless_server_gets_a_name() {
    let mut library = json(&[Tool::Codex]);
    library.paste("{\n  \"command\": hunter2\n}");
    let screen = shown(&mut library);
    assert!(
        screen.contains("Line 2") && !screen.contains("hunter2"),
        "{screen}"
    );
    assert_eq!(library.take_jobs(), vec![]);

    // By hand, too.
    type_in(&mut library, r#"{"command": "hunter2"}"#);
    let typed = shown(&mut library);
    assert!(
        typed.contains("22 characters") && !typed.contains("hunter2"),
        "{typed}"
    );
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    assert!(shown(&mut library).contains("A name holds"));
    type_in(&mut library, "docs");
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    assert_eq!(added(&mut library).0, "docs");
}

// Bug: an agent that only knows one scope refuses the server because another agent asked for a
// folder.
#[test]
fn each_agent_gets_a_scope_it_has() {
    use super::state::scope_in;
    assert_eq!(scope_in(Tool::Claude, McpScope::Local), McpScope::Local);
    assert_eq!(scope_in(Tool::Codex, McpScope::Local), McpScope::User);
}

// Bug: a variable written in front of the command is taken for the program, so its key is shown,
// and the server saved can never start (#134).
#[test]
fn a_variable_in_front_of_the_command_is_a_variable() {
    let mut library = form(&[Tool::Codex]);
    type_in(&mut library, "docs");
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    type_in(&mut library, "API_KEY=hunter2 npx -y server");
    let typed = shown(&mut library);
    assert!(
        typed.contains("API_KEY=") && !typed.contains("hunter2"),
        "{typed}"
    );
    // The command, no more variables, then the scope.
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    let review = shown(&mut library);
    assert!(
        review.contains("Target: npx") && !review.contains("hunter2"),
        "{review}"
    );
    press(&mut library, Key::Enter);

    let (_, target, _) = added(&mut library);
    let expected = NewMcpTarget::Command {
        program: "npx".into(),
        args: vec!["-y".into(), "server".into()],
        env: vec![("API_KEY".into(), "hunter2".into())],
    };
    assert_eq!(target, expected);
}

// Bug: pasted JSON whose `command` holds the whole line shows the key in it (#134).
#[test]
fn a_key_in_a_pasted_command_line_is_not_shown() {
    let mut library = json(&[Tool::Codex]);
    library.paste(r#"{"mcpServers":{"docs":{"command":"npx -y server --api-key hunter2"}}}"#);
    // The scope, then the review.
    press(&mut library, Key::Enter);
    let review = shown(&mut library);
    assert!(
        review.contains("Target: npx") && !review.contains("hunter2"),
        "{review}"
    );
}
