//! Long moving art stored as the rows that changed, and played without copying its other frames.

use std::sync::Arc;

use tb_core::art::{self, TextArt};
use tb_core::template::ArtSize;

const HEAD: &str = r#""id":"packed","name":"Packed","theme":"neutral","size":"small","technique":"line-drawing",
    "techniques":["line-drawing"],"bg":"any","columns":3,"rows":2,"fallback":null,"note":"",
    "lines":["abc","def"],"roles":["ttt","ddd"],"frame_ms":100"#;

/// Bug: a frame that lists only its changed rows is read with the wrong rows, or without the rows that
/// it leaves as they were in the frame before it.
#[test]
fn a_frame_of_changed_rows_is_read_whole() {
    let file = format!(
        r#"{{{HEAD},"frames":[
            {{"changed":[[1,"xyz","aaa"]]}},
            {{"changed":[[0,"123","ggg"]]}},
            {{"lines":["---","==="],"roles":["fff","fff"]}}]}}"#
    );
    let art: TextArt = serde_json::from_str(&file).unwrap();
    let frame = |i: usize| (&art.frames[i].lines, &art.frames[i].roles);
    assert_eq!(
        frame(0),
        (
            &vec!["abc".into(), "xyz".into()],
            &vec!["ttt".into(), "aaa".into()]
        )
    );
    assert_eq!(
        frame(1),
        (
            &vec!["123".into(), "xyz".into()],
            &vec!["ggg".into(), "aaa".into()]
        )
    );
    assert_eq!(frame(2).0, &["---".to_string(), "===".to_string()]);
}

/// A row that the piece does not have is an error, not a panic when it is played.
#[test]
fn a_changed_row_that_is_not_there_is_refused() {
    let file = format!(r#"{{{HEAD},"frames":[{{"changed":[[2,"xyz","aaa"]]}}]}}"#);
    assert!(serde_json::from_str::<TextArt>(&file).is_err());
}

/// NF-start-32. Bug: showing a frame copied the whole art with all its frames, every frame.
#[test]
fn playing_art_at_its_own_size_makes_each_frame_once() {
    let long = art::library()
        .iter()
        .max_by_key(|a| a.frames.len())
        .unwrap();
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
