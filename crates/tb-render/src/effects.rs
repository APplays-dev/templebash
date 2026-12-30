//! What Fire, Ice and Forest leave on the cursor's path (BH-term-18, BR-term-19). Every particle is
//! a function of the clock and a fixed seed.

use std::f32::consts::{FRAC_PI_3, PI};
use std::time::Duration;

use tb_core::color::Rgb;
use tb_core::settings::CursorEffect;

/// The most particles alive at once.
pub const CAP: usize = 200;
/// How wide a cell is for its height, near enough to measure a path.
const ASPECT: f32 = 0.5;
/// How long flames and frost take to reach the end of the path, in seconds at speed 1.
const RUN: f32 = 0.08;
/// And how long a vine takes to grow there.
const GROW: f32 = 0.12;
/// The most particles of the main kind for one move in a run of fast ones.
const BUSY: usize = 3;

/// A point in columns and rows of the view.
pub type Point = (f32, f32);
/// A distance in cell heights, to the right and down.
type Offset = (f32, f32);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Flame,
    Ember,
    Rime,
    Frost,
    Crystal,
    Vine,
    Leaf,
}

/// Times are in seconds at speed 1.
#[derive(Debug, Clone, Copy)]
pub struct Particle {
    kind: Kind,
    born: Duration,
    delay: f32,
    life: f32,
    /// The point of the path it belongs to, and where it is from there.
    at: Point,
    off: Offset,
    /// The other end of a line.
    to: Point,
    to_off: Offset,
    /// Cell heights per second.
    vel: Offset,
    size: f32,
    angle: f32,
    tone: f32,
}

/// Sizes are in cell heights.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// A soft round light.
    Glow { radius: f32 },
    /// A soft flame, pointed upwards, its core as hot as `heat` from 0 to 1.
    Flame { half: Offset, heat: f32 },
    /// A star of six arms.
    Crystal { radius: f32, angle: f32 },
    /// Half its length and half its width, turned by `angle`.
    Leaf { half: Offset, angle: f32 },
    /// A line with round ends to `to` and `off` from there.
    Line { to: Point, off: Offset, thick: f32 },
}

/// One particle as it looks now.
#[derive(Debug, Clone, Copy)]
pub struct Dot {
    pub at: Point,
    pub off: Offset,
    pub shape: Shape,
    pub color: Rgb,
    pub alpha: f32,
}

/// SplitMix64.
#[derive(Debug, Default)]
pub struct Rng(u64);

impl Rng {
    /// From 0 up to 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.next()
    }
}

fn lerp(from: Point, to: Point, f: f32) -> Point {
    (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f)
}

/// One move of the cursor, from the middle of a cell to the middle of another.
struct Path {
    from: Point,
    to: Point,
    /// In cell heights.
    length: f32,
    /// The direction of travel, one cell height long.
    along: Offset,
    born: Duration,
    /// Another move came just before.
    busy: bool,
}

impl Path {
    /// How many to make, `per` for each cell height of the path.
    fn count(&self, per: f32, least: usize, most: usize) -> usize {
        let most = if self.busy { BUSY.max(least) } else { most };
        ((self.length * per).ceil() as usize).clamp(least, most)
    }

    fn side(&self) -> Offset {
        (-self.along.1, self.along.0)
    }

    fn particle(&self, kind: Kind, f: f32) -> Particle {
        let at = lerp(self.from, self.to, f);
        Particle {
            kind,
            born: self.born,
            delay: f * RUN,
            life: 0.5,
            at,
            off: (0.0, 0.0),
            to: at,
            to_off: (0.0, 0.0),
            vel: (0.0, 0.0),
            size: 0.1,
            angle: 0.0,
            tone: 0.0,
        }
    }
}

/// Adds what `effect` leaves on a move, and drops the oldest over [`CAP`].
pub fn emit(
    effect: CursorEffect,
    particles: &mut Vec<Particle>,
    rng: &mut Rng,
    (from, to): (Point, Point),
    born: Duration,
    busy: bool,
) {
    let (dx, dy) = ((to.0 - from.0) * ASPECT, to.1 - from.1);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return;
    }
    let path = Path {
        from,
        to,
        length,
        along: (dx / length, dy / length),
        born,
        busy,
    };
    match effect {
        CursorEffect::None | CursorEffect::Sweep => {}
        CursorEffect::Fire => fire(&path, particles, rng),
        CursorEffect::Ice => ice(&path, particles, rng),
        CursorEffect::Forest => forest(&path, particles, rng),
    }
    let over = particles.len().saturating_sub(CAP);
    particles.drain(..over);
}

fn fire(path: &Path, out: &mut Vec<Particle>, rng: &mut Rng) {
    let flames = path.count(3.8, 2, 44);
    for i in 0..flames {
        let f = (i as f32 + rng.next()) / flames as f32;
        // A few tall ones among the small, so that the edge is ragged.
        let tall = if rng.next() < 0.2 { 1.35 } else { 1.0 };
        out.push(Particle {
            life: rng.range(0.32, 0.62),
            off: (rng.range(-0.22, 0.22), rng.range(-0.05, 0.32)),
            vel: (rng.range(-0.3, 0.3), rng.range(-1.9, -0.5)),
            size: rng.range(0.22, 0.42) * tall,
            tone: rng.next(),
            ..path.particle(Kind::Flame, f)
        });
    }
    let embers = if path.length > 1.0 {
        flames / 5 + 1
    } else {
        usize::from(rng.next() < 0.3)
    };
    for _ in 0..embers {
        let f = rng.next();
        out.push(Particle {
            life: rng.range(0.42, 0.64),
            off: (0.0, rng.range(-0.2, 0.2)),
            vel: (rng.range(-1.4, 1.4), rng.range(-2.6, -1.2)),
            size: rng.range(0.07, 0.11),
            ..path.particle(Kind::Ember, f)
        });
    }
}

fn ice(path: &Path, out: &mut Vec<Particle>, rng: &mut Rng) {
    let side = path.side();
    let across = |by: f32| (side.0 * by, side.1 * by);
    // A jagged edge of frost on both sides of the path.
    if path.length > 1.0 && !path.busy {
        let pieces = ((path.length / 0.4).ceil() as usize).clamp(2, 24);
        for sign in [-1.0, 1.0] {
            let mut off = across(sign * 0.45);
            for i in 0..pieces {
                let f = i as f32 / pieces as f32;
                let next = across(sign * rng.range(0.34, 0.56));
                out.push(Particle {
                    life: rng.range(0.46, 0.62),
                    off,
                    to: lerp(path.from, path.to, (i + 1) as f32 / pieces as f32),
                    to_off: next,
                    size: 0.025,
                    ..path.particle(Kind::Rime, f)
                });
                off = next;
            }
        }
    }
    let frost = path.count(2.4, 1, 34);
    for i in 0..frost {
        let f = (i as f32 + rng.next()) / frost as f32;
        let sign = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let size = rng.range(0.09, 0.24);
        out.push(Particle {
            life: rng.range(0.46, 0.66),
            off: across(sign * rng.range(0.34, 0.62)),
            size,
            angle: rng.range(0.0, FRAC_PI_3),
            tone: rng.next(),
            ..path.particle(Kind::Frost, f)
        });
    }
    // Of the crystals that fall, a short move often has none.
    let falling = if path.length > 1.0 {
        frost / 4 + 1
    } else {
        usize::from(rng.next() < 0.5)
    };
    for i in 0..falling {
        let f = (i as f32 + rng.next()) / falling as f32;
        out.push(Particle {
            life: rng.range(0.5, 0.66),
            off: (rng.range(-0.2, 0.2), rng.range(0.0, 0.4)),
            vel: (rng.range(-0.3, 0.3), rng.range(0.2, 0.8)),
            size: rng.range(0.2, 0.3),
            angle: rng.range(0.0, FRAC_PI_3),
            tone: rng.next(),
            ..path.particle(Kind::Crystal, f)
        });
    }
}

fn forest(path: &Path, out: &mut Vec<Particle>, rng: &mut Rng) {
    let side = path.side();
    let phase = rng.range(0.0, 2.0 * PI);
    let wiggle = |f: f32| {
        let by = 0.17 * (path.length * f * 3.4 + phase).sin();
        // The vine hangs below the middle of the line, clear of most letters.
        (side.0 * by, side.1 * by + 0.28)
    };
    let segments = if path.busy {
        2
    } else {
        ((path.length / 0.3).ceil() as usize).clamp(2, 44)
    };
    for i in 0..segments {
        let (f, next) = (i as f32 / segments as f32, (i + 1) as f32 / segments as f32);
        out.push(Particle {
            delay: f * GROW,
            life: 0.6,
            off: wiggle(f),
            to: lerp(path.from, path.to, next),
            to_off: wiggle(next),
            size: 0.065 - 0.025 * f,
            ..path.particle(Kind::Vine, f)
        });
    }
    let leaves = path.count(2.0, 1, 30);
    let heading = path.along.1.atan2(path.along.0);
    for i in 0..leaves {
        let f = (i as f32 + rng.next()) / leaves as f32;
        let turn = if i % 2 == 0 { 1.0 } else { -1.0 };
        let angle = heading + turn * rng.range(0.7, 1.3);
        let size = rng.range(0.2, 0.3);
        let stem = wiggle(f);
        out.push(Particle {
            delay: f * GROW + 0.02,
            life: rng.range(0.5, 0.58),
            off: (stem.0 + size * angle.cos(), stem.1 + size * angle.sin()),
            size,
            angle,
            tone: rng.next(),
            ..path.particle(Kind::Leaf, f)
        });
    }
}

/// How old the particle is in seconds at speed 1, below 0 while it waits to appear, or `None` once
/// it is gone.
pub fn age(particle: &Particle, now: Duration, speed: f32) -> Option<f32> {
    let age = now.saturating_sub(particle.born).as_secs_f32() * speed - particle.delay;
    (age < particle.life).then_some(age)
}

struct Palette {
    flame: [Rgb; 4],
    ember: Rgb,
    ice: [Rgb; 3],
    vine: Rgb,
    leaf: [Rgb; 2],
    withered: Rgb,
}

/// Bright on a dark background.
const ON_DARK: Palette = Palette {
    flame: [
        Rgb::hex(0xffe98a),
        Rgb::hex(0xff9b2f),
        Rgb::hex(0xe8431f),
        Rgb::hex(0x8c1d12),
    ],
    ember: Rgb::hex(0xffc25a),
    ice: [Rgb::hex(0xeefbff), Rgb::hex(0xa9dcff), Rgb::hex(0x5fa8e8)],
    vine: Rgb::hex(0x47994a),
    leaf: [Rgb::hex(0xa4d65e), Rgb::hex(0x4fb446)],
    withered: Rgb::hex(0xa5823a),
};

/// Deep on a light one.
const ON_LIGHT: Palette = Palette {
    flame: [
        Rgb::hex(0xf0a000),
        Rgb::hex(0xe86400),
        Rgb::hex(0xc62c10),
        Rgb::hex(0x7f170a),
    ],
    ember: Rgb::hex(0xd95a00),
    ice: [Rgb::hex(0x3f9ad8), Rgb::hex(0x2876c4), Rgb::hex(0x1b4f9c)],
    vine: Rgb::hex(0x2f6b2a),
    leaf: [Rgb::hex(0x5d9a1c), Rgb::hex(0x2c7a26)],
    withered: Rgb::hex(0x8a6420),
};

fn palette(light: bool) -> &'static Palette {
    if light { &ON_LIGHT } else { &ON_DARK }
}

/// The colour of the sweep, and of its front half where the effect has two.
pub fn sweep_colors(effect: CursorEffect, light: bool, cursor: Rgb) -> (Rgb, Option<Rgb>) {
    let p = palette(light);
    match effect {
        CursorEffect::None | CursorEffect::Sweep => (cursor, None),
        CursorEffect::Fire => (p.flame[2], Some(p.flame[1])),
        CursorEffect::Ice => (p.ice[2], Some(p.ice[1])),
        CursorEffect::Forest => (p.vine, Some(p.leaf[0])),
    }
}

/// How the particle looks at `age`, or `None` before it appears.
pub fn dot(particle: &Particle, age: f32, light: bool) -> Option<Dot> {
    if age < 0.0 {
        return None;
    }
    let p = palette(light);
    let t = (age / particle.life).clamp(0.0, 1.0);
    let moved = |fall: f32| {
        (
            particle.off.0 + particle.vel.0 * age,
            particle.off.1 + particle.vel.1 * age + fall * age * age,
        )
    };
    let size = particle.size;
    let (off, shape, color, alpha) = match particle.kind {
        Kind::Flame => {
            let size = size * (1.0 - 0.45 * t);
            let (right, down) = moved(0.0);
            let flicker = (age * 22.0 + particle.tone * 2.0 * PI).sin();
            (
                (right + 0.05 * flicker, down),
                Shape::Flame {
                    half: (size * 0.62, size * (1.0 + 0.12 * flicker)),
                    heat: (1.0 - t * 1.8).max(0.0),
                },
                ramp(&p.flame, 0.2 + 0.8 * t),
                0.85 * (1.0 - t).powf(0.55),
            )
        }
        Kind::Ember => (
            moved(2.5),
            Shape::Glow {
                radius: size * (1.0 - 0.4 * t),
            },
            p.ember,
            1.0 - t * t,
        ),
        Kind::Rime => (
            particle.off,
            Shape::Line {
                to: particle.to,
                off: particle.to_off,
                thick: size,
            },
            p.ice[1],
            0.75 * (1.0 - t * t),
        ),
        Kind::Frost => (
            particle.off,
            Shape::Crystal {
                radius: size * (0.4 + t * 4.0).min(1.0),
                angle: particle.angle,
            },
            ramp(&p.ice, particle.tone),
            0.9 * (1.0 - t * t),
        ),
        Kind::Crystal => {
            let melted = ((t - 0.45) / 0.55).max(0.0);
            (
                moved(1.8),
                Shape::Crystal {
                    radius: size * (1.0 - 0.7 * melted),
                    angle: particle.angle + age * 3.0,
                },
                ramp(&p.ice, particle.tone * 0.5),
                1.0 - t * t * t,
            )
        }
        Kind::Vine => {
            let dry = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
            (
                particle.off,
                Shape::Line {
                    to: particle.to,
                    off: particle.to_off,
                    thick: size * (1.0 - 0.4 * dry),
                },
                mix(p.vine, p.withered, dry),
                0.9 * (1.0 - dry * dry),
            )
        }
        Kind::Leaf => {
            // Out with a small overshoot, then it dries, turns and drops.
            let out = (age / 0.16).min(1.0) - 1.0;
            let grown = 1.0 + 2.7 * out * out * out + 1.7 * out * out;
            let dry = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
            let green = if particle.tone < 0.5 {
                p.leaf[0]
            } else {
                p.leaf[1]
            };
            (
                (particle.off.0, particle.off.1 + 0.3 * dry * dry),
                Shape::Leaf {
                    half: (
                        size * grown * (1.0 - 0.3 * dry),
                        size * 0.52 * grown * (1.0 - 0.45 * dry),
                    ),
                    angle: particle.angle + 0.8 * dry,
                },
                mix(green, p.withered, dry),
                0.85 * (1.0 - dry * dry),
            )
        }
    };
    (alpha > 0.0).then_some(Dot {
        at: particle.at,
        off,
        shape,
        color,
        alpha,
    })
}

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round();
    Rgb {
        r: channel(from.r, to.r) as u8,
        g: channel(from.g, to.g) as u8,
        b: channel(from.b, to.b) as u8,
    }
}

/// The colour `t` of the way, 0 to 1, along evenly spaced `stops`.
fn ramp(stops: &[Rgb], t: f32) -> Rgb {
    let last = stops.len() - 1;
    let at = t.clamp(0.0, 1.0) * last as f32;
    let i = (at as usize).min(last - 1);
    mix(stops[i], stops[i + 1], at - i as f32)
}

#[cfg(test)]
mod tests {
    //! In the crate, because the redraw time and the particle count do not show in a picture.

    use tb_core::geom::{CellPos, GridSize};
    use tb_core::id::ViewId;
    use tb_core::settings::MIN_CURSOR_SPEED;

    use super::*;
    use crate::cursor::{Animator, Motion, Target};

    #[test]
    fn a_burst_of_moves_stays_under_the_cap_and_comes_to_rest_within_the_time_of_br_term_19() {
        let motion = Motion {
            blink: false,
            glide: true,
            trail: true,
            // The slowest, so the longest.
            speed: MIN_CURSOR_SPEED,
        };
        for effect in [
            CursorEffect::Sweep,
            CursorEffect::Fire,
            CursorEffect::Ice,
            CursorEffect::Forest,
        ] {
            let mut cursors = Animator::default();
            let mut pose = |col, row, at| {
                cursors.begin(effect);
                let target = Target {
                    pos: CellPos::new(col, row),
                    grid: GridSize::new(120, 40),
                    scroll: 0,
                };
                let at = Duration::from_millis(at);
                cursors.pose((Some(ViewId(1)), 0), target, Some(motion), at)
            };
            let mut most = 0;
            for i in 0..300u16 {
                let col = if i % 2 == 0 { 3 } else { 110 };
                let shown = pose(col, i % 40, u64::from(i) * 5);
                most = most.max(shown.particles.len());
            }
            assert!(most <= CAP, "{effect:?}: {most} particles");
            if effect != CursorEffect::Sweep {
                assert!(most > CAP / 2, "{effect:?}: only {most} particles");
            }
            let last = 299 * 5;
            assert!(pose(110, 19, last + 100).next.is_some(), "{effect:?}");
            let rest = pose(110, 19, last + 1500);
            assert_eq!(rest.next, None, "{effect:?} still asks for frames");
            assert!(rest.particles.is_empty(), "{effect:?}");
        }
    }
}
