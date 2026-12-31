//! A picture resized on the Layout canvas (BH-start-24, 25).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{ArtSize, Crop, Layout, Piece, PieceKind};
use tb_settings::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    time: f64,
    labels: Vec<(String, Rect)>,
}

impl Window {
    /// Settings at Layout, with the theme's 34 by 12 picture alone and picked.
    fn new(layout: Layout) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Layout);
        let mut template = tb_core::builtin::templates()
            .iter()
            .find(|t| t.id.as_str() == "side-left")
            .unwrap()
            .clone();
        template.id = TemplateId::new("mine");
        template
            .pieces
            .retain(|p| matches!(p.kind, PieceKind::Art { .. }));
        (template.pieces[0].x, template.pieces[0].y) = (20, 4);
        (template.medium, template.small) = (None, None);
        template.layout = layout;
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
            labels: Vec::new(),
        };
        for _ in 0..3 {
            window.frame(Vec::new(), Modifiers::NONE);
        }
        window
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) -> (Vec<Request>, Rect) {
        self.time += 0.1;
        events.insert(0, Event::ModifiersChanged(modifiers));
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
            Some((node.label()?.to_owned(), rect))
        });
        self.labels = labels.collect();
        (requests, self.find("Art on the canvas"))
    }

    /// The place of what is called `label` in the last frame.
    fn find(&self, label: &str) -> Rect {
        let found = self.labels.iter().find(|(l, _)| l == label);
        found.unwrap_or_else(|| panic!("no {label}")).1
    }

    /// Takes hold of the picture at `point` of its place, drags by whole cells, saves what is
    /// asked and returns it: one edit for one drag.
    fn drag(
        &mut self,
        point: fn(&Rect) -> Pos2,
        (dcol, drow): (f32, f32),
        modifiers: Modifiers,
    ) -> (Piece, Option<ArtSize>, Crop) {
        let place = self.frame(Vec::new(), modifiers).1;
        let shown = self.settings.own_templates[0].pieces[0].clone();
        let (cols, rows) = match &shown.kind {
            PieceKind::Art { crop, size, .. } => {
                let at = size.map_or(tb_core::geom::GridSize::new(34, 12), ArtSize::cells);
                let part = crop.of(at);
                (part.cols, part.rows)
            }
            PieceKind::Text(_) => panic!("not a picture"),
        };
        let cell = place.size() / vec2(cols.into(), rows.into());
        let (from, to) = (point(&place), point(&place) + vec2(dcol, drow) * cell);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        let mut asked = Vec::new();
        for events in [
            vec![Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![Event::PointerMoved(from + (to - from) / 2.0)],
            vec![Event::PointerMoved(to)],
            vec![button(to, false)],
            Vec::new(),
        ] {
            asked.extend(self.frame(events, modifiers).0);
        }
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
        let PieceKind::Art { crop, size, .. } = &piece.kind else {
            panic!("not a picture");
        };
        (piece.clone(), *size, *crop)
    }

    fn pick(&mut self) {
        let at = self.frame(Vec::new(), Modifiers::NONE).1.center();
        self.press(at);
    }

    /// Clicks near the left edge of what is called `label`.
    fn click(&mut self, label: &str) {
        // It may stand below the part of the page that shows.
        let scroll = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -100.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        };
        let over = self.find("Art on the canvas").center();
        self.frame(vec![Event::PointerMoved(over), scroll], Modifiers::NONE);
        for _ in 0..10 {
            self.frame(Vec::new(), Modifiers::NONE);
        }
        let at = self.find(label).left_center() + vec2(10.0, 0.0);
        self.press(at);
    }

    fn press(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        self.frame(vec![button(true), button(false)], Modifiers::NONE);
    }
}

fn size(columns: u16, rows: u16) -> Option<ArtSize> {
    Some(ArtSize { columns, rows })
}

/// Bugs: a corner drag loses the proportions, or Shift does not let go of them; an edge changes the
/// other side; a left edge drags the right one along.
#[test]
fn corners_keep_the_proportions_and_edges_change_one_side() {
    let mut window = Window::new(Layout::default());
    window.pick();

    let (piece, at, _) = window.drag(Rect::right_bottom, (17.0, 1.0), Modifiers::NONE);
    assert_eq!(at, size(51, 18));
    assert_eq!(
        (piece.x, piece.y, piece.width, piece.height),
        (20, 4, 51, 18)
    );

    let (piece, at, _) = window.drag(Rect::right_bottom, (-11.0, 0.0), Modifiers::SHIFT);
    assert_eq!(at, size(40, 18));
    assert_eq!((piece.width, piece.height), (40, 18));

    let (piece, at, _) = window.drag(Rect::left_center, (-6.0, 3.0), Modifiers::NONE);
    assert_eq!(at, size(46, 18));
    assert_eq!((piece.x, piece.y), (14, 4));

    // At its own cells again it has no size, as before it was touched.
    let (piece, at, _) = window.drag(Rect::right_bottom, (-12.0, -6.0), Modifiers::SHIFT);
    assert_eq!(at, None);
    assert_eq!((piece.width, piece.height), (34, 12));
}

/// Bugs: a crop grip at a corner cuts one side only; a resize after a crop counts the crop in the old
/// cells and shows another part.
#[test]
fn a_resize_after_a_crop_keeps_the_part() {
    let mut window = Window::new(Layout::default());
    window.pick();
    window.click("Crop the picture");
    let (_, _, crop) = window.drag(Rect::left_top, (17.0, 6.0), Modifiers::NONE);
    assert_eq!((crop.left, crop.top), (17, 6));
    window.click("Crop the picture");

    let (piece, at, crop) = window.drag(Rect::right_bottom, (17.0, 6.0), Modifiers::NONE);
    assert_eq!(at, size(68, 24));
    assert_eq!(
        (crop.left, crop.top, crop.right, crop.bottom),
        (34, 12, 0, 0)
    );
    assert_eq!((piece.width, piece.height), (34, 12));
}

/// Bug: in one column a picture cannot be resized, or dragging it moves it.
#[test]
fn a_picture_in_one_column_is_resized_and_not_moved() {
    let mut window = Window::new(Layout {
        mode: tb_core::template::LayoutMode::Stacked,
        ..Layout::default()
    });
    window.pick();
    let (piece, at, _) = window.drag(Rect::center_bottom, (0.0, 6.0), Modifiers::NONE);
    assert_eq!(at, size(34, 18));
    assert_eq!((piece.x, piece.y), (20, 4));
}
