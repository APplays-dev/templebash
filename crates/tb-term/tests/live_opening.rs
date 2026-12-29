//! The block a view opens with, laid out again while real shells type and print (BH-start-15,
//! BR-start-16).

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_term::{ShellCommand, Space, View, ViewOptions};

const DEADLINE: Duration = Duration::from_secs(30);
const HEIGHT: u16 = 30;
/// Up and down through the three sizes of a template, as a dragged border does.
const WIDTHS: [u16; 14] = [96, 74, 61, 58, 44, 47, 63, 88, 101, 130, 70, 52, 99, 112];

/// A block that names its width, taller in a narrower view.
fn block(space: Space) -> Vec<u8> {
    let cols = space.size.cols;
    let tall = if cols >= 100 {
        4
    } else if cols >= 60 {
        8
    } else {
        12
    };
    let mut out = format!("[{cols}]{}\r\n", "=".repeat(usize::from(cols) - 8));
    for row in 1..tall.min(space.rows) {
        out += &format!("[{row}]\r\n");
    }
    out.into_bytes()
}

struct Shell {
    name: &'static str,
    /// It says when a command starts. The bash of macOS, version 3, cannot.
    marks_commands: bool,
    view: View,
    home: tempfile::TempDir,
}

impl Shell {
    fn start(name: &'static str, program: PathBuf, version: u32) -> Self {
        let home = tempfile::tempdir().unwrap();
        let at = |path: &str| home.path().join(path);
        let marks_commands = name != "bash" || version >= 5;
        // Like the one of macOS: it cannot mark its commands and starts with a notice.
        let old = "PS1='$ '\nPROMPT_COMMAND='PS0='\nprintf '\\nA notice.\\n%064d\\n%060d\\n' 0 0\n";
        let bashrc = if marks_commands { "PS1='$ '\n" } else { old };
        fs::write(at(".bashrc"), bashrc).unwrap();
        fs::write(at(".zshrc"), "PS1='$ '\n").unwrap();
        fs::create_dir(at("fish")).unwrap();
        let fish = "set -g fish_greeting\nfunction fish_prompt; echo -n '$ '; end\n";
        fs::write(at("fish/config.fish"), fish).unwrap();
        // Rows wider than the narrow sizes, each with its number at both ends. After row `$4` it
        // waits for the file `go`.
        let print = "i=$2; while [ $i -le $3 ]; do\n\
                     printf '<%03d:%050d:%03d>\\n' $i 0 $i; sleep $1\n\
                     if [ $i = \"$4\" ]; then until [ -e go ]; do sleep 0.01; done; fi\n\
                     i=$((i + 1)); done\n";
        fs::write(at("print"), print).unwrap();
        let full = "printf '\\033[?1049hfull'; read -r line; printf '\\033[?1049l'\n";
        fs::write(at("full"), full).unwrap();

        let dir = |key: &str| (key.into(), home.path().into());
        let options = ViewOptions {
            command: ShellCommand {
                program,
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
            size: GridSize::new(112, HEIGHT),
            scrollback_lines: 1000,
        };
        let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
        view.open_with(block);
        let mut shell = Self {
            name,
            marks_commands,
            view,
            home,
        };
        shell.wait("prompt", |s| s.view.at_empty_prompt());
        shell
    }

    /// Everything from the top of the scrollback, a line for each row.
    fn text(&mut self) -> String {
        let mut rows = Vec::new();
        let mut above = self.view.snapshot().history_len;
        loop {
            self.view.scroll_to_bottom();
            self.view.scroll(above as i32);
            let grid = self.view.snapshot();
            let screen = usize::from(HEIGHT);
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
        rows.join("\n")
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.view.poll_events();
            if done(self) {
                return;
            }
            let (name, text) = (self.name, self.text());
            assert!(Instant::now() < end, "{name}: no {what}:\n{text}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until `row` has been printed and the shell is at its next prompt.
    #[track_caller]
    fn wait_done(&mut self, row: usize) {
        let end = format!(":{row:03}>");
        self.wait("prompt after the rows", |s| {
            s.view.at_empty_prompt() && s.text().contains(&end)
        });
    }

    fn poll_for(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.view.poll_events();
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn key(&mut self, key: Key, text: Option<&str>) {
        let event = KeyEvent {
            key,
            mods: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        };
        self.view.send_key(&event).unwrap();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), Some(&c.to_string()));
        }
    }

    fn run(&mut self, line: &str) {
        self.type_text(line);
        self.key(Key::Enter, None);
    }

    fn resize(&mut self, cols: u16) {
        self.view.resize(GridSize::new(cols, HEIGHT)).unwrap();
    }

    /// The printed rows are there once each, in order, from the first to at least `least`.
    #[track_caller]
    fn check_rows(&mut self, least: usize, when: &str) {
        let text = self.text();
        let joined = text.replace('\n', "");
        let numbers: Vec<usize> = joined
            .split('<')
            .skip(1)
            .filter_map(|row| {
                let row = row.split_once('>')?.0;
                let (first, rest) = row.split_once(':')?;
                let (zeros, last) = rest.split_once(':')?;
                let whole = first == last && zeros.len() == 50;
                whole.then(|| first.parse().unwrap())
            })
            .collect();
        let expected: Vec<usize> = (1..=numbers.len().max(least)).collect();
        assert_eq!(numbers, expected, "{} {when}:\n{text}", self.name);
    }

    /// The first line is the block's for `cols`, and no other copy of it is left.
    #[track_caller]
    fn check_block(&mut self, cols: u16, when: &str) {
        let text = self.text();
        let name = self.name;
        assert!(
            text.starts_with(&format!("[{cols}]")),
            "{name} {when}:\n{text}"
        );
        assert_eq!(text.matches("]=").count(), 1, "{name} {when}:\n{text}");
    }
}

/// The shells to try that are on this machine. Before version 4 fish marks nothing.
fn shells() -> Vec<Shell> {
    let mut found = Vec::new();
    for name in ["bash", "fish", "zsh"] {
        let dirs = ["/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"];
        let program = dirs.map(|dir| Path::new(dir).join(name));
        let Some(program) = program.into_iter().find(|p| p.is_file()) else {
            continue;
        };
        let version = version(&program);
        if name == "bash" && version >= 5 {
            found.push(Shell::start(name, program.clone(), 3));
        }
        if name != "fish" || version >= 4 {
            found.push(Shell::start(name, program, version));
        }
    }
    found
}

/// The first number that `--version` prints.
fn version(program: &Path) -> u32 {
    let output = Command::new(program).arg("--version").output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let digits = text.split(|c: char| !c.is_ascii_digit());
    digits.filter_map(|n| n.parse().ok()).next().unwrap()
}

/// Pauses between two widths: none, within the shell's redraw, and past the block's own.
fn pauses() -> impl Iterator<Item = Duration> {
    [0, 2, 0, 15, 40, 0, 260]
        .map(Duration::from_millis)
        .into_iter()
        .cycle()
}

// Bugs: the block keeps the layout of another width once a command has run; laying it out drops,
// doubles or swaps rows of output.
#[test]
fn at_a_prompt_every_width_has_its_block_and_all_output() {
    for mut shell in shells() {
        shell.run("sh ./print 0 1 6");
        shell.wait_done(6);
        for (cols, pause) in WIDTHS.into_iter().cycle().take(42).zip(pauses()) {
            shell.resize(cols);
            shell.check_block(cols, "at once");
            shell.check_rows(6, &format!("at once at {cols}"));
            shell.poll_for(pause);
            shell.check_block(cols, "later");
            shell.check_rows(6, &format!("later at {cols}"));
        }
    }
}

// Bug: the cursor does not follow its row, so the shell redraws the line over output or elsewhere.
//
// The line fits the narrowest width. When a longer one stops wrapping, each of these shells itself
// erases as many rows above its prompt as the line lost, with or without a block.
#[test]
fn while_typing_the_line_and_the_output_stay() {
    for mut shell in shells() {
        shell.run("sh ./print 0 1 4");
        shell.wait_done(4);
        let line = "echo a b c d e f g h; sh ./print 0 5 6";
        for ((c, cols), pause) in line.chars().zip(WIDTHS.into_iter().cycle()).zip(pauses()) {
            shell.type_text(&c.to_string());
            shell.resize(cols);
            shell.check_block(cols, "at once");
            shell.check_rows(4, &format!("at once at {cols}"));
            shell.poll_for(pause);
            shell.check_rows(4, &format!("later at {cols}"));
        }
        shell.key(Key::Enter, None);
        shell.wait_done(6);
        shell.check_rows(6, "after the typed command");
        let (name, text) = (shell.name, shell.text());
        assert!(text.contains("\na b c d e f g h\n"), "{name}:\n{text}");
        assert_eq!(text.matches(line).count(), 1, "{name}:\n{text}");
    }
}

// Bugs: the rows of a running program move away under it; the block stays squeezed after it; rows
// that arrive during a resize are lost.
#[test]
fn while_a_program_prints_the_block_keeps_its_rows_and_takes_more_at_the_prompt() {
    for mut shell in shells() {
        // Three rows at most while the size changes: when they wrap, more of them would push the
        // whole block out of view, and then it rightly stays as it is.
        let command = "sh ./print 0.03 1 12 3";
        shell.run(command);
        shell.wait("a row", |s| s.text().contains(":001>"));
        // The command, or the notice that the shell started with.
        let text = shell.text();
        let mut below = text.lines().enumerate().skip(4);
        let (at, first) = below.find(|(_, line)| !line.is_empty()).unwrap();
        for (cols, pause) in WIDTHS.into_iter().take(10).zip(pauses()) {
            shell.resize(cols);
            shell.check_block(cols, "while printing");
            shell.check_rows(1, &format!("while printing at {cols}"));
            let text = shell.text();
            let row = text.lines().position(|line| line == first);
            assert_eq!(row, Some(at), "{} at {cols}:\n{text}", shell.name);
            shell.poll_for(pause.min(Duration::from_millis(15)));
        }
        shell.resize(70);
        fs::write(shell.home.path().join("go"), "").unwrap();
        shell.wait_done(12);
        if shell.marks_commands {
            shell.wait("the whole block", |s| s.text().contains("[7]"));
        }
        shell.check_block(70, "at the next prompt");
        shell.check_rows(12, "at the next prompt");

        shell.run("sh ./print 0.001 13 300");
        for (cols, pause) in WIDTHS.into_iter().cycle().take(28).zip(pauses()) {
            shell.resize(cols);
            shell.poll_for(pause);
            shell.check_rows(12, &format!("in a flood at {cols}"));
        }
        shell.wait_done(300);
        shell.check_rows(300, "after a flood");
    }
}

// Bug: a block that wrapped behind a full-screen program is not known again and stays scrambled.
#[test]
fn a_size_changed_under_a_full_screen_program_is_laid_out_at_the_next_prompt() {
    for mut shell in shells() {
        shell.run("sh ./print 0 1 3; sh ./full");
        shell.wait("the full screen", |s| s.view.snapshot().alt_screen);
        shell.resize(61);
        shell.resize(70);
        shell.key(Key::Enter, None);
        shell.wait_done(3);
        shell.wait("the block", |s| s.text().starts_with("[70]"));
        shell.check_block(70, "after the full screen");
        shell.check_rows(3, "after the full screen");
    }
}
