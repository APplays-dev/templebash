//! Scrolling in a window: how far the wheel and the touchpad go, at the speed chosen in
//! Settings (BH-term-22), and the scrollbars of the views (BH-term-20).

use std::ops::Range;

use tb_core::geom::{GridSize, PixelSize};
use tb_core::id::ViewId;
use tb_panes::Workspace;
use tb_render::{CellMetrics, Scrollbar};
use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta;

use crate::terminal::Scrolled;

/// Lines per notch of a mouse wheel at the normal speed.
const WHEEL_LINES: f32 = 3.0;

/// `delta` made `speed` times as long.
pub fn paced(delta: MouseScrollDelta, speed: f32) -> MouseScrollDelta {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => MouseScrollDelta::LineDelta(x * speed, y * speed),
        MouseScrollDelta::PixelDelta(moved) => {
            let speed = f64::from(speed);
            let paced = PhysicalPosition::new(moved.x * speed, moved.y * speed);
            MouseScrollDelta::PixelDelta(paced)
        }
    }
}

/// The wheel movement over a terminal view, counted in whole lines.
#[derive(Default)]
pub struct Wheel {
    /// Movement not yet worth a line: small touchpad moves add up to one.
    rest: f32,
}

impl Wheel {
    /// The whole lines that `delta` comes to, up being positive, in cells `high` pixels high.
    pub fn lines(&mut self, delta: MouseScrollDelta, high: u32, speed: f32) -> i32 {
        self.rest += match paced(delta, speed) {
            MouseScrollDelta::LineDelta(_, y) => y * WHEEL_LINES,
            MouseScrollDelta::PixelDelta(moved) => moved.y as f32 / high as f32,
        };
        let whole = self.rest.trunc();
        self.rest -= whole;
        whole as i32
    }
}

/// The width of a scrollbar, and the space between one and what is beside it, in logical pixels.
const WIDTH: f64 = 4.0;
const GAP: f64 = 1.0;

/// What a view shows: `visible` of its `total` lines, from the line `first`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    pub total: usize,
    pub visible: usize,
    pub first: usize,
}

impl Extent {
    /// Where the thumb stands on a track `high` pixels long, and how long it is: never shorter
    /// than `least`, so that it can be taken hold of in a long scrollback.
    fn thumb(self, high: u32, least: u32) -> (u32, u32) {
        let total = self.total.max(1) as u64;
        let len = u64::from(high) * self.visible as u64 / total;
        let len = u32::try_from(len).unwrap_or(high).max(least).min(high);
        let span = self.total.saturating_sub(self.visible).max(1) as u64;
        let top = (u64::from(high - len) * self.first as u64 + span / 2) / span;
        (u32::try_from(top).unwrap_or(high).min(high - len), len)
    }

    /// The first line when the thumb's top is at `top`.
    fn first_at(self, top: i64, high: u32, least: u32) -> usize {
        let travel = u64::from(high - self.thumb(high, least).1);
        if travel == 0 {
            return 0;
        }
        let span = self.total.saturating_sub(self.visible) as u64;
        let top = u64::try_from(top).unwrap_or(0).min(travel);
        ((top * span + travel / 2) / travel) as usize
    }
}

/// The width of a scrollbar in cells `cell` wide. It fits between the text and a border line,
/// which stands in the middle of its cell.
fn width(cell: CellMetrics, scale: f64) -> u32 {
    let px = |logical: f64| (logical * scale).round() as u32;
    px(WIDTH).min(cell.width.saturating_sub(px(GAP)) / 2).max(2)
}

/// The cells of a window of `size` pixels, in which `fits` cells have room. A window too narrow
/// for padding beside its text keeps room for a scrollbar, whether one shows or not, so that
/// one never covers text nor changes the number of columns (BR-term-21).
pub fn cells(fits: GridSize, size: PixelSize, cell: CellMetrics, scale: f64) -> GridSize {
    let alone = Workspace::new(ViewId(0), fits).layout();
    if alone.panes.iter().any(|p| p.inner.origin.col > 0) {
        return fits;
    }
    let gap = (GAP * scale).round() as u32;
    let room = size.width.saturating_sub(width(cell, scale) + 2 * gap);
    let cols = u16::try_from(room / cell.width).unwrap_or(u16::MAX);
    GridSize::new(cols, fits.rows)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Bar {
    view: ViewId,
    drawn: Scrollbar,
    /// The pixels across that take hold of it: never any of the view's text.
    reach: Range<u32>,
    /// The shortest thumb.
    least: u32,
    extent: Extent,
}

impl Bar {
    fn place(at: &Scrolled, cell: CellMetrics, size: PixelSize, scale: f64) -> Self {
        let px = |logical: f64| (logical * scale).round() as u32;
        let wide = width(cell, scale);
        let right = u32::from(at.cells.origin.col + at.cells.size.cols) * cell.width;
        // In a split it stands beside the text, inside the border; else at the window's edge.
        let (x, reach) = if at.framed {
            // With padding there is a whole column, so it stands off the text; without, it
            // fills the space before the border line.
            let (off, own) = if at.beside >= 2 {
                ((cell.width - wide) / 2, cell.width)
            } else {
                (0, wide)
            };
            (right + off, right..right + own)
        } else {
            let x = size.width.saturating_sub(wide + px(GAP)).max(right);
            (x, x.saturating_sub(px(WIDTH)).max(right)..size.width)
        };
        let y = u32::from(at.cells.origin.row) * cell.height;
        let high = u32::from(at.cells.size.rows) * cell.height;
        let least = cell.height.min(high);
        let (top, len) = at.extent.thumb(high, least);
        Self {
            view: at.view,
            drawn: Scrollbar {
                x,
                y,
                width: wide,
                height: high,
                thumb_y: y + top,
                thumb_height: len,
                held: false,
            },
            reach,
            least,
            extent: at.extent,
        }
    }

    fn holds(&self, at: PhysicalPosition<f64>) -> bool {
        let down = f64::from(self.drawn.y)..f64::from(self.drawn.y + self.drawn.height);
        let across = f64::from(self.reach.start)..f64::from(self.reach.end);
        across.contains(&at.x) && down.contains(&at.y)
    }

    /// The first line when the thumb is held `grab` pixels below its top at `y`.
    fn first_at(&self, y: f64, grab: f64) -> usize {
        let top = (y - grab - f64::from(self.drawn.y)).round() as i64;
        self.extent.first_at(top, self.drawn.height, self.least)
    }
}

/// The scrollbars as last drawn, and the one that is dragged.
#[derive(Default)]
pub struct Scrollbars {
    bars: Vec<Bar>,
    /// The view whose thumb is held, and how far below the thumb's top.
    held: Option<(ViewId, f64)>,
}

impl Scrollbars {
    /// Takes in what now scrolls, and returns what to draw.
    pub fn show(
        &mut self,
        scrolled: &[Scrolled],
        cell: CellMetrics,
        size: PixelSize,
        scale: f64,
    ) -> Vec<Scrollbar> {
        let place = |at| Bar::place(at, cell, size, scale);
        self.bars = scrolled.iter().map(place).collect();
        let held = self.held.map(|(view, _)| view);
        for bar in &mut self.bars {
            bar.drawn.held = held == Some(bar.view);
        }
        self.bars.iter().map(|bar| bar.drawn).collect()
    }

    pub fn over(&self, at: PhysicalPosition<f64>) -> bool {
        self.bars.iter().any(|bar| bar.holds(at))
    }

    /// A press of the left button. `None` when it is on no bar. On the thumb nothing moves; on
    /// the track the thumb goes there: the view and its first line are then given.
    pub fn press(&mut self, at: PhysicalPosition<f64>) -> Option<Option<(ViewId, usize)>> {
        let bar = self.bars.iter().find(|bar| bar.holds(at))?;
        let into = at.y - f64::from(bar.drawn.thumb_y);
        let high = f64::from(bar.drawn.thumb_height);
        let on_thumb = (0.0..high).contains(&into);
        let grab = if on_thumb { into } else { high / 2.0 };
        self.held = Some((bar.view, grab));
        Some((!on_thumb).then(|| (bar.view, bar.first_at(at.y, grab))))
    }

    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// Where a held thumb now takes its view.
    pub fn drag(&self, at: PhysicalPosition<f64>) -> Option<(ViewId, usize)> {
        let (view, grab) = self.held?;
        let bar = self.bars.iter().find(|bar| bar.view == view)?;
        Some((view, bar.first_at(at.y, grab)))
    }

    /// Lets go. True when a thumb was held.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some()
    }
}
#[cfg(test)]
mod tests {
    use tb_core::geom::{CellPos, CellRect};

    use super::*;

    // Bug: at a slow speed each small touchpad move rounds to no line, and the text never moves.
    #[test]
    fn small_moves_add_up_at_a_slow_speed() {
        let mut wheel = Wheel::default();
        let by = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 5.0));
        let lines: i32 = (0..64).map(|_| wheel.lines(by, 20, 0.25)).sum();
        assert_eq!(lines, 4);
    }

    const CELL: CellMetrics = CellMetrics {
        width: 8,
        height: 16,
    };
    const WINDOW: PixelSize = PixelSize {
        width: 800,
        height: 400,
    };

    fn view(framed: bool, cols: u16) -> Scrolled {
        Scrolled {
            view: ViewId(1),
            cells: CellRect {
                origin: CellPos::new(0, 0),
                size: GridSize::new(cols, 20),
            },
            beside: 2,
            framed,
            extent: Extent {
                total: 10_020,
                visible: 20,
                first: 10_000,
            },
        }
    }

    // Bugs: the thumb of a long scrollback is too small to take hold of, a drag cannot reach the
    // oldest or the newest line, or a press on text is taken for one on the bar (BR-term-21).
    #[test]
    fn a_bar_is_taken_beside_the_text_and_reaches_both_ends() {
        for (framed, cols) in [(false, 98), (true, 40)] {
            let mut bars = Scrollbars::default();
            let drawn = bars.show(&[view(framed, cols)], CELL, WINDOW, 1.0)[0];
            assert!(drawn.thumb_height >= CELL.height, "{drawn:?}");
            assert_eq!(drawn.thumb_y + drawn.thumb_height, drawn.y + drawn.height);
            let text = f64::from(cols) * f64::from(CELL.width);
            assert!(f64::from(drawn.x) >= text, "{drawn:?}");
            assert!(!bars.over(PhysicalPosition::new(text - 1.0, 10.0)));

            let on = |y| PhysicalPosition::new(f64::from(drawn.x), y);
            assert_eq!(bars.press(on(0.0)), Some(Some((ViewId(1), 0))));
            assert_eq!(bars.drag(on(5_000.0)), Some((ViewId(1), 10_000)));
            assert_eq!(bars.drag(on(-50.0)), Some((ViewId(1), 0)));
            assert!(bars.release());
            assert_eq!(bars.press(on(f64::from(drawn.thumb_y) + 1.0)), Some(None));
        }
    }

    // Bug: a narrow window has no padding beside its text, and a scrollbar would cover the last
    // column (BR-term-21).
    #[test]
    fn a_window_without_padding_keeps_room_for_a_bar() {
        let narrow = PixelSize {
            width: 320,
            height: 400,
        };
        let kept = cells(GridSize::new(40, 25), narrow, CELL, 1.0);
        assert_eq!(kept, GridSize::new(39, 25));
        let wide = cells(GridSize::new(100, 25), WINDOW, CELL, 1.0);
        assert_eq!(wide, GridSize::new(100, 25));
    }
}
