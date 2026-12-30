//! The Suggestions section, used with the pointer.

use tb_core::change::Change;
use tb_core::settings::{ListStyle, Settings, Suggestions};
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, accesskit, pos2, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    size: egui::Vec2,
    requests: Vec<Request>,
}

impl Window {
    fn new(width: f32) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Suggestions);
        Self {
            context,
            ui,
            size: vec2(width, 640.0),
            requests: Vec::new(),
        }
    }

    /// The controls with this label, from the top.
    fn frame(&mut self, events: Vec<Event>, label: &str) -> Vec<accesskit::Rect> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            ..Default::default()
        };
        let mut output = self.context.run_ui(input, |root| {
            let out = self.ui.show(root, &Settings::default(), History::default());
            self.requests.extend(out);
        });
        output.textures_delta.clear();
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        let mut found: Vec<_> = nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label))
            .filter_map(|(_, node)| node.bounds())
            .collect();
        found.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        found
    }

    /// The first frames measure.
    fn settled(&mut self, label: &str) -> Vec<accesskit::Rect> {
        for _ in 0..4 {
            self.frame(Vec::new(), label);
        }
        self.frame(Vec::new(), label)
    }

    fn click(&mut self, at: accesskit::Rect) {
        let pos = pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos), button(true)], "");
        self.frame(vec![button(false)], "");
    }
}

// Bug: the three rows have the same three labels, and a pick changes another size.
#[test]
fn a_pick_changes_its_own_size_only() {
    let mut window = Window::new(1000.0);
    let off = window.settled("Off");
    assert_eq!(off.len(), 3);
    window.click(off[1]);
    let mut wanted = Suggestions::default();
    wanted.list.medium = ListStyle::Off;
    assert_eq!(
        window.requests,
        [Request::Apply(Change::SetSuggestions(wanted))]
    );
}

// Bug: the three choices stand in one line and the last one is off a narrow window.
#[test]
fn every_choice_fits_340_pixels() {
    let mut window = Window::new(340.0);
    for label in ["Popover", "Strip below the line", "Off"] {
        let found = window.settled(label);
        assert_eq!(found.len(), 3, "{label}");
        for bounds in found {
            assert!(bounds.x1 <= 310.0, "{label}: {bounds:?}");
        }
    }
}
