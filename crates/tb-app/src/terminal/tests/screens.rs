//! The plugin screen over a view, with real shells and stand-in tools.

use std::sync::atomic::AtomicBool;

use tb_plugins::{
    AvailablePlugin, Cancel, Catalog, Listing, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, Tool,
};

use super::*;
use crate::terminal::screens::{mcp_sign_in_command, sign_in_command};

/// A tool with one plugin installed and one to add, whose changes take until `go`.
#[derive(Clone)]
struct Fake {
    tool: Tool,
    name: &'static str,
    go: Arc<AtomicBool>,
    cancel: Cancel,
}

impl PluginAdapter for Fake {
    fn tool(&self) -> Tool {
        self.tool
    }

    fn canceller(&self) -> Cancel {
        self.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        Ok(Listing::Plugins(vec![Plugin {
            tool: self.tool,
            id: format!("{}@shop", self.name),
            name: self.name.into(),
            version: None,
            enabled: true,
            origin: Origin::Local,
            description: None,
        }]))
    }

    fn run(&self, _: &PluginAction) -> Result<(), PluginError> {
        while !self.go.load(Ordering::Relaxed) {
            if self.cancel.is_cancelled() {
                return Err(PluginError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    fn available(&self) -> Result<Catalog, PluginError> {
        Ok(Catalog::Plugins(vec![AvailablePlugin {
            tool: self.tool,
            id: "aaa@shop".into(),
            name: "aaa".into(),
            description: None,
            version: None,
            marketplace: "shop".into(),
        }]))
    }

    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        Ok(Marketplaces::Listed(Vec::new()))
    }

    fn run_marketplace(&self, _: &MarketplaceAction) -> Result<(), PluginError> {
        Ok(())
    }
}

/// A window with `/bin/sh`, or with bash, whose empty prompt the `/` menu knows.
fn shell(bash: bool) -> Window {
    if !bash {
        return Window::open();
    }
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            // No startup files of the user's, so that the prompt is short.
            env: vec![("HOME".into(), "/nonexistent".into())],
            cwd: Some("/".into()),
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(move |id| {
            let _ = sender.send(id);
        }),
        home: None,
    };
    Window {
        terminal: Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts()),
        woken,
        effects: Vec::new(),
    }
}

/// Types `line` once the view in front waits at an empty prompt, and runs it.
#[cfg(unix)]
fn at_prompt(window: &mut Window, line: &str) {
    window.wait("empty prompt", |w| {
        w.terminal.view().is_some_and(View::at_empty_prompt)
    });
    window.run(line);
}

/// A window whose tools are stand-ins. The flag lets changes finish.
fn open(bash: bool, tools: &[(Tool, &'static str)]) -> (Window, Arc<AtomicBool>) {
    let mut window = shell(bash);
    let go = Arc::new(AtomicBool::new(false));
    let (tools, theirs) = (tools.to_vec(), Arc::clone(&go));
    let agents: Vec<Tool> = tools.iter().map(|&(tool, _)| tool).collect();
    window.terminal.tools.agents = Arc::new(move || agents.clone());
    window.terminal.tools.plugins = Arc::new(move || {
        let made = tools.iter().map(|&(tool, name)| {
            Box::new(Fake {
                tool,
                name,
                go: Arc::clone(&theirs),
                cancel: Cancel::default(),
            }) as Box<dyn PluginAdapter>
        });
        made.collect()
    });
    window.terminal.tools.mcp = Arc::new(|_| Vec::new());
    (window, go)
}

#[cfg(unix)]
fn pane_text(window: &Window, view: ViewId) -> String {
    let panes = window.terminal.panes(true);
    Window::text(panes.iter().filter(|p| p.view == Some(view)))
}

// Bugs: a key or a paste reaches the shell under the screen; the shell's output draws over the
// screen; the shell's text is gone or changed after Esc.
#[cfg(unix)]
#[test]
fn the_shell_under_a_screen_runs_on_and_gets_nothing() {
    let (mut window, _) = open(true, &[(Tool::Claude, "notes")]);
    at_prompt(&mut window, "echo alpha");
    window.shows("alpha");
    window.run("sleep 1; echo late$((1+1))");
    window.act(Action::OpenPlugins);
    window.shows("notes");
    window.press(Key::Tab, Modifiers::empty(), None);

    for c in "typed".chars() {
        window.press(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
    }
    window.terminal.paste("echo pasted\n");
    window.terminal.commit("echo composed");
    window.wait("output of the shell", |w| {
        let shell = w.terminal.view().expect("a shell").snapshot();
        let text: String = shell.cells().iter().map(|c| c.ch).collect();
        text.contains("late2")
    });
    let seen = window.view_text();
    assert!(seen.contains("Discover"), "{seen}");
    assert!(!seen.contains("late2") && !seen.contains("alpha"), "{seen}");

    // Once for the search, once for the screen.
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Escape, Modifiers::empty(), None);
    window.run("echo back$((2+2))");
    window.shows("back4");
    let seen = window.view_text();
    assert!(seen.contains("alpha") && seen.contains("late2"), "{seen}");
    for leaked in ["typed", "pasted", "composed"] {
        assert!(!seen.contains(leaked), "{seen}");
    }

    at_prompt(&mut window, "/plugins codex");
    window.shows("Codex is not installed.");
}

// Bugs: the other view of a split loses its input; what a job answered for one view lands on the
// screen of another.
#[cfg(unix)]
#[test]
fn each_view_of_a_split_has_its_own_screen_and_input() {
    let (mut window, _) = open(true, &[(Tool::Claude, "clyde"), (Tool::Codex, "dexter")]);
    let left = window.terminal.tabs.panes.focused();
    window.act(Action::SplitRight);
    let right = window.terminal.tabs.panes.focused();
    window.act(Action::Focus(tb_core::action::Direction::Left));
    window.act(Action::OpenPlugins);
    // Both tools: close it and ask for one, through the menu of this view's shell.
    window.press(Key::Escape, Modifiers::empty(), None);
    at_prompt(&mut window, "/plugins claude");

    window.act(Action::Focus(tb_core::action::Direction::Right));
    at_prompt(&mut window, "echo other");
    window.wait("echo in the other view", |w| {
        pane_text(w, right).contains("other")
    });
    at_prompt(&mut window, "/plugins codex");

    window.wait("both lists", |w| {
        pane_text(w, left).contains("clyde") && pane_text(w, right).contains("dexter")
    });
    let (a, b) = (pane_text(&window, left), pane_text(&window, right));
    assert!(!a.contains("dexter") && !b.contains("clyde"), "{a}\n{b}");
}

// Bugs: closing the window or the last view cuts a change off unasked, also once its screen is
// closed; how a change went is lost with the screen.
#[test]
fn closing_asks_while_a_change_runs_and_the_screen_keeps_how_it_went() {
    let (mut window, go) = open(false, &[(Tool::Claude, "notes")]);
    add_from_screen(&mut window);

    let asks = |window: &mut Window, last_view: bool| {
        window.terminal.read_plugin_job();
        if last_view {
            window.act(Action::CloseView);
        } else {
            assert!(window.terminal.request_close().is_empty());
        }
        let seen = window.screen();
        assert!(seen.contains("Claude: add aaa"), "{seen}");
        window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
        assert!(window.effects.is_empty(), "{:?}", window.effects);
    };
    asks(&mut window, false);
    asks(&mut window, true);
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Escape, Modifiers::empty(), None);
    assert!(!window.view_text().contains("Discover"));
    asks(&mut window, false);

    go.store(true, Ordering::Relaxed);
    window.wait("end of the change", |w| {
        w.terminal.screens.iter().all(|p| {
            // Drained here, as the window does before anything that may close it.
            p.library.borrow().running().is_none()
        })
    });
    window.act(Action::OpenPlugins);
    let seen = window.view_text();
    assert!(seen.contains("Added aaa."), "{seen}");
    window.terminal.read_plugin_job();
    assert!(!window.terminal.request_close().is_empty());
}

// Bug: `cmd.exe /c` splits a path to `claude.cmd` that holds `&` and runs the first part, and
// loses the quotes of one with spaces and brackets.
#[test]
fn a_command_script_is_signed_in_without_its_folder_on_the_command_line() {
    let folder = PathBuf::from("/a&b (x86)/npm");
    let args = ["auth", "login"].map(str::to_owned);
    let command = sign_in_command(folder.join("claude.cmd"), &args, None, true);
    let line: Vec<_> = command.args.iter().map(|a| a.to_string_lossy()).collect();
    assert_eq!(line, ["/d", "/c", r".\claude.cmd", "auth", "login"]);
    assert_eq!(command.cwd, Some(folder));
}

/// Opens the plugin screen of the view in front, goes to the first plugin's page and picks "Add".
fn add_from_screen(window: &mut Window) {
    window.act(Action::OpenPlugins);
    window.shows("notes");
    // Discover, the first plugin's page, "Add", then this agent in the pick list.
    window.press(Key::Tab, Modifiers::empty(), None);
    window.shows("aaa");
    window.press(Key::Enter, Modifiers::empty(), None);
    window.press(Key::Enter, Modifiers::empty(), None);
    window.press(Key::Char(' '), Modifiers::empty(), Some(" "));
    window.press(Key::Enter, Modifiers::empty(), None);
}

fn changes_running(window: &Window) -> usize {
    let screens = window.terminal.screens.iter();
    screens
        .filter(|p| p.library.borrow().running().is_some())
        .count()
}

/// Back to the shell from a plugin's page.
fn leave_screen(window: &mut Window) {
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Escape, Modifiers::empty(), None);
    assert!(!window.view_text().contains("Discover"));
}

// Bugs: a second change starts while one runs, from another window, from another view, or after
// the first one's screen was closed; the lock is never given back.
#[test]
fn one_change_runs_at_a_time_in_the_whole_app() {
    let (mut first, go) = open(false, &[(Tool::Claude, "notes")]);
    let (mut second, _go) = open(false, &[(Tool::Claude, "notes")]);
    add_from_screen(&mut first);
    assert_eq!(changes_running(&first), 1);

    add_from_screen(&mut second);
    assert_eq!(changes_running(&second), 0);
    let seen = second.view_text();
    assert!(seen.contains("A change is still running."), "{seen}");

    leave_screen(&mut first);
    first.act(Action::SplitRight);
    add_from_screen(&mut first);
    assert_eq!(changes_running(&first), 1);
    let seen = first.view_text();
    assert!(seen.contains("A change is still"), "{seen}");

    go.store(true, Ordering::Relaxed);
    first.wait("end of the change", |w| changes_running(w) == 0);
    // Still on the pick list: confirm again.
    second.press(Key::Enter, Modifiers::empty(), None);
    assert_eq!(changes_running(&second), 1);
}

// Bug: a view or a tab that is not the last closes over its running change without a question,
// also once its screen is closed.
#[test]
fn closing_a_view_or_tab_asks_while_its_change_runs() {
    let (mut window, _go) = open(false, &[(Tool::Claude, "notes")]);
    let other = window.terminal.tabs.panes.focused();
    window.act(Action::SplitRight);
    let changing = window.terminal.tabs.panes.focused();
    add_from_screen(&mut window);
    window.terminal.read_plugin_job();

    let asks = |window: &mut Window, question: &str| {
        let seen = window.screen();
        assert!(seen.contains(question), "{seen}");
        window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
        assert!(window.terminal.owns(changing));
        assert!(window.effects.is_empty(), "{:?}", window.effects);
    };
    window.act(Action::CloseView);
    asks(&mut window, "[y] close view");
    leave_screen(&mut window);
    window.act(Action::CloseView);
    asks(&mut window, "[y] close view");

    window.act(Action::NewTab);
    assert!(window.terminal.close_tab(0).is_empty());
    asks(&mut window, "[y] close tab");

    // A view without a change of its own closes at once.
    window.terminal.focus(other);
    window.act(Action::CloseView);
    assert!(!window.terminal.owns(other), "{}", window.screen());

    window.terminal.focus(changing);
    window.act(Action::CloseView);
    window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
    assert!(!window.terminal.owns(changing));
}

// Bugs: a sign-in to a project's server runs beside the command script and does not find it; the
// script's path, which may hold `&`, goes on the command line; `node` is taken from the project.
#[test]
fn a_server_sign_in_through_a_command_script_runs_in_the_views_folder() {
    let script = PathBuf::from("/a&b (x86)/npm/claude.cmd");
    let project = PathBuf::from("/code/project");
    let args = ["mcp", "login", "docs"].map(str::to_owned);
    let command = mcp_sign_in_command(script, &args, Some(project.clone()), true);
    assert_eq!(command.cwd, Some(project));
    let line: Vec<_> = command.args.iter().map(|a| a.to_string_lossy()).collect();
    assert_eq!(
        line,
        ["/d", "/v:off", "/c", "%TB_SIGN_IN%", "mcp", "login", "docs"]
    );
    let env = |name: &str| {
        let set = command.env.iter().find(|(key, _)| key == name);
        set.map(|(_, value)| value.to_string_lossy().into_owned())
    };
    assert_eq!(
        env("TB_SIGN_IN").as_deref(),
        Some("\"/a&b (x86)/npm/claude.cmd\"")
    );
    assert_eq!(
        env("NoDefaultCurrentDirectoryInExePath").as_deref(),
        Some("1")
    );
}

// Bug: the question about a view or a tab with a change says that a program runs, and not what a
// yes would cut off.
#[test]
fn the_question_about_a_view_or_tab_names_its_change() {
    let (mut window, _go) = open(false, &[(Tool::Claude, "notes")]);
    add_from_screen(&mut window);
    window.act(Action::NewTab);
    assert!(window.terminal.close_tab(0).is_empty());
    let seen = window.screen();
    assert!(seen.contains("Claude: add aaa"), "{seen}");
    assert!(!seen.contains("A program is"), "{seen}");
}

// Bugs: the shell of the last view ends while its change runs, and the window goes or asks about
// itself; the view goes before the user has seen how the change went, or never goes.
#[test]
fn a_view_whose_shell_ends_stays_for_its_change() {
    let (mut window, go) = open(false, &[(Tool::Claude, "notes")]);
    let view = window.terminal.tabs.panes.focused();
    add_from_screen(&mut window);
    window.terminal.read_plugin_job();
    leave_screen(&mut window);
    window.run("exit");
    window.wait("screen again, or the end of the window", |w| {
        let seen = w.screen();
        !w.effects.is_empty() || seen.contains("close window") || seen.contains("Discover")
    });
    let seen = window.screen();
    assert!(window.effects.is_empty(), "{:?}", window.effects);
    assert!(!seen.contains("close window"), "{seen}");

    go.store(true, Ordering::Relaxed);
    window.shows("Added aaa.");
    // As the window does before it hands over what woke it.
    window.terminal.read_plugin_job();
    assert!(window.terminal.owns(view) && window.effects.is_empty());

    window.press(Key::Escape, Modifiers::empty(), None);
    window.wait("closed window", |w| {
        w.effects.contains(&Effect::CloseWindow)
    });
}

// Bug: a screen left while its change runs is shown again after `cd`, and works in the folder that
// was left (#129).
#[cfg(unix)]
#[test]
fn a_screen_asked_for_in_another_folder_works_in_that_folder() {
    let (mut window, _go) = open(false, &[(Tool::Claude, "notes")]);
    let view = window.terminal.tabs.panes.focused();
    let went = |window: &mut Window, folder: &str| {
        // As a shell with the integration reports its folder.
        window.run(&format!(
            "cd {folder}; printf '\\033]7;file://{folder}\\007'"
        ));
        window.wait(folder, |w| {
            let cwd = w.terminal.view().and_then(View::cwd);
            cwd == Some(std::path::Path::new(folder))
        });
    };
    went(&mut window, "/usr");
    add_from_screen(&mut window);
    leave_screen(&mut window);
    went(&mut window, "/tmp");
    window.act(Action::OpenPlugins);
    let shown = window.terminal.screen_of(view);
    let shown = shown.and_then(|at| window.terminal.screens.get(at));
    assert_eq!(
        shown.and_then(|p| p.folder.as_deref()),
        Some(std::path::Path::new("/tmp"))
    );
}
