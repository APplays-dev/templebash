//! Suggestions: the gray rest of a command and the list of what can come next.

use egui::Ui;
use tb_core::change::Change;
use tb_core::settings::{ListStyle, Settings};

use crate::kit;
use crate::{Request, SettingsUi};

const STYLES: [(ListStyle, &str); 3] = [
    (ListStyle::Popover, "Popover"),
    (ListStyle::Strip, "Strip below the line"),
    (ListStyle::Off, "Off"),
];

pub fn show(ui: &mut Ui, _: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let mut next = settings.suggestions;
    kit::group(ui, "While you type", |ui| {
        kit::switch(ui, &mut next.ghost, "Show the rest of the command in gray");
    });
    kit::group(ui, "List of what comes next", |ui| {
        for (label, chosen) in [
            ("Wide", &mut next.list.wide),
            ("Medium", &mut next.list.medium),
            ("Small", &mut next.list.small),
        ] {
            kit::row(ui, label, |ui| {
                for (style, name) in STYLES {
                    if kit::choice(ui, *chosen == style, name).clicked() {
                        *chosen = style;
                    }
                }
            });
        }
        kit::hint(
            ui,
            "A popover is a box at the cursor. A strip is a table over the full width, directly \
             below the line.",
        );
    });
    if next != settings.suggestions {
        out.push(Request::Apply(Change::SetSuggestions(next)));
    }
}
