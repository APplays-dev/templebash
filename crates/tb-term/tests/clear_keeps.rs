//! What real shells leave on screen after `clear`, Ctrl+L and their own startup files (BH-term-16,
//! BH-shell-16, BR-shell-17).

// On Windows rows never move.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::color::Rgb;
use tb_core::geom::GridSize;
use tb_core::grid::CellColor;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_term::{ShellCommand, Space, View, ViewEvent, ViewOptions};

const DEADLINE: Duration = Duration::from_secs(30);
/// The start screen with the blank line under it, as it is followed by a prompt.
const TOP: &str = "[start 80]\n[1]\n[2]\n\n";

fn block(space: Space) -> Vec<u8> {
    if space.rows < 6 {
        return Vec::new();
    }
    format!("[start {}]\r\n[1]\r\n[2]\r\n\r\n", space.size.cols).into_bytes()
}

/// Each shell of this machine that marks its prompts by itself or through templebash.
fn shells() -> Vec<(&'static str, PathBuf)> {
    let found = ["bash", "zsh", "fish"].into_iter().filter_map(|name| {
        let dirs = ["/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"];
        let mut paths = dirs.iter().map(|dir| Path::new(dir).join(name));
        let program = paths.find(|p| p.is_file())?;
        // The bash of macOS cannot say when a command starts, and before version 4 fish marks
        // nothing.
        let oldest = match name {
            "bash" => 5,
            "fish" => 4,
            _ => 0,
        };
        (version(&program) >= oldest).then_some((name, program))
    });
    found.collect()
}

fn version(program: &Path) -> u32 {
    let output = Command::new(program).arg("--version").output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let digits = text.split(|c: char| !c.is_ascii_digit());
    digits.filter_map(|n| n.parse().ok()).next().unwrap()
}

struct Shell {
    name: &'static str,
    view: View,
    events: Vec<ViewEvent>,
    _home: tempfile::TempDir,
}

impl Shell {
    /// Starts the shell with `files` as the end of its own startup file.
    fn start(name: &'static str, program: &Path, files: &str, start_screen: bool) -> Self {
        let home = tempfile::tempdir().unwrap();
        let at = |path: &str| home.path().join(path);
        fs::write(at(".bashrc"), format!("PS1='$ '\n{files}")).unwrap();
        fs::write(at(".zshrc"), format!("PS1='$ '\n{files}")).unwrap();
        fs::create_dir(at("fish")).unwrap();
        let fish = "set -g fish_greeting\nset -g fish_autosuggestion_enabled 0\n\
                    function fish_prompt; echo -n '$ '; end\n";
        fs::write(at("fish/config.fish"), format!("{fish}{files}")).unwrap();
        let full = "printf '\\033[?1049hfull'; read -r line; printf '\\033[?1049l'\n";
        fs::write(at("full"), full).unwrap();
        // Absolute positions, and the cursor left where the prompt is to come.
        let draw = "printf '\\033[H\\033[2J\\033[3J\\033[3;1Hthird\\033[Htop'\n\
                    read -r line; printf '\\033[5;1H'\n";
        fs::write(at("draw"), draw).unwrap();
        // The order of some `clear`s.
        fs::write(at("wipe"), "printf '\\033[3J\\033[H\\033[2J'; echo after\n").unwrap();
        fs::write(at("redraw"), "printf '\\033[H\\033[2J'; echo drawn\n").unwrap();

        let dir = |key: &str| (key.into(), home.path().into());
        let options = ViewOptions {
            command: ShellCommand {
                program: program.to_owned(),
                args: Vec::new(),
                env: vec![
                    dir("HOME"),
                    dir("ZDOTDIR"),
                    dir("XDG_CONFIG_HOME"),
                    dir("XDG_DATA_HOME"),
                    dir("XDG_CACHE_HOME"),
                ],
                cwd: Some(home.path().into()),
            },
            size: GridSize::new(80, 20),
            scrollback_lines: 1000,
        };
        let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
        if start_screen {
            view.open_with(block);
        }
        Self {
            name,
            view,
            events: Vec::new(),
            _home: home,
        }
    }

    fn at_prompt(name: &'static str, program: &Path) -> Self {
        let mut shell = Self::start(name, program, "", true);
        shell.shows(&format!("{TOP}$"));
        shell
    }

    /// Everything from the top of the scrollback, a line for each row, without the blank end.
    fn text(&mut self) -> String {
        let mut rows = Vec::new();
        let mut above = self.view.snapshot().history_len;
        loop {
            self.view.scroll_to_bottom();
            self.view.scroll(above as i32);
            let grid = self.view.snapshot();
            let screen = usize::from(grid.size().rows);
            let take = if above == 0 {
                screen
            } else {
                above.min(screen)
            };
            for row in grid.cells().chunks(grid.size().cols.into()).take(take) {
                let row: String = row.iter().map(|c| c.ch).collect();
                rows.push(row.trim_end().to_owned());
            }
            if above == 0 {
                break;
            }
            above -= take;
        }
        rows.join("\n").trim_end().to_owned()
    }

    fn poll(&mut self) {
        let events = self.view.poll_events();
        self.events.extend(events);
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.poll();
            if done(self) {
                return;
            }
            let (name, text) = (self.name, self.text());
            assert!(Instant::now() < end, "{name}: no {what}:\n{text}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits for an empty or half typed prompt with exactly `text` from the top of the scrollback.
    #[track_caller]
    fn shows(&mut self, text: &str) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.poll();
            let seen = self.text();
            if seen == text {
                return;
            }
            let name = self.name;
            assert!(
                Instant::now() < end,
                "{name}: expected\n{text}\nseen\n{seen}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn key(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
        let event = KeyEvent {
            key,
            mods,
            text: text.map(Into::into),
            repeat: false,
        };
        self.view.send_key(&event).unwrap();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
        }
    }

    fn run(&mut self, line: &str) {
        self.type_text(line);
        self.key(Key::Enter, Modifiers::empty(), None);
    }

    fn ctrl_l(&mut self) {
        self.key(Key::Char('l'), Modifiers::CTRL, None);
    }

    /// Output that pushes the start screen into the scrollback.
    #[track_caller]
    fn fill(&mut self) {
        self.run("seq 100");
        self.wait("the numbers", |s| {
            s.view.at_empty_prompt() && s.text().contains("\n100\n")
        });
    }
}

// Bugs: the start screen is wiped; old lines stay in the scrollback; each clear stacks another copy;
// the half typed line is lost, or suggestions no longer find where it starts; after a clear a new
// width no longer lays the start screen out.
#[test]
fn clear_and_ctrl_l_leave_the_start_screen_and_the_prompt() {
    for (name, program) in shells() {
        let mut shell = Shell::at_prompt(name, &program);
        shell.fill();
        shell.type_text("echo ab");
        let mut line = String::from("echo ab");
        for _ in 0..3 {
            shell.ctrl_l();
            // What is typed after it shows that the shell has drawn its prompt again.
            shell.type_text("c");
            line.push('c');
            shell.shows(&format!("{TOP}$ {line}"));
            let typed = shell.view.typed_line().map(|typed| typed.text);
            assert_eq!(typed, Some(line.clone()), "{name}");
        }
        shell.key(Key::Enter, Modifiers::empty(), None);
        shell.shows(&format!("{TOP}$ {line}\nabccc\n$"));

        for _ in 0..3 {
            shell.fill();
            shell.run("clear");
            // A letter typed while `clear` still runs is echoed above the prompt.
            shell.shows(&format!("{TOP}$"));
            shell.type_text("q");
            shell.shows(&format!("{TOP}$ q"));
            shell.key(Key::Backspace, Modifiers::empty(), None);
            shell.shows(&format!("{TOP}$"));
        }

        shell.view.resize(GridSize::new(60, 20)).unwrap();
        shell.shows(&format!("{}$", TOP.replace("80", "60")));
    }
}

// Bugs: the start screen is put under a program that is drawing; an erase of the scrollback that
// comes first leaves the old screen there; a program that only redraws gets a second start screen.
#[test]
fn a_program_that_clears_draws_from_the_top_left() {
    for (name, program) in shells() {
        let mut shell = Shell::at_prompt(name, &program);
        shell.fill();
        shell.run("sh ./draw");
        shell.shows("top\n\nthird");
        shell.key(Key::Enter, Modifiers::empty(), None);
        shell.shows(&format!("{TOP}top\n\nthird\n\n$"));

        shell.fill();
        shell.run("sh ./wipe");
        shell.shows(&format!("{TOP}after\n$"));

        shell.fill();
        shell.run("sh ./redraw");
        shell.wait("the drawing", |s| {
            s.view.at_empty_prompt() && s.text().contains("drawn")
        });
        let text = shell.text();
        assert!(text.contains("\n100\n"), "{name}:\n{text}");
        assert_eq!(text.matches("[start").count(), 1, "{name}:\n{text}");
    }
}

// Bugs: the setting that asks for a blank screen is ignored; a view too low for the start screen
// gets it all the same.
#[test]
fn a_blank_screen_when_asked_or_when_there_is_no_room() {
    for (name, program) in shells() {
        let mut shell = Shell::at_prompt(name, &program);
        shell.view.set_clear_keeps_opening(false);
        shell.fill();
        shell.ctrl_l();
        shell.type_text("x");
        // The cleared screen is in the scrollback, as with any terminal.
        shell.wait("the prompt again", |s| s.text().ends_with("100\n$\n$ x"));
        shell.key(Key::Backspace, Modifiers::empty(), None);
        shell.run("clear");
        shell.shows("$");

        shell.view.set_clear_keeps_opening(true);
        shell.view.resize(GridSize::new(80, 5)).unwrap();
        shell.run("clear");
        shell.type_text("y");
        shell.shows("$ y");
    }
}

fn banner(rows: u8) -> String {
    (1..=rows).map(|n| format!("echo banner{n}\n")).collect()
}

fn hidden(shell: &Shell) -> Vec<usize> {
    let rows = shell.events.iter().filter_map(|e| match e {
        ViewEvent::StartupOutputHidden { rows } => Some(*rows),
        _ => None,
    });
    rows.collect()
}

fn takeovers(shell: &Shell) -> Vec<Option<String>> {
    let programs = shell.events.iter().filter_map(|e| match e {
        ViewEvent::StartupTakenOver { program } => Some(program.clone()),
        _ => None,
    });
    programs.collect()
}

// Bugs: another program's start screen stays, also in a view without ours, such as a new tab; a
// short error is taken off; the setting is ignored; the shell's own look at the terminal is
// reported.
#[test]
fn a_banner_of_the_shells_files_is_taken_off_at_the_first_prompt() {
    for (name, program) in shells() {
        let mut shell = Shell::start(name, &program, &banner(30), true);
        shell.shows(&format!("{TOP}$"));
        assert_eq!(hidden(&shell), [30], "{name}");
        assert_eq!(takeovers(&shell), [], "{name}");
        assert!(shell.view.at_empty_prompt(), "{name}");
        shell.run("echo ran");
        shell.shows(&format!("{TOP}$ echo ran\nran\n$"));

        let mut short = Shell::start(name, &program, &banner(3), true);
        short.shows(&format!("{TOP}banner1\nbanner2\nbanner3\n$"));
        assert!(hidden(&short).is_empty(), "{name}");

        let mut off = Shell::start(name, &program, &banner(4), true);
        off.view.set_hide_startup_output(false);
        off.shows(&format!("{TOP}banner1\nbanner2\nbanner3\nbanner4\n$"));

        for rows in [4, 30] {
            let mut bare = Shell::start(name, &program, &banner(rows), false);
            bare.shows("$");
            assert_eq!(hidden(&bare), [usize::from(rows)], "{name}");
            bare.run("echo ran");
            bare.shows("$ echo ran\nran\n$");
        }
        let mut bare = Shell::start(name, &program, &banner(3), false);
        bare.shows("banner1\nbanner2\nbanner3\n$");
    }
}

// Bugs: a question of the shell's files is taken off before it can be answered; files that clear
// the screen take the start screen with them.
#[test]
fn a_question_stays_until_answered_and_a_clear_of_the_files_keeps_the_start_screen() {
    for (name, program) in shells() {
        if name == "fish" {
            // In newer versions `read` marks a prompt of its own, which is taken for the first one:
            // what was printed above goes while it asks, and its own question stays
            // (docs/known-limits.md). In 4.2 it marks none, as in the other shells.
            let files = format!("{}read -P 'Continue? ' answer\n", banner(5));
            let mut shell = Shell::start(name, &program, &files, true);
            let marked = format!("{TOP}Continue?");
            let unmarked = format!("{TOP}banner1\nbanner2\nbanner3\nbanner4\nbanner5\nContinue?");
            shell.wait("the question", |s| {
                let text = s.text();
                text == marked || text == unmarked
            });
            shell.run("yes");
            let (marked, unmarked) = (format!("{TOP}Continue? yes\n$"), format!("{TOP}$"));
            shell.wait("the prompt", |s| {
                let text = s.text();
                text == marked || text == unmarked
            });
        } else {
            let files = format!("{}read -r answer\n", banner(5));
            let mut shell = Shell::start(name, &program, &files, true);
            shell.shows(&format!("{TOP}banner1\nbanner2\nbanner3\nbanner4\nbanner5"));
            shell.run("yes");
            shell.shows(&format!("{TOP}$"));
        }

        let mut cleared = Shell::start(name, &program, "clear\necho left\n", true);
        cleared.shows(&format!("{TOP}left\n$"));
    }
}

// Bug: a multiplexer that the shell's files start takes the view over and nothing says so.
#[test]
fn a_full_screen_program_of_the_files_is_named_once() {
    for (name, program) in shells() {
        let mut shell = Shell::start(name, &program, "sh ~/full\n", true);
        shell.wait("the warning", |s| !takeovers(s).is_empty());
        shell.key(Key::Enter, Modifiers::empty(), None);
        shell.shows(&format!("{TOP}$"));
        shell.run("sh ./full");
        shell.wait("the full screen", |s| s.view.snapshot().alt_screen);
        shell.key(Key::Enter, Modifiers::empty(), None);
        shell.wait("the prompt", |s| s.view.at_empty_prompt());
        let program = cfg!(target_os = "linux").then(|| "sh".to_owned());
        assert_eq!(takeovers(&shell), [program], "{name}");
    }
}

// Bug: the start screen that a clear puts back has the colours of a theme changed since.
#[test]
fn a_theme_changed_after_a_command_colours_the_start_screen_that_comes_back() {
    let was = Rgb { r: 1, g: 2, b: 3 };
    let now = Rgb { r: 4, g: 5, b: 6 };
    for (name, program) in shells() {
        let mut shell = Shell::start(name, &program, "", false);
        shell
            .view
            .open_with(|_| b"\x1b[38;2;1;2;3m[start]\x1b[m\r\n\r\n".to_vec());
        shell.shows("[start]\n\n$");
        shell.fill();
        shell.view.recolor_opening(&[(was, now)]);
        shell.run("clear");
        shell.shows("[start]\n\n$");
        let shown = shell.view.snapshot();
        assert_eq!(shown.cells()[0].fg, CellColor::Rgb(now), "{name}");
    }
}
