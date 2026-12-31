//! How far the wheel and the touchpad scroll, at the speed chosen in Settings (BH-term-22).

use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta;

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

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: at a slow speed each small touchpad move rounds to no line, and the text never moves.
    #[test]
    fn small_moves_add_up_at_a_slow_speed() {
        let mut wheel = Wheel::default();
        let by = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 5.0));
        let lines: i32 = (0..64).map(|_| wheel.lines(by, 20, 0.25)).sum();
        assert_eq!(lines, 4);
    }
}
