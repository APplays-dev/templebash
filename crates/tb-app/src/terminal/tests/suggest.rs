//! Suggestions while typing, with real shells.
//!
//! Every test types words of its own: what is run is remembered by all views of the process.

#![cfg(unix)]

use std::fs;
use std::sync::atomic::AtomicUsize;

use tb_core::settings::{ListStyle, Suggestions};
use tb_core::template::PerSize;

use super::*;

/// A home folder that goes with the test.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tb-suggest-{}-{n}", std::process::id()));
        fs::create_dir_all(path.join(".local/share/fish")).unwrap();
        Self(path)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Shell {
    window: Window,
    _home: Home,
}

/// A shell of 80 by 24 at its first prompt, `$ `, with `history` in its history file.
fn shell(program: &str, history: &[&str]) -> Shell {
    let home = Home::new();
    let lines: Vec<String> = history.iter().map(|line| format!("{line}\n")).collect();
    fs::write(home.0.join(".bashrc"), "PS1='$ '\n").unwrap();
    fs::write(home.0.join(".history"), lines.concat()).unwrap();
    let fish = history
        .iter()
        .map(|line| format!("- cmd: {line}\n  when: 1700000000\n"));
    fs::write(
        home.0.join(".local/share/fish/fish_history"),
        fish.collect::<String>(),
    )
    .unwrap();
    fs::create_dir_all(home.0.join(".config/fish")).unwrap();
    fs::write(
        home.0.join(".config/fish/config.fish"),
        "set -g fish_greeting\nfunction fish_prompt; echo -n '$ '; end\n",
    )
    .unwrap();
    let under = |name: &str| home.0.join(name).into_os_string();
    let env = [
        ("HOME", home.0.clone().into_os_string()),
        ("HISTFILE", under(".history")),
        ("XDG_CONFIG_HOME", under(".config")),
        ("XDG_DATA_HOME", under(".local/share")),
    ];
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: program.into(),
            args: Vec::new(),
            env: env.map(|(k, v)| (k.into(), v)).into(),
            cwd: Some(home.0.clone()),
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(move |id| {
            let _ = sender.send(id);
        }),
        home: None,
    };
    let terminal = Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts());
    let mut shell = Shell {
        window: Window {
            terminal,
            woken,
            effects: Vec::new(),
        },
        _home: home,
    };
    shell.at_prompt();
    shell
}

fn bash(history: &[&str]) -> Shell {
    shell("/bin/bash", history)
}

impl Shell {
    fn at_prompt(&mut self) {
        self.window.wait("empty prompt", |w| {
            w.terminal.view().is_some_and(View::at_empty_prompt)
        });
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let typed = c.to_string();
            self.window
                .press(Key::Char(c), Modifiers::empty(), Some(&typed));
        }
    }

    fn key(&mut self, key: Key) {
        self.window.press(key, Modifiers::empty(), None);
    }

    fn enter(&mut self) {
        self.key(Key::Enter);
    }

    fn typed(&mut self, line: &str) {
        self.window.wait(line, |w| {
            let typed = w.terminal.view().and_then(View::typed_line);
            typed.is_some_and(|t| t.text == line)
        });
    }

    /// Waits for the suggestions to `line` that hold `wanted`: a ghost or a line of the list.
    fn offers(&mut self, line: &str, wanted: &str) -> (Option<String>, Vec<String>) {
        self.typed(line);
        self.window.wait(wanted, |w| {
            w.terminal.offered().is_some_and(|(ghost, list)| {
                ghost.as_deref() == Some(wanted) || list.iter().any(|l| l == wanted)
            })
        });
        self.window.terminal.offered().unwrap()
    }

    /// Everything on screen, the ghost and the list with it.
    fn seen(&self) -> String {
        self.window.screen()
    }

    /// What the shell's screen holds, which is what copy and search see.
    fn grid(&self) -> String {
        let grid = self.window.terminal.view().unwrap().snapshot();
        grid.cells().iter().map(|c| c.ch).collect()
    }

    fn nothing_offered(&self, label: &str) {
        let offered = self.window.terminal.offered().unwrap_or_default();
        assert_eq!(offered, (None, Vec::new()), "{}", self.seen());
        assert!(!self.seen().contains(label), "{}", self.seen());
    }

    /// Lets what is on its way arrive.
    fn settle(&mut self) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(300) {
            if let Ok(id) = self.window.woken.recv_timeout(Duration::from_millis(20)) {
                self.window.terminal.poll(id);
            }
        }
    }
}

fn settings(ghost: bool, list: ListStyle) -> Suggestions {
    Suggestions {
        ghost,
        list: PerSize {
            wide: list,
            medium: list,
            small: list,
        },
    }
}

// Bugs: no ghost; the ghost is written into the grid, where copy takes it; Right goes to the shell
// and the ghost is lost, or taking it runs the line.
#[test]
fn right_takes_the_whole_ghost_which_is_not_on_the_shells_screen_before() {
    let mut shell = bash(&[": alpha one two"]);
    shell.type_text(": alp");
    shell.offers(": alp", "ha one two");
    assert!(
        shell.seen().contains("$ : alpha one two"),
        "{}",
        shell.seen()
    );
    assert!(!shell.grid().contains("one two"), "{}", shell.grid());

    shell.key(Key::Right);
    shell.typed(": alpha one two");
    // Nothing ran: the line is still being typed at the first prompt.
    assert_eq!(shell.grid().matches('$').count(), 1, "{}", shell.grid());
}

// Bug: the whole ghost is taken for its next word, or the blank before the word is lost.
#[test]
fn ctrl_right_takes_the_next_word_of_the_ghost() {
    let mut shell = bash(&[": bravo one two"]);
    shell.type_text(": bravo");
    shell.offers(": bravo", " one two");
    let word = if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CTRL
    };
    shell.window.press(Key::Right, word, None);
    shell.offers(": bravo one", " two");
}

// Bug: the ghost of the line before the last letter is typed in after it, or a held Right sends the
// ghost again.
#[test]
fn right_before_the_echo_or_held_down_is_a_plain_right() {
    let mut shell = bash(&[": mike one two"]);
    shell.type_text(": mi");
    shell.offers(": mi", "ke one two");

    shell.type_text("k");
    shell.key(Key::Right);
    shell.settle();
    shell.typed(": mik");

    shell.type_text("e");
    shell.offers(": mike", " one two");
    shell.window.terminal.key(&KeyEvent {
        key: Key::Right,
        mods: Modifiers::empty(),
        text: None,
        repeat: true,
    });
    shell.settle();
    shell.typed(": mike");
}

// Bugs: Enter or Tab on a chosen line runs it, or goes to the shell; the arrows move the wrong way.
#[test]
fn enter_and_tab_put_the_chosen_line_in_without_running_it() {
    let mut shell = bash(&[": charlie apple", ": charlie banana"]);
    shell.type_text(": charlie ");
    let (_, list) = shell.offers(": charlie ", ": charlie apple");
    assert!(list.len() >= 2, "{list:?}");

    shell.key(Key::Down);
    assert!(shell.seen().contains("▸ "), "{}", shell.seen());
    shell.enter();
    shell.typed(&list[0]);
    assert_eq!(shell.grid().matches('$').count(), 1, "{}", shell.grid());

    shell
        .window
        .press(Key::Char('u'), Modifiers::CTRL, Some("\u{15}"));
    shell.type_text(": charlie ");
    let (_, list) = shell.offers(": charlie ", ": charlie apple");
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    shell.typed(&list[1]);
    assert_eq!(shell.grid().matches('$').count(), 1, "{}", shell.grid());
}

// Bug: Enter runs the ghost or the first line of the list, which nobody chose (BR-sug-06).
#[test]
fn enter_without_a_choice_runs_the_line_as_typed() {
    let mut shell = bash(&["echo delta and more"]);
    shell.type_text("echo delta");
    shell.offers("echo delta", " and more");
    shell.enter();
    shell.window.wait("output", |w| {
        w.view_text().lines().any(|l| l.trim_end() == "delta")
    });
    shell.at_prompt();
    assert!(!shell.grid().contains("and more"), "{}", shell.grid());
}

// Bugs: Up is taken by the list; after Up the Down that leads back enters the list instead of
// going to the shell.
#[test]
fn up_and_down_stay_the_shells_history_until_the_list_is_entered() {
    let mut shell = bash(&[": echo-first", ": echo-second"]);
    shell.type_text(": ec");
    shell.offers(": ec", ": echo-first");
    shell.key(Key::Up);
    shell.typed(": echo-second");
    shell.settle();
    shell.nothing_offered("echo-first");
    shell.key(Key::Down);
    shell.typed(": ec");

    // Without a list, Down is the shell's from the first.
    shell
        .window
        .terminal
        .set_suggestions(settings(true, ListStyle::Off));
    shell.key(Key::Up);
    shell.key(Key::Up);
    shell.typed(": echo-first");
    shell.key(Key::Down);
    shell.typed(": echo-second");
}

// Bugs: Esc leaves the list up, or the next letter brings it back before the next command.
#[test]
fn esc_in_the_list_closes_it_until_the_next_command() {
    let mut shell = bash(&[": foxtrot one", ": foxtrot two"]);
    shell.type_text(": fox");
    shell.offers(": fox", ": foxtrot one");
    shell.key(Key::Down);
    shell.key(Key::Escape);
    shell.settle();
    shell.nothing_offered("▸");
    shell.type_text("t");
    let (ghost, list) = shell.offers(": foxt", "rot two");
    assert!(ghost.is_some() && list.is_empty(), "{ghost:?} {list:?}");

    shell.enter();
    shell.at_prompt();
    shell.type_text(": fox");
    shell.offers(": fox", ": foxtrot one");
}

// Bugs: history is read although both are off; a switch in Settings waits for a new tab.
#[test]
fn off_means_off_and_a_change_acts_at_once() {
    let mut shell = bash(&[": golf course"]);
    shell
        .window
        .terminal
        .set_suggestions(settings(false, ListStyle::Off));
    shell.type_text(": golf");
    shell.typed(": golf");
    shell.settle();
    assert!(!shell.window.terminal.has_engine());
    shell.nothing_offered("course");

    shell
        .window
        .terminal
        .set_suggestions(Suggestions::default());
    shell.offers(": golf", " course");
    shell
        .window
        .terminal
        .set_suggestions(settings(false, ListStyle::Off));
    assert!(!shell.window.terminal.has_engine());
    shell.nothing_offered("course");
}

// Bug: what was just run is only offered after the shell has written its history.
#[test]
fn a_command_just_run_is_offered_at_once_in_every_view() {
    let mut shell = bash(&[]);
    // Typed and run before the shell has echoed a letter.
    shell.window.run("echo hotel-california");
    shell.window.shows("\nhotel-california");
    shell.at_prompt();
    shell.type_text("echo hot");
    shell.offers("echo hot", "el-california");

    shell.window.act(Action::NewTab);
    shell.at_prompt();
    shell.type_text("echo hot");
    shell.offers("echo hot", "el-california");
}

// Bugs: a ghost or a list over a program's input, in a full-screen program, on a second line of a
// command, after a paste of several lines or over the `/` menu (BR-sug-09).
#[test]
fn nothing_is_offered_where_there_is_no_line_to_complete() {
    let mut shell = bash(&[": india ink", "/usr/bin/true india"]);

    shell.window.run("cat");
    shell
        .window
        .wait("cat", |w| w.terminal.view().is_some_and(View::is_busy));
    shell.type_text(": indi");
    shell.settle();
    shell.nothing_offered("india ink");
    shell
        .window
        .press(Key::Char('c'), Modifiers::CTRL, Some("\u{3}"));
    shell.at_prompt();

    shell
        .window
        .run("printf '\\e[?1049h'; read; printf '\\e[?1049l'");
    shell.window.wait("full screen", |w| {
        w.terminal.view().is_some_and(|v| v.snapshot().alt_screen)
    });
    shell.type_text(": indi");
    shell.settle();
    shell.nothing_offered("india ink");
    shell.enter();
    shell.at_prompt();

    shell.window.run("echo \"");
    shell.settle();
    shell.type_text(": indi");
    shell.settle();
    shell.nothing_offered("india ink");
    shell
        .window
        .press(Key::Char('c'), Modifiers::CTRL, Some("\u{3}"));
    shell.at_prompt();

    shell.window.terminal.paste("echo one\n: indi");
    shell.settle();
    shell.nothing_offered("india ink");
    // The bash of macOS knows no bracketed paste, so templebash asks first.
    if shell.window.terminal.ask.is_some() {
        shell.key(Key::Escape);
        assert!(shell.window.terminal.ask.is_none());
    }
    shell
        .window
        .press(Key::Char('c'), Modifiers::CTRL, Some("\u{3}"));
    shell.at_prompt();

    shell.type_text("/");
    shell.settle();
    assert!(shell.window.terminal.command_menu().is_some());
    assert_eq!(shell.window.terminal.offered().and_then(|o| o.0), None);
    // Typed on as a path, the menu goes and the line is one like any other.
    shell.type_text("usr/bin/tr");
    shell.offers("/usr/bin/tr", "ue india");
}

// Bugs: a click runs the line or selects text under the list; the wheel scrolls the scrollback.
#[test]
fn a_click_puts_a_line_in_and_the_wheel_scrolls_the_list() {
    let history: Vec<String> = (0..20).map(|n| format!(": juliett {n:02}")).collect();
    let history: Vec<&str> = history.iter().map(String::as_str).collect();
    let mut shell = bash(&history);
    shell.type_text(": juliett ");
    let (_, list) = shell.offers(": juliett ", ": juliett 00");
    // The list is the last pane.
    let list_pane = |shell: &Shell| shell.window.terminal.panes(true).pop().unwrap();
    let first = |shell: &Shell| {
        let text = Window::text([list_pane(shell)].iter());
        let row = text.lines().nth(1).unwrap();
        let col = row.find(": juliett").unwrap();
        row[col..col + 12].to_owned()
    };
    assert_eq!(first(&shell), list[0]);
    let origin = list_pane(&shell).origin;
    let at = CellPos::new(origin.col + 3, origin.row + 1);
    let mouse = |kind| MouseEvent {
        kind,
        pos: at,
        side: tb_core::input::CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 1,
    };
    shell
        .window
        .terminal
        .mouse(mouse(MouseKind::Scroll { lines: -3 }));
    assert_eq!(first(&shell), list[3], "{}", shell.seen());

    shell
        .window
        .terminal
        .mouse(mouse(MouseKind::Press(MouseButton::Left)));
    shell
        .window
        .terminal
        .mouse(mouse(MouseKind::Release(MouseButton::Left)));
    shell.typed(&list[3]);
    assert_eq!(shell.grid().matches('$').count(), 1, "{}", shell.grid());
}

// Bug: fish shows its own ghost and templebash a second one over it, or no list either (BR-sug-03).
#[test]
fn fish_gets_a_list_and_no_second_ghost() {
    let mut shell = shell("fish", &[": kilo gram"]);
    shell.type_text(": kil");
    let (ghost, _) = shell.offers(": kil", ": kilo gram");
    assert_eq!(ghost, None, "{}", shell.seen());
}
