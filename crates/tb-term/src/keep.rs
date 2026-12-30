//! The block a view opens with stays through `clear` and Ctrl+L (BH-term-16). What the shell's own
//! files print before the first prompt is taken off the screen there (BH-shell-16), and a
//! full-screen program of theirs is named (BR-shell-17).

use std::path::Path;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::TermMode;

use crate::limit::Cleared;
use crate::marks::{Mark, Phase};
use crate::{ShellCommand, View, ViewEvent};

/// Fewer rows than this are often errors of the shell's files, and stay.
const BANNER: usize = 4;

pub(crate) struct Keep {
    clear_keeps: bool,
    hide_banner: bool,
    /// The name of the shell, when the view runs one to type into.
    shell: Option<String>,
    /// The shell has been told to mark its prompts.
    marked: bool,
    /// The first command line has started.
    started: bool,
    /// The row, from the top of the scrollback, where the newest prompt starts.
    prompt_top: Option<usize>,
    /// Enter was sent since the command line started.
    entered: bool,
    /// What has been cleared since the last command ran.
    cleared: Cleared,
    /// The screen was cleared under a command line that was being edited, as Ctrl+L does.
    redrawn: bool,
    /// Nothing was on the screen when the newest prompt started.
    bare: bool,
    /// The system is macOS, whose `clear` may leave the scrollback.
    macos: bool,
    taken_over: bool,
    pub(crate) events: Vec<ViewEvent>,
}

impl Keep {
    pub(crate) fn new(shell: Option<String>, marked: bool) -> Self {
        Self {
            clear_keeps: true,
            hide_banner: true,
            shell,
            marked,
            started: false,
            prompt_top: None,
            entered: false,
            cleared: Cleared::default(),
            redrawn: false,
            bare: false,
            macos: cfg!(target_os = "macos"),
            taken_over: false,
            events: Vec::new(),
        }
    }

    /// `editing` says that Enter went to a command line, not to a program that reads.
    pub(crate) fn entered(&mut self, editing: bool) {
        self.entered = true;
        if editing {
            self.forget_clears();
        }
    }

    /// A clear before a command is not that command's. Before the first prompt all of them count.
    fn forget_clears(&mut self) {
        if self.started {
            self.cleared = Cleared::default();
            self.redrawn = false;
        }
    }
}

/// How many rows from the top of the scrollback the block takes the place of after a clear, with
/// `history` rows there. `None` leaves the screen as it is. `bare` says that nothing had been drawn
/// when the next prompt started.
fn replaced(
    macos: bool,
    cleared: Cleared,
    redrawn: bool,
    bare: bool,
    history: usize,
) -> Option<usize> {
    // Ctrl+L leaves nothing in the scrollback.
    if redrawn {
        return Some(history);
    }
    if !cleared.screen {
        return None;
    }
    // What `clear` has left there now is new.
    if cleared.history {
        return Some(0);
    }
    // A program that draws leaves something. What is left is a `clear` that keeps the scrollback:
    // macOS may have no other, and `clear -x` asks for it. A copy of the block may be up there.
    match (bare, macos) {
        (true, true) => Some(history),
        (true, false) if history == 0 => Some(0),
        _ => None,
    }
}

/// The name of the program, when it is a shell that will read what is typed.
pub(crate) fn interactive_shell(command: &ShellCommand) -> Option<String> {
    let interactive = |a: &std::ffi::OsString| a == "-i" || a == "-l" || a == "--login";
    command
        .args
        .iter()
        .all(interactive)
        .then(|| file_name(&command.program))
        .flatten()
}

fn file_name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().into_owned())
}

/// The last child that the process started and that still runs.
fn newest_child(pid: u32) -> Option<u32> {
    let children = std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).ok()?;
    children.split_whitespace().next_back()?.parse().ok()
}

/// Only Linux says it without running another program.
fn process_name(pid: u32) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    // A program may add to its name, as `tmux: client` does.
    let name = name.split(':').next()?.trim();
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    (!name.is_empty()).then_some(name)
}

impl View {
    /// Whether `clear` and Ctrl+L keep the block the view opened with, or leave a blank screen
    /// (BH-term-16). On at first. Never on Windows: ConPTY places the cursor by row number.
    pub fn set_clear_keeps_opening(&mut self, keep: bool) {
        self.keep.clear_keeps = keep;
    }

    /// Whether what the shell's files print before the first prompt is taken off the screen
    /// (BH-shell-16). On at first. Never on Windows.
    pub fn set_hide_startup_output(&mut self, hide: bool) {
        self.keep.hide_banner = hide;
    }

    /// Call after output has been drawn, before the mark that ends it is noted.
    pub(crate) fn screen_cleared(&mut self, cleared: Cleared) {
        if !cleared.screen && !cleared.history {
            return;
        }
        let editing = cleared.screen
            && self.prompt.phase == Phase::Input
            && !self.keep.entered
            && !self.pty.other_program_in_front();
        let keep = &mut self.keep;
        keep.redrawn |= editing;
        keep.cleared.screen |= cleared.screen;
        keep.cleared.history |= cleared.history;
        keep.prompt_top = None;
        keep.bare = false;
    }

    fn nothing_on_screen(&self) -> bool {
        let grid = self.term.grid();
        let cursor = grid.cursor.point;
        cursor.line.0 == 0
            && cursor.column.0 == 0
            && (0..grid.screen_lines() as i32).all(|line| grid[Line(line)].is_clear())
    }

    pub(crate) fn keep_marked(&mut self, mark: &Mark) {
        match mark {
            Mark::Prompt => {
                self.keep.prompt_top = Some(self.cursor_in_history().0);
                self.keep.bare = self.nothing_on_screen();
            }
            Mark::Running => self.keep.forget_clears(),
            Mark::Input => self.command_line_started(),
            _ => {}
        }
    }

    /// The only place where rows are moved for a clear: the shell has drawn its prompt, and from
    /// here on it moves only relative to its cursor.
    fn command_line_started(&mut self) {
        let cursor = self.cursor_in_history().0;
        let history = self.term.grid().history_size();
        let keep = &mut self.keep;
        let first = !std::mem::replace(&mut keep.started, true);
        keep.entered = false;
        let cleared = std::mem::take(&mut keep.cleared);
        let redrawn = std::mem::take(&mut keep.redrawn);
        let bare = std::mem::take(&mut keep.bare);
        let macos = keep.macos;
        let top = keep.prompt_top.take().filter(|&top| top <= cursor);
        // A shell that draws its prompt again marks no start: the screen was just cleared.
        let alone = if first { cursor } else { history };
        let prompt = cursor.saturating_sub(top.unwrap_or(alone)) + 1;

        if first {
            self.take_banner_off(cleared.screen, top.unwrap_or(cursor), prompt);
        } else if keep.clear_keeps
            && let Some(over) = replaced(macos, cleared, redrawn, bare, history)
        {
            self.lay_again(over, prompt, true);
        }
    }

    /// `top` is the first row of the first prompt; `cleared`, that the shell's files cleared the
    /// screen, which takes the block away.
    fn take_banner_off(&mut self, cleared: bool, top: usize, prompt: usize) {
        if !self.keep.hide_banner {
            return;
        }
        let block = self.opens_with_block();
        let history = self.term.grid().history_size();
        let from = if cleared {
            history
        } else if block {
            let Some(rows) = self.standing_block() else {
                return;
            };
            rows
        } else {
            0
        };
        let grid = self.term.grid();
        let printed = (from..top)
            .filter(|&row| !grid[Line(row as i32 - history as i32)].is_clear())
            .count();
        let banner = printed >= BANNER;
        let done = if block {
            let over = match (banner, cleared) {
                (true, _) => top,
                (false, true) => history,
                (false, false) => return,
            };
            self.lay_again(over, prompt, false)
        } else {
            banner && self.remove_top(top)
        };
        if done && banner {
            let hidden = ViewEvent::StartupOutputHidden { rows: printed };
            self.keep.events.push(hidden);
        }
    }

    /// Call after a poll has drawn.
    pub(crate) fn watch_takeover(&mut self) {
        let keep = &self.keep;
        // Without marks, what the user has started looks like what the files started.
        if keep.started
            || keep.taken_over
            || (!keep.marked && keep.entered)
            || !self.term.mode().contains(TermMode::ALT_SCREEN)
        {
            return;
        }
        let Some(shell) = &keep.shell else {
            return;
        };
        let mut front = self.pty.front();
        // Bash runs its files without job control: what they start stays in the shell's group.
        let shares = !self.pty.other_program_in_front();
        if shares {
            front = front.map(|shell| newest_child(shell).unwrap_or(shell));
        }
        // With no child, the shell's own name says only that nothing took its place.
        let program = front
            .and_then(process_name)
            .filter(|name| !(shares && name == shell));
        self.keep.taken_over = true;
        self.keep
            .events
            .push(ViewEvent::StartupTakenOver { program });
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    use tb_core::geom::GridSize;
    use tb_core::id::ViewId;

    use super::*;
    use crate::ViewOptions;

    const TOP: &str = "[start]\n\n$";

    /// A shell with a start screen, and scripts that print what some `clear`s print.
    fn shell(program: &Path, home: &Path, macos: bool) -> View {
        for rc in [".bashrc", ".zshrc"] {
            fs::write(home.join(rc), "PS1='$ '\n").unwrap();
        }
        let scripts = [
            ("two", "printf '\\033[H\\033[2J'"),
            ("end", "printf '\\033[H\\033[J'"),
            ("drawn", "printf '\\033[H\\033[2J'; echo drawn"),
        ];
        for (name, script) in scripts {
            fs::write(home.join(name), script).unwrap();
        }
        let env = ["HOME", "ZDOTDIR"].map(|key| (key.into(), home.into()));
        let options = ViewOptions {
            command: ShellCommand {
                program: program.to_owned(),
                args: Vec::new(),
                env: env.into(),
                cwd: Some(home.into()),
            },
            size: GridSize::new(80, 20),
            scrollback_lines: 1000,
        };
        let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
        view.open_with(|_| b"[start]\r\n\r\n".to_vec());
        view.keep.macos = macos;
        view
    }

    /// Everything from the top of the scrollback, without the blank end.
    fn text(view: &View) -> String {
        let grid = view.term.grid();
        let rows = -(grid.history_size() as i32)..grid.screen_lines() as i32;
        let rows: Vec<String> = rows
            .map(|line| {
                let row: String = (&grid[Line(line)]).into_iter().map(|c| c.c).collect();
                row.trim_end().to_owned()
            })
            .collect();
        rows.join("\n").trim_end().to_owned()
    }

    /// Types `line` and waits for the prompt after it.
    #[track_caller]
    fn run(view: &mut View, line: &str) -> String {
        if !line.is_empty() {
            view.paste(line).unwrap();
            view.type_in(b"\r".to_vec()).unwrap();
        }
        let end = Instant::now() + Duration::from_secs(30);
        let ran = format!("$ {line}");
        loop {
            view.poll_events();
            let seen = text(view);
            // The command line is gone when the screen was cleared.
            if view.at_empty_prompt() && (line.is_empty() || !seen.ends_with(&ran)) {
                thread::sleep(Duration::from_millis(50));
                view.poll_events();
                return text(view);
            }
            assert!(Instant::now() < end, "no prompt after {line}:\n{seen}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn shells() -> impl Iterator<Item = &'static Path> {
        // The bash of macOS is too old to say when a command starts.
        let bash = (!cfg!(target_os = "macos")).then_some("/bin/bash");
        let zsh = ["/bin/zsh", "/usr/bin/zsh"].into_iter();
        let zsh = zsh.map(Path::new).find(|p| p.is_file());
        bash.map(Path::new).into_iter().chain(zsh)
    }

    // Bug: a `clear` that sends no erase of the scrollback leaves a blank screen on macOS, or a
    // program that draws after it gets the start screen over its picture.
    #[test]
    fn on_macos_a_clear_that_leaves_the_scrollback_is_a_clear() {
        for program in shells() {
            let home = tempfile::tempdir().unwrap();
            let mut view = shell(program, home.path(), true);
            run(&mut view, "");
            for clear in ["sh two", "sh end"] {
                run(&mut view, "seq 100");
                assert_eq!(run(&mut view, clear), TOP, "{program:?} {clear}");
            }
            run(&mut view, "seq 100");
            let seen = run(&mut view, "sh drawn");
            assert!(seen.contains("\n100\n"), "{program:?}:\n{seen}");
            assert!(seen.ends_with("drawn\n$"), "{program:?}:\n{seen}");
            assert_eq!(seen.matches("[start]").count(), 1, "{program:?}:\n{seen}");
        }
    }

    // Bugs: `clear -x` loses the scrollback or stacks a second start screen; the only start screen,
    // wiped where it stood, stays away.
    #[test]
    fn elsewhere_the_scrollback_of_such_a_clear_stays() {
        for program in shells() {
            let home = tempfile::tempdir().unwrap();
            let mut view = shell(program, home.path(), false);
            run(&mut view, "");
            assert_eq!(run(&mut view, "sh end"), TOP, "{program:?}");
            run(&mut view, "seq 100");
            let seen = run(&mut view, "sh two");
            assert!(seen.contains("\n100\n"), "{program:?}:\n{seen}");
            assert_eq!(seen.matches("[start]").count(), 1, "{program:?}:\n{seen}");
        }
    }
}
