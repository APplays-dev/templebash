//! The eleven basic templates at the end of the list: one picture and a few facts.

use crate::color::ColorRole;
use crate::id::ArtId;
use crate::template::{
    Arrangement, ArtColor, ArtSource, BoxLine, Field, Layout, LayoutMode, LineStyle, Piece,
    StackAlign, Template, TextAlign, TextBox,
};

use super::{ART, aligned, art_at, art_piece, card, line, placed, sized, text_at};

pub(super) fn build() -> Vec<Template> {
    vec![
        art_left(),
        art_right(),
        centred(),
        rounded_box(),
        wide_banner(),
        symbols_and_boxes(),
        three_columns(),
        side_note(),
        small_card(),
        twin_cards(),
        art_below(),
    ]
}

fn art_left() -> Template {
    sized(
        "side-left",
        "Art left",
        "The picture with the facts at its right.",
        vec![theme_art(), text_at("info", (40, 3), 60, info())],
        placed(vec![art_at(0, 0), text_at("info", (38, 4), 38, info())]),
        column(
            StackAlign::Left,
            vec![art_at(0, 0), text_at("info", (0, 13), 44, info())],
        ),
    )
}

fn art_right() -> Template {
    sized(
        "side-right",
        "Art right",
        "The facts first, the picture at their right.",
        vec![
            text_at("info", (0, 3), 50, info()),
            Piece {
                x: 54,
                ..theme_art()
            },
        ],
        placed(vec![text_at("info", (0, 4), 40, info()), art_at(42, 0)]),
        // Text first, the picture under it.
        column(
            StackAlign::Left,
            vec![text_at("info", (0, 0), 44, info()), art_at(0, 5)],
        ),
    )
}

/// The text centred under the picture, both at the left edge.
fn centred() -> Template {
    let info = || aligned(TextAlign::Center, info());
    sized(
        "center-top",
        "Above, centred",
        "The text centred under the picture.",
        vec![art_at(2, 0), text_at("info", (0, 13), ART.0 + 4, info())],
        placed(vec![
            art_at(2, 0),
            text_at("info", (0, 13), ART.0 + 4, info()),
        ]),
        placed(vec![
            art_at(2, 0),
            text_at("info", (0, 13), ART.0 + 4, info()),
        ]),
    )
}

fn rounded_box() -> Template {
    let info = || TextBox {
        border: LineStyle::Rounded,
        ..info()
    };
    sized(
        "boxed",
        "Rounded box",
        "The facts in a rounded box beside the picture.",
        vec![
            art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (28, 15)),
            text_at("info", (32, 0), 60, info()),
        ],
        // The box stands at the middle of the picture's height.
        placed(vec![art_at(0, 0), text_at("info", (38, 3), 38, info())]),
        column(
            StackAlign::Left,
            vec![art_at(0, 0), text_at("info", (0, 13), 44, info())],
        ),
    )
}

fn wide_banner() -> Template {
    sized(
        "wide-banner",
        "Wide banner",
        "A picture over one block of facts.",
        vec![
            art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (64, 14)),
            text_at("info", (0, 15), 112, info()),
        ],
        placed(vec![art_at(0, 0), text_at("info", (0, 13), 76, info())]),
        column(
            StackAlign::Left,
            vec![art_at(0, 0), text_at("info", (0, 13), 44, info())],
        ),
    )
}

fn symbols_and_boxes() -> Template {
    let temple = |at, size| {
        art_piece(
            ArtSource::Piece(ArtId::new("temple-small")),
            ArtColor::Role(ColorRole::Accent),
            at,
            size,
        )
    };
    // The three boxes, one on the other, from `(x, y)`.
    let boxes = |x: u16, y: u16, width: u16| {
        let hardware = titled(
            "Hardware",
            ColorRole::Blue,
            vec![
                line("Host", Field::Host),
                line("CPU", Field::Cpu),
                line("GPU", Field::Gpu),
                line("Memory", Field::Memory),
                line("Disk", Field::Disk),
            ],
        );
        let software = titled(
            "Software",
            ColorRole::Magenta,
            vec![
                line("OS", Field::Os),
                line("Kernel", Field::Kernel),
                line("Shell", Field::Shell),
                line("Theme", Field::ThemeName),
            ],
        );
        let session = titled(
            "Session",
            ColorRole::Green,
            vec![
                line("Uptime", Field::Uptime),
                line("Load", Field::Load),
                line("Processes", Field::Processes),
                line("Terminal", Field::TerminalSize),
                line("", Field::ColorDots),
            ],
        );
        [
            text_at("hardware", (x, y), width, hardware),
            text_at("software", (x, y + 7), width, software),
            text_at("session", (x, y + 13), width, session),
        ]
    };
    let with = |art: Piece, boxes: [Piece; 3]| {
        let mut pieces = vec![art];
        pieces.extend(boxes);
        pieces
    };
    sized(
        "sym-boxes",
        "Symbols and 3 boxes",
        "A temple beside Hardware, Software and Session boxes.",
        with(temple((0, 0), (38, 17)), boxes(42, 0, 46)),
        placed(with(temple((0, 0), ART), boxes(36, 0, 38))),
        placed(with(temple((0, 0), ART), boxes(0, 13, 44))),
    )
}

/// The picture, the name under it, and one row of three facts. Midnight's own.
fn three_columns() -> Template {
    let name = || TextBox {
        lines: vec![line("", Field::App)],
        ..TextBox::default()
    };
    let fact = |id: &str, label: &str, field, at, width| {
        let text = TextBox {
            lines: vec![line(label, field)],
            ..TextBox::default()
        };
        text_at(id, at, width, text)
    };
    let facts = |[os, shell, window]: [((u16, u16), u16); 3]| {
        [
            fact("os", "OS", Field::Os, os.0, os.1),
            fact("shell", "Shell", Field::Shell, shell.0, shell.1),
            fact("window", "Window", Field::TerminalSize, window.0, window.1),
        ]
    };
    let with = |art: Piece, name: Piece, facts: [Piece; 3]| {
        let mut pieces = vec![art, name];
        pieces.extend(facts);
        pieces
    };
    sized(
        "columns",
        "Three columns",
        "The picture, the name under it, and one row of three facts.",
        with(
            art_at(0, 0),
            text_at("info", (0, 13), 56, name()),
            facts([((0, 15), 34), ((36, 15), 24), ((62, 15), 24)]),
        ),
        placed(with(
            art_at(0, 0),
            text_at("info", (0, 13), 56, name()),
            // The system's name is the longest of the three.
            facts([((0, 15), 30), ((31, 15), 22), ((54, 15), 22)]),
        )),
        // No room for three in a row: one under the other.
        placed(with(
            art_at(0, 0),
            text_at("info", (0, 13), 44, name()),
            facts([((0, 15), 44), ((0, 16), 44), ((0, 17), 44)]),
        )),
    )
}

/// A welcome beside the picture. No facts about the computer. Daylight's own.
fn side_note() -> Template {
    let note = || TextBox {
        lines: vec![
            line("", Field::Greeting),
            line("", Field::App),
            line("", Field::Date),
            line("", Field::Tip),
        ],
        ..TextBox::default()
    };
    sized(
        "note",
        "Side note",
        "A welcome beside the picture. No facts about the computer.",
        vec![art_at(0, 0), text_at("info", (38, 4), 44, note())],
        placed(vec![art_at(0, 0), text_at("info", (37, 4), 39, note())]),
        column(
            StackAlign::Left,
            vec![art_at(0, 0), text_at("info", (0, 13), 44, note())],
        ),
    )
}

/// The picture over a card a little wider than it. Organic's own.
fn small_card() -> Template {
    let about = || {
        card(
            "templebash",
            LineStyle::Rounded,
            vec![
                line("OS", Field::Os),
                line("Shell", Field::Shell),
                line("Window", Field::TerminalSize),
            ],
        )
    };
    // Two columns past the picture on each side, so that a system's name stays on one line.
    let at = || vec![art_at(2, 0), text_at("info", (0, 13), ART.0 + 4, about())];
    sized(
        "card",
        "Small card",
        "The picture over a card a little wider than it.",
        at(),
        placed(at()),
        placed(at()),
    )
}

/// The picture over two cards. Mars's own.
fn twin_cards() -> Template {
    let system = |at, width| {
        let lines = vec![line("OS", Field::Os), line("Shell", Field::Shell)];
        text_at("system", at, width, card("System", LineStyle::Thin, lines))
    };
    let session = |at, width| {
        let lines = vec![
            line("Uptime", Field::Uptime),
            line("Window", Field::TerminalSize),
        ];
        text_at(
            "session",
            at,
            width,
            card("Session", LineStyle::Thin, lines),
        )
    };
    sized(
        "twin-cards",
        "Twin cards",
        "The picture over two cards.",
        vec![art_at(0, 0), system((0, 13), 37), session((39, 13), 37)],
        placed(vec![
            art_at(0, 0),
            system((0, 13), 37),
            session((39, 13), 37),
        ]),
        placed(vec![
            art_at(0, 0),
            system((0, 13), 44),
            session((0, 17), 44),
        ]),
    )
}

/// The text first and the picture under it, as the ground.
fn art_below() -> Template {
    let at = |width| vec![text_at("info", (0, 0), width, info()), art_at(0, 5)];
    sized(
        "art-below",
        "Art below",
        "The text first and the picture under it.",
        at(56),
        placed(at(76)),
        placed(at(44)),
    )
}

/// An own size in one column, in the order of the pieces.
fn column(align: StackAlign, pieces: Vec<Piece>) -> Arrangement {
    let layout = Layout {
        mode: LayoutMode::Stacked,
        stack_when_small: false,
        stack_align: align,
        ..Layout::default()
    };
    Arrangement { layout, pieces }
}

/// The theme's own art, as the wide sizes of 0.5.0 hold it.
fn theme_art() -> Piece {
    art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (36, 14))
}

/// App name, then OS, shell and window size.
fn info() -> TextBox {
    TextBox {
        lines: vec![
            line("", Field::App),
            line("OS", Field::Os),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
        ],
        ..TextBox::default()
    }
}

/// A box with its title, border and labels in one colour.
fn titled(title: &str, color: ColorRole, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        border: LineStyle::Thin,
        border_color: color,
        title_color: color,
        label_color: color,
        lines,
        ..TextBox::default()
    }
}
