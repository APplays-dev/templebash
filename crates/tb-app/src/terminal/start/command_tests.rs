use super::*;

/// Bug: a command's colours, window title or direction marks reach the start screen.
#[test]
fn only_the_text_of_the_first_line_is_kept() {
    let output = b"\x1b]0;title\x07\x1b]8;;http://x\x1b\\\x1b[1;31mred\x1b[0m\x1b(B\t\
        a\xc2\x9b2Jb\xc2\x9d0;t\xc2\x9cc\xe2\x80\xae\xe2\x81\xa6\xd8\x9c\x07\x00d \xff\r\nsecond";
    assert_eq!(
        plain_first_line(output).as_deref(),
        Some("red abcd \u{fffd}")
    );
}

/// Bug: an empty line is shown as a value, or the second line takes its place.
#[test]
fn an_empty_first_line_is_no_value() {
    for output in [&b""[..], b"\nsecond", b" \x1b[2J \n", b"\x1b]0;unended"] {
        assert_eq!(plain_first_line(output), None, "{output:?}");
    }
}
