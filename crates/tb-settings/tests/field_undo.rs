//! Undo in a text field of Layout takes back only what was typed into that field (BR-start-13).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{Layout, Piece, PieceKind, Template, TextBox};
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{self, Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

fn title(piece: &Piece) -> &str {
    match &piece.kind {
        PieceKind::Text(text) => &text.title,
        PieceKind::Art { .. } => "",
    }
}

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
}

impl Window {
    /// One frame of a tall window. What is asked is applied to the only template.
    fn frame(&mut self, events: Vec<Event>) -> TreeUpdate {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 3000.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        for request in requests {
            if let Request::Apply(Change::EditTemplate(
                _,
                TemplateEdit::At(_, SizeEdit::UpdatePiece(piece)),
            )) = request
            {
                let pieces = &mut self.settings.own_templates[0].pieces;
                let old = pieces.iter_mut().find(|p| p.id == piece.id);
                *old.expect("a piece of the template") = piece;
            }
        }
        output.platform_output.accesskit_update.expect("a tree")
    }

    /// Does `action` to the control called `label`, and lets the frame after it pass.
    fn act(&mut self, action: Action, label: &str) {
        let tree = self.frame(Vec::new());
        let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
        let (id, _) = node.unwrap_or_else(|| panic!("no {label}"));
        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: tree.tree_id,
            target_node: *id,
            data: None,
        })]);
        self.frame(Vec::new());
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.frame(Vec::new());
    }

    fn titles(&self) -> Vec<&str> {
        let pieces = &self.settings.own_templates[0].pieces;
        pieces.iter().map(title).collect()
    }
}

fn text_box(id: &str, y: u16) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: 0,
        y,
        width: 40,
        height: 0,
        kind: PieceKind::Text(TextBox {
            title: id.into(),
            ..TextBox::default()
        }),
    }
}

// Bug: every box shows its Title field under one id, so Ctrl+Z in the second box brings back the
// title of the first.
#[test]
fn undo_in_a_title_field_does_not_bring_another_box_s_title() {
    let template = Template::new(
        TemplateId::new("mine"),
        "Mine",
        Layout::default(),
        vec![text_box("Alpha", 0), text_box("Beta", 4)],
    );
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    let mut window = Window {
        context,
        ui,
        settings: Settings {
            template: template.id.clone(),
            own_templates: vec![template],
            ..Settings::default()
        },
    };
    for _ in 0..3 {
        window.frame(Vec::new());
    }
    window.act(Action::Focus, "Box title");
    window.key(Key::End, Modifiers::NONE);
    window.frame(vec![Event::Text("1".into())]);
    assert_eq!(window.titles(), ["Alpha1", "Beta"]);

    // The focus leaves the field, as it does with a click.
    window.act(Action::Focus, "Beta");
    window.act(Action::Click, "Beta");
    window.act(Action::Focus, "Box title");
    window.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(window.titles(), ["Alpha1", "Beta"]);
}
