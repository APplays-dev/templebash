//! The colours of a scrollbar, the same in views, plugin screens, Settings and menus
//! (BH-term-20).

use crate::color::Rgb;
use crate::theme::ThemeColors;

/// The contrast that a thing which is not text needs to be seen (WCAG 2, 1.4.11).
const SEEN: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollbarColors {
    pub track: Rgb,
    pub thumb: Rgb,
    /// The thumb while it is dragged.
    pub held: Rgb,
}

/// The theme's scrollbar on a surface of the colour `behind`, which in Settings and menus is not
/// the theme's own.
pub fn colors(theme: &ThemeColors, behind: Rgb) -> ScrollbarColors {
    let thumb = seen(theme.dim, behind);
    ScrollbarColors {
        track: mix(behind, thumb, 0.2),
        thumb,
        held: seen(theme.accent, behind),
    }
}

/// `color`, taken toward black or white until it can be seen on `behind`.
fn seen(color: Rgb, behind: Rgb) -> Rgb {
    let (black, white) = (Rgb::hex(0), Rgb::hex(0xff_ffff));
    let far = if black.contrast_ratio(behind) > white.contrast_ratio(behind) {
        black
    } else {
        white
    };
    (0..10u8)
        .map(|step| mix(color, far, f32::from(step) / 10.0))
        .find(|c| c.contrast_ratio(behind) >= SEEN)
        .unwrap_or(far)
}

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round();
    Rgb {
        r: channel(from.r, to.r) as u8,
        g: channel(from.g, to.g) as u8,
        b: channel(from.b, to.b) as u8,
    }
}
