//! Tests of what has a scrollbar.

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
