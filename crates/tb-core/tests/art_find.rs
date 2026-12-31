//! Built-in art is read one piece at a time; the library, read whole, says what each search finds.
//! One test only: once anything has read the library, pieces come from there.

use std::fs;
use std::path::Path;

use tb_core::art::{self, TextArt};
use tb_core::id::ArtId;

/// Bug: a start screen that asks for a piece by its id gets another piece, none, or a master.
///
/// Bug: a picture resized on the start screen is made from a small drawing, because the id of its
/// larger one does not say that it is a size of the same picture.
#[test]
fn one_piece_is_found_as_in_the_whole_library() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design-system/art/pieces");
    let paths = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let ids = paths.filter(|path| path.extension().is_some_and(|e| e == "json"));
    let ids = ids.map(|path| ArtId::new(path.file_stem().unwrap().to_str().unwrap()));
    let alone: Vec<_> = ids
        .map(|id| {
            let piece = art::find(&id);
            (id, piece, piece.map(|a| art::largest(a, &[])))
        })
        .collect();

    assert!(!alone.is_empty());
    for (id, piece, largest) in alone {
        let listed = art::library().iter().find(|a| a.id == id);
        assert_eq!(piece, listed, "{id:?}");
        let largest_listed = listed.map(|a| art::master_of(&id).unwrap_or_else(|| widest(a)));
        assert_eq!(largest, largest_listed, "{id:?}");
    }
}

fn widest(piece: &'static TextArt) -> &'static TextArt {
    let wider = art::library().iter().find(|a| {
        a.fallback.as_ref() == Some(&piece.id) && a.name == piece.name && a.columns > piece.columns
    });
    wider.map_or(piece, widest)
}
