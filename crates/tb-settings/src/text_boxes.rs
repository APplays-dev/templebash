//! Text: ready-made text boxes to search, filter and add to the start screen (BH-set-12).

use std::sync::OnceLock;

use egui::{Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use tb_core::change::{SizeEdit, TemplateEdit};
use tb_core::color::ColorRole;
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    BoxLine, DESIGN_COLUMNS, Field, Fill, Layout, LineStyle, LineValue, MAX_PIECES, Piece,
    PieceKind, SizeClass, Template, TextAlign, TextBox,
};

use crate::kit::{self, color};
use crate::{Request, SettingsUi, art_filter, layout, layout_screen as screen, themes};

/// The columns a ready-made box is drawn and added at.
const BOX_COLUMNS: u16 = 40;
/// The most rows a box takes, which sets the height of every picture so that the grid stays one.
const PICTURE_ROWS: f32 = 10.0;
/// The narrowest a card is before the grid has one column fewer.
const CARD_MIN: f32 = 290.0;
const CARD_GAP: f32 = 8.0;

const SIZES: [(SizeClass, &str); 3] = [
    (SizeClass::Wide, "Wide"),
    (SizeClass::Medium, "Medium"),
    (SizeClass::Small, "Small"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    System,
    Time,
    Commands,
    Personal,
    Decorative,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Time => "Time",
            Self::Commands => "Commands",
            Self::Personal => "Personal",
            Self::Decorative => "Decorative",
        }
    }
}

const KINDS: [(Option<Kind>, &str); 6] = [
    (None, "All"),
    (Some(Kind::System), "System"),
    (Some(Kind::Time), "Time"),
    (Some(Kind::Commands), "Commands"),
    (Some(Kind::Personal), "Personal"),
    (Some(Kind::Decorative), "Decorative"),
];

/// A box that is ready to add, and the one-piece template it is drawn in.
struct Ready {
    name: &'static str,
    note: &'static str,
    kinds: &'static [Kind],
    drawn: Template,
    /// Everything the box says, for the search.
    said: String,
}

impl Ready {
    fn text(&self) -> &TextBox {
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

/// The 15 boxes, in the order they are shown.
fn all() -> &'static [Ready] {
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

/// What the section keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    find: String,
    kind: Option<Kind>,
    /// Which of [`SIZES`] a box is added to.
    size: usize,
}

impl State {
    fn narrows(&self) -> bool {
        !self.find.is_empty() || self.kind.is_some()
    }

    fn clear(&mut self) {
        self.find.clear();
        self.kind = None;
    }

    fn takes(&self, ready: &Ready) -> bool {
        let of_kind = self.kind.is_none_or(|kind| ready.kinds.contains(&kind));
        of_kind && art_filter::has_words(&ready.said, &self.find)
    }
}

/// Said when a box is added to a template that holds the most pieces there are.
const FULL: &str =
    "This size of the template is full: it holds 14 pieces. Remove one on Layout to add a box.";

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let found: Vec<&Ready> = all().iter().filter(|r| page.text_boxes.takes(r)).collect();
    kit::group(ui, "Find a text box", |ui| {
        let state = &mut page.text_boxes;
        kit::row(ui, "Find", |ui| {
            let width = (ui.available_width() - 96.0).clamp(80.0, 300.0);
            if let Some(find) = page.typing.field(ui, "Find a text box", &state.find, width) {
                state.find = find;
            }
            if state.narrows() && kit::button(ui, "Clear filters").clicked() {
                state.clear();
            }
        });
        kit::row(ui, "Kind", |ui| {
            for (kind, label) in KINDS {
                if kit::choice(ui, state.kind == kind, label).clicked() {
                    state.kind = kind;
                }
            }
        });
        let count = if found.len() == all().len() {
            format!("{} text boxes", all().len())
        } else {
            format!("{} of {} text boxes", found.len(), all().len())
        };
        kit::hint(ui, &count);
    });

    let whole = screen::current(settings);
    let size = SIZES[page.text_boxes.size].0;
    let shown = screen::sized(whole, size);
    kit::group(ui, "Add to the start screen", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Template");
            ui.strong(&whole.name);
            let whose = if screen::is_builtin(whole) {
                "built in: your first change makes a copy"
            } else {
                "yours"
            };
            ui.label(egui::RichText::new(whose).color(kit::DIM));
        });
        kit::row(ui, "Add to", |ui| {
            for (i, (each, label)) in SIZES.iter().enumerate() {
                let label = format!("{label} ({})", each.design_columns());
                if kit::choice(ui, page.text_boxes.size == i, &label).clicked() {
                    page.text_boxes.size = i;
                }
            }
        });
        if shown.pieces.len() >= MAX_PIECES {
            kit::warning(ui, FULL);
        }
    });

    kit::group(ui, "Text boxes", |ui| {
        if found.is_empty() {
            empty(ui, &mut page.text_boxes);
        }
        let columns = grid_columns(ui.available_width());
        for row in found.chunks(columns) {
            ui.columns(columns, |cells| {
                for (cell, ready) in cells.iter_mut().zip(row) {
                    card(cell, page, settings, ready, &shown, out);
                }
            });
        }
        kit::hint(
            ui,
            "A box you add can be moved, resized and rewritten on Layout.",
        );
    });
}

/// One column where a card would be too narrow to read its box, at most three.
fn grid_columns(width: f32) -> usize {
    (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)) as usize).clamp(1, 3)
}

fn empty(ui: &mut Ui, state: &mut State) {
    let find = state.find.trim();
    let text = if find.is_empty() {
        "No text box matches these filters.".to_owned()
    } else {
        format!("No text box matches \"{find}\".")
    };
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(text).size(14.0));
        if kit::button(ui, "Clear filters").clicked() {
            state.clear();
        }
    });
}

fn card(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    ready: &Ready,
    shown: &Template,
    out: &mut Vec<Request>,
) {
    let size = SIZES[page.text_boxes.size];
    let on = |p: &Piece| matches!(&p.kind, PieceKind::Text(text) if text == ready.text());
    let added = shown.pieces.iter().any(on);
    let edge = if added {
        egui::Color32::from_gray(0xd0)
    } else {
        kit::LINE
    };
    egui::Frame::new()
        .stroke(Stroke::new(1.0, edge))
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(ready.name).strong()).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let kinds: Vec<_> = ready.kinds.iter().map(|k| k.label()).collect();
                    let kinds = egui::RichText::new(kinds.join(" · ")).small();
                    ui.label(kinds.color(kit::DIM));
                });
            });
            picture(ui, settings, ready);
            kit::hint(ui, ready.note);
            let label = if added {
                format!("Added to {}", size.1)
            } else {
                "Add to start screen".to_owned()
            };
            let button = ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                kit::choice(ui, added, &label)
            });
            let button = button.inner;
            let said = if added {
                format!("{} added to {}", ready.name, size.1)
            } else {
                format!("Add {} to the start screen, {} size", ready.name, size.1)
            };
            button.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &said));
            if button.clicked() && !added {
                add(page, settings, ready, shown, out);
            }
        });
}

/// The box as the start screen draws it, with the values Settings shows everywhere.
fn picture(ui: &mut Ui, settings: &Settings, ready: &Ready) {
    let theme = themes::current(settings);
    let cell = ((ui.available_width() - 8.0) / f32::from(BOX_COLUMNS)).clamp(2.0, 8.0);
    let (_, height) = screen::font(ui.painter(), cell);
    let size = vec2(ui.available_width(), PICTURE_ROWS * height + 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, ready.name));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let canvas = screen::compose_now(ui, &ready.drawn, settings, DESIGN_COLUMNS);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        0.0,
        color(theme.colors.background),
        Stroke::new(1.0, kit::LINE),
        StrokeKind::Inside,
    );
    let drawn = vec2(
        f32::from(BOX_COLUMNS) * cell,
        canvas.rows().len() as f32 * height,
    );
    let at = rect.center() - drawn / 2.0;
    screen::paint(&painter, at, &canvas, vec2(cell, height), theme);
}

/// Puts the box in the start screen in use, in the size that is chosen, under every piece.
fn add(
    page: &mut SettingsUi,
    settings: &Settings,
    ready: &Ready,
    shown: &Template,
    out: &mut Vec<Request>,
) {
    let (size, label) = SIZES[page.text_boxes.size];
    if shown.pieces.len() >= MAX_PIECES {
        page.say(FULL, true);
        return;
    }
    let whole = screen::current(settings);
    let columns = size.design_columns();
    let piece = Piece {
        id: layout::new_id(whole),
        visible: true,
        x: 2,
        y: layout::below(settings, shown, columns),
        width: BOX_COLUMNS.min(columns - 4),
        height: 0,
        kind: PieceKind::Text(ready.text().clone()),
    };
    let edit = TemplateEdit::At(size, SizeEdit::AddPiece(piece));
    layout::apply(page, whole, edit, out);
    let after = if screen::is_builtin(whole) {
        layout::COPIED
    } else {
        "Undo takes it off again."
    };
    page.say(format!("{} added to {label}. {after}", ready.name), false);
}
