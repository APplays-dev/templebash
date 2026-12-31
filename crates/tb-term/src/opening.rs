//! The block a view opens with, such as a start screen. The terminal draws it and the shell never
//! sees it. It is composed again for each new size, above the lines that the shell and programs
//! wrote, which are moved as whole rows and never written again (BR-start-16).
//!
//! It takes as many rows as it needs only where nothing on the screen is placed by row number: before
//! the first command, and at the prompt of a shell that marks its commands. Elsewhere it is *held*: it
//! keeps the rows it has, so that every row below stays at its number.

use std::time::{Duration, Instant};

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Grid, Row, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte;
use alacritty_terminal::vte::ansi::{Color, Processor};
use tb_core::color::Rgb;
use tb_core::geom::GridSize;

use crate::limit::Limited;
use crate::marks::Phase;
use crate::{Size, View};

/// How long the size and the shell's output must be still before the block is composed again without
/// a new size.
const SETTLE: Duration = Duration::from_millis(200);
/// Set on the first cell of each row of the block. It is not drawn or copied, it stays through
/// reflow, and whatever the shell writes over the row removes it.
const TAG: &str = "templebash:opening";
/// The most rows of a block that are kept while it is composed.
const TALLEST: usize = 4096;

/// What a block is composed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// The size of the view.
    pub size: GridSize,
    /// The most rows that the block may take.
    pub rows: u16,
}

impl From<GridSize> for Space {
    /// The whole view but the row of the prompt.
    fn from(size: GridSize) -> Self {
        Self {
            size,
            rows: size.rows.saturating_sub(1),
        }
    }
}

type Compose = Box<dyn FnMut(Space) -> Vec<u8> + Send>;

pub(crate) struct Opening {
    compose: Compose,
    /// The lines of the block as last drawn. Another text in their place is not ours.
    drawn: Vec<String>,
    /// What it was last composed for.
    space: Space,
    /// Colours that [`View::recolor_opening`] has changed since it was composed.
    recolored: Vec<(Rgb, Rgb)>,
    /// `compose` gives another block than the one on show, which could not be replaced yet.
    waiting: bool,
    /// A command has run.
    ran: bool,
    /// The shell marks the start of its commands, so that a marked prompt means that none runs.
    marks_commands: bool,
    /// The size changed and the block may not have its final form yet: compose it once more after
    /// the shell's next prompt.
    owed: bool,
    /// When to compose it once more.
    due: Option<Instant>,
    /// Something has written into the block or cut it: it is left as it is, until a clear.
    lost: bool,
}

impl Opening {
    /// A command runs; `marked` says that the shell told so.
    pub(crate) fn command_ran(&mut self, marked: bool) {
        self.ran = true;
        self.marks_commands |= marked;
    }
}

impl View {
    /// Draws the block that `compose` gives for the size of the view, as lines that each end with a
    /// line break. Call it before the first [`Self::poll_events`].
    ///
    /// Not composed again on Windows: ConPTY places the cursor by row number, so rows must not
    /// move under it. [`Self::recolor_opening`] still works there.
    pub fn open_with(&mut self, compose: impl FnMut(Space) -> Vec<u8> + Send + 'static) {
        let mut compose: Compose = Box::new(compose);
        let space = self.size().into();
        let bytes = compose(space);
        self.feed_output(&bytes);
        let grid = self.term.grid_mut();
        let top = -(grid.history_size() as i32);
        for line in top..grid.cursor.point.line.0 {
            tag(&mut grid[Line(line)]);
        }
        let rows = block_rows(grid);
        self.opening = Some(Opening {
            compose,
            drawn: block_text(grid, rows),
            space,
            recolored: Vec::new(),
            waiting: false,
            ran: false,
            marks_commands: false,
            owed: false,
            due: None,
            lost: false,
        });
    }

    /// Gives the fixed colours of the opening block others: each `(from, to)`. Where it stands,
    /// until a command has run; a block composed again, such as after a clear, has them too.
    pub fn recolor_opening(&mut self, colors: &[(Rgb, Rgb)]) {
        if self.has_opening() {
            self.paint_opening(colors);
        }
        if let Some(opening) = &mut self.opening {
            // The block's own colours stay the ones it is composed in.
            for (_, now) in &mut opening.recolored {
                if let Some(&(_, to)) = colors.iter().find(|(from, _)| from == now) {
                    *now = to;
                }
            }
            for &(from, to) in colors {
                if !opening.recolored.iter().any(|(own, _)| *own == from) {
                    opening.recolored.push((from, to));
                }
            }
        }
    }

    fn paint_opening(&mut self, colors: &[(Rgb, Rgb)]) {
        let grid = self.term.grid_mut();
        let mut inside = false;
        let mut wrapped = false;
        for line in -(grid.history_size() as i32)..grid.screen_lines() as i32 {
            let row = &mut grid[Line(line)];
            inside = tagged(row) || (inside && wrapped);
            wrapped = wraps(row);
            if !inside {
                continue;
            }
            for col in 0..grid.columns() {
                recolor(&mut grid[Line(line)][Column(col)], colors);
            }
        }
    }

    /// Composes the block again for the space it has and puts what changed where it stands: the
    /// next frame of moving art. No row moves and the cursor stays, so a running program, ConPTY and
    /// the line being typed are not touched; a selection stays too.
    ///
    /// `None` when there is no whole block in sight to play. Else whether anything changed.
    pub fn play_opening(&mut self) -> Option<bool> {
        let opening = self.opening.as_mut().filter(|o| !o.lost && !o.waiting)?;
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        let grid = self.term.grid_mut();
        let rows = opening.drawn.len();
        let columns = usize::from(opening.space.size.cols);
        let first_in_sight = grid.history_size() - grid.display_offset();
        // Rows that reflow wrapped are more than were drawn.
        if rows <= first_in_sight
            || grid.columns() < columns
            || block_rows(grid) != rows
            || block_text(grid, rows) != opening.drawn
        {
            return None;
        }
        let block = render(&(opening.compose)(opening.space), opening.space.size);
        if block.len() > rows {
            return Some(false);
        }
        let blank = Row::new(columns);
        let mut changed = false;
        let top = -(grid.history_size() as i32);
        for (at, line) in (top..).take(rows).enumerate() {
            let new = block.get(at).unwrap_or(&blank);
            for col in (0..columns).map(Column) {
                let mut cell = new[col].clone();
                recolor(&mut cell, &opening.recolored);
                let old = &mut grid[Line(line)][col];
                if col.0 == 0 {
                    cell.set_hyperlink(old.hyperlink());
                }
                if *old != cell {
                    *old = cell;
                    changed = true;
                }
            }
        }
        if changed {
            opening.drawn = block_text(grid, rows);
        }
        Some(changed)
    }

    /// True while no command has run since the view opened with its block or put it back after a
    /// clear, and the block is whole.
    pub fn has_opening(&self) -> bool {
        self.opening.as_ref().is_some_and(|o| !o.ran && !o.lost)
    }

    /// Draws another block in place of the one the view opened with: at once, by the rules of a new
    /// size once a command has run. One that is out of view is not touched, and a clear that puts
    /// it back draws the new one. Nothing is touched, a selection neither, when it looks like the one
    /// on show. Never on Windows.
    pub fn reopen_with(&mut self, compose: impl FnMut(Space) -> Vec<u8> + Send + 'static) {
        if cfg!(windows) {
            return;
        }
        let Some(opening) = &mut self.opening else {
            return;
        };
        opening.compose = Box::new(compose);
        opening.recolored.clear();
        opening.waiting = true;
        if let Some(rows) = self.find_opening() {
            self.lay_opening(rows, Reason::Reopened);
        } else if let Some(opening) = &mut self.opening {
            opening.owed = true;
        }
    }

    pub(crate) fn size(&self) -> GridSize {
        let grid = self.term.grid();
        GridSize::new(grid.columns() as u16, grid.screen_lines() as u16)
    }

    /// Changes the size of the grid, and the block with it. The shell must not have heard of the
    /// new size yet.
    pub(crate) fn resize_grid(&mut self, size: Size) {
        // Blank rows do not reflow, so what the shell wrote reflows as if the block were not there.
        let found = self.find_opening();
        if let Some(rows) = found {
            blank(self.term.grid_mut(), rows);
        }
        let history = self.term.grid().history_size();
        self.term.resize(size);
        if cfg!(windows) || self.opening.as_ref().is_none_or(|o| o.lost) {
            return;
        }
        self.undo_scroll(history);
        // Rows that the scrollback limit cut are gone from the count.
        let found = match found {
            Some(_) => Some(block_rows(self.term.grid())),
            // The new size may have brought it back into view.
            None => self.find_opening(),
        };
        if let Some(opening) = &mut self.opening {
            opening.owed = true;
        }
        if let Some(rows) = found {
            self.lay_opening(rows, Reason::Resized);
        }
        if self.has_opening() {
            self.settle_later();
        }
    }

    /// Lines that wrap in a narrower view scroll the screen up, even when there are blank rows below
    /// the output. Takes those rows back from the scrollback, down to the `history` rows of before.
    fn undo_scroll(&mut self, history: usize) {
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            return;
        }
        let grid = self.term.grid();
        let (cols, lines) = (grid.columns(), grid.screen_lines());
        let cursor = grid.cursor.point.line.0;
        let blank = (cursor + 1..lines as i32)
            .rev()
            .take_while(|&line| grid[Line(line)].is_clear())
            .count();
        let back = blank.min(grid.history_size().saturating_sub(history));
        // More lines come from the scrollback, and fewer lines cut the blank ones at the bottom.
        let size = |lines: usize| Size::new(GridSize::new(cols as u16, lines as u16));
        self.term.resize(size(lines + back));
        self.term.resize(size(lines));
    }

    /// Call when the shell has marked a prompt. After a size change that can be the shell drawing
    /// its prompt again, later than the block was composed, or the end of a program that held it.
    pub(crate) fn prompt_marked(&mut self) {
        if self.opening.as_ref().is_some_and(|o| o.owed) {
            self.settle_later();
        }
    }

    fn settle_later(&mut self) {
        if let Some(opening) = &mut self.opening {
            opening.due = Some(Instant::now() + SETTLE);
            if let Ok(mut deadline) = self.pty.shared.settle_deadline.lock() {
                *deadline = opening.due;
            }
        }
    }

    /// Call at the end of a poll; `drew` says that the shell is still writing. True when the block
    /// was drawn again.
    pub(crate) fn settle_opening(&mut self, drew: bool) -> bool {
        // A shell that does not mark its prompts never says that a full-screen program is over.
        let unmarked = |o: &Opening| o.waiting && !o.marks_commands;
        if drew
            && self.opening.as_ref().is_some_and(unmarked)
            && !self.term.mode().contains(TermMode::ALT_SCREEN)
        {
            self.settle_later();
            return false;
        }
        let Some(due) = self.opening.as_ref().and_then(|o| o.due) else {
            return false;
        };
        if drew {
            self.settle_later();
        } else if due <= Instant::now() {
            if let Some(opening) = &mut self.opening {
                opening.due = None;
            }
            return match self.find_opening() {
                Some(rows) => self.lay_opening(rows, Reason::Settled),
                None => false,
            };
        } else if let Ok(mut deadline) = self.pty.shared.settle_deadline.lock() {
            *deadline = Some(due);
        }
        false
    }

    /// How many rows the block takes, from the top of the scrollback. `None` when it must stay as it
    /// is for now. A block that something has written into or cut is given up for good.
    fn find_opening(&mut self) -> Option<usize> {
        // The other screen hides the grid that has the block.
        if cfg!(windows) || self.term.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        let opening = self.opening.as_mut().filter(|o| !o.lost)?;
        let grid = self.term.grid();
        let rows = block_rows(grid);
        // With no rows there is no telling whether a command has cleared the screen since.
        if block_text(grid, rows) != opening.drawn || (opening.ran && rows == 0) {
            opening.lost = true;
            return None;
        }
        let history = grid.history_size();
        let on_screen = rows > history || (rows == 0 && history == 0);
        (on_screen && self.cursor_in_history().0 >= rows).then_some(rows)
    }

    /// True when the view opened with a block that shows something.
    pub(crate) fn opens_with_block(&self) -> bool {
        self.opening.as_ref().is_some_and(|o| !o.drawn.is_empty())
    }

    /// How many rows the block takes, when it stands whole at the top of the scrollback.
    pub(crate) fn standing_block(&self) -> Option<usize> {
        let opening = self.opening.as_ref().filter(|o| !o.lost)?;
        let grid = self.term.grid();
        let rows = block_rows(grid);
        (block_text(grid, rows) == opening.drawn).then_some(rows)
    }

    /// Takes the first `rows` rows of the scrollback and screen away and moves the rest up: what
    /// [`Self::lay_again`] does for a view without a block.
    pub(crate) fn remove_top(&mut self, rows: usize) -> bool {
        if cfg!(windows) || self.term.mode().contains(TermMode::ALT_SCREEN) {
            return false;
        }
        self.replace_top(rows, Vec::new(), false);
        self.term.selection = None;
        true
    }

    /// Composes the block afresh and puts it in place of the first `over` rows of the scrollback
    /// and screen, to stand above a prompt of `prompt` rows. False when nothing changed: on
    /// Windows, without a block, or, with `must_fit`, when the view is too low for both.
    pub(crate) fn lay_again(&mut self, over: usize, prompt: usize, must_fit: bool) -> bool {
        if cfg!(windows) || self.term.mode().contains(TermMode::ALT_SCREEN) {
            return false;
        }
        let size = self.size();
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let mut space = Space::from(size);
        let below = u16::try_from(prompt).unwrap_or(u16::MAX);
        space.rows = space.rows.min(size.rows.saturating_sub(below));
        let mut block = render(&(opening.compose)(space), size);
        if block.is_empty() || (must_fit && block.len() + prompt > usize::from(size.rows)) {
            return false;
        }
        recolor_rows(&mut block, &opening.recolored);
        block.iter_mut().for_each(tag);
        self.replace_top(over, block, false);
        let grid = self.term.grid();
        let drawn = block_text(grid, block_rows(grid));
        if let Some(opening) = &mut self.opening {
            opening.drawn = drawn;
            opening.space = space;
            opening.waiting = false;
            opening.ran = false;
            opening.lost = false;
            opening.owed = false;
            opening.due = None;
        }
        self.term.selection = None;
        true
    }

    /// Composes the block again in place of its `rows` rows. True when that changed the screen.
    fn lay_opening(&mut self, rows: usize, reason: Reason) -> bool {
        let busy = self.pty.other_program_in_front();
        let at_prompt = self.prompt.phase == Phase::Input;
        let size = self.size();
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let free = !busy && (!opening.ran || (opening.marks_commands && at_prompt));
        let mut space = Space::from(size);
        if !free {
            space.rows = space.rows.min(rows.try_into().unwrap_or(u16::MAX));
        }
        let mut block = render(&(opening.compose)(space), size);
        // One row stays, so that the block can come back when there is room for it again.
        if free && block.is_empty() && rows > 0 && (reason != Reason::Reopened || opening.ran) {
            block.push(Row::new(usize::from(size.cols)));
        }
        if !free {
            block.resize_with(rows, || Row::new(usize::from(size.cols)));
        }
        recolor_rows(&mut block, &opening.recolored);
        block.iter_mut().for_each(tag);
        let text: Vec<String> = block.iter().map(row_text).collect();
        opening.waiting = false;
        if free && opening.ran {
            opening.owed = false;
        }
        opening.drawn = text;
        opening.space = space;
        if reason == Reason::Reopened {
            // Held to the rows it has, it may lack some of its own.
            opening.owed |= !free;
        }
        // A settled block that is free and has no command under it is laid again all the same:
        // that drops the stale copies of the prompt.
        let may_stay = match reason {
            Reason::Resized => false,
            Reason::Settled => opening.ran || !free,
            Reason::Reopened => true,
        };
        if may_stay && stands(self.term.grid(), rows, &block) {
            return false;
        }
        let drop_copies = reason == Reason::Settled && !opening.ran;

        if free {
            self.replace_top(rows, block, drop_copies);
        } else {
            let grid = self.term.grid_mut();
            let top = -(grid.history_size() as i32);
            for (line, row) in (top..).zip(block) {
                grid[Line(line)] = row;
            }
        }
        self.term.selection = None;
        true
    }

    /// Puts `block` in place of the first `rows` rows. Every row below is moved as it is, with the
    /// cursors and the start of the prompt; what no longer fits goes up into the scrollback. The
    /// shell moves only relative to its cursor, so it does not notice.
    fn replace_top(&mut self, rows: usize, block: Vec<Row<Cell>>, drop_copies: bool) {
        let cursor = self.cursor_in_history().0;
        let grid = self.term.grid_mut();
        let (columns, lines) = (grid.columns(), grid.screen_lines());
        let history = grid.history_size();
        let offset = grid.display_offset();
        let at = |row: usize, history: usize| Line(row as i32 - history as i32);
        let last = (cursor..history + lines)
            .rev()
            .find(|&row| !grid[at(row, history)].is_clear())
            .unwrap_or(cursor);

        let pen = std::mem::take(&mut grid.cursor.template);
        let mut rest: Vec<Row<Cell>> = (rows..=last)
            .map(|row| std::mem::replace(&mut grid[at(row, history)], Row::new(columns)))
            .collect();
        let mut dropped = 0;
        if drop_copies && let Some(prompt) = self.prompt.start.0.checked_sub(rows) {
            dropped = drop_stale(&mut rest, prompt);
        }
        grid.clear_history();
        grid.reset_region(..);

        let taken = block.len();
        let above = (taken + rest.len()).saturating_sub(lines);
        let mut left = above;
        while left > 0 {
            let step = left.min(lines);
            grid.scroll_up(&(Line(0)..at(lines, 0)), step);
            left -= step;
        }
        // At the scrollback limit the first rows are lost. They are the block's: the rows below it
        // were within the limit before.
        let kept = grid.history_size();
        let cut = above - kept;
        for (row, content) in block.into_iter().chain(rest).skip(cut).enumerate() {
            grid[at(row, kept)] = content;
        }

        let moved = |row: usize| (row + taken).saturating_sub(rows + dropped + cut);
        grid.cursor.point.line = at(moved(cursor), kept);
        grid.cursor.template = pen;
        let saved = history as i32 + grid.saved_cursor.point.line.0;
        if let Ok(saved) = usize::try_from(saved)
            && saved >= rows
        {
            let line = at(moved(saved), kept).0;
            grid.saved_cursor.point.line = Line(line.clamp(0, lines as i32 - 1));
        }
        grid.scroll_display(Scroll::Delta(offset as i32));
        self.prompt.start.0 = moved(self.prompt.start.0);
    }
}

/// Why the block is composed again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    Resized,
    /// The shell has gone quiet after a new size.
    Settled,
    /// It is another block.
    Reopened,
}

/// `bytes` as rows of a view of that size. Drawn on a screen of its own: a running program may have
/// left the view's in any mode.
fn render(bytes: &[u8], size: GridSize) -> Vec<Row<Cell>> {
    let config = Config {
        scrolling_history: TALLEST,
        ..Config::default()
    };
    let mut term = Term::new(config, &Size::new(size), VoidListener);
    Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut Limited::new(&mut term), bytes);
    let grid = term.grid();
    (-(grid.history_size() as i32)..grid.cursor.point.line.0)
        .map(|line| grid[Line(line)].clone())
        .collect()
}

fn recolor_rows(rows: &mut [Row<Cell>], colors: &[(Rgb, Rgb)]) {
    for cell in rows.iter_mut().flat_map(|row| row.into_iter()) {
        recolor(cell, colors);
    }
}

/// Gives a cell in a fixed colour another one: each `(from, to)`.
fn recolor(cell: &mut Cell, colors: &[(Rgb, Rgb)]) {
    let Color::Spec(spec) = cell.fg else {
        return;
    };
    let was = Rgb {
        r: spec.r,
        g: spec.g,
        b: spec.b,
    };
    if let Some(&(_, to)) = colors.iter().find(|(from, _)| *from == was) {
        cell.fg = Color::Spec(vte::ansi::Rgb {
            r: to.r,
            g: to.g,
            b: to.b,
        });
    }
}

/// Empties the first `rows` rows and leaves their tags.
fn blank(grid: &mut Grid<Cell>, rows: usize) {
    let columns = grid.columns();
    let top = -(grid.history_size() as i32);
    for line in (top..).take(rows) {
        let mut row = Row::new(columns);
        tag(&mut row);
        grid[Line(line)] = row;
    }
}

/// How many rows from the top of the scrollback are the block's.
fn block_rows(grid: &Grid<Cell>) -> usize {
    // A row that reflow wrapped carries its tag on its first line only.
    let mut wrapped = false;
    (-(grid.history_size() as i32)..grid.screen_lines() as i32)
        .take_while(|&line| {
            let row = &grid[Line(line)];
            let inside = wrapped || tagged(row);
            wrapped = inside && wraps(row);
            inside
        })
        .count()
}

/// True when the first `rows` rows are `block`, in text and in looks.
fn stands(grid: &Grid<Cell>, rows: usize, block: &[Row<Cell>]) -> bool {
    let top = -(grid.history_size() as i32);
    block.len() == rows
        && (top..)
            .zip(block)
            .all(|(line, row)| grid[Line(line)] == *row)
}

/// The first `rows` rows as lines, those that reflow wrapped joined again.
fn block_text(grid: &Grid<Cell>, rows: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for at in (-(grid.history_size() as i32)..).take(rows) {
        let row = &grid[Line(at)];
        push_text(&mut line, row);
        if !wraps(row) {
            lines.push(line.trim_end().to_owned());
            line.clear();
        }
    }
    lines
}

fn row_text(row: &Row<Cell>) -> String {
    let mut text = String::new();
    push_text(&mut text, row);
    text.truncate(text.trim_end().len());
    text
}

fn push_text(text: &mut String, row: &Row<Cell>) {
    let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
    let cells = row
        .into_iter()
        .filter(|cell| !cell.flags.intersects(spacer));
    text.extend(cells.map(|cell| cell.c));
}

/// A line that starts to wrap in a narrower view is redrawn by the shell further down, which
/// leaves the first rows of the old copy above it. `rest[prompt]` is the row the shell marked as its
/// prompt's; the rows above it that repeat what follows are that copy. Returns how many it took out.
fn drop_stale(rest: &mut Vec<Row<Cell>>, prompt: usize) -> usize {
    let text = |row: &Row<Cell>| row.into_iter().map(|cell| cell.c).collect::<String>();
    let prompt = prompt.min(rest.len());
    let stale = (1..=prompt.min(rest.len().saturating_sub(prompt)))
        .rev()
        .find(|&k| {
            (prompt - k..prompt).all(|i| wraps(&rest[i]) && text(&rest[i]) == text(&rest[i + k]))
        });
    let dropped = stale.unwrap_or(0);
    rest.drain(prompt - dropped..prompt);
    dropped
}

fn tag(row: &mut Row<Cell>) {
    row[Column(0)].set_hyperlink(Some(Hyperlink::new(Some(TAG), TAG.to_owned())));
}

fn tagged(row: &Row<Cell>) -> bool {
    row[Column(0)].hyperlink().is_some_and(|h| h.uri() == TAG)
}

fn wraps(row: &Row<Cell>) -> bool {
    row.into_iter()
        .next_back()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
}
