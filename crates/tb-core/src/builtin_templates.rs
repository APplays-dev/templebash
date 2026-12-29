//! The twelve built-in templates, each placed by hand for the wide, medium and small sizes.
//! `x` and `width` count in the columns of their size: 112, 76 and 44.

use crate::color::ColorRole;
use crate::id::{ArtId, PieceId, TemplateId};
use crate::template::{
    Arrangement, ArtColor, ArtSource, BoxLine, Charset, Field, Layout, LayoutMode, LineStyle,
    LineValue, Piece, PieceKind, StackAlign, Template, TextAlign, TextBox,
};

/// The size of every small library piece.
const ART: (u16, u16) = (34, 12);
/// The `x` that centres such a piece in 112, 76 and 44 columns.
const WIDE_MIDDLE: u16 = 39;
const MEDIUM_MIDDLE: u16 = 21;
const SMALL_MIDDLE: u16 = 5;

/// The order is the order in Settings. The six of 0.5.0 come first, and their wide size is the one
/// of 0.5.0.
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
        dashboard(),
    ]
}

fn art_left() -> Template {
    sized(
        "side-left",
        "Art left",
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
            StackAlign::Center,
            vec![text_at("info", (0, 0), 44, info()), art_at(SMALL_MIDDLE, 5)],
        ),
    )
}

fn centred() -> Template {
    let info = || aligned(TextAlign::Center, info());
    sized(
        "center-top",
        "Above, centred",
        vec![
            art_piece(ArtSource::Theme, ArtColor::Theme, (34, 0), (44, 13)),
            text_at("info", (28, 14), 56, info()),
        ],
        placed(vec![
            art_at(MEDIUM_MIDDLE, 0),
            text_at("info", (10, 13), 56, info()),
        ]),
        column(
            StackAlign::Center,
            vec![
                art_at(SMALL_MIDDLE, 0),
                text_at("info", (0, 13), 44, info()),
            ],
        ),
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
        vec![
            art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (28, 15)),
            text_at("info", (32, 0), 60, info()),
        ],
        // The box stands at the middle of the picture's height.
        placed(vec![art_at(0, 0), text_at("info", (38, 3), 38, info())]),
        column(
            StackAlign::Center,
            vec![
                art_at(SMALL_MIDDLE, 0),
                text_at("info", (0, 13), 44, info()),
            ],
        ),
    )
}

fn wide_banner() -> Template {
    sized(
        "wide-banner",
        "Wide banner",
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
        with(temple((0, 0), (38, 17)), boxes(42, 0, 46)),
        placed(with(temple((0, 0), ART), boxes(36, 0, 38))),
        placed(with(temple((SMALL_MIDDLE, 0), ART), boxes(0, 13, 44))),
    )
}

/// The picture, the name under it, and one row of three facts. Midnight's own.
fn three_columns() -> Template {
    let name = || {
        aligned(
            TextAlign::Center,
            TextBox {
                lines: vec![line("", Field::App)],
                ..TextBox::default()
            },
        )
    };
    let fact = |id: &str, label: &str, field, at, width| {
        let text = TextBox {
            lines: vec![line(label, field)],
            ..TextBox::default()
        };
        text_at(id, at, width, aligned(TextAlign::Center, text))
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
        with(
            art_at(WIDE_MIDDLE, 0),
            text_at("info", (28, 13), 56, name()),
            facts([((7, 15), 30), ((41, 15), 30), ((75, 15), 30)]),
        ),
        placed(with(
            art_at(MEDIUM_MIDDLE, 0),
            text_at("info", (10, 13), 56, name()),
            // The system's name is the longest of the three.
            facts([((0, 15), 30), ((31, 15), 22), ((54, 15), 22)]),
        )),
        // No room for three in a row: one under the other.
        placed(with(
            art_at(SMALL_MIDDLE, 0),
            text_at("info", (0, 13), 44, name()),
            facts([((0, 15), 44), ((0, 16), 44), ((0, 17), 44)]),
        )),
    )
}

/// A welcome, set against the picture's left side. No facts about the computer. Daylight's own.
fn side_note() -> Template {
    let note = |align| {
        aligned(
            align,
            TextBox {
                lines: vec![
                    line("", Field::Greeting),
                    line("", Field::App),
                    line("", Field::Date),
                    line("", Field::Tip),
                ],
                ..TextBox::default()
            },
        )
    };
    sized(
        "note",
        "Side note",
        vec![
            text_at("info", (2, 4), 44, note(TextAlign::Right)),
            art_at(50, 0),
        ],
        placed(vec![
            text_at("info", (0, 4), 31, note(TextAlign::Right)),
            art_at(35, 0),
        ]),
        column(
            StackAlign::Center,
            vec![
                art_at(SMALL_MIDDLE, 0),
                text_at("info", (0, 13), 44, note(TextAlign::Center)),
            ],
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
    let at = |middle| {
        vec![
            art_at(middle, 0),
            text_at("info", (middle - 2, 13), ART.0 + 4, about()),
        ]
    };
    sized(
        "card",
        "Small card",
        at(WIDE_MIDDLE),
        placed(at(MEDIUM_MIDDLE)),
        placed(at(SMALL_MIDDLE)),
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
        vec![
            art_at(WIDE_MIDDLE, 0),
            system((22, 13), 32),
            session((58, 13), 32),
        ],
        placed(vec![
            art_at(MEDIUM_MIDDLE, 0),
            system((0, 13), 37),
            session((39, 13), 37),
        ]),
        placed(vec![
            art_at(SMALL_MIDDLE, 0),
            system((0, 13), 44),
            session((0, 17), 44),
        ]),
    )
}

/// The text first and the picture under it, as the ground. Forest's own.
fn art_below() -> Template {
    let info = || aligned(TextAlign::Center, info());
    let at = |x, width, middle| vec![text_at("info", (x, 0), width, info()), art_at(middle, 5)];
    sized(
        "art-below",
        "Art below",
        at(28, 56, WIDE_MIDDLE),
        placed(at(0, 76, MEDIUM_MIDDLE)),
        placed(at(0, 44, SMALL_MIDDLE)),
    )
}

/// Four boxes of everything the start screen can tell, with the picture.
fn dashboard() -> Template {
    let tile = |id: &str, title: &str, at, width, lines| Piece {
        // Four lines and the border, so that the rows of boxes are level.
        height: 6,
        ..text_at(id, at, width, card(title, LineStyle::Thin, lines))
    };
    let system = |at, width| {
        let lines = vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Theme", Field::ThemeName),
        ];
        tile("system", "System", at, width, lines)
    };
    let hardware = |at, width| {
        let lines = vec![
            line("Host", Field::Host),
            line("CPU", Field::Cpu),
            line("GPU", Field::Gpu),
            line("Memory", Field::Memory),
        ];
        tile("hardware", "Hardware", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line("Uptime", Field::Uptime),
            line("Load", Field::Load),
            line("Processes", Field::Processes),
            line("Window", Field::TerminalSize),
        ];
        tile("session", "Session", at, width, lines)
    };
    let today = |at, width| {
        let lines = vec![
            line("", Field::Date),
            line("Disk", Field::Disk),
            line("", Field::Tip),
            line("", Field::ColorDots),
        ];
        tile("today", "Today", at, width, lines)
    };
    let mut template = sized(
        "dashboard",
        "Dashboard",
        vec![
            art_at(0, 0),
            system((40, 0), 35),
            hardware((77, 0), 35),
            session((40, 6), 35),
            today((77, 6), 35),
        ],
        placed(vec![
            art_at(MEDIUM_MIDDLE, 0),
            system((0, 13), 37),
            hardware((39, 13), 37),
            session((0, 19), 37),
            today((39, 19), 37),
        ]),
        placed(vec![
            art_at(SMALL_MIDDLE, 0),
            system((0, 13), 44),
            hardware((0, 19), 44),
            session((0, 25), 44),
            today((0, 31), 44),
        ]),
    );
    // In a window wider than the design the boxes would drift away from the picture.
    template.layout.mode = LayoutMode::MaxWidth;
    template.layout.max_width_px = 960;
    template
}

/// A template with its wide pieces and its own medium and small sizes.
fn sized(
    id: &str,
    name: &str,
    wide: Vec<Piece>,
    medium: Arrangement,
    small: Arrangement,
) -> Template {
    Template {
        medium: Some(medium),
        small: Some(small),
        ..Template::new(TemplateId::new(id), name, Layout::default(), wide)
    }
}

/// An own size whose pieces stand where they are put, at any width of the size.
fn placed(pieces: Vec<Piece>) -> Arrangement {
    let layout = Layout {
        stack_when_small: false,
        ..Layout::default()
    };
    Arrangement { layout, pieces }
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

/// The theme's own art, at the size of its small piece.
fn art_at(x: u16, y: u16) -> Piece {
    art_piece(ArtSource::Theme, ArtColor::Theme, (x, y), ART)
}

fn art_piece(source: ArtSource, color: ArtColor, at: (u16, u16), size: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new("art"),
        visible: true,
        x: at.0,
        y: at.1,
        width: size.0,
        height: size.1,
        kind: PieceKind::Art {
            source,
            charset: Charset::Ascii,
            color,
        },
    }
}

fn text_at(id: &str, at: (u16, u16), width: u16, text: TextBox) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: at.0,
        y: at.1,
        width,
        height: 0,
        kind: PieceKind::Text(text),
    }
}

fn line(label: &str, field: Field) -> BoxLine {
    BoxLine {
        label: label.into(),
        value: LineValue::Field(field),
    }
}

fn aligned(align: TextAlign, text: TextBox) -> TextBox {
    TextBox { align, ..text }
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

/// A quiet box: a faint border, and the accent only in its title.
fn card(title: &str, border: LineStyle, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        border,
        title_color: ColorRole::Accent,
        lines,
        ..TextBox::default()
    }
}
