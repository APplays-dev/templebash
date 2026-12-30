//! A kept picture drawn again (BR-start-27).

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use tb_image::{Options, Source, Style, convert, keep};

/// A ring on a clear background, with a red half.
fn picture() -> Vec<u8> {
    let image = RgbaImage::from_fn(400, 300, |x, y| {
        let (dx, dy) = (x as f32 - 200.0, y as f32 - 150.0);
        let far = dx.hypot(dy);
        if !(60.0..140.0).contains(&far) {
            Rgba([0, 0, 0, 0])
        } else if x < 200 {
            Rgba([220, 40, 40, 255])
        } else {
            Rgba([230, 230, 230, 255])
        }
    });
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).unwrap();
    png.into_inner()
}

/// Bugs: the kept picture draws something else than what was added, because a choice is lost with
/// the note or the PNG is not the picture; a new size is not the size asked for.
#[test]
fn the_kept_picture_draws_the_piece_again() {
    let bytes = picture();
    let options = Options {
        style: Style::Braille,
        contrast: 130,
        threshold: 20,
        ..Options::default()
    };
    let pieces = convert(&bytes, "own", "ring", &options).unwrap();
    let source = Source::open(&keep(&bytes).unwrap()).unwrap();
    let noted = Options::from_note(&options.note()).unwrap();

    let again = source.draw(&noted, pieces[0].columns, pieces[0].rows);
    assert_eq!(again.lines, pieces[0].lines);
    assert_eq!(again.roles, pieces[0].roles);

    let large = source.draw(&noted, 150, 55);
    assert_eq!((large.columns, large.rows), (150, 55));
    assert!(large.lines.iter().all(|l| l.chars().count() == 150));
}
