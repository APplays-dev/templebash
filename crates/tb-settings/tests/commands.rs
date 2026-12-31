//! The Commands page: what a start screen asks to run, and the user's yes or no (BH-set-14).

use std::collections::BTreeSet;

use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{BoxLine, Layout, LineValue, Piece, PieceKind, Template, TextBox};
use tb_settings::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

/// A second line, a direction override that would reorder what is read, and a gap that pushes the
/// end out of sight.
const COMMAND: &str = "date\nrm -r x\u{202e}     ";

struct Page {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
}

impl Page {
    fn new() -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Commands);
        let text = TextBox {
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Command(COMMAND.into()),
            }],
            ..TextBox::default()
        };
        let piece = Piece {
            id: PieceId::new("box"),
            visible: true,
            x: 0,
            y: 0,
            width: 30,
            height: 0,
            kind: PieceKind::Text(text),
        };
        let id = TemplateId::new("theirs");
        let own = Template::new(id, "Theirs", Layout::default(), vec![piece]);
        let settings = Settings {
            own_templates: vec![own],
            ..Settings::default()
        };
        Self {
            context,
            ui,
            settings,
        }
    }

    /// What was asked for, and the texts on screen with the middle of each.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<Request>, Vec<(String, Pos2)>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let seen = tree.nodes.iter().filter_map(|(_, node)| {
            let text = node.label().or_else(|| node.value())?.to_owned();
            let b = node.bounds()?;
            let middle = Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0);
            Some((text, middle))
        });
        (requests, seen.collect())
    }

    fn click(&mut self, label: &str) -> Vec<Request> {
        let (_, seen) = self.frame(Vec::new());
        let at = seen.iter().find(|(l, _)| l == label);
        let at = at.unwrap_or_else(|| panic!("no {label} in {seen:?}")).1;
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        let mut asked = self.frame(vec![press(true)]).0;
        asked.extend(self.frame(vec![press(false)]).0);
        asked
    }
}

// Bugs: the page shows a command with its second line or an invisible character hidden; showing it
// allows it; Allow asks for another text than the one that would run.
#[test]
fn a_command_is_shown_in_full_and_allowed_only_by_a_click() {
    let mut page = Page::new();
    let mut asked = Vec::new();
    for _ in 0..3 {
        asked.extend(page.frame(Vec::new()).0);
    }
    assert_eq!(asked, [Request::ReadAllowedCommands]);
    let (_, seen) = page.frame(Vec::new());
    let shown = "date‹new line›\nrm -r x‹U+202E›‹5 spaces›";
    assert!(seen.iter().any(|(text, _)| text == shown), "{seen:?}");

    let asked = page.click("Allow command 1");
    assert_eq!(asked, [Request::AllowCommand(COMMAND.into())]);

    page.ui
        .set_allowed_commands(BTreeSet::from([COMMAND.to_owned()]));
    for _ in 0..2 {
        page.frame(Vec::new());
    }
    let asked = page.click("Take back command 1");
    assert_eq!(asked, [Request::TakeBackCommand(COMMAND.into())]);
}
