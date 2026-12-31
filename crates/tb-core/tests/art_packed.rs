//! Long moving art, played without copying its other frames; packed frames are the library's only.

use std::collections::HashMap;
use std::sync::Arc;

use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::start::{self, Screen};
use tb_core::template::{ArtSize, ArtSource, PieceKind};

const HEAD: &str = r#""id":"packed","name":"Packed","theme":"neutral","size":"small","technique":"line-drawing",
    "techniques":["line-drawing"],"bg":"any","columns":3,"rows":2,"fallback":null,"note":"",
    "lines":["abc","def"],"roles":["ttt","ddd"],"frame_ms":100"#;

fn longest() -> &'static TextArt {
    art::library()
        .iter()
        .max_by_key(|a| a.frames.len())
        .unwrap()
}

/// NF-start-32. Bug: asking again for a frame that was made before made another copy of it.
#[test]
fn playing_art_at_its_own_size_makes_each_frame_once() {
    let long = longest();
    assert!(long.moves());
    let size = ArtSize {
        columns: long.columns,
        rows: long.rows,
    };
    let step = u64::from(long.frame_ms);
    for ms in [0, step, 2 * step] {
        let shown = art::drawn(long, size, ms);
        assert!(shown.frames.is_empty(), "one frame, not the whole art");
        assert_eq!((&shown.lines[..], &shown.roles[..]), long.at(ms));
        assert!(Arc::ptr_eq(&shown, &art::drawn(long, size, ms)));
    }
}

/// BH-start-23. Bug: a picture whose chosen size is its own stands on one frame.
#[test]
fn art_sized_as_it_is_drawn_plays_on_the_start_screen() {
    let long = longest();
    let mut template = builtin::templates()[0].clone();
    template
        .pieces
        .retain(|p| matches!(p.kind, PieceKind::Art { .. }));
    template.pieces.truncate(1);
    (template.medium, template.small) = (None, None);
    let mut screens = |chosen: Option<ArtSize>| -> Vec<_> {
        if let PieceKind::Art { source, size, .. } = &mut template.pieces[0].kind {
            (*source, *size) = (ArtSource::Piece(long.id.clone()), chosen);
        }
        let at = |frame: u64| {
            start::compose(&Screen {
                template: &template,
                columns: 200,
                rows: 100,
                cell_width: 8.4,
                theme_art: &ArtId::new("midnight-moon"),
                own_art: &[],
                values: &HashMap::new(),
                time_ms: frame * u64::from(long.frame_ms),
            })
        };
        (0..=long.frames.len() as u64).map(at).collect()
    };
    let own = ArtSize {
        columns: long.columns,
        rows: long.rows,
    };
    let sized = screens(Some(own));
    assert!(sized.iter().any(|screen| *screen != sized[0]));
    assert_eq!(sized, screens(None));
}

/// Bug: art from a settings file or an import with a `{}` frame loaded with a blank picture in it.
/// Only the built-in library reads packed frames, so theirs are refused too.
#[test]
fn art_from_settings_takes_whole_frames_only() {
    for frame in ["{}", r#"{"changed":[[1,"xyz","aaa"]]}"#] {
        let file = format!(r#"{{{HEAD},"frames":[{frame}]}}"#);
        assert!(serde_json::from_str::<TextArt>(&file).is_err(), "{frame}");
    }
}
