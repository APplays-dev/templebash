//! A template's three sizes: the form in the settings file, and which pieces a width takes.

use tb_core::geom::CellPos;
use tb_core::layout;
use tb_core::template::Template;

/// As 0.5.0 writes a template.
const WIDE_ONLY: &str = concat!(
    r#"{"id":"mine","name":"Mine","#,
    r#""layout":{"mode":"max_width","max_width_px":720,"stack_when_small":true,"stack_align":"center"},"#,
    r#""pieces":[{"id":"art","visible":true,"x":0,"y":0,"width":28,"height":3,"#,
    r#""kind":{"art":{"source":"theme","charset":"ascii","color":"theme"}}}]}"#,
);

/// The same, with a small size of its own.
const SIZED: &str = concat!(
    r#"{"id":"mine","name":"Mine","#,
    r#""layout":{"mode":"by_size","wide_mode":"max_width","max_width_px":720,"#,
    r#""stack_when_small":true,"stack_align":"center"},"#,
    r#""pieces":[{"id":"art","visible":true,"x":0,"y":0,"width":28,"height":3,"#,
    r#""kind":{"art":{"source":"theme","charset":"ascii","color":"theme"}}}],"#,
    r#""small":{"layout":{"mode":"responsive","max_width_px":720,"stack_when_small":false,"#,
    r#""stack_align":"left"},"#,
    r#""pieces":[{"id":"art","visible":true,"x":22,"y":1,"width":10,"height":3,"#,
    r#""kind":{"art":{"source":"theme","charset":"ascii","color":"theme"}}}]}}"#,
);

fn read(file: &str) -> Template {
    serde_json::from_str(file).unwrap()
}

/// Bug: a template saved by 0.5.0 came back with other keys, or an own size was lost on the way.
#[test]
fn both_file_forms_are_written_as_they_were_read() {
    for file in [WIDE_ONLY, SIZED] {
        assert_eq!(serde_json::to_string(&read(file)).unwrap(), file);
    }
}

/// Bug: an own size was drawn from the wide pieces, or scaled by the wide design columns.
#[test]
fn a_width_takes_the_pieces_of_its_own_size() {
    let template = read(SIZED);
    let at = |columns| layout::arrange(&template, columns)[0].rect.origin;
    assert_eq!(at(44), CellPos::new(22, 1));
    assert_eq!(at(80).row, 0);
}
