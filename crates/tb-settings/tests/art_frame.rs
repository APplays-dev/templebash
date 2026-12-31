//! A picture with a frame on the Layout canvas (BH-start-30): the rectangle that is dragged is the
//! frame's, and the picture inside follows it.

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{ArtFrame, ArtSize, Crop, Layout, LineStyle, Piece, PieceKind};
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
        // The rectangle of the piece counts the frame: 4 columns and 2 rows more.
        (template.pieces[0].width, template.pieces[0].height) = (38, 14);
        if let PieceKind::Art { frame, .. } = &mut template.pieces[0].kind {
            *frame = Some(ArtFrame {
                border: LineStyle::Rounded,
                ..ArtFrame::default()
            });
        }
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
                (part.cols + 4, part.rows + 2)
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

/// Bug: the frame is outside what is dragged, so that the picture follows the pointer and the frame
/// grows 4 columns and 2 rows beyond it.
#[test]
fn dragging_a_corner_of_a_framed_picture_moves_the_frame_with_the_pointer() {
    let mut window = Window::new(Layout::default());
    window.pick();
    // Shift lets go of the proportions: 6 columns and 3 rows more for the whole rectangle.
    let (piece, at, _) = window.drag(Rect::right_bottom, (6.0, 3.0), Modifiers::SHIFT);
    assert_eq!(at, size(40, 15));
    assert_eq!((piece.width, piece.height), (44, 17));

    // Back to its own cells, the picture has no size, and the frame is round it.
    let (piece, at, _) = window.drag(Rect::right_bottom, (-6.0, -3.0), Modifiers::SHIFT);
    assert_eq!(at, None);
    assert_eq!((piece.width, piece.height), (38, 14));
    assert!(matches!(piece.kind, PieceKind::Art { frame: Some(_), .. }));
}
