//! Cropping a picture on the Layout canvas, and the search over the art.

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::geom::GridSize;
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{Crop, PieceKind};
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    time: f64,
}

impl Window {
    /// Settings at `section`, in a window with room for the whole canvas.
    fn new(section: Section) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(section);
        let mut template = tb_core::builtin::templates()
            .iter()
            .find(|t| t.id.as_str() == "side-left")
            .unwrap()
            .clone();
        template.id = TemplateId::new("mine");
        let settings = Settings {
            template: template.id.clone(),
            own_templates: vec![template],
            ..Settings::default()
        };
        let mut window = Self {
            context,
            ui,
            settings,
            time: 0.0,
        };
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        window
    }

    /// One frame. What Settings asks for, and every label with its place.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<Request>, Vec<(String, Rect)>) {
        // Egui takes a press longer than 0.8 seconds for no click.
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 3000.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let labels = tree.nodes.iter().filter_map(|(_, node)| {
            let b = node.bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            );
            Some((node.label().or_else(|| node.value())?.to_owned(), rect))
        });
        (requests, labels.collect())
    }

    fn rect(&mut self, label: &str) -> Rect {
        let (_, labels) = self.frame(Vec::new());
        let found = labels.iter().find(|(l, _)| l == label);
        found.unwrap_or_else(|| panic!("no {label}")).1
    }

    fn click(&mut self, label: &str) -> Vec<Request> {
        // Near its left edge: a switch says that it is wider than it is.
        let at = self.rect(label).left_center() + vec2(10.0, 0.0);
        self.drag(at, at)
    }

    fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<Request> {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        if from != to {
            self.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)]);
            self.frame(vec![Event::PointerMoved(to)]);
        }
        self.frame(vec![button(to, false)]).0
    }

    /// Drags the picture at `point` of its place by whole cells, saves the one edit that Settings asks for and returns the picture's
    /// place, size and crop.
    fn crop(&mut self, point: fn(&Rect) -> Pos2, (dcol, drow): (f32, f32)) -> ([u16; 4], Crop) {
        let PieceKind::Art { crop, .. } = self.settings.own_templates[0].pieces[0].kind else {
            panic!("not a picture");
        };
        // The theme's own picture.
        let part = crop.of(GridSize::new(34, 12));
        let cells = vec2(part.cols.into(), part.rows.into());
        let place = self.rect("Art on the canvas");
        let (cell, from) = (place.size() / cells, point(&place));
        let asked = self.drag(from, from + vec2(dcol, drow) * cell);
        let [
            Request::Apply(Change::EditTemplate(
                _,
                TemplateEdit::At(_, SizeEdit::UpdatePiece(piece)),
            )),
        ] = &asked[..]
        else {
            panic!("one edit for one drag, not {asked:?}");
        };
        self.settings.own_templates[0].pieces[0] = piece.clone();
        let PieceKind::Art { crop, .. } = &piece.kind else {
            panic!("not a picture");
        };
        ([piece.x, piece.y, piece.width, piece.height], *crop)
    }
}

/// BR-start-20. Bugs: a left or top edge drags the picture along instead of cutting it; moving the
/// picture under the crop changes how large it is; the crop is not one step to undo.
#[test]
fn dragging_an_edge_crops_and_dragging_the_picture_moves_it() {
    let mut window = Window::new(Section::Layout);
    window.click("Art on the canvas");
    window.click("Crop the picture");

    let cut = |left, top, right, bottom| Crop {
        left,
        top,
        right,
        bottom,
    };
    let left = window.crop(Rect::left_center, (6.0, 0.0));
    assert_eq!(left, ([6, 0, 28, 12], cut(6, 0, 0, 0)));
    let bottom = window.crop(Rect::center_bottom, (0.0, -3.0));
    assert_eq!(bottom, ([6, 0, 28, 9], cut(6, 0, 0, 3)));
    let moved = window.crop(Rect::center, (2.0, -1.0));
    assert_eq!(moved, ([6, 0, 28, 9], cut(4, 1, 2, 2)));
}

/// Bug: the search on the Text art page shows pieces that do not match, or says a wrong number.
#[test]
fn the_text_art_page_shows_what_the_search_finds() {
    let mut window = Window::new(Section::TextArt);
    window.click("Find a picture");
    window.frame(vec![Event::Text("paper boat".into())]);
    window.frame(Vec::new());
    let (_, labels) = window.frame(Vec::new());
    let has = |label: &str| labels.iter().any(|(l, _)| l == label);
    let total = tb_core::art::library().len();
    assert!(has("Paper boat") && !has("Cup of tea"));
    assert!(has(&format!("1 of {total} pictures")));
}
