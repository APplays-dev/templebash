//! What is suggested while typing, as text on the grid: the ghost after the cursor, and the list
//! as a popover or a strip.

use tb_core::color::ColorRole;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::{Attrs, CellColor, GridSnapshot};

use crate::chrome::{self, cut, put, text_width};

const TEXT: CellColor = CellColor::Role(ColorRole::Text);
const DIM: CellColor = CellColor::Role(ColorRole::Dim);
const FAINT: CellColor = CellColor::Role(ColorRole::Faint);
const ACCENT: CellColor = CellColor::Role(ColorRole::Accent);

/// Where a label starts: after the border or the margin, the mark of the chosen row and a space.
pub(crate) const LABEL_AT: u16 = 3;
/// The widest kind, `subcommand`, and the gap after it.
const KIND: u16 = 12;
/// A detail narrower than this says nothing.
const DETAIL_LEAST: u16 = 10;
const LABEL_LEAST: u16 = 10;

pub(crate) struct ListRow<'a> {
    pub label: &'a str,
    pub kind: &'static str,
    pub detail: &'a str,
    /// The typed parts that the label holds.
    pub typed: Vec<&'a str>,
}

pub(crate) struct Table<'a> {
    /// The rows on screen.
    pub rows: Vec<ListRow<'a>>,
    /// Of `rows`.
    pub chosen: Option<usize>,
    /// The chosen or else the first row on screen, and how many there are.
    pub position: (usize, usize),
    /// Of the widest label of all, so that scrolling moves no column.
    pub widest: u16,
}

/// Where the columns start and how wide they are.
struct Columns {
    label: u16,
    kind: Option<u16>,
    detail: Option<(u16, u16)>,
}

impl Columns {
    /// `end` is the first column that the text does not reach.
    fn new(end: u16, widest: u16) -> Self {
        let room = end.saturating_sub(LABEL_AT);
        let kind_width = if room >= 36 { KIND } else { 0 };
        let most = if room >= 36 {
            (room * 11 / 20).max(LABEL_LEAST)
        } else {
            room
        };
        let mut label = widest.clamp(LABEL_LEAST, most.max(LABEL_LEAST)).min(room);
        let left = room.saturating_sub(label + 2 + kind_width);
        let detail = (left >= DETAIL_LEAST).then_some((LABEL_AT + label + 2 + kind_width, left));
        if detail.is_none() {
            label = room.saturating_sub(kind_width + u16::from(kind_width > 0) * 2);
        }
        Self {
            label,
            kind: (kind_width > 0).then_some(LABEL_AT + label + 2),
            detail,
        }
    }
}

/// Marks the characters of `label` that stand for what was typed: the start of each part, else
/// the first place that holds it.
fn matched(label: &str, typed: &[&str]) -> Vec<bool> {
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let letters: Vec<char> = label.chars().map(lower).collect();
    let mut marks = vec![false; letters.len()];
    for part in typed {
        let part: Vec<char> = part.chars().map(lower).collect();
        if part.is_empty() {
            continue;
        }
        if let Some(at) = letters.windows(part.len()).position(|w| w == part) {
            marks[at..at + part.len()].fill(true);
        }
    }
    marks
}

fn surface(size: GridSize) -> GridSnapshot {
    let mut grid = GridSnapshot::blank(size);
    for row in 0..size.rows {
        for col in 0..size.cols {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                (cell.fg, cell.bg) = (TEXT, CellColor::Surface);
            }
        }
    }
    grid
}

/// One row of the list at `row`, between the columns `from` and `to`.
fn draw_row(
    grid: &mut GridSnapshot,
    row: u16,
    (from, to): (u16, u16),
    columns: &Columns,
    item: &ListRow<'_>,
    chosen: bool,
) {
    let marks = matched(item.label, &item.typed);
    let label = cut(item.label, usize::from(columns.label));
    let mut col = LABEL_AT;
    let mut letter = [0; 4];
    for (at, c) in label.chars().enumerate() {
        let hit = marks.get(at).copied().unwrap_or(false) && c != '…';
        let (fg, attrs) = match (hit, chosen) {
            (false, _) => (TEXT, Attrs::empty()),
            // The chosen row is one bar: another colour would cut a hole in it.
            (true, true) => (TEXT, Attrs::BOLD),
            (true, false) => (ACCENT, Attrs::BOLD),
        };
        col = put(grid, col, row, c.encode_utf8(&mut letter), fg, attrs);
    }
    let quiet = if chosen { TEXT } else { DIM };
    if let Some(at) = columns.kind {
        put(grid, at, row, item.kind, quiet, Attrs::empty());
    }
    if let Some((at, width)) = columns.detail {
        let detail = cut(item.detail, usize::from(width));
        put(grid, at, row, &detail, quiet, Attrs::empty());
    }
    if chosen {
        put(grid, from, row, "▸", TEXT, Attrs::BOLD);
        for col in from..to {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                cell.attrs |= Attrs::INVERSE;
                if cell.ch == ' ' {
                    cell.fg = TEXT;
                }
            }
        }
    }
}

/// The keys that the list takes now, written into a border and ending before column `end`. What
/// does not fit is left out.
fn hint(grid: &mut GridSnapshot, row: u16, end: u16, table: &Table<'_>) {
    let keys: &[(&str, &str)] = if table.chosen.is_some() {
        &[("↑↓", " move  "), ("enter", " put in  "), ("esc", " close")]
    } else {
        &[("↓", " pick")]
    };
    let (at, count) = table.position;
    let position = if count > table.rows.len() {
        format!("{}/{count}  ", at + 1)
    } else {
        String::new()
    };
    let width = |keys: &[(&str, &str)]| {
        let words = keys.iter().map(|(k, w)| text_width(k) + text_width(w));
        words.sum::<u16>() + text_width(&position) + 2
    };
    let mut shown = keys;
    while !shown.is_empty() && width(shown) + 1 > end {
        shown = &shown[..shown.len() - 1];
    }
    if shown.is_empty() {
        return;
    }
    let mut col = end - width(shown);
    col = put(grid, col, row, " ", DIM, Attrs::empty());
    col = put(grid, col, row, &position, DIM, Attrs::empty());
    for (key, does) in shown {
        col = put(grid, col, row, key, ACCENT, Attrs::BOLD);
        col = put(grid, col, row, does, DIM, Attrs::empty());
    }
    put(grid, col, row, " ", DIM, Attrs::empty());
}

/// A bordered box: the rows, with the keys in the lower border.
pub(crate) fn popover(cols: u16, table: &Table<'_>) -> GridSnapshot {
    let shown = u16::try_from(table.rows.len()).unwrap_or(u16::MAX);
    let size = GridSize::new(cols, shown.saturating_add(2));
    let mut grid = surface(size);
    chrome::outline(&mut grid, FAINT);
    let columns = Columns::new(cols.saturating_sub(2), table.widest);
    for (index, (row, item)) in (1..).zip(&table.rows).enumerate() {
        let inside = (1, cols.saturating_sub(1));
        let chosen = table.chosen == Some(index);
        draw_row(&mut grid, row, inside, &columns, item, chosen);
    }
    hint(&mut grid, size.rows - 1, cols.saturating_sub(2), table);
    grid
}

/// A table over the full width: a rule that names the columns, then the rows.
pub(crate) fn strip(cols: u16, table: &Table<'_>) -> GridSnapshot {
    let shown = u16::try_from(table.rows.len()).unwrap_or(u16::MAX);
    let size = GridSize::new(cols, shown.saturating_add(1));
    let mut grid = surface(size);
    for col in 0..cols {
        put(&mut grid, col, 0, "─", FAINT, Attrs::empty());
    }
    let columns = Columns::new(cols.saturating_sub(1), table.widest);
    let mut name = |at: u16, word: &str| {
        put(&mut grid, at - 1, 0, &format!(" {word} "), DIM, Attrs::BOLD);
    };
    name(LABEL_AT, "suggestion");
    if let Some(at) = columns.kind {
        name(at, "kind");
    }
    if let Some((at, _)) = columns.detail {
        name(at, "detail");
    }
    hint(&mut grid, 0, cols.saturating_sub(1), table);
    for (index, (row, item)) in (1..).zip(&table.rows).enumerate() {
        let chosen = table.chosen == Some(index);
        draw_row(&mut grid, row, (1, cols), &columns, item, chosen);
    }
    grid
}

/// Writes `rest` from the cursor on, over blanks only: it ends before anything else on the row,
/// such as a right prompt, and at the edge of the view.
pub(crate) fn ghost(grid: &mut GridSnapshot, rest: &str) {
    let (from, row) = (grid.cursor.pos.col, grid.cursor.pos.row);
    let cols = grid.size().cols;
    let taken = (from..cols).find(|&col| {
        grid.cell(CellPos::new(col, row))
            .is_some_and(|c| c.ch != ' ')
    });
    // A blank stays between the ghost and what stands there.
    let end = taken.map_or(cols, |col| col.saturating_sub(1));
    let room = end.saturating_sub(from);
    if room > 0 {
        let rest = cut(rest, usize::from(room));
        put(grid, from, row, &rest, DIM, Attrs::empty());
    }
}

#[cfg(test)]
mod tests {
    use tb_core::grid::{CellWidth, CursorState};

    use super::*;

    fn line(grid: &GridSnapshot) -> String {
        grid.cells().iter().map(|c| c.ch).collect()
    }

    fn at(col: u16, text: &str) -> GridSnapshot {
        let mut grid = GridSnapshot::blank(GridSize::new(12, 1));
        put(&mut grid, 0, 0, text, TEXT, Attrs::empty());
        grid.cursor = CursorState {
            pos: CellPos::new(col, 0),
            ..CursorState::default()
        };
        grid
    }

    // Bugs: a long ghost stops without a sign, halves a wide character at the edge, or writes over
    // a right prompt.
    #[test]
    fn the_ghost_is_cut_at_the_edge_and_before_what_stands_there() {
        let mut grid = at(7, "$ echo ");
        ghost(&mut grid, "漢字漢字");
        assert_eq!(line(&grid), "$ echo 漢 字 …");
        assert_eq!(grid.cells()[9].width, CellWidth::Wide);

        let mut grid = at(3, "$ e");
        put(&mut grid, 9, 0, "git", TEXT, Attrs::empty());
        ghost(&mut grid, "cho hello");
        assert_eq!(line(&grid), "$ echo … git");
    }
}
