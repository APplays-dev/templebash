//! The Commands section: every command that a start screen asks to run, in full, and whether it is
//! allowed (BH-set-14, BR-start-40).

use std::collections::BTreeSet;

use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, Ui, WidgetInfo};
use tb_core::settings::Settings;

use crate::{Request, SettingsUi, kit};

#[derive(Debug, Default)]
pub struct State {
    /// As the program last read them.
    pub(crate) allowed: BTreeSet<String>,
    /// They were asked for since Settings or this section was opened.
    pub(crate) asked: bool,
}

impl SettingsUi {
    /// The commands that are allowed, in answer to [`Request::ReadAllowedCommands`] and after each
    /// change to them.
    pub fn set_allowed_commands(&mut self, allowed: BTreeSet<String>) {
        self.commands.allowed = allowed;
    }
}

/// Whether some start screen asks to run a command.
pub fn any(settings: &Settings) -> bool {
    let mut own = settings.own_templates.iter();
    own.any(|template| !template.commands().is_empty())
}

/// Each command with the names of the start screens that ask for it, then the allowed ones that no
/// start screen asks for any more, so that they can be taken back.
fn listed<'a>(
    settings: &'a Settings,
    allowed: &'a BTreeSet<String>,
) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut listed: Vec<(&str, Vec<&str>)> = Vec::new();
    for template in &settings.own_templates {
        for command in template.commands() {
            match listed.iter_mut().find(|(c, _)| *c == command) {
                Some((_, names)) => names.push(&template.name),
                None => listed.push((command, vec![&template.name])),
            }
        }
    }
    for command in allowed {
        if !listed.iter().any(|(c, _)| c == command) {
            listed.push((command, Vec::new()));
        }
    }
    listed
}

/// Letters that are drawn as blank space.
const BLANK_LETTERS: [char; 4] = ['\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}'];

/// `command` in the parts it is shown in: its plain text, and names (`true`) for what would not show
/// by itself. Plain are the visible ASCII characters and the letters and digits that `drawn` says
/// the font has; every other character is named, so that none can hide, reorder or pass for
/// another.
fn parts(command: &str, mut drawn: impl FnMut(char) -> bool) -> Vec<(String, bool)> {
    let mut parts = Vec::new();
    let mut rest = command.chars().peekable();
    let mut first = true;
    while let Some(c) = rest.next() {
        match c {
            ' ' => {
                let mut count = 1;
                while rest.next_if_eq(&' ').is_some() {
                    count += 1;
                }
                // At an end, or in a long run that pushes the rest out of sight, they are counted.
                let edge = first || rest.peek().is_none();
                parts.push(match count {
                    1 if edge => ("‹space›".to_owned(), true),
                    n if n > 2 || edge => (format!("‹{n} spaces›"), true),
                    n => (" ".repeat(n), false),
                });
            }
            '\n' => parts.extend([("‹new line›".to_owned(), true), ("\n".to_owned(), false)]),
            '\r' => parts.push(("‹return›".to_owned(), true)),
            '\t' => parts.push(("‹tab›".to_owned(), true)),
            c if c.is_ascii_graphic()
                || (c.is_alphanumeric() && !BLANK_LETTERS.contains(&c) && drawn(c)) =>
            {
                parts.push((c.to_string(), false));
            }
            c => parts.push((format!("‹U+{:04X}›", u32::from(c)), true)),
        }
        first = false;
    }
    parts
}

/// The whole command, wrapped where it is longer than a line.
fn full_text(ui: &mut Ui, command: &str) {
    let font = FontId::monospace(12.0);
    let mut job = LayoutJob::default();
    job.wrap.break_anywhere = true;
    let drawn = |c| ui.ctx().fonts_mut(|fonts| fonts.has_glyph(&font, c));
    for (text, named) in parts(command, drawn) {
        let ink = if named { kit::WARN } else { kit::TEXT };
        job.append(&text, 0.0, TextFormat::simple(font.clone(), ink));
    }
    ui.vertical(|ui| ui.add(egui::Label::new(job).wrap()));
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let allowed = &page.commands.allowed;
    kit::group(ui, "Commands of your start screens", |ui| {
        kit::hint(
            ui,
            "An allowed command runs by itself, with no further question, while the start screen \
             is in view.",
        );
        if cfg!(windows) {
            kit::hint(ui, "Commands do not run on Windows yet.");
        }
        let all = listed(settings, allowed);
        if all.is_empty() {
            kit::hint(
                ui,
                "There are none. On Layout, set a line of a text box to Command and type it.",
            );
        }
        for (i, (command, screens)) in all.into_iter().enumerate() {
            // By its text, so that a click never lands on a command that took this place.
            ui.push_id(command, |ui| {
                ui.separator();
                full_text(ui, command);
                if screens.is_empty() {
                    kit::hint(ui, "No start screen asks for it now.");
                } else {
                    kit::hint(ui, &format!("Asked for by: {}", screens.join(", ")));
                }
                ui.horizontal_wrapped(|ui| {
                    let is_allowed = allowed.contains(command);
                    let (state, action) = if is_allowed {
                        ("Allowed", "Take back")
                    } else {
                        ("Not allowed", "Allow")
                    };
                    ui.label(state);
                    let button = kit::button(ui, action);
                    let name = format!("{action} command {}", i + 1);
                    button.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if button.clicked() {
                        let ask = if is_allowed {
                            Request::TakeBackCommand
                        } else {
                            Request::AllowCommand
                        };
                        out.push(ask(command.to_owned()));
                    }
                });
            });
        }
    });
}
