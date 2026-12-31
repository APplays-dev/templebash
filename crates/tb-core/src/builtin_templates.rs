//! The nineteen built-in templates, each placed by hand for the wide, medium and small sizes.
//! `x` and `width` count in the columns of their size: 112, 76 and 44. All of them start at the left
//! edge of the window and stay there, however wide it is.

use crate::color::ColorRole;
use crate::id::{ArtId, PieceId, TemplateId};
use crate::template::{
    Arrangement, ArtColor, ArtSource, BoxLine, Charset, Crop, Field, Layout, LayoutMode, LineStyle,
    LineValue, Piece, PieceKind, StackAlign, Template, TextAlign, TextBox,
};

#[path = "builtin_templates/scenes.rs"]
mod scenes;

/// The size of the small library pieces that the themes use.
const ART: (u16, u16) = (34, 12);

/// What each built-in shows, in one line.
const NOTES: [(&str, &str); 19] = [
    ("side-left", "The picture with the facts at its right."),
    ("side-right", "The facts first, the picture at their right."),
    ("center-top", "The text centred under the picture."),
    ("boxed", "The facts in a rounded box beside the picture."),
    ("wide-banner", "A picture over one block of facts."),
    (
        "sym-boxes",
        "A temple beside Hardware, Software and Session boxes.",
    ),
    (
        "columns",
        "The picture, the name under it, and one row of three facts.",
    ),
    (
        "note",
        "A welcome beside the picture. No facts about the computer.",
    ),
    ("card", "The picture over a card a little wider than it."),
    ("twin-cards", "The picture over two cards."),
    ("art-below", "The text first and the picture under it."),
    (
        "dashboard",
        "Four boxes of everything the start screen can tell.",
    ),
    ("big-temple", "The largest temple over two boxes."),
    (
        "moon-valley",
        "A large moon over mountains with the boxes beside it.",
    ),
    ("big-wordmark", "The name in large letters over the facts."),
    (
        "panorama",
        "A cabin across the window over boxes and a strip with the day.",
    ),
    (
        "control-room",
        "The Mars base over three boxes, and readings at its side.",
    ),
    ("magazine", "Pictures and boxes change sides half way down."),
    (
        "gallery",
        "Three framed pictures hung together, with their plaques.",
    ),
];

/// The order is the order in Settings: big scenes first, the basic templates last (BH-start-17).
pub(super) fn build() -> Vec<Template> {
    let templates = vec![
        panorama(),
        control_room(),
        gallery(),
        moon_valley(),
        big_temple(),
        big_wordmark(),
        dashboard(),
        magazine(),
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
    ];
    let noted = templates.into_iter().map(with_note);
    scenes::build().into_iter().chain(noted).collect()
}

fn with_note(template: Template) -> Template {
    let note = NOTES.iter().find(|(id, _)| *id == template.id.as_str());
    Template {
        note: note.map(|(_, note)| (*note).into()).unwrap_or_default(),
        ..template
    }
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
    sized("card", "Small card", at(), placed(at()), placed(at()))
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
        at(56),
        placed(at(76)),
        placed(at(44)),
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
    sized(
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
            art_at(0, 0),
            system((0, 13), 37),
            hardware((39, 13), 37),
            session((0, 19), 37),
            today((39, 19), 37),
        ]),
        placed(vec![
            art_at(0, 0),
            system((0, 13), 44),
            hardware((0, 19), 44),
            session((0, 25), 44),
            today((0, 31), 44),
        ]),
    )
}

/// A box about the computer and one about this session, for the big pictures.
fn system_box(at: (u16, u16), width: u16) -> Piece {
    let lines = vec![
        line("OS", Field::Os),
        line("Shell", Field::Shell),
        line("Memory", Field::Memory),
    ];
    text_at("system", at, width, card("System", LineStyle::Thin, lines))
}

fn session_box(at: (u16, u16), width: u16) -> Piece {
    let lines = vec![
        line("Uptime", Field::Uptime),
        line("Window", Field::TerminalSize),
        line("Theme", Field::ThemeName),
    ];
    let text = card("Session", LineStyle::Thin, lines);
    text_at("session", at, width, text)
}

/// A library picture at `(0, 0)`, `size` large.
fn library_art(id: &str, size: (u16, u16)) -> Piece {
    let source = ArtSource::Piece(ArtId::new(id));
    art_piece(source, ArtColor::Theme, (0, 0), size)
}

/// The largest temple, as wide as the window, over two boxes. A lower window takes a smaller one and
/// the boxes move up with it.
fn big_temple() -> Template {
    sized(
        "big-temple",
        "Big temple",
        vec![
            library_art("temple-full", (104, 30)),
            system_box((0, 31), 51),
            session_box((53, 31), 51),
        ],
        placed(vec![
            library_art("temple-large", (72, 22)),
            system_box((0, 23), 37),
            session_box((39, 23), 37),
        ]),
        placed(vec![
            library_art("temple-small", ART),
            system_box((0, 13), 44),
            session_box((0, 18), 44),
        ]),
    )
}

/// The large moon over mountains with the boxes beside it, so that it also fits a low window.
fn moon_valley() -> Template {
    let hello = |at, width| {
        let lines = vec![line("", Field::Greeting), line("", Field::Date)];
        text_at("hello", at, width, card("", LineStyle::Rounded, lines))
    };
    sized(
        "moon-valley",
        "Moon valley",
        vec![
            library_art("midnight-moon-mountains-large", (72, 22)),
            // Wide enough for the longest date on one line.
            hello((73, 0), 39),
            system_box((73, 5), 39),
            session_box((73, 11), 39),
        ],
        placed(vec![
            library_art("midnight-moon-mountains-large", (72, 22)),
            system_box((0, 23), 37),
            session_box((39, 23), 37),
        ]),
        placed(vec![
            library_art("midnight-moon", ART),
            system_box((0, 13), 44),
            session_box((0, 18), 44),
        ]),
    )
}

/// The program's name in large letters, cropped to the letters, over the facts.
fn big_wordmark() -> Template {
    let word = |id: &str, size: (u16, u16), crop: Crop| {
        let mut piece = library_art(id, size);
        if let PieceKind::Art { crop: cut, .. } = &mut piece.kind {
            *cut = crop;
        }
        piece
    };
    let facts = |at, width| {
        let lines = vec![
            line("OS", Field::Os),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
        ];
        text_at("info", at, width, card("", LineStyle::Rounded, lines))
    };
    let letters = Crop {
        left: 14,
        top: 3,
        right: 19,
        bottom: 9,
    };
    sized(
        "big-wordmark",
        "Big wordmark",
        vec![
            word("templebash-wordmark-banner", (71, 18), letters),
            facts((74, 0), 38),
        ],
        placed(vec![
            library_art("templebash-wordmark-panel", (64, 18)),
            facts((0, 19), 64),
        ]),
        placed(vec![
            library_art("templebash-mark", ART),
            facts((0, 13), 44),
        ]),
    )
}

/// A picture across the window over a row of boxes and a strip with the day.
fn panorama() -> Template {
    // The cabin and its trees, without the sky above them.
    let sky = Crop {
        left: 2,
        top: 12,
        right: 2,
        bottom: 0,
    };
    // Enough of the sky is left for the smoke over the chimney.
    let roofs = Crop {
        top: 5,
        ..Crop::default()
    };
    sized(
        "panorama",
        "Panorama",
        vec![
            trimmed(picture("art", "forest-cabin-night", (0, 0), (100, 18)), sky),
            tile("system", "System", (0, 19), 36, 6, system_lines()),
            tile("load", "Load", (38, 19), 31, 6, load_lines()),
            tile("commands", "Commands", (71, 19), 29, 6, commands(4)),
            tile("today", "Today", (0, 26), 74, 4, day_lines()),
            tile("colours", "Colours", (76, 26), 24, 4, colour_lines()),
        ],
        placed(vec![
            trimmed(
                picture("art", "forest-cabin-night-large", (0, 0), (72, 17)),
                roofs,
            ),
            tile("system", "System", (0, 18), 37, 6, system_lines()),
            tile("load", "Load", (39, 18), 33, 6, load_lines()),
            tile("today", "Today", (0, 25), 49, 4, day_lines()),
            tile("colours", "Colours", (51, 25), 21, 4, colour_lines()),
            tile("commands", "Commands", (0, 30), 72, 4, commands(2)),
        ]),
        under_small(
            "forest-cabin-night-small",
            [
                ("system", "System", system_lines()),
                ("load", "Load", load_lines()),
                ("today", "Today", day_lines()),
                ("colours", "Colours", colour_lines()),
            ],
        ),
    )
}

/// Two columns: the base, with a truck driving past it, over three boxes, and a column of readings at
/// its side.
fn control_room() -> Template {
    let machine = || {
        vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
            line("Host", Field::Host),
        ]
    };
    let gauges = || {
        let mut lines = load_lines();
        lines.insert(3, line("Processes", Field::Processes));
        lines
    };
    let chips = || vec![line("", Field::Cpu), line("", Field::Gpu)];
    let session = || {
        let mut lines = vec![line("User", Field::User)];
        lines.extend(colour_lines());
        lines
    };
    // Narrow enough for the readings to stay beside it in any wide window.
    let sides = Crop {
        left: 2,
        right: 2,
        ..Crop::default()
    };
    sized(
        "control-room",
        "Control room",
        vec![
            trimmed(picture("art", "mars-base-truck", (0, 0), (68, 22)), sides),
            tile("system", "System", (70, 0), 42, 7, machine()),
            tile("load", "Load", (70, 8), 42, 7, gauges()),
            tile("chips", "Chips", (70, 16), 42, 6, chips()),
            tile("commands", "Commands", (0, 23), 26, 5, commands(3)),
            tile("today", "Today", (28, 23), 40, 5, today_lines()),
            tile("session", "Session", (70, 23), 42, 5, session()),
        ],
        // The truck is wider than half the window, so the boxes go under it, and only as many as
        // leave it on a window of 36 rows.
        placed(vec![
            trimmed(
                picture("art", "mars-base-truck-large", (0, 0), (64, 19)),
                Crop {
                    top: 1,
                    ..Crop::default()
                },
            ),
            tile("system", "System", (0, 19), 37, 7, machine()),
            tile("load", "Load", (39, 19), 37, 7, gauges()),
            tile("chips", "Chips", (0, 26), 76, 4, chips()),
            tile("today", "Today", (0, 30), 53, 4, day_lines()),
            tile("colours", "Colours", (55, 30), 21, 4, colour_lines()),
        ]),
        under_small(
            "mars-planet",
            [
                ("system", "System", machine()),
                ("load", "Load", gauges()),
                ("chips", "Chips", chips()),
                ("session", "Session", session()),
            ],
        ),
    )
}

/// Pictures and boxes change sides half way down.
fn magazine() -> Template {
    let about = || {
        let mut lines = system_lines();
        lines.extend([line("Theme", Field::ThemeName), line("", Field::ColorDots)]);
        lines
    };
    let session = || {
        let mut lines = load_lines();
        lines.extend([
            line("Processes", Field::Processes),
            line("Host", Field::Host),
        ]);
        lines
    };
    // The train and the moon with little of the ground, narrow enough to stand beside the boxes in
    // any wide window.
    let train = |sides, bottom| Crop {
        left: sides,
        right: sides,
        top: 1,
        bottom,
    };
    let keys = || {
        text_lines(&[
            ("Tab", "finish a name"),
            ("Ctrl+R", "find in history"),
            ("Ctrl+A", "start of line"),
            ("Ctrl+C", "stop a program"),
        ])
    };
    sized(
        "magazine",
        "Magazine",
        vec![
            picture("art", "ringed-planet-small", (0, 0), ART),
            tile("today", "Today", (38, 0), 68, 5, today_lines()),
            tile("commands", "Commands", (38, 6), 33, 6, commands(4)),
            tile("keys", "Keys", (73, 6), 33, 6, keys()),
            tile("system", "System", (0, 13), 36, 8, about()),
            tile("load", "Load", (0, 22), 36, 8, session()),
            trimmed(
                picture("art-2", "night-train", (38, 13), (68, 17)),
                train(2, 4),
            ),
        ],
        placed(vec![
            trimmed(picture("art", "night-train", (0, 0), (72, 14)), train(0, 7)),
            picture("art-2", "ringed-planet-small", (0, 15), ART),
            tile("system", "System", (36, 15), 36, 6, system_lines()),
            tile("load", "Load", (36, 21), 36, 7, {
                let mut lines = load_lines();
                lines.push(line("Processes", Field::Processes));
                lines
            }),
            tile("today", "Today", (0, 29), 49, 4, {
                vec![line("", Field::Date), line("Host", Field::Host)]
            }),
            tile("colours", "Colours", (51, 29), 21, 4, colour_lines()),
        ]),
        under_small(
            "night-train-small",
            [
                ("system", "System", about()),
                ("load", "Load", session()),
                ("today", "Today", today_lines()),
                ("keys", "Keys", keys()),
            ],
        ),
    )
}

/// Three framed pictures hung together, with their plaques.
fn gallery() -> Template {
    let plaque = |id: &str, title: &str, at, width, height, lines| Piece {
        height,
        ..text_at(id, at, width, card(title, LineStyle::Double, lines))
    };
    let system = || vec![line("", Field::Os), line("", Field::Shell)];
    let room = || vec![line("Memory", Field::Memory), line("Disk", Field::Disk)];
    let visit = || vec![line("Uptime", Field::Uptime), line("", Field::ColorDots)];
    let date = || vec![line("", Field::Date)];
    // Narrow enough to hang beside the small ones in any wide window.
    let sides = Crop {
        left: 4,
        right: 2,
        ..Crop::default()
    };
    let shore = Crop {
        bottom: 2,
        ..Crop::default()
    };
    sized(
        "gallery",
        "Gallery",
        vec![
            picture("art", "windmill-small", (0, 0), ART),
            trimmed(picture("art-2", "lighthouse", (38, 0), (66, 22)), sides),
            picture("art-3", "aquarium-small", (0, 13), ART),
            plaque("today", "Today", (38, 22), 66, 3, date()),
            plaque("system", "System", (0, 26), 34, 4, system()),
            plaque("load", "Load", (38, 26), 31, 4, room()),
            plaque("colours", "Visit", (73, 26), 31, 4, visit()),
        ],
        placed(vec![
            trimmed(picture("art", "lighthouse", (0, 0), (72, 20)), shore),
            plaque("today", "Today", (0, 20), 72, 3, date()),
            plaque("system", "System", (0, 24), 35, 4, system()),
            plaque("load", "Load", (37, 24), 35, 4, room()),
            plaque("colours", "Visit", (0, 29), 72, 4, visit()),
        ]),
        placed(vec![
            picture("art", "lighthouse-small", (0, 0), ART),
            plaque("today", "Today", (0, 13), 44, 3, date()),
            plaque("system", "System", (0, 16), 44, 4, system()),
            plaque("load", "Load", (0, 20), 44, 4, room()),
            plaque("colours", "Visit", (0, 24), 44, 4, visit()),
        ]),
    )
}

/// One of the library's pictures at its own place. Every picture of a template needs its own id.
fn picture(piece: &str, id: &str, at: (u16, u16), size: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new(piece),
        x: at.0,
        y: at.1,
        ..library_art(id, size)
    }
}

fn trimmed(mut piece: Piece, cut: Crop) -> Piece {
    if let PieceKind::Art { crop, .. } = &mut piece.kind {
        *crop = cut;
    }
    piece
}

/// A card of a set height, so that the boxes of a row stay level when a value is missing.
fn tile(
    id: &str,
    title: &str,
    at: (u16, u16),
    width: u16,
    height: u16,
    lines: Vec<BoxLine>,
) -> Piece {
    Piece {
        height,
        ..text_at(id, at, width, card(title, LineStyle::Thin, lines))
    }
}

/// The small size of a filled template: a small picture over its boxes, each on the next.
fn under_small(art: &str, boxes: [(&str, &str, Vec<BoxLine>); 4]) -> Arrangement {
    let mut pieces = vec![picture("art", art, (0, 0), ART)];
    let mut row = ART.1 + 1;
    for (id, title, lines) in boxes {
        let height = lines.len() as u16 + 2;
        pieces.push(tile(id, title, (0, row), 44, height, lines));
        row += height;
    }
    placed(pieces)
}

fn system_lines() -> Vec<BoxLine> {
    vec![
        line("OS", Field::Os),
        line("Kernel", Field::Kernel),
        line("Shell", Field::Shell),
        line("Window", Field::TerminalSize),
    ]
}

fn load_lines() -> Vec<BoxLine> {
    vec![
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Uptime", Field::Uptime),
    ]
}

fn day_lines() -> Vec<BoxLine> {
    vec![line("", Field::Greeting), line("", Field::Date)]
}

fn today_lines() -> Vec<BoxLine> {
    let mut lines = day_lines();
    lines.push(line("", Field::Tip));
    lines
}

fn colour_lines() -> Vec<BoxLine> {
    vec![line("", Field::ThemeName), line("", Field::ColorDots)]
}

/// The first `count` of a few commands worth knowing.
fn commands(count: usize) -> Vec<BoxLine> {
    let mut lines = text_lines(&[
        ("ls -la", "all files"),
        ("cd -", "last folder"),
        ("du -sh *", "folder sizes"),
        ("grep -rn", "search in files"),
    ]);
    lines.truncate(count);
    lines
}

fn text_lines(all: &[(&str, &str)]) -> Vec<BoxLine> {
    let line = |&(label, text): &(&str, &str)| BoxLine {
        label: label.into(),
        value: LineValue::Text(text.into()),
    };
    all.iter().map(line).collect()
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
            crop: Crop::default(),
            size: None,
            frame: None,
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
