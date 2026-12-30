//! The pictures kept beside the settings file (BR-start-27).

use std::sync::Arc;

use tb_core::art;
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::ArtId;
use tb_store::{Store, keep_picture, kept_picture, picture_key};

/// Bugs: the picture of a removed piece stays on the disk, or undo brings the piece back without
/// it.
#[test]
fn a_picture_is_deleted_with_its_piece_and_returns_with_undo() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    let clock = Arc::new(ManualClock::default());
    let (mut store, _) = Store::open(file.clone(), clock);
    let mut piece = art::library()[0].clone();
    piece.id = ArtId::new("own-cat");
    let id = piece.id.clone();
    let key = picture_key(&piece);
    store.apply(Change::AddPicture(vec![piece])).unwrap();
    keep_picture(&file, &key, b"png", "note").unwrap();
    let kept = Some((b"png".to_vec(), "note".to_owned()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.path().join("pictures").join(format!("{key}.png"));
        let mode = std::fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    store.apply(Change::RemovePicture(id)).unwrap();
    assert_eq!(kept_picture(&file, &key), None);
    assert_eq!(
        std::fs::read_dir(dir.path().join("pictures"))
            .unwrap()
            .count(),
        0
    );
    store.undo().unwrap();
    assert_eq!(kept_picture(&file, &key), kept);
    store.redo().unwrap();
    assert_eq!(kept_picture(&file, &key), None);
}
