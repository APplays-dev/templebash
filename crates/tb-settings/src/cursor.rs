//! Cursor: shape, blink, colour and how it moves.

use std::time::Duration;

use egui::{Color32, FontId, Frame, Margin, Painter, Pos2, Sense, Shape, Stroke, Ui, pos2, vec2};
use tb_core::change::{Change, ColorSlot};
use tb_core::settings::{
    CursorEffect, CursorSettings, MAX_CURSOR_SPEED, MIN_CURSOR_SPEED, Settings,
};
use tb_core::theme::CursorShape;

use crate::kit::{self, color};
use crate::{Request, SettingsUi, themes};

const SHAPES: [(CursorShape, &str); 4] = [
    (CursorShape::Block, "Block"),
    (CursorShape::Bar, "Bar"),
    (CursorShape::Underline, "Underline"),
    (CursorShape::Slanted, "Slanted"),
];

const EFFECTS: [(CursorEffect, &str); 5] = [
    (CursorEffect::None, "None"),
    (CursorEffect::Sweep, "Sweep"),
    (CursorEffect::Fire, "Fire"),
    (CursorEffect::Ice, "Ice"),
    (CursorEffect::Forest, "Forest"),
];

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let now = settings.cursor;
    let mut next = now;
    let theme = themes::current(settings);
    let reduced = page.environment.reduced_motion && now.respect_reduced_motion;
    page.pair(
        ui,
        out,
        |ui, page, out| {
            kit::group(ui, "Shape", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (shape, name) in SHAPES {
                        if kit::choice(ui, now.style.shape == shape, name).clicked() {
                            next.style.shape = shape;
                        }
                    }
                });
                preview(ui, theme, now, reduced);
            });
            kit::group(ui, "Effect", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (effect, name) in EFFECTS {
                        if kit::choice(ui, now.effect == effect, name).clicked() {
                            next.effect = effect;
                        }
                    }
                });
                kit::hint(ui, "An effect takes the place of glide and trail.");
            });
            kit::group(ui, "Colour", |ui| {
                themes::color_row(ui, page, theme, ColorSlot::Cursor, out);
                kit::hint(ui, "The cursor colour belongs to the theme.");
            });
        },
        |ui, page, _| {
            kit::group(ui, "Motion", |ui| {
                kit::switch(ui, &mut next.style.blink, "Blink");
                kit::switch(ui, &mut next.style.glide, "Smooth glide between positions");
                kit::switch(ui, &mut next.style.trail, "Trail behind the cursor");
                kit::row(ui, "Speed", |ui| {
                    let slider =
                        egui::Slider::new(&mut next.speed, MIN_CURSOR_SPEED..=MAX_CURSOR_SPEED)
                            .step_by(0.25)
                            .suffix("×");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
            });
            kit::group(ui, "Reduced motion", |ui| {
                kit::switch(
                    ui,
                    &mut next.respect_reduced_motion,
                    "Follow my system setting",
                );
                kit::hint(
                    ui,
                    if page.environment.reduced_motion && next.respect_reduced_motion {
                        "Your system asks for less motion, so blink, glide, trail and effects are \
                         paused. Your choices are kept."
                    } else {
                        "Blink, glide, trail and effects stop when your system asks for less motion."
                    },
                );
            });
            kit::hint(ui, "The terminal behind this window uses the same cursor.");
        },
    );
    if next != now {
        out.push(Request::Apply(Change::SetCursor(next)));
    }
}

/// How long the preview cursor rests before it hops.
const REST: f64 = 1.6;
/// The preview's two lines, and the room above them for flames to rise into.
const LINE: f32 = 20.0;
const ABOVE: f32 = 12.0;
const HEIGHT: f32 = 17.0;

/// A prompt whose cursor hops along a line and to the next one, to show how it moves.
fn preview(ui: &mut Ui, theme: &tb_core::theme::Theme, set: CursorSettings, reduced: bool) {
    let c = theme.colors;
    let style = set.style;
    let effect = if reduced {
        CursorEffect::None
    } else {
        set.effect
    };
    Frame::new()
        .fill(color(c.background))
        .stroke(Stroke::new(1.0, kit::LINE))
        .inner_margin(Margin::symmetric(10, 10))
        .show(ui, |ui| {
            let size = vec2(ui.available_width(), ABOVE + 2.0 * LINE);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let painter = ui.painter().with_clip_rect(rect);
            let text = |words: &str| {
                painter.layout_no_wrap(words.to_owned(), FontId::monospace(14.0), color(c.text))
            };
            let first = text("~ $ ls -la ");
            let cell = first.size().x / 11.0;
            let top = rect.min + vec2(0.0, ABOVE);
            let places = [
                top + vec2(11.0 * cell, 0.0),
                top + vec2(19.0 * cell, 0.0),
                top + vec2(4.0 * cell, LINE),
            ];

            let time = ui.input(|i| i.time);
            let speed = f64::from(set.speed);
            let moves = !reduced && (effect != CursorEffect::None || style.glide || style.trail);
            let step = (time / REST) as u64;
            let since = time - step as f64 * REST;
            let place = |step: u64| places[if moves { (step % 3) as usize } else { 0 }];
            let (from, to) = (place(step.wrapping_sub(1)), place(step));
            let along = |time: f64| {
                let done = (since * speed / time).min(1.0) as f32;
                from + (to - from) * (1.0 - (1.0 - done).powi(3))
            };
            let fade = 0.46 / speed;
            let mut at = to;
            if effect != CursorEffect::None {
                at = along(0.08);
                if since * speed < 0.18 {
                    let mut ends = outline(style.shape, along(0.18), cell).to_vec();
                    ends.extend(outline(style.shape, at, cell));
                    let ink = palette(effect, theme).map_or(color(c.cursor), |p| p[1]);
                    painter.add(Shape::convex_polygon(hull(ends), ink, Stroke::NONE));
                }
            } else if style.glide && !reduced {
                at = along(0.12);
            }
            painter.galley(top, first, color(c.text));
            painter.galley(top + vec2(0.0, LINE), text("~ $ "), color(c.text));
            if effect == CursorEffect::None
                && style.trail
                && moves
                && since < fade
                && from.y == to.y
            {
                let trail = egui::Rect::from_two_pos(from, to + vec2(0.0, HEIGHT));
                let strength = 0.42 * (1.0 - since / fade) as f32;
                painter.rect_filled(trail, 0.0, color(c.cursor).gamma_multiply(strength));
            }
            if let Some(colors) = palette(effect, theme) {
                particles(
                    &painter,
                    effect,
                    colors,
                    (from + vec2(cell / 2.0, 0.0), to + vec2(cell / 2.0, 0.0)),
                    (since * speed) as f32,
                    step,
                );
            }
            let period = 1.2 / speed;
            // As in the terminal, a hop starts the blink over.
            let phase = if moves { since } else { time };
            let lit = !style.blink || reduced || (phase % period) < period / 2.0;
            if lit {
                painter.add(Shape::convex_polygon(
                    outline(style.shape, at, cell).to_vec(),
                    color(c.cursor),
                    Stroke::NONE,
                ));
            }
            // Draw each frame while something moves or fades, else at the next blink or hop.
            let busy = match effect {
                CursorEffect::None => fade,
                CursorEffect::Sweep => 0.18 / speed,
                _ => f64::from(LIFE) / speed,
            };
            let after = if moves && since < busy {
                0.016
            } else {
                let mut after = if moves { REST - since } else { 1.0 };
                if style.blink && !reduced {
                    after = after.min(period / 2.0 - phase % (period / 2.0));
                }
                after
            };
            if moves || (style.blink && !reduced) {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(after.max(0.016)));
            }
        });
}

/// How long the preview's particles last, in seconds at speed 1.
const LIFE: f32 = 0.7;

/// The colours of an effect from its start to its end, near those of the terminal.
fn palette(effect: CursorEffect, theme: &tb_core::theme::Theme) -> Option<[Color32; 3]> {
    let light = theme.colors.background.luminance() > 0.2;
    let [first, second, third] = match (effect, light) {
        (CursorEffect::None | CursorEffect::Sweep, _) => return None,
        (CursorEffect::Fire, false) => [0xffe98a, 0xff9b2f, 0xc0331a],
        (CursorEffect::Fire, true) => [0xf0a000, 0xe86400, 0xa0220e],
        (CursorEffect::Ice, false) => [0xeefbff, 0xa9dcff, 0x5fa8e8],
        (CursorEffect::Ice, true) => [0x3f9ad8, 0x2876c4, 0x1b4f9c],
        (CursorEffect::Forest, false) => [0xa4d65e, 0x4fb446, 0xa5823a],
        (CursorEffect::Forest, true) => [0x5d9a1c, 0x2c7a26, 0x8a6420],
    };
    Some([first, second, third].map(|hex: u32| color(tb_core::color::Rgb::hex(hex))))
}

/// A few flames, crystals or leaves along the hop, `age` seconds after it.
fn particles(
    painter: &Painter,
    effect: CursorEffect,
    colors: [Color32; 3],
    (from, to): (Pos2, Pos2),
    age: f32,
    step: u64,
) {
    let count = ((to - from).length() / 7.0).clamp(4.0, 24.0) as u32;
    // A fraction that differs from particle to particle and hop to hop.
    let scatter = |i: u32, salt: u32| {
        let seed = (step as u32)
            .wrapping_mul(31)
            .wrapping_add(i * 7 + salt)
            .wrapping_mul(0x9e37_79b9);
        (seed >> 16) as f32 / 65536.0
    };
    let mut before = from + vec2(0.0, HEIGHT - 4.0);
    for i in 0..count {
        let f = (i + 1) as f32 / count as f32;
        let on = from + (to - from) * f;
        let age = age - f * 0.1;
        let done = age / (LIFE - 0.1);
        if !(0.0..1.0).contains(&done) {
            before = on + vec2(0.0, HEIGHT - 4.0);
            continue;
        }
        let (a, b) = (scatter(i, 1) - 0.5, scatter(i, 2));
        let faded = |ink: Color32| ink.gamma_multiply(1.0 - done * done);
        let ink = faded(colors[((done * 3.0) as usize).min(2)]);
        match effect {
            CursorEffect::Fire => {
                let at = on + vec2(a * 6.0, HEIGHT - 4.0 - age * (14.0 + 18.0 * b));
                painter.circle_filled(at, (2.0 + 3.0 * b) * (1.0 - done * 0.6), ink);
            }
            CursorEffect::Ice => {
                let at = on + vec2(a * 8.0, b * HEIGHT + age * age * 24.0);
                let stroke = Stroke::new(1.0, faded(colors[(i % 3) as usize]));
                for arm in 0..3 {
                    let turn = std::f32::consts::FRAC_PI_3 * arm as f32 + age * 3.0;
                    let way = vec2(turn.cos(), turn.sin()) * (3.0 + 2.0 * b) * (1.0 - done * 0.5);
                    painter.line_segment([at - way, at + way], stroke);
                }
            }
            _ => {
                let stem = on + vec2(0.0, HEIGHT - 4.0 + 2.0 * (f * 11.0).sin());
                let ink = faded(colors[if done < 0.6 { 1 } else { 2 }]);
                painter.line_segment([before, stem], Stroke::new(1.5, ink));
                before = stem;
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let way = vec2(a, side).normalized() * 7.0 * (age / 0.16).min(1.0);
                let across = vec2(-way.y, way.x) * 0.35;
                let mid = stem + way * 0.5;
                let leaf = vec![stem, mid + across, stem + way, mid - across];
                let green = faded(colors[if done < 0.6 { (i % 2) as usize } else { 2 }]);
                painter.add(Shape::convex_polygon(leaf, green, Stroke::NONE));
            }
        }
    }
}

/// The smallest convex shape around `points`, in order.
fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let turns_right = |a: Pos2, b: Pos2, c: Pos2| {
        let (ab, ac) = (b - a, c - a);
        ab.x * ac.y - ab.y * ac.x > 0.0
    };
    let mut hull: Vec<Pos2> = Vec::new();
    // One side from left to right, then the other back.
    for _ in 0..2 {
        let start = hull.len();
        for &point in &points {
            while hull.len() > start + 1
                && !turns_right(hull[hull.len() - 2], hull[hull.len() - 1], point)
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
        points.reverse();
    }
    hull
}

/// The corners of the cursor with its left top at `at`.
fn outline(shape: CursorShape, at: Pos2, width: f32) -> [Pos2; 4] {
    let part = |x: f32, y: f32, w: f32, h: f32| {
        [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|(x, y)| pos2(at.x + x, at.y + y))
    };
    match shape {
        CursorShape::Block => part(0.0, 0.0, width, HEIGHT),
        CursorShape::Bar => part(0.0, 0.0, 2.0, HEIGHT),
        CursorShape::Underline => part(0.0, HEIGHT - 3.0, width, 3.0),
        CursorShape::Slanted => [
            at + vec2(2.5, 0.0),
            at + vec2(width + 2.5, 0.0),
            at + vec2(width - 2.5, HEIGHT),
            at + vec2(-2.5, HEIGHT),
        ],
    }
}
