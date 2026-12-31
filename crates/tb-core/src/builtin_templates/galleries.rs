//! The Galleries: framed pictures with a little text. The wide sizes are hung as drawn; the medium
//! and small ones take the same pictures, fewer or closer cut.
//!
//! A framed picture's rectangle counts the frame: the picture starts two columns and one row in, and
//! is four columns and two rows smaller. Pictures do not scale with the window, so the wide sizes
//! are narrow enough to stand as they are at 100 columns too.

use crate::color::ColorRole;
use crate::template::{
    ArtFrame, BoxLine, Crop, Field, Piece, PieceKind, Template, TextAlign, TextBox,
};

use super::{aligned, line, picture, placed, sized, text_at, trimmed};

fn cut(left: u16, top: u16, right: u16, bottom: u16) -> Crop {
    Crop {
        left,
        top,
        right,
        bottom,
    }
}

/// `piece` in a thin frame with `title` in it.
fn framed(mut piece: Piece, title: &str, title_color: ColorRole) -> Piece {
    if let PieceKind::Art { frame, .. } = &mut piece.kind {
        *frame = Some(ArtFrame {
            title: title.into(),
            title_color,
            ..ArtFrame::default()
        });
    }
    piece
}

/// Three small pictures under a wide one, and a line of readings.
pub(super) fn filmstrip() -> Template {
    let centred = |id: &str, at, width, lines| {
        let text = TextBox {
            lines,
            ..TextBox::default()
        };
        text_at(id, at, width, aligned(TextAlign::Center, text))
    };
    let day = || vec![line("", Field::Date), line("", Field::ColorDots)];
    let system = || vec![line("", Field::Os), line("", Field::Shell)];
    let room = || vec![line("Memory", Field::Memory), line("Disk", Field::Disk)];
    let facts = || -> Vec<BoxLine> { system().into_iter().chain(room()).collect() };

    let train = |at, size, crop| {
        let art = trimmed(picture("art-2", "night-train-small", at, size), crop);
        framed(art, "02  Night train", ColorRole::Dim)
    };
    let planet = |at, size, crop| {
        let art = trimmed(picture("art-3", "ringed-planet-small", at, size), crop);
        framed(art, "03  Ringed planet", ColorRole::Dim)
    };
    let windmill = |title, at, size, crop| {
        let art = trimmed(picture("art-4", "mars-windmill-small", at, size), crop);
        framed(art, title, ColorRole::Dim)
    };
    let lake = |art: Piece| framed(art, "01  Temple lake", ColorRole::Text);
    sized(
        "gallery",
        "Gallery filmstrip",
        vec![
            lake(trimmed(
                picture("art", "temple-lake", (0, 0), (100, 17)),
                cut(4, 6, 4, 5),
            )),
            train((0, 18), (31, 11), cut(4, 3, 3, 0)),
            planet((35, 18), (31, 11), cut(4, 1, 3, 2)),
            windmill("04  Mars windmill", (70, 18), (30, 11), cut(2, 0, 4, 0)),
            centred("today", (0, 30), 37, day()),
            centred("system", (38, 30), 29, system()),
            centred("load", (70, 30), 30, room()),
        ],
        // The planet gives way: two small pictures fill the width.
        placed(vec![
            lake(trimmed(
                picture("art", "temple-lake-large", (0, 0), (76, 15)),
                cut(0, 5, 0, 4),
            )),
            train((0, 16), (38, 11), cut(0, 3, 0, 0)),
            windmill("03  Mars windmill", (40, 16), (36, 11), Crop::default()),
            centred("today", (0, 28), 38, day()),
            centred("system", (40, 28), 36, facts()),
        ]),
        placed(vec![
            lake(picture("art", "temple-lake-small", (0, 0), (38, 14))),
            windmill("02  Mars windmill", (0, 15), (36, 11), Crop::default()),
            centred("today", (0, 27), 38, day()),
            centred("system", (0, 30), 38, facts()),
        ]),
    )
}
