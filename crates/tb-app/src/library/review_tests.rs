//! The page shown before a server is added.

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::Tool;

use super::{Library, Page};

fn press(library: &mut Library, key: Key, text: Option<&str>) {
    library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: text.map(Into::into),
        repeat: false,
    });
}

fn typed(library: &mut Library, text: &str) {
    for c in text.chars() {
        press(library, Key::Char(c), Some(&c.to_string()));
    }
}

// Bug: a key typed as an argument or inside the address stands on the screen for anyone to read.
#[test]
fn the_review_shows_no_argument_and_nothing_past_the_host() {
    let cases = [
        (0, "npx -y server --token hunter2", "npx (+4 arguments)"),
        (
            1,
            "https://me:hunter2@host.example:8443/hunter2?key=hunter2",
            "https://host.example:8443/…",
        ),
    ];
    for (kind, target, shown) in cases {
        let mut library = Library::new(Page::Mcp, Some(Tool::Codex), vec![Tool::Codex]);
        press(&mut library, Key::Tab, None);
        typed(&mut library, "docs");
        press(&mut library, Key::Enter, None);
        for _ in 0..kind {
            press(&mut library, Key::Down, None);
        }
        press(&mut library, Key::Enter, None);
        typed(&mut library, target);
        press(&mut library, Key::Enter, None);
        // No variables or headers.
        press(&mut library, Key::Enter, None);
        let grid = library.draw(GridSize::new(70, 20));
        let screen: String = grid.cells().iter().map(|c| c.ch).collect();
        assert!(screen.contains("Add docs?"), "{screen}");
        assert!(screen.contains(shown), "{screen}");
        assert!(!screen.contains("hunter2"), "{screen}");
    }
}
