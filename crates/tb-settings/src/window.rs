//! Window: font size, see-through, blur, and the lines between panes.

use egui::{FontId, Frame, Margin, Stroke, Ui, text::LayoutJob};
use tb_core::change::Change;
use tb_core::color::ColorRole;
use tb_core::settings::{
    MAX_BLUR, MAX_FONT_SIZE, MAX_SCROLL_SPEED, MIN_FONT_SIZE, MIN_SCROLL_SPEED, PaneStyle,
    Settings, ShellChoice,
};
use tb_core::template::LineStyle;

use crate::kit::{self, color};
use crate::{Request, SettingsUi, themes};

pub const LINES: [(LineStyle, &str); 6] = [
    (LineStyle::None, "None"),
    (LineStyle::Thin, "Thin"),
    (LineStyle::Rounded, "Rounded"),
    (LineStyle::Heavy, "Heavy"),
    (LineStyle::Dashed, "Dashed"),
    (LineStyle::Double, "Double"),
];

pub const ROLES: [(ColorRole, &str); 10] = [
    (ColorRole::Faint, "Border"),
    (ColorRole::Dim, "Dim"),
    (ColorRole::Text, "Text"),
    (ColorRole::Accent, "Accent"),
    (ColorRole::Red, "Red"),
    (ColorRole::Green, "Green"),
    (ColorRole::Yellow, "Yellow"),
    (ColorRole::Blue, "Blue"),
    (ColorRole::Magenta, "Magenta"),
    (ColorRole::Cyan, "Cyan"),
];

/// A shell found on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellEntry {
    pub name: String,
    pub choice: ShellChoice,
}

/// The default shell: the system's, one that was found, or a program by its path (BR-shell-07).
fn shell(ui: &mut Ui, page: &mut SettingsUi, chosen: &ShellChoice, out: &mut Vec<Request>) {
    let mut pick = None;
    kit::group(ui, "Shell", |ui| {
        let shells = &page.environment.shells;
        ui.horizontal_wrapped(|ui| {
            let system = *chosen == ShellChoice::Default;
            if kit::choice(ui, system, "System default").clicked() {
                pick = Some(ShellChoice::Default);
            }
            for entry in shells {
                if kit::choice(ui, *chosen == entry.choice, &entry.name).clicked() {
                    pick = Some(entry.choice.clone());
                }
            }
        });
        let listed = shells.iter().any(|entry| entry.choice == *chosen);
        let own = match chosen {
            ShellChoice::Program(path) if !listed => Some(path.display().to_string()),
            ShellChoice::Wsl(name) if !listed => Some(format!("WSL: {name}")),
            _ => None,
        };
        let id = egui::Id::unique("shell program");
        let mut path: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        kit::row(ui, "Another program", |ui| {
            let width = (ui.available_width() - 60.0).clamp(80.0, 260.0);
            if let Some(typed) = page.typing.field(ui, "Shell program", &path, width) {
                path = typed;
                ui.data_mut(|d| d.insert_temp(id, path.clone()));
            }
            if kit::button(ui, "Use").clicked() && !path.trim().is_empty() {
                pick = Some(ShellChoice::Program(path.trim().into()));
            }
        });
        if let Some(own) = own {
            kit::hint(ui, &format!("In use: {own}"));
        }
        kit::hint(ui, "New views use it.");
    });
    if let Some(pick) = pick.filter(|pick| pick != chosen) {
        out.push(Request::Apply(Change::SetShell(pick)));
    }
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let mut font = settings.font_size;
    let mut see = settings.window;
    let mut panes = settings.panes;
    let mut speed = settings.scroll_speed;
    page.pair(
        ui,
        out,
        |ui, page, _| {
            kit::group(ui, "Font", |ui| {
                kit::row(ui, "Font size", |ui| {
                    let slider =
                        egui::Slider::new(&mut font, MIN_FONT_SIZE..=MAX_FONT_SIZE).suffix(" px");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
                kit::hint(
                    ui,
                    "One size for every character, so everything stays on the grid.",
                );
            });
            kit::group(ui, "See-through", |ui| {
                kit::switch(ui, &mut see.keep_text_readable, "Keep text readable");
                kit::row(ui, "Transparency", |ui| {
                    let slider = egui::Slider::new(&mut see.transparency, 0..=100).suffix("%");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
                if see.keep_text_readable {
                    let colors = &themes::current(settings).colors;
                    let limit = page.environment.transparency_limit.map(|of| of(colors));
                    match limit {
                        Some(limit) if see.transparency > limit => kit::warning(
                            ui,
                            &format!(
                                "Held at {limit}%: with this theme, text would be hard to read \
                                 above that."
                            ),
                        ),
                        _ => kit::hint(
                            ui,
                            "Limits how see-through the window gets, so that text keeps its \
                             contrast over any desktop.",
                        ),
                    }
                } else {
                    kit::warning(
                        ui,
                        "No limit. Text may be hard to read over a busy desktop.",
                    );
                }
                if page.environment.blur {
                    kit::row(ui, "Blur", |ui| {
                        let slider = egui::Slider::new(&mut see.blur, 0..=MAX_BLUR).suffix(" px");
                        let response = ui.add(slider);
                        kit::ring(ui, &response);
                    });
                    kit::hint(
                        ui,
                        "Blur softens the desktop behind the window. It shows once transparency is \
                         above 0%.",
                    );
                }
            });
            kit::group(ui, "Scrolling", |ui| {
                kit::row(ui, "Scroll speed", |ui| {
                    // Logarithmic, so that the normal speed is in the middle.
                    let slider = egui::Slider::new(&mut speed, MIN_SCROLL_SPEED..=MAX_SCROLL_SPEED)
                        .logarithmic(true)
                        .fixed_decimals(2)
                        .suffix("×");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
                kit::hint(
                    ui,
                    "Of the mouse wheel and the touchpad. 1.00× is normal: three lines for one \
                     notch of a wheel.",
                );
            });
        },
        |ui, _, _| {
            kit::group(ui, "Borders and dividers", |ui| {
                kit::row(ui, "Line style", |ui| {
                    kit::select(ui, "Line style", &mut panes.line, &LINES);
                });
                kit::row(ui, "Line colour", |ui| {
                    kit::select(ui, "Line colour", &mut panes.color, &ROLES);
                });
                preview(ui, settings, settings.panes);
                kit::hint(
                    ui,
                    "Lines go between split views. The view in use is drawn in the accent.",
                );
            });
        },
    );
    shell(ui, page, &settings.shell, out);
    kit::group(ui, "Setup", |ui| {
        if kit::button(ui, "Run setup again").clicked() {
            out.push(Request::RunSetup);
        }
        let asks = if page.environment.offer_wsl {
            "Theme, start screen, Claude Code and WSL, one step at a time."
        } else {
            "Theme, start screen and Claude Code, one step at a time."
        };
        kit::hint(ui, asks);
    });
    if font != settings.font_size {
        out.push(Request::Apply(Change::SetFontSize(font)));
    }
    if see != settings.window {
        out.push(Request::Apply(Change::SetWindow(see)));
    }
    if speed != settings.scroll_speed {
        out.push(Request::Apply(Change::SetScrollSpeed(speed)));
    }
    if panes != settings.panes {
        out.push(Request::Apply(Change::SetPaneStyle(panes)));
    }
}

/// The corners, the flat and the upright line of a style.
fn box_chars(line: LineStyle) -> [char; 6] {
    match line {
        LineStyle::None => [' '; 6],
        LineStyle::Thin => ['┌', '┐', '└', '┘', '─', '│'],
        LineStyle::Rounded => ['╭', '╮', '╰', '╯', '─', '│'],
        LineStyle::Heavy => ['┏', '┓', '┗', '┛', '━', '┃'],
        LineStyle::Dashed => ['┌', '┐', '└', '┘', '┄', '┆'],
        LineStyle::Double => ['╔', '╗', '╚', '╝', '═', '║'],
    }
}

/// Two panes side by side in the chosen lines, the first one in use.
fn preview(ui: &mut Ui, settings: &Settings, panes: PaneStyle) {
    let c = themes::current(settings).colors;
    let [tl, tr, bl, br, flat, up] = box_chars(panes.line);
    let mut job = LayoutJob::default();
    let font = FontId::monospace(12.0);
    let mut put = |text: String, ink| {
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: color(ink),
            line_height: Some(14.0),
            ..Default::default()
        };
        job.append(&text, 0.0, format);
    };
    let edge = |left, right| format!("{left}{}{right}", flat.to_string().repeat(13));
    let (used, other) = (c.accent, c.role(panes.color));
    put(edge(tl, tr), used);
    put(edge(tl, tr) + "\n", other);
    for (first, second) in [
        ("$ ls         ", "$ git status "),
        ("docs  src    ", "clean        "),
    ] {
        put(up.to_string(), used);
        put(first.to_owned(), c.text);
        put(up.to_string(), used);
        put(up.to_string(), other);
        put(second.to_owned(), c.text);
        put(format!("{up}\n"), other);
    }
    put(edge(bl, br), used);
    put(edge(bl, br), other);
    Frame::new()
        .fill(color(c.background))
        .stroke(Stroke::new(1.0, kit::LINE))
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(job).extend());
        });
}
