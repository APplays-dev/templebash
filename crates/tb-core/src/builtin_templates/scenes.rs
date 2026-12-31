//! The five big scenes at the head of the list. The wide sizes are placed as drawn; the medium and
//! small ones take the same parts with the small pictures.

use crate::color::ColorRole;
use crate::template::{BoxLine, Crop, Field, Fill, LineStyle, Piece, Template, TextAlign, TextBox};

use super::{ART, line, picture, placed, sized, text_at, text_lines, trimmed};

pub(super) fn build() -> Vec<Template> {
    vec![departures(), launch_pad(), neon_street()]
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
                preflight((0, 1), 38),
                fuel((0, 10), 38),
                crew((0, 16), 38),
                controls((0, 23), 38),
                picture("art", "rocket-launch-large", (40, 0), (72, 22)),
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
                    picture("art-2", "rainy-city", (63, 0), (49, 22)),
                    sides(11, 12),
                ),
                system((0, 23), 31),
                machine((31, 23), 27),
                session((58, 23), 28),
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
                system((0, 22), 44),
                machine((0, 25), 44),
                session((0, 28), 44),
                today((0, 31), 44),
            ]),
        ),
    )
}
