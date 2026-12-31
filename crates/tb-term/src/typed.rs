//! The line being typed at a marked prompt, read from the grid.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use tb_core::geom::CellPos;

use crate::View;
use crate::marks::Phase;

/// What has been typed, from where the prompt ends to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedLine {
    pub text: String,
    /// A byte offset into `text`.
    pub cursor: usize,
    /// Something stands directly after the cursor: more of the line, or a shell's own suggestion.
    pub cells_after: bool,
    /// The cell on the screen where `text` starts.
    pub start: CellPos,
}

impl View {
    /// The typed line with what stands after the cursor, without a right prompt: for a cursor that
    /// was moved back into the line. `None` also where a right prompt cannot be told from the
    /// command, so that no cut off command is remembered.
    pub fn line_to_run(&self) -> Option<String> {
        let typed = self.typed_line()?;
        let (rest, one_row) = self.after_cursor();
        let mut rest = rest.trim_end();
        let grid = self.term.grid();
        let (columns, cursor) = (grid.columns(), grid.cursor.point);
        let screen_row = cursor.line.0 + grid.display_offset() as i32;
        // Only a command of one row has a right prompt beside it.
        if one_row && i32::from(typed.start.row) == screen_row {
            let reaches_the_edge = (columns - 2..columns).any(|col| {
                let cell = &grid[cursor.line][Column(col)];
                cell.c != ' ' || cell.flags.contains(Flags::WIDE_CHAR_SPACER)
            });
            let known = rest
                .strip_suffix(self.right_prompt.as_str())
                .filter(|before| !self.right_prompt.is_empty() && before.ends_with("  "));
            match known {
                Some(before) => rest = before.trim_end(),
                None if reaches_the_edge && rest.contains("  ") => return None,
                None => {}
            }
        }
        Some(format!("{}{rest}", typed.text))
    }

    /// What stands from the cursor to the end of its wrapped line, and true when that is one row.
    pub(crate) fn after_cursor(&self) -> (String, bool) {
        let grid = self.term.grid();
        let (columns, cursor) = (grid.columns(), grid.cursor.point);
        let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        let mut rest = String::new();
        let mut line = cursor.line;
        let mut from = cursor.column.0 + usize::from(grid.cursor.input_needs_wrap);
        loop {
            for col in (from..columns).map(Column) {
                let cell = &grid[line][col];
                if !cell.flags.intersects(spacer) {
                    rest.push(cell.c);
                    rest.extend(cell.zerowidth().into_iter().flatten());
                }
            }
            let wraps = grid[line][Column(columns - 1)]
                .flags
                .contains(Flags::WRAPLINE);
            if !wraps || line.0 + 1 >= grid.screen_lines() as i32 {
                break;
            }
            (line, from) = (line + 1, 0);
        }
        (rest, line == cursor.line)
    }

    /// `None` without a marked prompt, while a program runs, and when the line is not one line that
    /// the view wrapped, or starts above the screen.
    ///
    /// On Windows this can list the processes.
    pub fn typed_line(&self) -> Option<TypedLine> {
        if self.prompt.phase != Phase::Input
            || self.pty.shared.exit.get().is_some()
            || self.term.mode().contains(TermMode::ALT_SCREEN)
            || self.pty.other_program_in_front()
        {
            return None;
        }
        let grid = self.term.grid();
        let (columns, cursor) = (grid.columns(), grid.cursor.point);
        let end = cursor.column.0 + usize::from(grid.cursor.input_needs_wrap);
        let (row, mut column) = self.prompt.start;
        let mut first = Line(row as i32 - grid.history_size() as i32);
        // The mark of a prompt as wide as the view lands on the prompt's own last cell. The shell
        // then breaks the row, or wraps it with a blank, and the line starts on the next one.
        if column + 1 == columns && first < cursor.line {
            let last = &grid[first][Column(column)];
            let nothing_typed = self.prompt.untouched && (cursor.line, end) == (first + 1, 0);
            if !last.flags.contains(Flags::WRAPLINE) || last.c == ' ' || nothing_typed {
                (first, column) = (first + 1, 0);
            }
        }
        let on_screen = first.0 + grid.display_offset() as i32;
        if (first, column) > (cursor.line, end)
            || !(0..grid.screen_lines() as i32).contains(&on_screen)
        {
            return None;
        }
        let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        let mut text = String::new();
        for line in (first.0..=cursor.line.0).map(Line) {
            let from = if line == first { column } else { 0 };
            let last = line == cursor.line;
            for col in (from..if last { end } else { columns }).map(Column) {
                let cell = &grid[line][col];
                if !cell.flags.intersects(spacer) {
                    text.push(cell.c);
                    text.extend(cell.zerowidth().into_iter().flatten());
                }
            }
            if !last
                && !grid[line][Column(columns - 1)]
                    .flags
                    .contains(Flags::WRAPLINE)
            {
                return None;
            }
        }
        // A right prompt stands further away.
        let cells_after = !grid.cursor.input_needs_wrap
            && (cursor.column.0..columns)
                .take(2)
                .any(|col| grid[cursor.line][Column(col)].c != ' ');
        Some(TypedLine {
            cursor: text.len(),
            text,
            cells_after,
            start: CellPos::new(column as u16, on_screen as u16),
        })
    }
}
