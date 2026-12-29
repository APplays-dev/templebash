//! The screen as cells: a titled thin border with the tabs in it, the list or page, a status line
//! and the keys in the bottom border. Every colour is a role, so themes apply.

use std::ops::Range;

use tb_core::color::ColorRole;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::{Attrs, CellColor, CursorState, GridSnapshot};
use tb_core::input::{Key, Modifiers};

use super::state::{Hit, RowId, Screen, Step, Target, tool_name};
use super::view::{Content, Item, Tone};
use super::{Library, Page};
use crate::chrome::{cut, outline, put, tail, text_width, width};

const TEXT: CellColor = CellColor::Role(ColorRole::Text);
const DIM: CellColor = CellColor::Role(ColorRole::Dim);
const FAINT: CellColor = CellColor::Role(ColorRole::Faint);
const ACCENT: CellColor = CellColor::Role(ColorRole::Accent);
const BAD: CellColor = CellColor::Role(ColorRole::Red);
/// The narrowest list that has room for a row's note.
const NOTE_FROM: usize = 34;

/// Text from a tool without what could steer the screen: control characters and the marks that
/// turn the reading direction.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\t' || c == '\n' { ' ' } else { c })
        .filter(|&c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

/// `text` in lines of at most `room` cells, broken at spaces where it can be.
fn wrap(text: &str, room: u16) -> Vec<String> {
    let mut lines = Vec::new();
    if room == 0 {
        return lines;
    }
    for paragraph in text.lines() {
        let paragraph = clean(paragraph);
        let (mut line, mut used) = (String::new(), 0u16);
        for word in paragraph.split(' ').filter(|w| !w.is_empty()) {
            let wide = text_width(word);
            if used > 0 && used.saturating_add(wide).saturating_add(1) > room {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            if used > 0 {
                line.push(' ');
                used += 1;
            }
            for c in word.chars() {
                let cells = width(c);
                if used + cells > room && used > 0 {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                if cells <= room {
                    line.push(c);
                    used += cells;
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// Writes at most `room` cells of `text`, and returns the next free column.
fn write(
    grid: &mut GridSnapshot,
    (col, row): (u16, u16),
    room: usize,
    text: &str,
    (fg, attrs): (CellColor, Attrs),
) -> u16 {
    if room == 0 {
        return col;
    }
    put(grid, col, row, &cut(&clean(text), room), fg, attrs)
}

/// One line of the scrolling part.
enum Line<'a> {
    Text(Tone, String),
    Row(&'a RowId, &'a str, &'a str, &'a str),
}

impl Library {
    /// The screen at `size`, and where it can be clicked.
    pub fn draw(&mut self, size: GridSize) -> GridSnapshot {
        let mut grid = GridSnapshot::blank(size);
        self.hits.clear();
        if size != self.size {
            self.size = size;
            self.cursor_mut().free = false;
        }
        if size.cols < 4 || size.rows < 2 {
            return grid;
        }
        outline(&mut grid, FAINT);
        self.title(&mut grid);
        self.keys(&mut grid);
        let content = self.content();
        self.body(&mut grid, &content);
        grid
    }

    fn title(&mut self, grid: &mut GridSnapshot) {
        let cols = grid.size().cols;
        let only = match self.sides.as_slice() {
            [side] => format!("{} ", tool_name(side.tool)),
            _ => String::new(),
        };
        let name = match self.page {
            Page::Plugins => " plugins ",
            Page::Mcp => " MCP ",
        };
        let title = format!(" {only}{}", name.trim_start());
        let names = self.tab_names();
        let wanted: u16 = names.iter().map(|n| text_width(n) + 3).sum();
        let right = cols - 1;
        let mut col = 1;
        if 1 + text_width(&title) + wanted <= right {
            col = write(
                grid,
                (col, 0),
                usize::from(right - col),
                &title,
                (ACCENT, Attrs::BOLD),
            );
            for (tab, name) in names.iter().enumerate() {
                let look = if tab == self.tab {
                    (ACCENT, Attrs::INVERSE | Attrs::BOLD)
                } else {
                    (DIM, Attrs::empty())
                };
                let label = format!(" {name} ");
                let end = write(
                    grid,
                    (col + 1, 0),
                    usize::from(right - col - 1),
                    &label,
                    look,
                );
                self.hits.push(Hit {
                    row: 0,
                    cols: col + 1..end,
                    target: Target::Tab(tab),
                });
                col = end;
            }
        } else {
            // No room for them all: the one shown, with arrows to the others.
            let before = (self.tab + names.len() - 1) % names.len();
            let after = (self.tab + 1) % names.len();
            for (text, tab) in [("‹ ", before), (names[self.tab], self.tab), (" ›", after)] {
                let end = write(
                    grid,
                    (col, 0),
                    usize::from(right - col),
                    text,
                    (ACCENT, Attrs::BOLD),
                );
                self.hits.push(Hit {
                    row: 0,
                    cols: col..end,
                    target: Target::Tab(tab),
                });
                col = end;
            }
        }
    }

    /// The keys that work here, in the bottom border, the needed ones first.
    fn keys(&mut self, grid: &mut GridSnapshot) {
        let GridSize { cols, rows } = grid.size();
        let top = self.stack.is_empty();
        let form = self.on_form();
        let searching = self.page == Page::Plugins && self.tab == 0 && !self.query.0.is_empty();
        let back = if top && !form && !searching {
            "close"
        } else {
            "back"
        };
        let mut keys = vec![("esc", back, Some((Key::Escape, Modifiers::empty())))];
        if self.busy.is_some() {
            keys.push(("ctrl+c", "cancel", Some((Key::Char('c'), Modifiers::CTRL))));
        }
        let enter = match self.stack.last() {
            Some((Screen::Error(_), _)) => None,
            Some((Screen::AddSource(..), _)) => Some("add"),
            Some(_) => Some("choose"),
            None if form => Some(match self.form.step {
                Step::Name | Step::Target | Step::Key | Step::Value => "next",
                Step::Tool | Step::Kind | Step::Scope | Step::Review => "choose",
            }),
            None => Some("open"),
        };
        keys.extend(enter.map(|does| ("enter", does, Some((Key::Enter, Modifiers::empty())))));
        keys.push(("↑↓", "move", None));
        if top {
            keys.push(("tab", "tabs", Some((Key::Tab, Modifiers::empty()))));
            if self.page == Page::Plugins && self.tab == 0 {
                keys.push(("type", "search", None));
            }
        }
        keys.push(("f5", "refresh", Some((Key::F(5), Modifiers::empty()))));

        let row = rows - 1;
        let mut col = 2;
        for (key, does, press) in keys {
            let wide = text_width(key) + text_width(does) + 1;
            if col + wide > cols - 1 {
                continue;
            }
            let start = col;
            col = put(grid, col, row, key, ACCENT, Attrs::BOLD);
            col = put(grid, col + 1, row, does, DIM, Attrs::empty());
            if let Some((key, mods)) = press {
                self.hits.push(Hit {
                    row,
                    cols: start..col,
                    target: Target::Key(key, mods),
                });
            }
            col += 2;
        }
    }

    fn body(&mut self, grid: &mut GridSnapshot, content: &Content) {
        let rows = grid.size().rows;
        let mut row = 1;
        if let Some((label, typed)) = &content.field
            && row < rows - 1
        {
            field(grid, label, typed);
            row += 1;
        }
        let end = self.status(grid, row, rows - 1);
        self.scrolling(grid, content, row..end);
    }

    /// The line about the last thing done, or what runs, below the list. Returns the row the
    /// list ends before.
    fn status(&self, grid: &mut GridSnapshot, row: u16, end: u16) -> u16 {
        let status = self
            .note
            .clone()
            .or_else(|| self.busy.as_ref().map(|busy| busy.label.clone()));
        // In a view this low the list matters more.
        let Some(status) = status.filter(|_| end.saturating_sub(row) >= 2) else {
            return end;
        };
        let room = usize::from(grid.size().cols - 4);
        write(grid, (2, end - 1), room, &status, (ACCENT, Attrs::empty()));
        end - 1
    }

    /// The part that scrolls, in `rows`.
    fn scrolling(&mut self, grid: &mut GridSnapshot, content: &Content, rows: Range<u16>) {
        let cols = grid.size().cols;
        let room = cols - 4;
        let lines = lines(content, room);
        // The column the second part of every row starts in.
        let names = content.items.iter().filter_map(|item| match item {
            Item::Row { label, about, .. } if !about.is_empty() => Some(text_width(label)),
            _ => None,
        });
        let name_room = names.max().unwrap_or(0).min(room.saturating_mul(2) / 5);

        let ids = content.ids();
        let chosen = self.cursor().among(&ids);
        let chosen_line = chosen.and_then(|at| {
            let id = ids[at];
            lines
                .iter()
                .position(|l| matches!(l, Line::Row(other, ..) if *other == id))
        });
        let scroll = self.scroll_to(lines.len(), chosen, chosen_line, rows.len());

        for ((index, line), row) in lines.iter().enumerate().skip(scroll).zip(rows) {
            match line {
                Line::Text(tone, text) => {
                    let look = match tone {
                        Tone::Plain => (TEXT, Attrs::empty()),
                        Tone::Dim => (DIM, Attrs::empty()),
                        Tone::Head => (ACCENT, Attrs::BOLD),
                        Tone::Bad => (BAD, Attrs::empty()),
                    };
                    write(grid, (2, row), usize::from(room), text.as_str(), look);
                }
                Line::Row(id, label, about, note) => {
                    row_line(grid, row, [label, about, note], name_room);
                    if Some(index) == chosen_line {
                        highlight(grid, row);
                    }
                    self.hits.push(Hit {
                        row,
                        cols: 1..cols - 1,
                        target: Target::Row((*id).clone()),
                    });
                }
            }
        }
    }

    /// The first line on show, with `high` rows for `lines` of them.
    fn scroll_to(
        &mut self,
        lines: usize,
        chosen: Option<usize>,
        chosen_line: Option<usize>,
        high: usize,
    ) -> usize {
        self.page_rows = high.max(1);
        let cursor = self.cursor_mut();
        cursor.scroll = cursor.scroll.min(lines.saturating_sub(high));
        if let Some(line) = chosen_line.filter(|_| !cursor.free && high > 0) {
            if chosen == Some(0) && line < high {
                // With what stands above the first row.
                cursor.scroll = 0;
            } else {
                cursor.scroll = cursor.scroll.clamp((line + 1).saturating_sub(high), line);
            }
        }
        let scroll = cursor.scroll;
        self.hidden = chosen_line.is_some_and(|line| line < scroll || line >= scroll + high);
        scroll
    }
}

/// The field that is typed into, on the first row, with the cursor after it.
fn field(grid: &mut GridSnapshot, label: &str, typed: &str) {
    let cols = grid.size().cols;
    let room = usize::from(cols - 4);
    let at = write(grid, (2, 1), room, label, (ACCENT, Attrs::BOLD));
    let left = usize::from((cols - 2).saturating_sub(at + 1));
    let col = if left == 0 {
        at
    } else {
        put(
            grid,
            at,
            1,
            &tail(&clean(typed), left),
            TEXT,
            Attrs::empty(),
        )
    };
    grid.cursor = CursorState {
        pos: CellPos::new(col.min(cols - 2), 1),
        visible: true,
        ..CursorState::default()
    };
}

/// The content as lines of `room` cells.
fn lines(content: &Content, room: u16) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    for item in &content.items {
        match item {
            Item::Text(tone, text) => {
                lines.extend(wrap(text, room).into_iter().map(|l| Line::Text(*tone, l)));
            }
            Item::Row {
                id,
                label,
                about,
                note,
            } => lines.push(Line::Row(id, label, about, note)),
        }
    }
    lines
}

/// Marks the chosen row, between the borders.
fn highlight(grid: &mut GridSnapshot, row: u16) {
    for col in 1..grid.size().cols - 1 {
        if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
            // One colour, or the reversed bar takes a shade per column.
            cell.fg = TEXT;
            cell.attrs |= Attrs::INVERSE;
        }
    }
}

/// A row: its name, what it is, and a note at the right, in columns.
fn row_line(grid: &mut GridSnapshot, row: u16, [label, about, note]: [&str; 3], names: u16) {
    let room = usize::from(grid.size().cols - 4);
    let note = clean(note);
    // A short note, such as `off`, fits anywhere; a long one only where there is room.
    let wanted = usize::from(text_width(&note));
    let note_wide = if wanted <= room / 3 || room >= NOTE_FROM {
        wanted.min(room / 2)
    } else {
        0
    };
    let left = room - note_wide - usize::from(note_wide > 0);
    let name_room = if about.is_empty() {
        left
    } else {
        usize::from(names).min(left)
    };
    write(grid, (2, row), name_room, label, (TEXT, Attrs::empty()));
    if !about.is_empty() {
        let at = 2 + names + 2;
        let about_room = left.saturating_sub(usize::from(names) + 2);
        write(grid, (at, row), about_room, about, (DIM, Attrs::empty()));
    }
    if note_wide > 0 {
        let at = grid.size().cols - 2 - u16::try_from(note_wide).unwrap_or(0);
        write(grid, (at, row), note_wide, &note, (DIM, Attrs::empty()));
    }
}
