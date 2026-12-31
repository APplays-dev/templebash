//! Adding a ready-made text box from the Text page (BH-set-12).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    BoxLine, Layout, LineValue, MAX_PIECES, Piece, PieceKind, SizeClass, Template, TextBox,
};
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

const ADD: &str = "Add System card to the start screen, Wide size";

/// Clicks "Add System card" in a Text page over `settings`. Returns what was asked and every
/// label on screen before and after the click.
fn click_add(settings: &Settings) -> (Vec<Request>, [Vec<String>; 2]) {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Text);
    let mut frame = |events: Vec<Event>| {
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
        let labels = tree
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label().or_else(|| n.value()));
        let labels: Vec<String> = labels.map(str::to_owned).collect();
        let button = tree.nodes.iter().find(|(_, n)| n.label() == Some(ADD));
        let middle = button
            .and_then(|(_, n)| n.bounds())
            .map(|b| Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
        (requests, labels, middle)
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    let (_, before, at) = frame(Vec::new());
    let at = at.expect("the button of the System card");
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(at)]);
    let mut asked = frame(vec![press(true)]).0;
    asked.extend(frame(vec![press(false)]).0);
    let labels = frame(Vec::new()).1;
    (asked, [before, labels])
}

fn piece(n: usize) -> Piece {
    Piece {
        id: PieceId::new(format!("piece-{n}")),
        visible: true,
        x: 0,
        y: n as u16,
        width: 20,
        height: 0,
        kind: PieceKind::Text(TextBox {
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text("here".into()),
            }],
            ..TextBox::default()
        }),
    }
}

// Bug: the box lands on top of a piece that is there, in a size that was not chosen, or is added
// to the built-in template itself.
#[test]
fn adding_puts_the_box_in_the_chosen_size_under_the_pieces() {
    let (asked, _) = click_add(&Settings::default());
    let [
        Request::Apply(Change::EditTemplate(
            id,
            TemplateEdit::At(SizeClass::Wide, SizeEdit::AddPiece(piece)),
        )),
    ] = &asked[..]
    else {
        panic!("one box added to the wide size, not {asked:?}");
    };
    // The change is asked of the template in use: the store makes the copy of a built-in one.
    assert_eq!(id, &Settings::default().template);
    assert_eq!((piece.x, piece.width, piece.height), (2, 40, 0));
    assert!(piece.y > 0, "under the pieces that are there: {piece:?}");
    assert!(matches!(&piece.kind, PieceKind::Text(text) if text.title == "System"));
}

// Bug: a full template takes a 15th piece, or does not say why nothing was added.
#[test]
fn a_full_template_says_so_and_adds_nothing() {
    let pieces = (0..MAX_PIECES).map(piece).collect();
    let template = Template::new(TemplateId::new("full"), "Full", Layout::default(), pieces);
    let settings = Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        ..Settings::default()
    };
    let (asked, [before, after]) = click_add(&settings);
    assert!(asked.is_empty(), "nothing added: {asked:?}");
    // The page says it in the Add box, and the click says it again at the bottom.
    let said = |labels: &[String]| labels.iter().filter(|l| l.contains("is full")).count();
    assert!(said(&after) > said(&before), "{after:?}");
}

/// A Text page over default settings that is worked through the accessibility tree, so that two
/// controls can be used in one frame.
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
        ui.open(Section::Text);
        let mut page = Self {
            context,
            ui,
            settings: Settings::default(),
        };
        for _ in 0..3 {
            page.frame(Vec::new());
        }
        page
    }

    fn frame(&mut self, events: Vec<Event>) -> (Vec<Request>, TreeUpdate) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        (requests, tree)
    }

    /// Does `action` to every control named in `labels`, all in the same frame.
    fn act(&mut self, action: Action, labels: &[&str]) -> Vec<Request> {
        let tree = self.frame(Vec::new()).1;
        let events = labels.iter().map(|&label| {
            let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
            let (id, _) = node.unwrap_or_else(|| panic!("no {label}"));
            Event::AccessKitActionRequest(ActionRequest {
                action,
                target_tree: tree.tree_id,
                target_node: *id,
                data: None,
            })
        });
        let events = events.collect();
        self.frame(events).0
    }

    fn labels(&mut self) -> Vec<String> {
        let tree = self.frame(Vec::new()).1;
        let labels = tree.nodes.iter();
        let labels = labels.filter_map(|(_, n)| n.label().or_else(|| n.value()));
        labels.map(str::to_owned).collect()
    }
}

/// What the Text page says it found after `words` are typed into its search.
fn found(words: &str) -> String {
    let mut page = Page::new();
    page.act(Action::Focus, &["Find a text box"]);
    page.frame(vec![Event::Text(words.into())]);
    let labels = page.labels();
    let count = labels.into_iter().find(|l| l.ends_with(" text boxes"));
    count.expect("a count")
}

// Bug: the search reads the names the program gives the live values, so words that a card shows
// find nothing and words that no card shows find one.
#[test]
fn the_search_finds_what_the_cards_show() {
    assert_eq!(found("sample linux"), "1 of 15 text boxes");
    assert_eq!(found("terminalsize"), "0 of 15 text boxes");
}

// Bug: two boxes are asked for in one frame, only the first is queued, and the page says that the
// second was added.
#[test]
fn a_box_that_was_not_queued_is_not_said_to_be_added() {
    let mut page = Page::new();
    let hardware = "Add Hardware to the start screen, Wide size";
    let asked = page.act(Action::Click, &[ADD, hardware]);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let labels = page.labels();
    let told = |name: &str| {
        let start = format!("{name} added to Wide.");
        labels.iter().any(|l| l.starts_with(&start))
    };
    assert!(told("System card"), "{labels:?}");
    assert!(!told("Hardware"), "{labels:?}");
}
