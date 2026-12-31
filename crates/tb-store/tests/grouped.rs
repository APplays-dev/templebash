//! Two stores on one file, changing different settings of one group. Each test names the bug it
//! catches.

use std::path::Path;
use std::sync::Arc;

use tb_core::builtin;
use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::clock::ManualClock;
use tb_core::template::{LineStyle, Piece, SizeClass};
use tb_store::Store;

fn open(path: &Path) -> Store {
    let (store, problem) = Store::open(path.to_owned(), Arc::new(ManualClock::default()));
    assert!(problem.is_none(), "{problem:?}");
    store
}

/// Bug (#123): a change carries a whole group from what this copy read earlier, and puts back the
/// settings of that group that another copy changed since.
#[test]
fn a_change_keeps_the_sibling_setting_of_another_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut a, mut b) = (open(&path), open(&path));

    let mut window = b.snapshot().window;
    window.blur = 25;
    b.apply(Change::SetWindow(window)).unwrap();
    let mut cursor = b.snapshot().cursor;
    cursor.speed = 2.0;
    cursor.style.glide = !cursor.style.glide;
    let glide = cursor.style.glide;
    b.apply(Change::SetCursor(cursor)).unwrap();
    let mut panes = b.snapshot().panes;
    panes.line = LineStyle::Double;
    b.apply(Change::SetPaneStyle(panes)).unwrap();
    let mut suggestions = b.snapshot().suggestions;
    suggestions.ghost = false;
    b.apply(Change::SetSuggestions(suggestions)).unwrap();

    let mut window = a.snapshot().window;
    window.transparency = 40;
    let mut cursor = a.snapshot().cursor;
    cursor.style.blink = false;
    let mut panes = a.snapshot().panes;
    panes.color = tb_core::color::ColorRole::Accent;
    let mut suggestions = a.snapshot().suggestions;
    suggestions.list.wide = tb_core::settings::ListStyle::Off;
    a.apply(Change::SetWindow(window)).unwrap();
    a.apply(Change::SetCursor(cursor)).unwrap();
    a.apply(Change::SetPaneStyle(panes)).unwrap();
    a.apply(Change::SetSuggestions(suggestions)).unwrap();

    let s = open(&path).snapshot();
    assert_eq!(
        (s.window.transparency, s.window.blur, s.cursor.speed),
        (40, 25, 2.0)
    );
    assert_eq!((s.cursor.style.blink, s.cursor.style.glide), (false, glide));
    assert_eq!(
        (s.panes.line, s.panes.color),
        (LineStyle::Double, panes.color)
    );
    assert_eq!(
        (s.suggestions.ghost, s.suggestions.list.wide),
        (false, suggestions.list.wide)
    );
}

fn first_piece(store: &Store) -> Piece {
    let s = store.snapshot();
    s.find_template(&s.template).unwrap().pieces[0].clone()
}

/// Bug (#123): moving a piece puts back the whole piece, and with it what another copy changed
/// on that piece.
#[test]
fn moving_a_piece_keeps_what_another_copy_changed_on_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut a = open(&path);
    let built_in = builtin::templates()[0].id.clone();
    a.apply(Change::DuplicateTemplate(built_in)).unwrap();
    let mut b = open(&path);
    let id = a.snapshot().template.clone();
    let update = |piece| {
        let edit = SizeEdit::UpdatePiece(piece);
        Change::EditTemplate(id.clone(), TemplateEdit::At(SizeClass::Wide, edit))
    };

    let mut theirs = first_piece(&b);
    theirs.visible = false;
    b.apply(update(theirs)).unwrap();
    let mut mine = first_piece(&a);
    mine.x += 3;
    let x = mine.x;
    a.apply(update(mine)).unwrap();

    let piece = first_piece(&open(&path));
    assert_eq!((piece.x, piece.visible), (x, false));
}

/// Bug (#123): undo puts back the whole group as it was, with what another copy changed in it.
#[test]
fn undo_and_redo_keep_the_sibling_setting_of_another_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut a, mut b) = (open(&path), open(&path));

    let mut window = a.snapshot().window;
    window.transparency = 40;
    a.apply(Change::SetWindow(window)).unwrap();
    let mut window = b.snapshot().window;
    window.blur = 25;
    b.apply(Change::SetWindow(window)).unwrap();

    assert!(a.undo().unwrap());
    let undone = open(&path).snapshot().window;
    assert_eq!((undone.transparency, undone.blur), (0, 25));
    assert!(a.redo().unwrap());
    let redone = open(&path).snapshot().window;
    assert_eq!((redone.transparency, redone.blur), (40, 25));
}
