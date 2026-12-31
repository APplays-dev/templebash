//! A scrollbar in a drawn picture.

use std::io::Write;
use std::sync::Arc;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_render::{Frame, Layer, RenderError, RenderStyle, Renderer, Scrollbar};

/// Bug: a popup over a view is crossed by the view's scrollbar, or the bar is drawn under the
/// view's own cells and cannot be seen (BH-term-20, BR-term-21).
#[test]
fn a_scrollbar_lies_over_the_views_and_under_what_pops_up() {
    for theme in builtin::themes() {
        let style = RenderStyle {
            theme: theme.clone(),
            font_size: 14,
            cursor: CursorSettings::default(),
            window: WindowSettings::default(),
            reduced_motion: false,
        };
        let size = PixelSize {
            width: 200,
            height: 100,
        };
        let clock = Arc::new(ManualClock::default());
        let mut renderer = match Renderer::offscreen(size, 1.0, style, clock) {
            Ok(renderer) => renderer,
            Err(RenderError::NoAdapter) => {
                let _ = writeln!(std::io::stderr(), "SKIPPED: no graphics adapter");
                return;
            }
            Err(error) => panic!("renderer: {error}"),
        };
        let view = GridSnapshot::blank(GridSize::new(20, 5));
        let popup = GridSnapshot::blank(GridSize::new(20, 1));
        let layer = |id, grid| Layer {
            view: id,
            origin: CellPos::new(0, 0),
            grid,
            focused: false,
        };
        let bar = Scrollbar {
            x: 100,
            y: 0,
            width: 4,
            height: 80,
            thumb_y: 40,
            thumb_height: 20,
            held: false,
        };
        renderer.set_scrollbars(vec![bar], 1);
        let image = renderer
            .render_to_image(&Frame {
                size: GridSize::new(20, 5),
                layers: &[layer(Some(ViewId(1)), &view), layer(None, &popup)],
            })
            .unwrap();
        let at = |x: u32, y: u32| {
            let i = ((y * size.width + x) * 4) as usize;
            [image.rgba[i], image.rgba[i + 1], image.rgba[i + 2]]
        };
        let background = theme.colors.background;
        let background = [background.r, background.g, background.b];
        assert_ne!(at(101, 50), background, "{:?}: no thumb", theme.id);
        assert_ne!(at(101, 70), at(101, 50), "{:?}: no track", theme.id);
        assert_eq!(at(101, 2), background, "{:?}: over the popup", theme.id);
    }
}
