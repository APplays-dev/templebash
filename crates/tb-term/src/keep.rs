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
    }

    pub(crate) fn keep_marked(&mut self, mark: &Mark) {
        match mark {
            Mark::Prompt => self.keep.prompt_top = Some(self.cursor_in_history().0),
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
        let top = keep.prompt_top.take().filter(|&top| top <= cursor);
        // A shell that draws its prompt again marks no start: the screen was just cleared.
        let alone = if first { cursor } else { history };
        let prompt = cursor.saturating_sub(top.unwrap_or(alone)) + 1;

        if first {
            self.take_banner_off(cleared.screen, top.unwrap_or(cursor), prompt);
        } else if keep.clear_keeps && (redrawn || cleared.screen && cleared.history) {
            // Ctrl+L leaves nothing in the scrollback. After `clear` what is there now is new.
            let over = if redrawn { history } else { 0 };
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
