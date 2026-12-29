//! An edit under Layout belongs to the size that is chosen there (BR-start-13).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    BoxLine, Layout, LineValue, Piece, PieceKind, SizeClass, Template, TextBox,
};
use tb_settings::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

/// One frame of a tall window. Returns what was asked and where the node called `label` is.
fn frame(
    context: &egui::Context,
    ui: &mut SettingsUi,
    settings: &Settings,
    events: Vec<Event>,
    label: &str,
) -> (Vec<Request>, Option<Pos2>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
        events,
        ..Default::default()
    };
    let mut requests = Vec::new();
    let mut output = context.run_ui(input, |root| {
        requests.extend(ui.show(root, settings, History::default()));
    });
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.expect("a tree");
    let node = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label));
    let middle = node
        .and_then(|(_, node)| node.bounds())
        .map(|b| Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
    (requests, middle)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

// Bug: an edit made with Medium chosen changes the wide size, or saves a position counted in the
// wide size's 112 columns, so that the piece jumps.
#[test]
fn a_drag_in_medium_saves_a_medium_position() {
    let piece = Piece {
        id: PieceId::new("words"),
        visible: true,
        x: 56,
        y: 0,
        width: 56,
        height: 0,
        kind: PieceKind::Text(TextBox {
            title: "words".into(),
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text("here".into()),
            }],
            ..TextBox::default()
        }),
    };
    let template = Template::new(
        TemplateId::new("mine"),
        "Mine",
        Layout::default(),
        vec![piece],
    );
    let settings = Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        ..Settings::default()
    };
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    let mut run = |events, label: &str| frame(&context, &mut ui, &settings, events, label);

    for _ in 0..3 {
        run(Vec::new(), "");
    }
    let at = run(Vec::new(), "Medium (76)").1.expect("the choice");
    run(vec![Event::PointerMoved(at)], "");
    run(vec![button(at, true)], "");
    run(vec![button(at, false)], "");
    for _ in 0..2 {
        run(Vec::new(), "");
    }
    let from = run(Vec::new(), "words on the canvas").1.expect("the box");
    let mut asked = run(vec![Event::PointerMoved(from)], "").0;
    asked.extend(run(vec![button(from, true)], "").0);
    asked.extend(run(vec![Event::PointerMoved(from + vec2(0.0, 12.0))], "").0);
    let to = from + vec2(0.0, 60.0);
    asked.extend(run(vec![Event::PointerMoved(to), button(to, false)], "").0);

    let [
        Request::Apply(Change::EditTemplate(
            _,
            TemplateEdit::At(SizeClass::Medium, SizeEdit::UpdatePiece(piece)),
        )),
    ] = &asked[..]
    else {
        panic!("one edit of the medium size, not {asked:?}");
    };
    // Half of 76 columns, as it was drawn, and further down.
    assert_eq!((piece.x, piece.width), (38, 38));
    assert!(piece.y > 0, "{piece:?}");
}
