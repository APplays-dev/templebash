//! The table of ready-made text boxes of the Text page.

use std::sync::OnceLock;

use tb_core::color::ColorRole;
use tb_core::id::{PieceId, TemplateId};
use tb_core::template::{
    BoxLine, Field, Fill, Layout, LineStyle, LineValue, Piece, PieceKind, Template, TextAlign,
    TextBox,
};

use super::{BOX_COLUMNS, Kind};

/// A box that is ready to add, and the one-piece template it is drawn in.
pub(super) struct Ready {
    pub(super) name: &'static str,
    pub(super) note: &'static str,
    pub(super) kinds: &'static [Kind],
    pub(super) drawn: Template,
    /// Everything the box says, for the search.
    pub(super) said: String,
}

impl Ready {
    pub(super) fn text(&self) -> &TextBox {
        match &self.drawn.pieces[0].kind {
            PieceKind::Text(text) => text,
            PieceKind::Art { .. } => unreachable!("a ready box is a text box"),
        }
    }
}

fn say(label: &str, text: &str) -> BoxLine {
    BoxLine {
        label: label.into(),
        value: LineValue::Text(text.into()),
    }
}

fn live(label: &str, field: Field) -> BoxLine {
    BoxLine {
        label: label.into(),
        value: LineValue::Field(field),
    }
}

/// Lines with a label each.
fn pairs(all: &[(&str, &str)]) -> Vec<BoxLine> {
    all.iter().map(|(label, text)| say(label, text)).collect()
}

/// Lines without a label.
fn plain(all: &[&str]) -> Vec<BoxLine> {
    all.iter().map(|text| say("", text)).collect()
}

fn ready(name: &'static str, note: &'static str, kinds: &'static [Kind], text: TextBox) -> Ready {
    // What the search finds: the words of the box, and the names of its live values.
    let lines = text.lines.iter().flat_map(|line| {
        let value = match &line.value {
            LineValue::Text(text) => text.clone(),
            LineValue::Field(field) => format!("{field:?}"),
        };
        [line.label.clone(), value]
    });
    let words = [name, note, text.title.as_str()].map(String::from);
    let kinds_said = kinds.iter().map(|kind| kind.label().to_owned());
    let said = words.into_iter().chain(kinds_said).chain(lines);
    let said = said.collect::<Vec<_>>().join("\n");
    let piece = Piece {
        id: PieceId::new("ready"),
        visible: true,
        x: 0,
        y: 0,
        width: BOX_COLUMNS,
        height: 0,
        kind: PieceKind::Text(text),
    };
    let drawn = Template::new(
        TemplateId::new("ready"),
        name,
        Layout {
            stack_when_small: false,
            ..Layout::default()
        },
        vec![piece],
    );
    Ready {
        name,
        note,
        kinds,
        drawn,
        said,
    }
}

/// The ready-made boxes, in the order they are shown.
pub(super) fn all() -> &'static [Ready] {
    static ALL: OnceLock<Vec<Ready>> = OnceLock::new();
    ALL.get_or_init(build)
}

fn build() -> Vec<Ready> {
    use ColorRole::{Accent, Blue, Cyan, Dim, Green, Magenta, Red, Text, Yellow};
    use Kind::{Commands, Decorative, Personal, System, Time};
    let boxed = TextBox::default;
    vec![
        ready(
            "System card",
            "OS, kernel, shell and theme.",
            &[System],
            TextBox {
                title: "System".into(),
                border: LineStyle::Rounded,
                title_color: Accent,
                lines: vec![
                    live("OS", Field::Os),
                    live("Kernel", Field::Kernel),
                    live("Shell", Field::Shell),
                    live("Theme", Field::ThemeName),
                ],
                ..boxed()
            },
        ),
        ready(
            "Hardware",
            "Host, processor, graphics, memory and disk.",
            &[System],
            TextBox {
                title: "Hardware".into(),
                border: LineStyle::Thin,
                border_color: Blue,
                title_color: Blue,
                label_color: Blue,
                lines: vec![
                    live("Host", Field::Host),
                    live("CPU", Field::Cpu),
                    live("GPU", Field::Gpu),
                    live("Memory", Field::Memory),
                    live("Disk", Field::Disk),
                ],
                ..boxed()
            },
        ),
        ready(
            "Load readings",
            "How busy the computer is, one reading a line.",
            &[System],
            TextBox {
                title: "Load".into(),
                border: LineStyle::Heavy,
                border_color: Yellow,
                title_color: Yellow,
                value_color: Yellow,
                lines: vec![
                    live("Load", Field::Load),
                    live("Memory", Field::Memory),
                    live("Disk", Field::Disk),
                    live("Processes", Field::Processes),
                ],
                ..boxed()
            },
        ),
        ready(
            "Session",
            "Who is in, where, and for how long.",
            &[System, Time],
            TextBox {
                title: "Session".into(),
                border: LineStyle::Dashed,
                border_color: Green,
                title_color: Green,
                label_color: Green,
                lines: vec![
                    live("User", Field::User),
                    live("Host", Field::Host),
                    live("Uptime", Field::Uptime),
                    live("Window", Field::TerminalSize),
                ],
                ..boxed()
            },
        ),
        ready(
            "Greeting",
            "A welcome, the app, the date and a tip on a soft ground.",
            &[Personal, Time],
            TextBox {
                fill: Fill::Soft,
                align: TextAlign::Center,
                lines: vec![
                    live("", Field::Greeting),
                    live("", Field::App),
                    live("", Field::Date),
                    live("", Field::Tip),
                ],
                ..boxed()
            },
        ),
        ready(
            "Today",
            "The date and how long the computer has been up.",
            &[Time],
            TextBox {
                title: "Today".into(),
                border: LineStyle::Double,
                border_color: Magenta,
                title_color: Magenta,
                label_color: Magenta,
                align: TextAlign::Center,
                lines: vec![
                    live("", Field::Date),
                    say("", "· · ·"),
                    live("Up", Field::Uptime),
                ],
                ..boxed()
            },
        ),
        ready(
            "Quick commands",
            "Six commands worth knowing.",
            &[Commands],
            TextBox {
                title: "Commands".into(),
                border: LineStyle::Thin,
                fill: Fill::Soft,
                title_color: Accent,
                label_color: Accent,
                value_color: Dim,
                lines: pairs(&[
                    ("ls -la", "all files"),
                    ("cd -", "last folder"),
                    ("du -sh *", "folder sizes"),
                    ("grep -rn", "search in files"),
                    ("df -h", "free space"),
                    ("history", "past commands"),
                ]),
                ..boxed()
            },
        ),
        ready(
            "Git cheat sheet",
            "Look, stage, save and catch up.",
            &[Commands],
            TextBox {
                title: "Git".into(),
                border: LineStyle::Rounded,
                border_color: Red,
                title_color: Red,
                label_color: Text,
                value_color: Dim,
                lines: pairs(&[
                    ("git status", "what changed"),
                    ("git diff", "unstaged edits"),
                    ("git add -p", "stage in parts"),
                    ("git commit", "save staged"),
                    ("git log --oneline", "history"),
                    ("git switch NAME", "change branch"),
                    ("git pull", "get updates"),
                ]),
                ..boxed()
            },
        ),
        ready(
            "File commands",
            "Copy, move and delete, asking first.",
            &[Commands],
            TextBox {
                title: "Files".into(),
                border: LineStyle::Dashed,
                fill: Fill::Soft,
                border_color: Cyan,
                title_color: Cyan,
                label_color: Cyan,
                lines: pairs(&[
                    ("cp -i A B", "copy"),
                    ("mv -i A B", "move or rename"),
                    ("mkdir -p a/b", "make folders"),
                    ("rm -i FILE", "delete, ask first"),
                    ("find . -name X", "find by name"),
                    ("tar -tf A.tgz", "list archive"),
                ]),
                ..boxed()
            },
        ),
        ready(
            "Shortcuts",
            "Keys that save typing.",
            &[Commands],
            TextBox {
                title: "Keys".into(),
                border: LineStyle::Heavy,
                fill: Fill::Solid,
                border_color: Dim,
                label_color: Text,
                value_color: Dim,
                lines: pairs(&[
                    ("Tab", "finish a name"),
                    ("Ctrl+R", "find in history"),
                    ("Ctrl+A", "start of line"),
                    ("Ctrl+E", "end of line"),
                    ("Ctrl+L", "clear the screen"),
                    ("Ctrl+C", "stop a program"),
                ]),
                ..boxed()
            },
        ),
        ready(
            "Sticky note",
            "Your own words on a solid slip.",
            &[Personal],
            TextBox {
                title: "Note".into(),
                fill: Fill::Solid,
                title_color: Yellow,
                lines: plain(&[
                    "Back up before you upgrade.",
                    "Water the plants at five.",
                    "Call home on Sunday.",
                ]),
                ..boxed()
            },
        ),
        ready(
            "To-do list",
            "Ticks and open boxes, typed by you.",
            &[Personal],
            TextBox {
                title: "To do".into(),
                border: LineStyle::Rounded,
                fill: Fill::Soft,
                title_color: Green,
                lines: plain(&[
                    "[x] read the mail",
                    "[x] pull the latest code",
                    "[ ] write the notes",
                    "[ ] push the branch",
                    "[ ] stretch for five minutes",
                ]),
                ..boxed()
            },
        ),
        ready(
            "Quote",
            "One line of your own, between two rules.",
            &[Decorative],
            TextBox {
                value_color: Accent,
                align: TextAlign::Center,
                lines: plain(&[
                    "───────────────",
                    "Small steps, saved often.",
                    "───────────────",
                ]),
                ..boxed()
            },
        ),
        ready(
            "Name plate",
            "Your name and computer in a double frame.",
            &[Personal, Decorative],
            TextBox {
                border: LineStyle::Double,
                fill: Fill::Solid,
                border_color: Text,
                align: TextAlign::Center,
                lines: vec![
                    live("", Field::User),
                    say("", "─────"),
                    live("", Field::Host),
                ],
                ..boxed()
            },
        ),
        ready(
            "Colour strip",
            "The theme's eight colours and its name.",
            &[Decorative],
            TextBox {
                value_color: Dim,
                align: TextAlign::Center,
                lines: vec![
                    say("", "░░▒▒▓▓████▓▓▒▒░░"),
                    live("", Field::ColorDots),
                    live("", Field::ThemeName),
                ],
                ..boxed()
            },
        ),
    ]
}
