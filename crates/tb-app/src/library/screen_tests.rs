//! What a narrow view and a failed change leave on the screen.

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{
    Listing, Marketplaces, McpCheck, McpChecks, McpListing, McpScope, McpServer, McpState,
    McpTarget, Origin, Plugin, PluginError, Tool,
};

use super::{ChangeName, Library, Page, Update};

fn done(result: Result<(), String>) -> Update {
    Update::Done {
        change: ChangeName::Plugin,
        results: vec![(Tool::Claude, result)],
    }
}

const NARROW: GridSize = GridSize::new(40, 18);

fn press(library: &mut Library, key: Key) {
    library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    library.draw(NARROW);
}

fn shown(library: &mut Library) -> String {
    let grid = library.draw(NARROW);
    let rows = grid.cells().chunks(usize::from(NARROW.cols));
    rows.map(|row| row.iter().map(|c| c.ch).collect::<String>() + "\n")
        .collect::<String>()
        // Between the words of a key in the border stands the border.
        .replace('─', " ")
}

fn with_one_plugin() -> Library {
    let mut library = Library::new(Page::Plugins, vec![Tool::Claude]);
    let plugin = Plugin {
        tool: Tool::Claude,
        id: "alpha@shop".into(),
        name: "alpha".into(),
        version: None,
        enabled: true,
        origin: Origin::Local,
        description: None,
    };
    library.update(Update::Installed(
        Tool::Claude,
        Ok(Listing::Plugins(vec![plugin])),
    ));
    library
}

// Bug: after a change failed, the screen still says to wait for it and to stop it with ctrl+c.
#[test]
fn a_failed_change_takes_its_wait_note_along() {
    for error in [
        PluginError::Failed("no network".into()),
        PluginError::TimedOut(std::time::Duration::from_secs(60)),
    ] {
        let mut library = with_one_plugin();
        press(&mut library, Key::Tab);
        press(&mut library, Key::Enter);
        press(&mut library, Key::Enter);
        // A second change while the first runs.
        press(&mut library, Key::Enter);
        assert!(shown(&mut library).contains("Wait"));
        library.update(done(Err(error.to_string())));
        let screen = shown(&mut library);
        assert!(!screen.contains("Wait"), "{screen}");
    }
}

// Bug: the result of a check, the point of checking, is cut off in a narrow view.
#[test]
fn a_check_result_is_whole_at_40_columns() {
    let name = "filesystem-and-search".to_owned();
    let mut library = Library::new(Page::Mcp, vec![Tool::Codex]);
    let server = McpServer {
        name: name.clone(),
        scope: McpScope::Project,
        target: McpTarget::Web {
            address: "https://example.test/mcp".into(),
        },
        secret_names: Vec::new(),
        enabled: Some(true),
    };
    let listing = McpListing::Servers(vec![server]);
    library.update(Update::Servers(Tool::Codex, Ok(listing)));
    for state in [McpState::NeedsSignIn, McpState::Other] {
        let results = vec![McpCheck {
            name: name.clone(),
            state,
        }];
        library.update(Update::Checks(Tool::Codex, Ok(McpChecks::Results(results))));
        let screen = shown(&mut library);
        let word = if state == McpState::Other {
            "no state told"
        } else {
            "needs sign-in"
        };
        assert!(screen.contains(word), "{screen}");
    }
}

// Bug: a key that does not fit in the bottom border is left out, so nothing says it exists.
#[test]
fn every_key_is_shown_at_40_columns() {
    let mut library = with_one_plugin();
    press(&mut library, Key::Tab);
    press(&mut library, Key::Tab);
    press(&mut library, Key::Tab);
    let all = [
        "esc close",
        "enter open",
        "tab next tab",
        "type search",
        "f5 refresh",
    ];
    let screen = shown(&mut library);
    for key in all {
        assert!(screen.contains(key), "{key}:\n{screen}");
    }
}

// Bug: the token in a marketplace's address stands in the status line and the close question.
#[test]
fn a_marketplace_is_added_without_showing_its_token() {
    let mut library = Library::new(Page::Plugins, vec![Tool::Claude]);
    library.update(Update::Marketplaces(
        Tool::Claude,
        Ok(Marketplaces::Listed(Vec::new())),
    ));
    press(&mut library, Key::Tab);
    press(&mut library, Key::Tab);
    press(&mut library, Key::Enter);
    library.paste("https://user:SECRET@host.test/org/repo");
    press(&mut library, Key::Enter);
    let change = library.running().expect("the change runs");
    let running = shown(&mut library);
    library.update(done(Ok(())));
    for text in [change, running, shown(&mut library)] {
        assert!(text.contains("host.test"), "{text}");
        assert!(!text.contains("SECRET"), "{text}");
    }
}
