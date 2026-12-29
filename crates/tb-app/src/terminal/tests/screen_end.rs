//! A change that ends while something waits for it: a close question, or a shell that has ended.

use std::sync::atomic::AtomicBool;

use tb_plugins::{
    Cancel, Catalog, Listing, MarketplaceAction, Marketplaces, Origin, Plugin, PluginAction,
    PluginAdapter, PluginError, Tool,
};

use super::*;

/// One installed plugin, whose changes take until `go`.
struct Slow {
    go: Arc<AtomicBool>,
    cancel: Cancel,
}

impl PluginAdapter for Slow {
    fn tool(&self) -> Tool {
        Tool::Claude
    }

    fn canceller(&self) -> Cancel {
        self.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        Ok(Listing::Plugins(vec![Plugin {
            tool: Tool::Claude,
            id: "notes@shop".into(),
            name: "notes".into(),
            version: None,
            enabled: true,
            origin: Origin::Local,
            description: None,
        }]))
    }

    fn run(&self, _: &PluginAction) -> Result<(), PluginError> {
        while !self.go.load(Ordering::Relaxed) && !self.cancel.is_cancelled() {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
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

/// A window whose `claude` is a stand-in. The flag lets its changes finish.
fn open() -> (Window, Arc<AtomicBool>) {
    let mut window = Window::open();
    let go = Arc::new(AtomicBool::new(false));
    let theirs = Arc::clone(&go);
    window.terminal.tools.plugins = Arc::new(move || {
        let tool = Slow {
            go: Arc::clone(&theirs),
            cancel: Cancel::default(),
        };
        vec![Box::new(tool) as Box<dyn PluginAdapter>]
    });
    (window, go)
}

/// Starts "Turn off" on the plugin screen of the view in front.
fn start_a_change(window: &mut Window) {
    window.act(Action::OpenPlugins);
    window.shows("✓ notes");
    window.press(Key::Enter, Modifiers::empty(), None);
    window.press(Key::Enter, Modifiers::empty(), None);
    window.terminal.read_plugin_job();
}

/// What the window does each time it wakes, until `done`.
fn tick_until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let started = Instant::now();
    while !done(window) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no {what}:\n{}",
            window.screen()
        );
        std::thread::sleep(Duration::from_millis(10));
        window.terminal.read_plugin_job();
        let effects = window.terminal.settle_question();
        window.effects.extend(effects);
    }
}

// Bug: the change ends while the question about closing its view or tab is open, and the question
// stays, asking about nothing.
#[test]
fn a_close_question_about_a_change_is_answered_when_it_ends() {
    for tab in [false, true] {
        let (mut window, go) = open();
        if tab {
            window.act(Action::NewTab);
        } else {
            window.act(Action::SplitRight);
        }
        let changing = window.terminal.tabs.panes.focused();
        start_a_change(&mut window);
        if tab {
            assert!(window.terminal.close_tab(1).is_empty());
        } else {
            window.act(Action::CloseView);
        }
        assert!(window.screen().contains("[y] close"), "{}", window.screen());
        assert!(window.terminal.awaits_plugin_job(), "nothing looks again");

        go.store(true, Ordering::Relaxed);
        tick_until(&mut window, "close", |w| !w.terminal.owns(changing));
        let seen = window.screen();
        assert!(!seen.contains("[y] close"), "{seen}");
    }
}

// Bug: Esc leaves the screen of a view whose shell has ended, and the view goes with the change's
// result before anyone saw it.
#[test]
fn a_screen_over_an_ended_shell_is_left_only_after_its_change() {
    let (mut window, go) = open();
    start_a_change(&mut window);
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Escape, Modifiers::empty(), None);
    window.run("exit");
    window.shows("Discover");

    // Back to the list, then out.
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Escape, Modifiers::empty(), None);
    let seen = window.view_text();
    assert!(seen.contains("Discover"), "{seen}");
    assert!(seen.contains("Waiting for the change"), "{seen}");

    go.store(true, Ordering::Relaxed);
    window.shows("Turned off notes.");
    window.terminal.read_plugin_job();
    assert!(window.effects.is_empty(), "{:?}", window.effects);

    window.press(Key::Escape, Modifiers::empty(), None);
    window.wait("closed window", |w| {
        w.effects.contains(&Effect::CloseWindow)
    });
}

#[test]
fn shots_close() {
    for (cols, rows) in [(80, 22), (40, 18)] {
        let size = GridSize::new(cols, rows);
        let (mut window, _go) = open();
        window.terminal.resize(size);
        window.act(Action::SplitRight);
        start_a_change(&mut window);
        for name in ["q01-close-view", "q02-close-window"] {
            if name == "q01-close-view" {
                window.act(Action::CloseView);
            } else {
                window.terminal.request_close();
            }
            let (_, q) = window.terminal.question().unwrap();
            crate::library::shots_tmp::save(name, q.grid.size(), &q.grid);
            window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
        }
    }
}
