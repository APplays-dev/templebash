//! What scrolls in the views of the tab in front.

use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::id::ViewId;
use tb_core::input::Modifiers;

use super::{Pane, Session, Terminal};
use crate::scroll::Extent;

/// A view that has more to show than fits, for its scrollbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrolled {
    pub view: ViewId,
    /// The cells that scroll, in cells of the window.
    pub cells: CellRect,
    /// The columns right of them that are the view's own: its padding and border.
    pub beside: u16,
    /// The tab is split, so the view has a border.
    pub framed: bool,
    pub extent: Extent,
}

impl Terminal {
    /// The wheel over `at`, a cell of the window, goes to a program that takes the mouse.
    pub fn program_takes_wheel(&self, at: CellPos, mods: Modifiers) -> bool {
        let row = at.row.saturating_sub(self.top());
        // The wheel goes to the view under the pointer, and past them all to the focused one.
        let under = self.tabs.panes.layout().panes.into_iter().find(|p| {
            let (origin, size) = (p.outer.origin, p.outer.size);
            (origin.col..origin.col + size.cols).contains(&at.col)
                && (origin.row..origin.row + size.rows).contains(&row)
        });
        let view = under.map_or_else(|| self.tabs.panes.focused(), |p| p.view);
        if self.screen_of(view).is_some() || mods.contains(Modifiers::SHIFT) {
            return false;
        }
        let session = self.tabs.sessions.get(&view);
        session
            .and_then(Session::view)
            .is_some_and(|v| v.takes_mouse())
    }

    /// The views that need a scrollbar: none where all is in sight, none while a full screen
    /// program is in front (BR-term-21). `panes` are what [`Terminal::panes`] gave.
    pub fn scrolled(&self, panes: &[Pane]) -> Vec<Scrolled> {
        // The wheel does nothing under a question either.
        if self.ask.is_some() {
            return Vec::new();
        }
        let layout = self.tabs.panes.layout();
        let framed = layout.panes.len() > 1;
        let one = |pane: tb_panes::PaneRect| {
            let view = Some(pane.view);
            let grid = &panes.iter().find(|p| p.view == view)?.grid;
            let mut cells = pane.inner;
            cells.origin.row += self.top();
            let extent = if let Some(library) = self.library_of(pane.view) {
                let (rows, lines, first) = library.borrow().scrolled()?;
                cells.origin.row += rows.start;
                cells.size = GridSize::new(cells.size.cols, rows.end - rows.start);
                Extent {
                    total: lines,
                    visible: usize::from(rows.end - rows.start),
                    first,
                }
            } else {
                if grid.alt_screen || grid.history_len == 0 {
                    return None;
                }
                let visible = usize::from(grid.size().rows);
                Extent {
                    total: grid.history_len + visible,
                    visible,
                    first: grid.history_len - grid.scroll_offset,
                }
            };
            let right = |r: CellRect| r.origin.col + r.size.cols;
            Some(Scrolled {
                view: pane.view,
                cells,
                beside: right(pane.outer).saturating_sub(right(pane.inner)),
                framed,
                extent,
            })
        };
        layout.panes.into_iter().filter_map(one).collect()
    }

    /// How many of the panes last given are views and their borders: scrollbars go over these.
    pub fn base_panes(&self) -> usize {
        self.base_panes.get()
    }

    /// Shows `view` from the line `first`, for a drag of its scrollbar.
    pub fn scroll_view_to(&mut self, view: ViewId, first: usize) {
        if let Some(library) = self.library_of(view) {
            library.borrow_mut().scroll_to_line(first);
        } else if let Some(shell) = self
            .tabs
            .sessions
            .get_mut(&view)
            .and_then(Session::view_mut)
        {
            shell.scroll_to(first);
        }
        self.dirty = true;
    }
}
