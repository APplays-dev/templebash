//! What scrolls in the views of the tab in front.

use tb_core::geom::CellPos;
use tb_core::input::Modifiers;

use super::{Session, Terminal};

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
}
