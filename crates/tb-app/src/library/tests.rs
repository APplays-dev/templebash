//! Each test is one way the screen could fail its user.

use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::{CellWidth, GridSnapshot};
use tb_core::input::{CellSide, Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_plugins::{
    AvailablePlugin, Catalog, Listing, Marketplace, Marketplaces, McpAction, McpCheck, McpChecks,
    McpListing, McpScope, McpServer, McpState, McpTarget, NewMcpTarget, Origin, Plugin,
    PluginAction, PluginError, Tool,
};

use super::{Change, ChangeName, Job, Library, Outcome, Page, Update};

fn change(tool: Tool, change: Change) -> Job {
    Job::Change {
        change,
        tools: vec![tool],
    }
}

const SIZE: GridSize = GridSize::new(70, 20);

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

fn type_in(library: &mut Library, text: &str) {
    for c in text.chars() {
        library.key(&KeyEvent {
            key: Key::Char(c),
            mods: Modifiers::empty(),
            text: Some(c.to_string().into()),
            repeat: false,
        });
        library.draw(SIZE);
    }
}

/// The grid as lines of text, a wide character taking its two cells.
fn lines(grid: &GridSnapshot) -> Vec<String> {
    let cols = usize::from(grid.size().cols);
    let rows = grid.cells().chunks(cols.max(1));
    rows.map(|row| {
        row.iter()
            .filter(|c| c.width != CellWidth::Spacer)
            .map(|c| c.ch)
            .collect()
    })
    .collect()
}

fn shown(library: &mut Library) -> String {
    lines(&library.draw(SIZE)).join("\n")
}

/// The text of the highlighted line.
fn highlighted(library: &mut Library) -> String {
    let grid = library.draw(SIZE);
    let cols = usize::from(SIZE.cols);
    // Below the top border, where the chosen tab is inverted too.
    let row = grid
        .cells()
        .chunks(cols)
        .skip(1)
        .find(|row| row[1].attrs.contains(tb_core::grid::Attrs::INVERSE));
    row.map(|r| r.iter().map(|c| c.ch).collect())
        .unwrap_or_default()
}

/// Clicks the first cell of `text` where it is drawn.
fn click(library: &mut Library, text: &str) {
    let lines = lines(&library.draw(SIZE));
    let (row, col) = lines
        .iter()
        .enumerate()
        .find_map(|(row, line)| {
            let at = line.find(text)?;
            Some((row, line[..at].chars().count()))
        })
        .unwrap_or_else(|| panic!("{text:?} is not in\n{}", lines.join("\n")));
    library.mouse(&MouseEvent {
        kind: MouseKind::Press(MouseButton::Left),
        pos: CellPos::new(col as u16, row as u16),
        side: CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 1,
    });
}

fn plugin(name: &str) -> Plugin {
    Plugin {
        tool: Tool::Claude,
        id: format!("{name}@shop"),
        name: name.into(),
        version: Some("1.0".into()),
        enabled: true,
        origin: Origin::Local,
        description: None,
    }
}

fn offer(name: &str, about: &str) -> AvailablePlugin {
    AvailablePlugin {
        tool: Tool::Claude,
        id: format!("{name}@shop"),
        name: name.into(),
        description: Some(about.into()),
        version: None,
        marketplace: "shop".into(),
    }
}

fn installed(library: &mut Library, plugins: Vec<Plugin>) {
    library.update(Update::Installed(
        Tool::Claude,
        Ok(Listing::Plugins(plugins)),
    ));
}

/// The Installed tab of Claude with these plugins, the first highlighted.
fn with_installed(names: &[&str]) -> Library {
    let mut library = Library::new(Page::Plugins, Some(Tool::Claude), vec![Tool::Claude]);
    installed(&mut library, names.iter().map(|n| plugin(n)).collect());
    library.take_jobs();
    library
}

fn servers(tool: Tool, names: &[&str]) -> Update {
    let server = |name: &&str| McpServer {
        name: (*name).to_owned(),
        scope: McpScope::User,
        target: McpTarget::Web {
            address: "https://example.test/mcp".into(),
        },
        secret_names: vec!["TOKEN".into()],
        enabled: (tool == Tool::Codex).then_some(true),
    };
    Update::Servers(
        tool,
        Ok(McpListing::Servers(names.iter().map(server).collect())),
    )
}

// Bug: a tiny or shrinking view panics the renderer of the whole program.
#[test]
fn every_screen_draws_at_any_size_while_scrolled() {
    let long = "describes 世界 a plugin ".repeat(40);
    let mut library = Library::new(Page::Plugins, None, vec![Tool::Claude, Tool::Codex]);
    let offers = (0..60).map(|i| offer(&format!("p{i:02}"), &long)).collect();
    library.update(Update::Catalog(Tool::Claude, Ok(Catalog::Plugins(offers))));
    let sizes = [
        (20, 4),
        (0, 0),
        (1, 9),
        (9, 1),
        (4, 2),
        (5, 3),
        (6, 5),
        (80, 30),
    ];
    press(&mut library, Key::Tab);
    for screen in 0..3 {
        press(&mut library, Key::End);
        for (cols, rows) in sizes {
            let size = GridSize::new(cols, rows);
            assert_eq!(library.draw(size).size(), size);
        }
        match screen {
            0 => _ = press(&mut library, Key::Enter),
            1 => (0..50).for_each(|_| _ = press(&mut library, Key::Down)),
            _ => {}
        }
    }
    let mut form = Library::new(Page::Mcp, Some(Tool::Claude), vec![Tool::Claude]);
    press(&mut form, Key::Tab);
    type_in(&mut form, &"n".repeat(100));
    for (cols, rows) in sizes {
        form.draw(GridSize::new(cols, rows));
    }
}

// Bug: at the smallest view the highlighted row is out of sight and Enter acts on it unseen.
#[test]
fn the_highlighted_row_is_in_sight_at_20_by_4() {
    let mut library = with_installed(&["a", "b", "c", "d", "e"]);
    for _ in 0..3 {
        press(&mut library, Key::Down);
    }
    let small = lines(&library.draw(GridSize::new(20, 4)));
    assert!(small[1..3].iter().any(|l| l.contains(" d ")), "{small:?}");
}

// Bug: Esc from a question closes the screen, or comes back to another row.
#[test]
fn esc_goes_back_one_step_at_a_time() {
    let mut library = with_installed(&["alpha", "beta"]);
    press(&mut library, Key::Down);
    press(&mut library, Key::Enter);
    click(&mut library, "Remove…");
    assert!(shown(&mut library).contains("Remove beta?"));
    assert_eq!(press(&mut library, Key::Escape), Outcome::Stay);
    assert!(shown(&mut library).contains("Turn off"));
    assert_eq!(press(&mut library, Key::Escape), Outcome::Stay);
    assert!(highlighted(&mut library).contains("beta"));
    assert_eq!(press(&mut library, Key::Escape), Outcome::Close);
}

// Bug: a new list moves another plugin under the highlight, and Enter acts on that one.
#[test]
fn a_new_list_keeps_the_highlight_on_the_same_plugin() {
    let mut library = with_installed(&["beta", "gamma"]);
    press(&mut library, Key::Down);
    installed(
        &mut library,
        vec![plugin("alpha"), plugin("beta"), plugin("gamma")],
    );
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    assert_eq!(
        library.take_jobs(),
        vec![change(
            Tool::Claude,
            Change::Plugin(PluginAction::Disable("gamma@shop".into()))
        )]
    );
}

// Bug: a plugin or a server is removed without the question, or by pressing Enter twice.
#[test]
fn removing_waits_for_a_yes() {
    let mut library = with_installed(&["alpha"]);
    press(&mut library, Key::Enter);
    click(&mut library, "Remove…");
    // Keep is highlighted: a second Enter keeps.
    press(&mut library, Key::Enter);
    assert_eq!(library.take_jobs(), vec![]);
    click(&mut library, "Remove…");
    click(&mut library, "Yes, remove");
    let remove = PluginAction::Remove("alpha@shop".into());
    assert_eq!(
        library.take_jobs(),
        vec![change(Tool::Claude, Change::Plugin(remove))]
    );

    let mut library = Library::new(Page::Mcp, Some(Tool::Codex), vec![Tool::Codex]);
    library.update(servers(Tool::Codex, &["docs"]));
    library.take_jobs();
    click(&mut library, "docs");
    click(&mut library, "Remove…");
    assert_eq!(library.take_jobs(), vec![]);
    press(&mut library, Key::Down);
    press(&mut library, Key::Enter);
    let remove = McpAction::Remove {
        name: "docs".into(),
        scope: McpScope::User,
    };
    assert_eq!(
        library.take_jobs(),
        vec![change(Tool::Codex, Change::Server(remove))]
    );

    // Its plugins leave with a marketplace, so the question names them.
    let mut library = with_installed(&["alpha"]);
    let shop = Marketplace {
        tool: Tool::Claude,
        name: "shop".into(),
        source: None,
    };
    let shops = Ok(Marketplaces::Listed(vec![shop]));
    library.update(Update::Marketplaces(Tool::Claude, shops));
    press(&mut library, Key::Tab);
    press(&mut library, Key::Tab);
    press(&mut library, Key::Enter);
    click(&mut library, "Remove…");
    assert!(shown(&mut library).contains("alpha."));
    assert_eq!(library.take_jobs(), vec![]);
}

// Bug: a check starts the servers without saying so, or never stops running for an agent.
#[test]
fn a_check_says_it_starts_the_servers_and_ends() {
    let mut library = Library::new(Page::Mcp, None, vec![Tool::Claude, Tool::Codex]);
    library.update(servers(Tool::Claude, &["web"]));
    library.update(servers(Tool::Codex, &["docs"]));
    library.take_jobs();
    let answer = |tool, name: &str, state| {
        let name = name.to_owned();
        let results = vec![McpCheck { name, state }];
        Update::Checks(tool, Ok(McpChecks::Results(results)))
    };
    let agents = [
        (Tool::Claude, "web", McpState::Connected, "connected"),
        (Tool::Codex, "docs", McpState::NeedsSignIn, "needs sign-in"),
    ];
    for (tool, name, state, word) in agents {
        click(
            &mut library,
            if tool == Tool::Claude {
                "Claude"
            } else {
                "Codex"
            },
        );
        shown(&mut library);
        click(&mut library, "Check the servers");
        assert!(shown(&mut library).contains("starts"));
        assert_eq!(library.take_jobs(), vec![]);
        click(&mut library, "Start the check");
        assert_eq!(library.take_jobs(), vec![Job::Check(tool)]);
        assert!(shown(&mut library).contains("Checking"));
        library.update(answer(tool, name, state));
        let screen = shown(&mut library);
        assert!(!screen.contains("Checking"), "{screen}");
        assert!(screen.contains(word), "{screen}");
        press(&mut library, Key::Escape);
    }
}

// Bug: a second change starts while one runs, or a failure is shown as done.
#[test]
fn one_change_at_a_time_and_a_failure_shows_the_tools_text() {
    let mut library = with_installed(&["alpha"]);
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    assert_eq!(library.take_jobs().len(), 1);
    assert!(shown(&mut library).contains("Wait"));
    let error = PluginError::Failed("no network: try later".into());
    let results = vec![(Tool::Claude, Err(error.to_string()))];
    library.update(Update::Done {
        change: ChangeName::Plugin,
        results,
    });
    let screen = shown(&mut library);
    assert!(screen.contains("no network: try later"), "{screen}");
    assert!(!screen.contains("Turned off"), "{screen}");
    assert_eq!(library.running(), None);
}

// Bug: text from a tool steers the screen or a wide character pushes the border out.
#[test]
fn a_tools_text_cannot_leave_its_cells() {
    let nasty = "\u{1b}[2J\r\u{7}\u{202e}世界世界世界世界世界世界世界世界世界世界世界世界 end";
    let mut library = Library::new(Page::Plugins, Some(Tool::Claude), vec![Tool::Claude]);
    let offers = vec![offer(nasty, nasty)];
    library.update(Update::Catalog(Tool::Claude, Ok(Catalog::Plugins(offers))));
    press(&mut library, Key::Tab);
    for cols in 20..45 {
        for open in [false, true] {
            if open {
                press(&mut library, Key::Enter);
            }
            let grid = library.draw(GridSize::new(cols, 12));
            for cell in grid.cells() {
                assert!(
                    !cell.ch.is_control() && cell.ch != '\u{202e}',
                    "{:?}",
                    cell.ch
                );
            }
            for row in 1..11 {
                let right = grid.cell(CellPos::new(cols - 1, row)).map(|c| c.ch);
                assert_eq!(right, Some('│'), "{cols} row {row}");
            }
        }
        press(&mut library, Key::Escape);
    }
}

// Bug: a key typed or pasted into the form can be read off the screen or out of a log.
#[test]
fn a_secret_is_never_shown() {
    for paste in [false, true] {
        let mut library = Library::new(Page::Mcp, Some(Tool::Claude), vec![Tool::Claude]);
        press(&mut library, Key::Tab);
        type_in(&mut library, "docs");
        press(&mut library, Key::Enter);
        press(&mut library, Key::Enter);
        type_in(&mut library, "npx -y \"a server\"");
        press(&mut library, Key::Enter);
        if paste {
            library.paste("API_KEY=hunter2-secret\n");
        } else {
            type_in(&mut library, "API_KEY=hunter2-secret");
        }
        let mut seen = vec![shown(&mut library), format!("{library:?}")];
        press(&mut library, Key::Enter);
        // No more variables, then the scope for everywhere.
        press(&mut library, Key::Enter);
        press(&mut library, Key::Down);
        press(&mut library, Key::Enter);
        seen.push(shown(&mut library));
        library.take_jobs();
        press(&mut library, Key::Enter);
        let jobs = library.take_jobs();
        seen.extend([
            format!("{jobs:?}"),
            format!("{library:?}"),
            shown(&mut library),
        ]);
        for text in seen {
            assert!(!text.contains("hunter2"), "{text}");
        }
        // And what the tool gets is what was typed.
        let [
            Job::Change {
                change: Change::Server(McpAction::Add(new)),
                tools,
            },
        ] = jobs.as_slice()
        else {
            panic!("{jobs:?}");
        };
        assert_eq!(tools, &[Tool::Claude]);
        assert_eq!((new.name.as_str(), new.scope), ("docs", McpScope::User));
        assert_eq!(
            new.target,
            NewMcpTarget::Command {
                program: "npx".into(),
                args: vec!["-y".into(), "a server".into()],
                env: vec![("API_KEY".into(), "hunter2-secret".into())],
            }
        );
    }
}

// Bug: search misses a description, or a plugin shows as addable when it is already installed.
#[test]
fn search_covers_descriptions_and_marks_installed() {
    let mut library = Library::new(Page::Plugins, Some(Tool::Claude), vec![Tool::Claude]);
    installed(&mut library, vec![plugin("linter")]);
    let offers = vec![
        offer("alpha", "Formats SQL files"),
        offer("beta", "Deploys"),
    ];
    library.update(Update::Catalog(Tool::Claude, Ok(Catalog::Plugins(offers))));
    press(&mut library, Key::Tab);
    assert!(shown(&mut library).contains("✓ linter"));
    type_in(&mut library, "sql");
    let screen = shown(&mut library);
    assert!(screen.contains("alpha"), "{screen}");
    assert!(
        !screen.contains("beta") && !screen.contains("linter"),
        "{screen}"
    );
    press(&mut library, Key::Enter);
    press(&mut library, Key::Enter);
    // The pick list, with the screen's own agent ticked.
    press(&mut library, Key::Enter);
    assert!(library.take_jobs().contains(&change(
        Tool::Claude,
        Change::Plugin(PluginAction::Add("alpha@shop".into()))
    )));
}
