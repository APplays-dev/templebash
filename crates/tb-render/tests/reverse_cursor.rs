//! The cursor on text whose background has its colour.

use std::cell::OnceCell;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::{Attrs, CursorState, GridSnapshot};
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_core::theme::CursorShape;
use tb_render::{Frame, Image, Layer, RenderError, RenderStyle, Renderer};

fn style() -> RenderStyle {
    RenderStyle {
        theme: builtin::themes()[1].clone(),
        font_size: 14,
        cursor: CursorSettings::default(),
        window: WindowSettings::default(),
        reduced_motion: true,
    }
}

/// One test at a time on the GPU until its thread ends: the Vulkan loader can segfault when one
/// thread uses a device while another destroys one.
fn take_gpu() {
    static GPU: Mutex<()> = Mutex::new(());
    thread_local!(static HELD: OnceCell<MutexGuard<'static, ()>> = const { OnceCell::new() });
    HELD.with(|held| {
        held.get_or_init(|| GPU.lock().unwrap_or_else(PoisonError::into_inner));
    });
}

/// A renderer sized for `grid`, or `None`, said out loud, on a machine with no adapter.
fn renderer(
    grid: GridSize,
    scale: f64,
    style: RenderStyle,
) -> Option<(Renderer, Arc<ManualClock>)> {
    take_gpu();
    let clock = Arc::new(ManualClock::default());
    let empty = PixelSize::default();
    let mut renderer = match Renderer::offscreen(empty, scale, style, clock.clone()) {
        Ok(renderer) => renderer,
        Err(RenderError::NoAdapter) => {
            assert!(
                !(cfg!(target_os = "linux") && std::env::var_os("CI").is_some()),
                "CI on Linux must have a graphics adapter"
            );
            // Written past the test harness, which would swallow `eprintln!`.
            let _ = writeln!(
                std::io::stderr(),
                "SKIPPED: no graphics adapter, a tb-render test did not run"
            );
            return None;
        }
        Err(error) => panic!("renderer: {error}"),
    };
    let cell = renderer.cell_metrics();
    renderer.resize(
        PixelSize {
            width: u32::from(grid.cols) * cell.width,
            height: u32::from(grid.rows) * cell.height,
        },
        scale,
    );
    Some((renderer, clock))
}

fn draw(renderer: &mut Renderer, grid: &GridSnapshot) -> Image {
    renderer
        .render_to_image(&Frame {
            size: grid.size(),
            layers: &[Layer {
                view: Some(ViewId(1)),
                origin: CellPos::new(0, 0),
                grid,
                focused: true,
            }],
        })
        .expect("render")
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let at = (y * image.size.width + x) as usize * 4;
    image.rgba[at..at + 4].try_into().expect("four bytes")
}

fn put(grid: &mut GridSnapshot, col: u16, row: u16, ch: char) {
    grid.cell_mut(CellPos::new(col, row))
        .expect("in the grid")
        .ch = ch;
}

// Bug: in Midnight the cursor has the text colour, which is the background of reverse video, so it
// is painted in the colour the cell already has.
#[test]
fn the_cursor_shows_on_reverse_video_text() {
    const SIZE: GridSize = GridSize::new(3, 1);
    let Some((mut renderer, _)) = renderer(SIZE, 1.0, style()) else {
        return;
    };
    let cell = renderer.cell_metrics();
    let mut grid = GridSnapshot::blank(SIZE);
    put(&mut grid, 1, 0, 'a');
    for col in 0..3 {
        let each = grid.cell_mut(CellPos::new(col, 0)).expect("in the grid");
        each.attrs = Attrs::INVERSE;
    }
    let without = draw(&mut renderer, &grid);
    for shape in [CursorShape::Block, CursorShape::Bar, CursorShape::Underline] {
        grid.cursor = CursorState {
            pos: CellPos::new(1, 0),
            visible: true,
            shape: Some(shape),
            ..grid.cursor
        };
        let image = draw(&mut renderer, &grid);
        let changed = (cell.width..2 * cell.width)
            .flat_map(|x| (0..cell.height).map(move |y| (x, y)))
            .filter(|&(x, y)| pixel(&image, x, y) != pixel(&without, x, y))
            .count();
        // A bar or an underline is at least one row or column of the cell.
        assert!(changed >= cell.width as usize, "{shape:?}: {changed}");
        if shape == CursorShape::Block {
            let all = (cell.width * cell.height) as usize;
            assert!(changed > all / 2, "{shape:?}: {changed} of {all}");
        }
    }
}
