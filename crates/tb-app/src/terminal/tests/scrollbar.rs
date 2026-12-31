//! Tests of what has a scrollbar.

use tb_core::geom::GridSize;

use super::*;

// Bugs: a view with scrollback has no scrollbar or a drag of it shows other lines; a full screen
// program gets one over its screen (BH-term-20, BR-term-21).
#[test]
fn a_scrollback_has_a_bar_and_a_full_screen_program_none() {
    let mut window = Window::open();
    let scrolled = |w: &Window| w.terminal.scrolled(&w.terminal.panes(true));
    window.shows("$");
    assert_eq!(scrolled(&window), []);

    window.run("seq 1001 1200; echo to\"\"gether");
    window.shows("together");
    let bar = scrolled(&window)[0];
    assert_eq!(bar.extent.first, bar.extent.total - bar.extent.visible);
    window.terminal.scroll_view_to(bar.view, 0);
    assert!(window.view_text().contains("1001"), "{}", window.screen());
    assert_eq!(scrolled(&window)[0].extent.first, 0);

    window.run("printf '\\033[?1049h'; sleep 60");
    window.wait("full screen", |w| scrolled(w).is_empty());
}

// Bug: a plugin screen with more lines than rows shows no bar, or a drag of it does not move the
// list (BH-term-20).
#[test]
fn a_long_screen_has_a_bar_that_moves_its_list() {
    use crate::library::{Library, Page};
    use tb_plugins::Tool;

    let tools = vec![
        Tool::Claude,
        Tool::Codex,
        Tool::Grok,
        Tool::Gemini,
        Tool::Antigravity,
        Tool::Copilot,
        Tool::Devin,
        Tool::Cursor,
    ];
    let mut screen = Library::new(Page::Mcp, None, tools);
    screen.draw(GridSize::new(60, 6));
    let (rows, lines, first) = screen.scrolled().expect("more lines than rows");
    assert!(first == 0 && lines > rows.len());

    screen.scroll_to_line(1);
    screen.draw(GridSize::new(60, 6));
    assert_eq!(screen.scrolled().map(|s| s.2), Some(1));
}
