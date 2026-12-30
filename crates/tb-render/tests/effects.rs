//! Effects seen in pictures of the grid.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::{CursorState, GridSnapshot};
use tb_core::id::ViewId;
use tb_core::settings::{CursorEffect, CursorSettings, WindowSettings};
use tb_render::{Frame, Image, Layer, RenderError, RenderStyle, Renderer};

const SIZE: GridSize = GridSize::new(20, 4);

/// The picture 30ms after the cursor went from the first row to the third, and the one of a cursor
/// that was there all along. `None`, said out loud, with no graphics adapter.
fn moved_and_rested(effect: CursorEffect, reduced_motion: bool) -> Option<(Image, Image)> {
    let style = RenderStyle {
        theme: builtin::themes()[1].clone(),
        font_size: 14,
        cursor: CursorSettings {
            effect,
            ..CursorSettings::default()
        },
        window: WindowSettings::default(),
        reduced_motion,
    };
    let clock = Arc::new(ManualClock::default());
    let empty = PixelSize::default();
    let mut renderer = match Renderer::offscreen(empty, 1.0, style, clock.clone()) {
        Ok(renderer) => renderer,
        Err(RenderError::NoAdapter) => {
            assert!(
                !(cfg!(target_os = "linux") && std::env::var_os("CI").is_some()),
                "CI on Linux must have a graphics adapter"
            );
            let _ = writeln!(
                std::io::stderr(),
                "SKIPPED: no graphics adapter, a tb-render test did not run"
            );
            return None;
        }
        Err(error) => panic!("renderer: {error}"),
    };
    let cell = renderer.cell_metrics();
    let size = PixelSize {
        width: u32::from(SIZE.cols) * cell.width,
        height: u32::from(SIZE.rows) * cell.height,
    };
    renderer.resize(size, 1.0);
    // Chrome has no effects, so a view that is new has none yet.
    let mut draw = |col, row, view| {
        let mut grid = GridSnapshot::blank(SIZE);
        grid.cursor = CursorState {
            pos: CellPos::new(col, row),
            visible: true,
            shape: None,
            blink: None,
        };
        renderer
            .render_to_image(&Frame {
                size: SIZE,
                layers: &[Layer {
                    view: Some(ViewId(view)),
                    origin: CellPos::new(0, 0),
                    grid: &grid,
                    focused: true,
                }],
            })
            .expect("render")
    };
    draw(2, 0, 1);
    clock.advance(Duration::from_millis(10));
    draw(14, 2, 1);
    clock.advance(Duration::from_millis(30));
    let moved = draw(14, 2, 1);
    let rested = draw(14, 2, 2);
    Some((moved, rested))
}

#[test]
fn reduced_motion_turns_every_effect_off() {
    for effect in [
        CursorEffect::Sweep,
        CursorEffect::Fire,
        CursorEffect::Ice,
        CursorEffect::Forest,
    ] {
        let Some((moved, rested)) = moved_and_rested(effect, true) else {
            return;
        };
        assert!(moved == rested, "{effect:?} shows with reduced motion");
        let Some((moved, rested)) = moved_and_rested(effect, false) else {
            return;
        };
        assert!(moved != rested, "{effect:?} shows nothing with motion on");
    }
}
