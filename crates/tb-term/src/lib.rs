//! One view: a shell in a pseudo terminal, its grid, scrollback, selection and prompt marks.
//!
//! # Prompt marks
//!
//! Bash, zsh and fish started with no arguments but `-i`, `-l` or `--login` print OSC 133 and OSC 7 marks:
//! a temporary startup file runs the user's own files and then adds them; fish gets them after its own
//! files. Command Prompt started
//! with no arguments, and PowerShell with none but `-NoLogo` or `-NoProfile`, mark their prompt only:
//! Enter at a prompt then stands for the start of a command, until the next prompt. Other shells, and
//! shells that run a script, give no marks unless the user set them up. Without marks
//! [`View::at_empty_prompt`] is false, so `/` always reaches the shell, and [`View::cwd`] is `None`.
//!
//! Any output can hold marks, so they never make a shell look less busy than the system says it is.
//! On Unix the system knows which program is in front of the terminal. On Windows the shell's child
//! processes are looked for, when [`View::is_busy`] or [`View::at_empty_prompt`] needs it. A shell
//! whose programs Windows does not list, such as WSL, is always busy and never at a prompt.

#[cfg(any(windows, target_os = "macos", test))]
mod bundle;
#[cfg(any(windows, test))]
mod children;
mod facts;
mod fish;
mod foreign;
mod input;
mod integration;
mod keep;
mod limit;
mod marks;
mod opening;
mod pty;
mod shell;
mod snapshot;
mod typed;

use std::cell::OnceCell;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{ClipboardType, Config, Osc52, Term, TermMode, viewport_to_point};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Processor};
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::input::{CellSide, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};

pub use crate::facts::ShellFacts;
use crate::keep::Keep;
use crate::limit::{Cleared, Limited};
use crate::marks::{Mark, OscLimit, Phase, Prompt, Scanner};
use crate::opening::Opening;
pub use crate::opening::Space;
use crate::pty::Pty;
pub use crate::shell::ShellKind;
pub use crate::typed::TypedLine;

/// The longest one `poll_events` draws output, so that input stays quick in a flood (NF-scope-05).
const POLL_BUDGET: Duration = Duration::from_millis(8);
/// An exited shell is reported this late at most, though something still writes to its terminal.
const EXIT_PATIENCE: Duration = Duration::from_secs(1);
/// The most rows one scroll event sends to a program.
const MAX_SCROLL_REPORTS: u32 = 64;
/// The longest title that is kept, in bytes.
const TITLE_MAX: usize = 1024;

/// The program a view runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCommand {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Added to the inherited environment.
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
}

impl ShellCommand {
    /// The user's own shell (BR-shell-01). On Windows and macOS the bundled bash, when a whole
    /// bundle is installed with the program (BR-shell-02).
    pub fn system_default() -> Self {
        integration::system_default()
    }

    /// True on Windows without a bundle and without Git for Windows: [`Self::system_default`] is
    /// then the command prompt, which has no Linux commands.
    pub fn system_default_is_command_prompt() -> bool {
        integration::is_command_prompt()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOptions {
    pub command: ShellCommand,
    pub size: GridSize,
    pub scrollback_lines: usize,
}

/// Called from any thread when `View::poll_events` has something.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitStatus {
    pub code: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewEvent {
    /// The snapshot changed. Sent at most once between two polls.
    OutputReady,
    /// `None` restores the default title.
    Title(Option<String>),
    Bell,
    /// The shell reported its folder.
    Cwd(PathBuf),
    /// A program asked to put text on the clipboard.
    CopyToClipboard(String),
    /// Sent once. The view takes no more input.
    Exit(ExitStatus),
    /// What the shell's own files printed before the first prompt has been taken off the screen:
    /// this many rows that are not blank (BH-shell-16). Sent at most once.
    StartupOutputHidden {
        rows: usize,
    },
    /// A full-screen program took the view before the first prompt, named where the system says
    /// (BR-shell-17). Sent at most once.
    StartupTakenOver {
        program: Option<String>,
    },
}

/// Where a mouse event went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseOutcome {
    /// The running program uses the mouse (BR-term-13).
    SentToProgram,
    /// It made, changed or cleared a selection, or scrolled.
    Handled,
    /// Free for the caller, for example to open a menu.
    Ignored,
}

#[derive(Debug, thiserror::Error)]
pub enum TermError {
    #[error("cannot start {}: {reason}", program.display())]
    Spawn { program: PathBuf, reason: String },
    #[error("pseudo terminal: {0}")]
    Pty(String),
    #[error("input or output failed")]
    Io(#[from] io::Error),
    #[error("the shell has exited")]
    Exited,
}

/// What the grid asks for while it reads output.
struct Listener(mpsc::Sender<Event>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

#[derive(Clone, Copy)]
struct Size(GridSize);

impl Size {
    /// The grid needs room for one wide character.
    fn new(size: GridSize) -> Self {
        Self(GridSize::new(
            size.cols.clamp(2, 4096),
            size.rows.clamp(1, 4096),
        ))
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.0.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.0.cols)
    }
}

/// Who gets the mouse until the button is released.
#[derive(Clone, Copy)]
enum Grab {
    Program,
    Selection,
}

/// Events of one poll. Only the newest of each kind matters, so a flood cannot grow the list.
#[derive(Default)]
struct Pending {
    title: Option<Option<String>>,
    bell: bool,
    cwd: bool,
    clipboard: Option<String>,
}

/// One shell and its screen. Dropping it ends the shell.
pub struct View {
    id: ViewId,
    // Declared before `_integration`, so the shell is gone before its startup files are.
    pty: Pty,
    term: Term<Listener>,
    events: Receiver<Event>,
    parser: Processor,
    /// For what templebash writes to the screen itself, so that it cannot land inside a sequence
    /// that `parser` is reading from the program.
    local_parser: Processor,
    scanner: Scanner,
    osc_limit: OscLimit,
    /// The program that was in front when bracketed paste was last turned on.
    paste_owner: Option<u32>,
    prompt: Prompt,
    /// What stood after the cursor when input last went to an empty prompt: empty without a right
    /// prompt.
    right_prompt: String,
    /// The shell does not mark the start of a command, so Enter at a prompt stands for it.
    enter_runs: bool,
    shell: ShellKind,
    facts: OnceCell<ShellFacts>,
    pending: Pending,
    title: Option<String>,
    cwd: Option<PathBuf>,
    grab: Option<Grab>,
    last_motion: Option<CellPos>,
    exit_sent: bool,
    /// Set until something other than templebash changes it.
    opening: Option<Opening>,
    keep: Keep,
    _integration: Option<tempfile::TempDir>,
}

impl View {
    pub fn spawn(id: ViewId, options: ViewOptions, waker: Waker) -> Result<Self, TermError> {
        let size = Size::new(options.size);
        let shell = ShellKind::of(&options.command);
        let mut enter_runs = false;
        let typed_into = keep::interactive_shell(&options.command);
        let (command, integration) = match integration::inject(&options.command) {
            Some((command, dir)) => (command, Some(dir)),
            None => match integration::inject_prompt(&options.command) {
                Some(command) => {
                    enter_runs = true;
                    (command, None)
                }
                None => (options.command, None),
            },
        };
        let marked = enter_runs || integration.is_some();
        let pty = Pty::spawn(&command, size.0, waker)?;
        let (sender, events) = mpsc::channel();
        let config = Config {
            scrolling_history: options.scrollback_lines,
            // Stands for "the program did not choose"; see `snapshot`.
            default_cursor_style: CursorStyle {
                shape: CursorShape::Hidden,
                blinking: false,
            },
            // Programs may set the clipboard and never read it.
            osc52: Osc52::OnlyCopy,
            ..Config::default()
        };
        Ok(Self {
            id,
            pty,
            term: Term::new(config, &size, Listener(sender)),
            events,
            parser: Processor::new(),
            local_parser: Processor::new(),
            scanner: Scanner::default(),
            osc_limit: OscLimit::default(),
            paste_owner: None,
            prompt: Prompt::default(),
            right_prompt: String::new(),
            enter_runs,
            shell,
            facts: OnceCell::new(),
            pending: Pending::default(),
            title: None,
            cwd: None,
            grab: None,
            last_motion: None,
            exit_sent: false,
            opening: None,
            keep: Keep::new(typed_into, marked),
            _integration: integration,
        })
    }

    pub fn id(&self) -> ViewId {
        self.id
    }

    /// Never blocks.
    pub fn poll_events(&mut self) -> Vec<ViewEvent> {
        self.pty.shared.polled();
        let started = Instant::now();
        let mut drew = false;
        let mut drained = false;
        while started.elapsed() < POLL_BUDGET {
            match self.pty.read_output() {
                Some(bytes) => {
                    self.advance(&bytes);
                    drew = true;
                }
                None => {
                    drained = true;
                    break;
                }
            }
        }
        let timeout = self.parser.sync_timeout().sync_timeout();
        if timeout.is_some_and(|at| at <= Instant::now()) {
            let parser = &mut self.parser;
            self.prompt.follow(&mut self.term, |term| {
                parser.stop_sync(&mut Limited::new(term))
            });
            self.handle_events();
            drew = true;
        }
        if let Ok(mut deadline) = self.pty.shared.sync_deadline.lock() {
            *deadline = self.parser.sync_timeout().sync_timeout();
        }
        if drew {
            let cursor = self.cursor_in_history();
            self.prompt.settle(cursor);
        }
        if !drained {
            self.pty.shared.wake();
        }
        if drew {
            self.watch_takeover();
        }
        drew |= self.settle_opening(drew || !drained);

        let mut events = Vec::new();
        if drew {
            events.push(ViewEvent::OutputReady);
        }
        let pending = std::mem::take(&mut self.pending);
        events.extend(pending.title.map(ViewEvent::Title));
        events.extend(pending.bell.then_some(ViewEvent::Bell));
        events.extend(self.cwd.clone().filter(|_| pending.cwd).map(ViewEvent::Cwd));
        events.extend(pending.clipboard.map(ViewEvent::CopyToClipboard));
        events.append(&mut self.keep.events);
        if let Some(&(status, at)) = self.pty.shared.exit.get()
            && !self.exit_sent
            && (drained || at.elapsed() > EXIT_PATIENCE)
        {
            self.exit_sent = true;
            events.push(ViewEvent::Exit(status));
        }
        events
    }

    /// Draws output of the program, within the limits on what the grid keeps.
    fn advance(&mut self, mut bytes: &[u8]) {
        loop {
            let (end, cut) = self.osc_limit.take(bytes);
            let (now, rest) = bytes.split_at(end);
            self.draw(now);
            if !cut {
                break;
            }
            // CAN ends the sequence and the parsers obey what they have of it; the `!` spoils the
            // base64 of a clipboard copy, so that half a text is not copied.
            self.draw(b"!\x18");
            bytes = rest;
        }
        self.handle_events();
    }

    /// Draws `bytes` and notes the marks in them.
    fn draw(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let (read, mark) = self.scanner.next(bytes);
            let read = if read == 0 { bytes.len() } else { read };
            let (now, rest) = bytes.split_at(read);
            let parser = &mut self.parser;
            let mut cleared = Cleared::default();
            self.prompt.follow(&mut self.term, |term| {
                let mut grid = Limited::new(term);
                parser.advance(&mut grid, now);
                cleared = grid.cleared;
            });
            self.screen_cleared(cleared);
            bytes = rest;
            match mark {
                Some(Mark::Cwd(dir)) if self.cwd.as_ref() != Some(&dir) => {
                    self.cwd = Some(dir);
                    self.pending.cwd = true;
                }
                Some(Mark::BracketedPaste) => {
                    self.paste_owner = self.pty.front();
                    // A line editor turns it on. Where Enter stands for the start of a command,
                    // the next prompt has its marks.
                    if !self.enter_runs
                        && self.prompt.phase == Phase::Running
                        && !self.pty.other_program_in_front()
                    {
                        self.prompt.reads_a_line();
                    }
                }
                Some(mark) => {
                    // Unseen when the paste's owner ends: on Windows, and anywhere for a built-in.
                    let owner_unknowable = cfg!(windows) || self.enter_runs;
                    if matches!(mark, Mark::Prompt) && owner_unknowable {
                        self.local_parser
                            .advance(&mut Limited::new(&mut self.term), b"\x1b[?2004l");
                    }
                    if matches!(mark, Mark::Running)
                        && let Some(opening) = &mut self.opening
                    {
                        opening.command_ran(true);
                    }
                    let cursor = self.cursor_in_history();
                    self.prompt.mark(&mark, cursor);
                    self.keep_marked(&mark);
                    if matches!(mark, Mark::Input) {
                        self.prompt_marked();
                    }
                }
                None => {}
            }
        }
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::PtyWrite(text) => self.pty.reply(text),
                Event::ColorRequest(index, reply) => {
                    // Only colours that the program set itself are known here.
                    if let Some(color) = self.term.colors()[index] {
                        self.pty.reply(reply(color));
                    }
                }
                Event::Title(mut title) => {
                    title.truncate(title.floor_char_boundary(TITLE_MAX));
                    self.title = Some(title);
                    self.pending.title = Some(self.title.clone());
                }
                Event::ResetTitle => {
                    self.title = None;
                    self.pending.title = Some(None);
                }
                Event::Bell => self.pending.bell = true,
                Event::ClipboardStore(ClipboardType::Clipboard, text) => {
                    self.pending.clipboard = Some(text);
                }
                _ => {}
            }
        }
    }

    fn cursor_in_history(&self) -> (usize, usize) {
        let grid = self.term.grid();
        let cursor = grid.cursor.point;
        (
            grid.history_size() + usize::try_from(cursor.line.0).unwrap_or(0),
            cursor.column.0,
        )
    }

    /// True once a [`Self::poll_events`] has drawn something to see from the program. What
    /// [`Self::feed_output`] drew does not count.
    pub fn has_program_output(&self) -> bool {
        self.scanner.printed()
    }

    /// The visible screen, with cursor and selection.
    pub fn snapshot(&self) -> GridSnapshot {
        snapshot::take(&self.term)
    }

    /// Input that the user made: the view jumps back to the program and drops the selection.
    fn type_in(&mut self, bytes: Vec<u8>) -> Result<(), TermError> {
        // Enter runs the line, for a shell that gives no marks. A bracketed paste runs nothing.
        let enter = bytes.contains(&b'\r') && !bytes.starts_with(b"\x1b");
        if enter
            && self.has_opening()
            && !(bytes == b"\r" && self.at_empty_prompt())
            && let Some(opening) = &mut self.opening
        {
            opening.command_ran(false);
        }
        // Here nothing after the cursor can be part of the command.
        if self.empty_prompt() {
            self.right_prompt = self.after_cursor().0.trim().to_owned();
        }
        self.pty.write(bytes)?;
        self.prompt.sent();
        if enter {
            self.keep.entered(self.prompt.phase == Phase::Input);
        }
        if enter && self.enter_runs {
            self.prompt.entered();
        }
        self.term.selection = None;
        self.term.scroll_display(Scroll::Bottom);
        Ok(())
    }

    /// Encodes the key for the program, as its terminal modes require.
    pub fn send_key(&mut self, event: &KeyEvent) -> Result<(), TermError> {
        let Some(bytes) = shell::key(self.shell, *self.term.mode(), event) else {
            return Ok(());
        };
        self.type_in(bytes)?;
        if let Some(aside) = shell::reads_aside(self.shell, event) {
            self.prompt.aside = aside;
        }
        Ok(())
    }

    pub fn send_mouse(&mut self, event: &MouseEvent) -> Result<MouseOutcome, TermError> {
        let grid = self.term.grid();
        let last = grid.columns() as u16 - 1;
        let pos = CellPos::new(
            event.pos.col.min(last),
            event.pos.row.min(grid.screen_lines() as u16 - 1),
        );
        // Past the right edge is the far side of the last cell, wherever the pointer is in its own.
        let side = if event.pos.col > last {
            CellSide::Right
        } else {
            event.side
        };
        let event = MouseEvent {
            pos,
            side,
            ..*event
        };
        // Shift keeps the mouse for templebash (BR-term-13).
        let program = self.term.mode().intersects(TermMode::MOUSE_MODE)
            && !event.mods.contains(Modifiers::SHIFT);
        match event.kind {
            MouseKind::Press(button) => {
                if program {
                    self.grab = Some(Grab::Program);
                    self.last_motion = Some(pos);
                    self.report(button_code(button), &event, false)?;
                    return Ok(MouseOutcome::SentToProgram);
                }
                Ok(self.press(button, &event))
            }
            MouseKind::Release(button) => match self.grab.take() {
                Some(Grab::Program) => {
                    self.report(button_code(button), &event, true)?;
                    Ok(MouseOutcome::SentToProgram)
                }
                Some(Grab::Selection) => {
                    self.drag(&event);
                    Ok(MouseOutcome::Handled)
                }
                None => Ok(MouseOutcome::Ignored),
            },
            MouseKind::Move { held } => {
                if held.is_none() {
                    // A release that happened outside the view.
                    self.grab = None;
                }
                match self.grab {
                    Some(Grab::Selection) => {
                        self.drag(&event);
                        Ok(MouseOutcome::Handled)
                    }
                    Some(Grab::Program) => self.motion(held, &event),
                    None if program && held.is_none() => self.motion(held, &event),
                    None => Ok(MouseOutcome::Ignored),
                }
            }
            MouseKind::Scroll { lines } => self.wheel(lines, program, &event),
        }
    }

    /// The program takes the mouse itself: the wheel is its, unless Shift is held (BR-term-13).
    pub fn takes_mouse(&self) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE)
    }

    fn report(&mut self, code: u8, event: &MouseEvent, released: bool) -> Result<(), TermError> {
        let mode = *self.term.mode();
        // The program may have stopped listening since the button went down.
        if mode.intersects(TermMode::MOUSE_MODE)
            && let Some(bytes) = input::mouse(mode, code, event.mods, released, event.pos)
        {
            self.pty.write(bytes)?;
            self.prompt.sent();
        }
        Ok(())
    }

    fn motion(
        &mut self,
        held: Option<MouseButton>,
        event: &MouseEvent,
    ) -> Result<MouseOutcome, TermError> {
        let mode = *self.term.mode();
        let wanted = mode.contains(TermMode::MOUSE_MOTION)
            || (held.is_some() && mode.contains(TermMode::MOUSE_DRAG));
        if !wanted {
            return Ok(MouseOutcome::Ignored);
        }
        if self.last_motion != Some(event.pos) {
            self.last_motion = Some(event.pos);
            let code = held.map_or(input::NO_BUTTON, button_code);
            self.report(input::MOTION + code, event, false)?;
        }
        Ok(MouseOutcome::SentToProgram)
    }

    fn wheel(
        &mut self,
        lines: i32,
        program: bool,
        event: &MouseEvent,
    ) -> Result<MouseOutcome, TermError> {
        if lines == 0 {
            return Ok(MouseOutcome::Ignored);
        }
        let count = lines.unsigned_abs().min(MAX_SCROLL_REPORTS);
        if program {
            let code = if lines > 0 {
                input::WHEEL_UP
            } else {
                input::WHEEL_DOWN
            };
            for _ in 0..count {
                self.report(code, event, false)?;
            }
            return Ok(MouseOutcome::SentToProgram);
        }
        // A full screen program without mouse support, such as `less`, has no history to scroll.
        let arrows = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        if self.term.mode().contains(arrows) && !event.mods.contains(Modifiers::SHIFT) {
            let arrow = if lines > 0 { 'A' } else { 'B' };
            let lead = if self.term.mode().contains(TermMode::APP_CURSOR) {
                'O'
            } else {
                '['
            };
            let bytes = format!("\x1b{lead}{arrow}").repeat(count as usize);
            self.pty.write(bytes.into_bytes())?;
            self.prompt.sent();
            return Ok(MouseOutcome::SentToProgram);
        }
        self.scroll(lines);
        Ok(MouseOutcome::Handled)
    }

    fn press(&mut self, button: MouseButton, event: &MouseEvent) -> MouseOutcome {
        if button != MouseButton::Left {
            return MouseOutcome::Ignored;
        }
        let point = self.point(event.pos);
        let kind = match event.clicks {
            0 | 1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            _ => SelectionType::Lines,
        };
        // A double click on empty space is free for the menu (BH-term-11).
        if kind == SelectionType::Semantic && self.term.grid()[point].c == ' ' {
            self.term.selection = None;
            return MouseOutcome::Ignored;
        }
        self.term.selection = Some(Selection::new(kind, point, side(event.side)));
        self.grab = Some(Grab::Selection);
        MouseOutcome::Handled
    }

    fn drag(&mut self, event: &MouseEvent) {
        let point = self.point(event.pos);
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side(event.side));
        }
    }

    /// The grid cell under a position on the screen.
    fn point(&self, pos: CellPos) -> Point {
        let at = Point::new(usize::from(pos.row), Column(usize::from(pos.col)));
        viewport_to_point(self.term.grid().display_offset(), at)
    }

    /// True for a line break into a program without bracketed paste (BR-term-14).
    pub fn paste_needs_confirmation(&self, text: &str) -> bool {
        !self.bracketed_paste() && input::has_line_break(text)
    }

    /// Bracketed paste is on, and was not left on by a program that is no longer in front, such as
    /// an `ssh` that lost its connection. Windows cannot tell which program turned it on; there a
    /// shell's next prompt mark turns it off.
    fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
            && self
                .paste_owner
                .is_none_or(|owner| self.pty.front() == Some(owner))
    }

    /// Pastes without asking.
    pub fn paste(&mut self, text: &str) -> Result<(), TermError> {
        if text.is_empty() {
            return Ok(());
        }
        self.type_in(input::paste(self.bracketed_paste(), text))
    }

    /// Draws `bytes` on the screen as if the program had written them. The shell does not see them.
    pub fn feed_output(&mut self, bytes: &[u8]) {
        self.local_parser
            .advance(&mut Limited::new(&mut self.term), bytes);
        // Questions in `bytes` get no answer: it would reach the shell as typed input.
        while self.events.try_recv().is_ok() {}
    }

    pub fn resize(&mut self, size: GridSize) -> Result<(), TermError> {
        let size = Size::new(size);
        // Not `at_empty_prompt`: on Windows it lists the processes, and a resize comes often.
        let was_empty =
            self.empty_prompt() && (cfg!(windows) || !self.pty.other_program_in_front());
        let changed = size.0 != self.size();
        if changed {
            self.resize_grid(size);
        }
        // Reflow moves the prompt.
        if was_empty {
            self.prompt.start = self.cursor_in_history();
        }
        self.pty.resize(size.0)
    }

    /// Positive scrolls up, into history.
    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    /// Shows the view from the line `first`, counted from the oldest line kept.
    pub fn scroll_to(&mut self, first: usize) {
        let grid = self.term.grid();
        let offset = grid.history_size().saturating_sub(first);
        // Both are lines of the scrollback, which is far short of `i32::MAX`.
        self.scroll(offset as i32 - grid.display_offset() as i32);
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn selection_text(&self) -> Option<String> {
        let range = self.term.selection.as_ref()?.to_range(&self.term)?;
        let end = range.end;
        let flags = self.term.grid()[end].flags;
        // A wide character that wrapped left this cell empty. A copy that ends on it gets a wrong
        // character from alacritty_terminal, so such a copy ends one cell earlier.
        let text = if flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
            let before = Point::new(end.line, end.column - 1);
            (range.start <= before).then(|| self.term.bounds_to_string(range.start, before))
        } else {
            self.term.selection_to_string()
        };
        text.filter(|s| !s.is_empty())
    }

    pub fn clear_selection(&mut self) {
        self.term.selection = None;
    }

    /// The shell shows a prompt with nothing typed, outside a full screen program (BR-term-10),
    /// and no key has gone to it that may have started a history search.
    ///
    /// On Windows this can list the processes: ask when the user does something, not every frame.
    pub fn at_empty_prompt(&self) -> bool {
        self.empty_prompt() && !self.prompt.aside && !self.pty.other_program_in_front()
    }

    /// What the marks and the screen say about an empty prompt. Any output can forge a mark.
    fn empty_prompt(&self) -> bool {
        let grid = self.term.grid();
        let cursor = &grid.cursor;
        // A right prompt is far from the cursor; typed text starts at it.
        let blank = cursor.input_needs_wrap
            || (cursor.point.column.0..grid.columns())
                .take(2)
                .all(|col| grid[cursor.point.line][Column(col)].c == ' ');
        self.prompt.phase == Phase::Input
            && !self.prompt.unanswered
            && self.pty.shared.exit.get().is_none()
            && !self.term.mode().contains(TermMode::ALT_SCREEN)
            && self.prompt.start == self.cursor_in_history()
            && blank
    }

    /// A program other than the shell is running (BR-term-07).
    ///
    /// On Windows this can list the processes: ask when the user does something, not every frame.
    pub fn is_busy(&self) -> bool {
        self.pty.shared.exit.get().is_none()
            && (self.prompt.phase == Phase::Running
                || self.term.mode().contains(TermMode::ALT_SCREEN)
                || self.pty.other_program_in_front())
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }

    pub fn exit_status(&self) -> Option<ExitStatus> {
        self.pty.shared.exit.get().map(|&(status, _)| status)
    }
}

fn button_code(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    }
}

fn side(side: CellSide) -> Side {
    match side {
        CellSide::Left => Side::Left,
        CellSide::Right => Side::Right,
    }
}
