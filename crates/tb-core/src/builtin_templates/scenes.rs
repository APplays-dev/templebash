//! The five big scenes at the head of the list. The wide sizes are placed as drawn; the medium and
//! small ones take the same parts with the small pictures.

use crate::color::ColorRole;
use crate::template::{
    BoxLine, Crop, Field, Fill, LineStyle, Piece, PieceKind, Template, TextAlign, TextBox,
};

use super::{ART, aligned, line, picture, placed, sized, text_at, text_lines, trimmed};

pub(super) fn build() -> Vec<Template> {
    vec![
        departures(),
        launch_pad(),
        neon_street(),
        waterfall(),
        lighthouse_watch(),
    ]
}

fn noted(note: &str, template: Template) -> Template {
    Template {
        note: note.into(),
        ..template
    }
}

fn sides(left: u16, right: u16) -> Crop {
    Crop {
        left,
        right,
        ..Crop::default()
    }
}

/// Text without a border.
fn plain(title: &str, color: ColorRole, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        title_color: color,
        lines,
        ..TextBox::default()
    }
}

/// A flip board over a timetable of readings.
fn departures() -> Template {
    let section = |id: &str, title: &str, at, width, lines| {
        text_at(id, at, width, plain(title, ColorRole::Yellow, lines))
    };
    let machine = |at, width| {
        let lines = vec![
            line("Host     ", Field::Host),
            line("CPU      ", Field::Cpu),
            line("GPU      ", Field::Gpu),
            line("Memory   ", Field::Memory),
        ];
        section("machine", "A  MACHINE", at, width, lines)
    };
    let system = |at, width| {
        let lines = vec![
            line("OS       ", Field::Os),
            line("Kernel   ", Field::Kernel),
            line("Shell    ", Field::Shell),
            line("Window   ", Field::TerminalSize),
        ];
        section("system", "B  SYSTEM", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line("User     ", Field::User),
            line("Uptime   ", Field::Uptime),
            line("Processes", Field::Processes),
            line("Load     ", Field::Load),
        ];
        section("session", "C  SESSION", at, width, lines)
    };
    // A title is cut at the window's edge; a line of text would go on to a second row.
    let rule = |at, width: u16| {
        let title = "═".repeat(usize::from(width));
        Piece {
            height: 2,
            ..text_at(
                "rule",
                at,
                width,
                plain(&title, ColorRole::Faint, Vec::new()),
            )
        }
    };
    let announcements = |at, width| {
        let lines = vec![
            line("", Field::Greeting),
            line("", Field::Date),
            line("", Field::Tip),
        ];
        section("now", "ANNOUNCEMENTS", at, width, lines)
    };
    let baggage = |at, width| {
        let lines = vec![
            line("Disk ", Field::Disk),
            line("Theme", Field::ThemeName),
            line("", Field::ColorDots),
        ];
        section("store", "BAGGAGE", at, width, lines)
    };
    let connections = |at, width| {
        let lines = text_lines(&[
            ("Tab      ", "finish a name"),
            ("Ctrl+R   ", "find in history"),
            ("Ctrl+C   ", "stop a program"),
        ]);
        section("keys", "CONNECTIONS", at, width, lines)
    };
    // The small board without the blank cells round it.
    let board = || {
        let crop = Crop {
            left: 2,
            top: 1,
            right: 3,
            bottom: 2,
        };
        trimmed(picture("art", "split-flap-small", (0, 0), (29, 9)), crop)
    };
    noted(
        "A flip board with the readings set out like a timetable.",
        sized(
            "departures",
            "Departures",
            vec![
                trimmed(
                    picture("art", "split-flap-large", (0, 0), (62, 22)),
                    sides(5, 5),
                ),
                machine((65, 1), 47),
                system((65, 8), 47),
                session((65, 15), 47),
                rule((0, 22), 112),
                announcements((0, 24), 38),
                baggage((40, 24), 23),
                connections((65, 24), 47),
            ],
            placed(vec![
                board(),
                machine((32, 0), 44),
                system((32, 6), 44),
                rule((0, 11), 76),
                session((0, 13), 30),
                announcements((32, 13), 44),
                baggage((0, 19), 30),
                connections((32, 19), 44),
            ]),
            placed(vec![
                board(),
                machine((0, 10), 44),
                system((0, 16), 44),
                session((0, 22), 44),
                rule((0, 28), 44),
                announcements((0, 30), 44),
                baggage((0, 35), 44),
            ]),
        ),
    )
}

/// A checklist at the left of a rocket on its pad.
fn launch_pad() -> Template {
    let checked = |id: &str, title: &str, at, width, lines| {
        let text = TextBox {
            label_color: ColorRole::Green,
            ..plain(title, ColorRole::Accent, lines)
        };
        text_at(id, at, width, text)
    };
    let preflight = |at, width| {
        let lines = vec![
            line("[x] OS        ", Field::Os),
            line("[x] Kernel    ", Field::Kernel),
            line("[x] Shell     ", Field::Shell),
            line("[x] CPU       ", Field::Cpu),
            line("[x] GPU       ", Field::Gpu),
            line("[x] Window    ", Field::TerminalSize),
        ];
        checked("preflight", "PRE-FLIGHT CHECKLIST", at, width, lines)
    };
    let fuel = |at, width| {
        let lines = vec![
            line("[x] Memory    ", Field::Memory),
            line("[x] Disk      ", Field::Disk),
            line("[x] Load      ", Field::Load),
        ];
        checked("fuel", "FUEL", at, width, lines)
    };
    let crew = |at, width| {
        let lines = vec![
            line("[x] User      ", Field::User),
            line("[x] Host      ", Field::Host),
            line("[x] Uptime    ", Field::Uptime),
            line("[x] Processes ", Field::Processes),
        ];
        checked("crew", "CREW", at, width, lines)
    };
    let controls = |at, width| {
        let lines = text_lines(&[
            ("[ ] Tab       ", "finish a name"),
            ("[ ] Ctrl+R    ", "find in history"),
            ("[ ] Ctrl+C    ", "stop a program"),
        ]);
        let text = TextBox {
            value_color: ColorRole::Dim,
            ..plain("CONTROLS", ColorRole::Accent, lines)
        };
        text_at("keys", at, width, text)
    };
    let mission = |at, width| {
        let text = TextBox {
            border: LineStyle::Heavy,
            border_color: ColorRole::Dim,
            align: TextAlign::Center,
            ..plain(
                "Mission control",
                ColorRole::Accent,
                vec![line("", Field::Greeting), line("", Field::Date)],
            )
        };
        text_at("mission", at, width, text)
    };
    let rocket = |at| picture("art", "rocket-launch-small", at, ART);
    noted(
        "A pre-flight checklist beside a rocket about to leave.",
        sized(
            "launch-pad",
            "Launch pad",
            vec![
                preflight((0, 1), 37),
                fuel((0, 10), 37),
                crew((0, 16), 37),
                controls((0, 23), 37),
                // Short of the empty ends of its ground, so that the checklist fits beside it in
                // any wide window.
                trimmed(
                    picture("art", "rocket-launch-large", (43, 0), (66, 22)),
                    sides(3, 3),
                ),
                mission((40, 23), 72),
            ],
            placed(vec![
                preflight((0, 1), 40),
                fuel((0, 9), 40),
                crew((0, 14), 40),
                rocket((42, 0)),
                mission((42, 13), 34),
                controls((42, 18), 34),
            ]),
            placed(vec![
                rocket((0, 0)),
                mission((0, 13), 34),
                preflight((0, 18), 44),
                fuel((0, 26), 44),
                crew((0, 31), 44),
            ]),
        ),
    )
}

fn bare(lines: Vec<BoxLine>) -> TextBox {
    plain("", ColorRole::Accent, lines)
}

/// A neon sign and a rainy street over one strip of facts.
fn neon_street() -> Template {
    let strip = |id: &str, at, width, lines| {
        let text = TextBox {
            fill: Fill::Solid,
            label_color: ColorRole::Accent,
            ..bare(lines)
        };
        text_at(id, at, width, text)
    };
    let system = |at, width| {
        let lines = vec![
            line(" OS    ", Field::Os),
            line(" Kernel", Field::Kernel),
            line(" Shell ", Field::Shell),
        ];
        strip("system", at, width, lines)
    };
    let machine = |at, width| {
        let lines = vec![
            line(" Memory", Field::Memory),
            line(" Disk  ", Field::Disk),
            line(" Load  ", Field::Load),
        ];
        strip("machine", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line(" User  ", Field::User),
            line(" Host  ", Field::Host),
            line(" Uptime", Field::Uptime),
        ];
        strip("session", at, width, lines)
    };
    let today = |at, width| {
        let lines = vec![
            line(" Today    ", Field::Date),
            line(" Window   ", Field::TerminalSize),
            line(" Processes", Field::Processes),
        ];
        strip("today", at, width, lines)
    };
    // The small sign without the blank cells beside it.
    let sign = || {
        trimmed(
            picture("art", "neon-sign-small", (0, 0), (30, 12)),
            sides(2, 2),
        )
    };
    let street = |at, size| picture("art-2", "rainy-city-small", at, size);
    // Without the rain high above the roofs, so that the street stands close under the sign.
    let near = Crop {
        top: 3,
        ..Crop::default()
    };
    // In one column every label is as long as the longest, so that the values line up.
    let level = |mut piece: Piece| {
        if let PieceKind::Text(text) = &mut piece.kind {
            for line in &mut text.lines {
                line.label = format!("{:<10}", line.label);
            }
        }
        piece
    };
    // One blank column is left at each side: cropped closer, the small sign of a low window would
    // lose its frame.
    let wide_sign = Crop {
        bottom: 1,
        ..sides(5, 5)
    };
    noted(
        "A neon sign and a rainy street over one strip of facts.",
        sized(
            "neon-street",
            "Neon street",
            vec![
                trimmed(
                    picture("art", "neon-sign-large", (0, 1), (62, 21)),
                    wide_sign,
                ),
                trimmed(
                    picture("art-2", "rainy-city", (74, 0), (38, 22)),
                    sides(21, 13),
                ),
                // A column is free in the middle of the strip, so that rounding in a narrower
                // window does not run one box into the next.
                system((0, 23), 31),
                machine((31, 23), 25),
                session((57, 23), 29),
                today((86, 23), 26),
            ],
            placed(vec![
                sign(),
                street((42, 0), ART),
                system((0, 13), 38),
                machine((38, 13), 38),
                session((0, 16), 38),
                today((38, 16), 38),
            ]),
            placed(vec![
                sign(),
                trimmed(street((0, 12), (34, 9)), near),
                level(system((0, 22), 44)),
                level(machine((0, 25), 44)),
                level(session((0, 28), 44)),
                today((0, 31), 44),
            ]),
        ),
    )
}

/// The labels without the padding after them, for a box that has no column to spare.
fn tight(mut piece: Piece) -> Piece {
    if let PieceKind::Text(text) = &mut piece.kind {
        for line in &mut text.lines {
            line.label.truncate(line.label.trim_end().len());
        }
    }
    piece
}

/// Falling water in the middle, readings on both banks.
fn waterfall() -> Template {
    let heading = |id: &str, at, width, rule: &str, align| {
        let text = TextBox {
            value_color: ColorRole::Cyan,
            ..bare(text_lines(&[("", rule)]))
        };
        text_at(id, at, width, aligned(align, text))
    };
    let machine = |at, width| {
        let lines = vec![
            line("Host   ", Field::Host),
            line("CPU    ", Field::Cpu),
            line("GPU    ", Field::Gpu),
            line("Memory ", Field::Memory),
            line("Disk   ", Field::Disk),
        ];
        text_at("machine", at, width, bare(lines))
    };
    let system = |at, width| {
        let lines = vec![
            line("OS     ", Field::Os),
            line("Kernel ", Field::Kernel),
            line("Shell  ", Field::Shell),
            line("Theme  ", Field::ThemeName),
        ];
        text_at("system", at, width, bare(lines))
    };
    let session = |at, width| {
        let lines = vec![
            line("User     ", Field::User),
            line("Uptime   ", Field::Uptime),
            line("Load     ", Field::Load),
            line("Processes", Field::Processes),
            line("Window   ", Field::TerminalSize),
        ];
        text_at("session", at, width, bare(lines))
    };
    let keys = |at, width| {
        let lines = text_lines(&[
            ("Tab      ", "finish a name"),
            ("Ctrl+R   ", "find in history"),
            ("Ctrl+L   ", "clear the screen"),
            ("Ctrl+C   ", "stop a program"),
        ]);
        text_at("keys", at, width, bare(lines))
    };
    let hello = |at, width| {
        let lines = vec![
            line("", Field::Greeting),
            line("", Field::Date),
            line("", Field::Tip),
        ];
        text_at("hello", at, width, aligned(TextAlign::Center, bare(lines)))
    };
    let left = TextAlign::Left;
    // At the right edge, so that a heading too long for its box still ends there.
    let right = TextAlign::Right;
    // The small falls, without the empty sides and the empty row over them.
    let falls = Crop {
        top: 1,
        ..sides(5, 5)
    };
    let top = Crop {
        top: 1,
        ..Crop::default()
    };
    noted(
        "Falling water in the middle, readings on both banks.",
        sized(
            "waterfall",
            "Waterfall",
            vec![
                trimmed(
                    picture("art", "waterfall-large", (30, 0), (52, 22)),
                    sides(10, 10),
                ),
                heading("h-machine", (0, 3), 27, "MACHINE ───────────────────", left),
                machine((0, 5), 27),
                heading("h-system", (0, 13), 27, "SYSTEM ────────────────────", left),
                system((0, 15), 27),
                heading(
                    "h-session",
                    (85, 3),
                    27,
                    "─────────────────── SESSION",
                    right,
                ),
                session((85, 5), 27),
                heading("h-keys", (85, 13), 27, "────────────────────── KEYS", right),
                keys((85, 15), 27),
                hello((30, 23), 52),
            ],
            placed(vec![
                trimmed(picture("art", "waterfall-small", (27, 0), (24, 11)), falls),
                heading("h-machine", (0, 1), 26, "MACHINE ──────────────────", left),
                tight(machine((0, 3), 26)),
                heading("h-system", (0, 10), 26, "SYSTEM ───────────────────", left),
                tight(system((0, 12), 26)),
                heading("h-session", (52, 1), 24, "──────────────── SESSION", right),
                tight(session((52, 3), 24)),
                heading("h-keys", (52, 10), 24, "─────────────────── KEYS", right),
                tight(keys((52, 12), 24)),
                hello((27, 12), 24),
            ]),
            placed(vec![
                trimmed(picture("art", "waterfall-small", (0, 0), (34, 11)), top),
                hello((0, 12), 34),
                heading(
                    "h-machine",
                    (0, 16),
                    34,
                    "MACHINE ──────────────────────────",
                    left,
                ),
                machine((0, 18), 44),
                heading(
                    "h-system",
                    (0, 24),
                    34,
                    "SYSTEM ───────────────────────────",
                    left,
                ),
                system((0, 26), 44),
                heading(
                    "h-session",
                    (0, 31),
                    34,
                    "SESSION ──────────────────────────",
                    left,
                ),
                session((0, 33), 44),
            ]),
        ),
    )
}

/// A turning light over the sea, with the readings in the sky beside it.
fn lighthouse_watch() -> Template {
    let head = || vec![line("", Field::Greeting), line("", Field::Date)];
    let facts = || {
        vec![
            line("Host    ", Field::Host),
            line("OS      ", Field::Os),
            line("Kernel  ", Field::Kernel),
            line("Shell   ", Field::Shell),
        ]
    };
    let gauges = || {
        vec![
            line("CPU     ", Field::Cpu),
            line("Memory  ", Field::Memory),
            line("Disk    ", Field::Disk),
            line("Load    ", Field::Load),
            line("Uptime  ", Field::Uptime),
        ]
    };
    let part = |id: &str, title: &str, at, width, lines| {
        text_at(id, at, width, plain(title, ColorRole::Yellow, lines))
    };
    // One box for the medium and small sizes, a dot between its groups.
    let watch = |at, width| {
        let dot = || text_lines(&[("", "·")]);
        let lines = [head(), dot(), facts(), dot(), gauges()].concat();
        part("watch", "THE WATCH", at, width, lines)
    };
    // Three boxes for the wide size: the rows between them take up the long values, so that the
    // column does not reach down and push the sea.
    let column = || {
        [
            part("watch", "THE WATCH", (77, 0), 35, head()),
            part("facts", "", (77, 4), 35, facts()),
            part("gauges", "", (77, 9), 35, gauges()),
        ]
    };
    let tip = |at, width| text_at("tip", at, width, bare(vec![line("", Field::Tip)]));
    let dots = |at, width| text_at("dots", at, width, bare(vec![line("", Field::ColorDots)]));
    // Without its own sea, and short of the last columns of its beam, so that the readings stay
    // beside it in any wide window.
    let light = Crop {
        right: 4,
        bottom: 6,
        ..Crop::default()
    };
    // The whole sea in one box, so that no line of it has a joint. The rows are shorter than the
    // narrowest wide window, so that none goes on to a second row.
    let sea = {
        let rows = [
            "~  -~ -   ~         ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -",
            "-~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -",
            "~~-   ~~~   -~~     ~~-   ~~~   -~~     ~~-   ~~~   -~~     ~~-   ~~~   -~~     ~~-   ~~~   -~~",
            "~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~ ~   --~~~",
            "~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -   ~  -~ -",
            "-~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -     -~~  -    ~~  -",
        ];
        let lines = text_lines(&rows.map(|row| ("", row)));
        let text = TextBox {
            value_color: ColorRole::Blue,
            ..bare(lines)
        };
        text_at("sea", (0, 16), 112, text)
    };
    let small = || picture("art", "lighthouse-small", (0, 0), ART);
    noted(
        "A turning light over the sea, with a quiet column in the sky.",
        sized(
            "lighthouse-watch",
            "Lighthouse watch",
            [
                trimmed(picture("art", "lighthouse", (0, 0), (68, 16)), light),
                sea,
            ]
            .into_iter()
            .chain(column())
            .chain([tip((0, 23), 72), dots((77, 23), 35)])
            .collect(),
            placed(vec![
                small(),
                watch((38, 0), 38),
                tip((0, 15), 36),
                dots((38, 15), 38),
            ]),
            placed(vec![
                small(),
                watch((0, 13), 44),
                tip((0, 28), 44),
                dots((0, 30), 44),
            ]),
        ),
    )
}
