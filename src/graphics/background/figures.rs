//! The drawings that can be behind the board. Lengths are in units of the design space, of which about
//! 1200 fit in the height of the window, and angles are in turns. Between them, the drawings have the colours
//! of all seven gems, though each has only two.

use super::{
    Backdrop,
    linework::{Drawing, Ink, View, polar},
};
use bevy::{
    math::{Affine3A, EulerRot},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

/// The drawing of a backdrop and how to look at it.
pub fn figure(backdrop: Backdrop) -> (Drawing, View) {
    match backdrop {
        Backdrop::Dial => dial(),
        Backdrop::Astrolabe => astrolabe(),
        Backdrop::Quadrature => quadrature(),
        Backdrop::Armillary => armillary(),
        Backdrop::Rose => rose(),
        Backdrop::Shaft => shaft(),
        Backdrop::Nautilus => nautilus(),
        Backdrop::Corona => corona(),
        Backdrop::Guilloche => guilloche(),
    }
}

const fn ink(width: f32, light: f32, tint: f32, spin: i32) -> Ink {
    Ink {
        width,
        light,
        tint,
        spin,
    }
}

/// Points along a curve, for `t` from 0 to 1.
fn curve(steps: usize, at: impl Fn(f32) -> Vec3) -> Vec<Vec3> {
    (0..=steps).map(|i| at(i as f32 / steps as f32)).collect()
}

/// An arc about the middle, between two angles.
fn arc(radius: f32, from: f32, to: f32) -> Vec<Vec3> {
    let steps = ((to - from).abs() * radius.sqrt() * 8.0).ceil().max(4.0);
    curve(steps as usize, |t| polar(radius, from + (to - from) * t))
}

fn polygon(corners: usize, radius: f32, turn: f32) -> Vec<Vec3> {
    star(corners, 1, radius, turn)
}

/// A polygon that skips `step` corners at a time. `corners` and `step` have no common divisor.
fn star(corners: usize, step: usize, radius: f32, turn: f32) -> Vec<Vec3> {
    (0..corners)
        .map(|i| polar(radius, turn + (i * step) as f32 / corners as f32))
        .collect()
}

/// A number from 0 to 1 that looks random.
fn scatter(i: usize) -> f32 {
    (i as f32 * 0.618_034 + 0.37 * (i as f32 * 12.99).sin()).rem_euclid(1.0)
}

fn lift(z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::Z * z)
}

impl Drawing {
    fn ring(&mut self, ink: Ink, radius: f32) {
        let mut points = arc(radius, 0.0, 1.0);
        points.pop();
        self.closed(ink, &points);
    }

    /// Short lines across a ring.
    fn ticks(&mut self, ink: Ink, n: usize, from: f32, to: f32) {
        self.around(n, |d, _| {
            d.open(ink, &[polar(from, 0.0), polar(to, 0.0)]);
        });
    }

    /// Lines of many lengths, which fade as they go out.
    fn rays(&mut self, ink: Ink, n: usize, from: f32, to: f32) {
        self.around(n, |d, i| {
            let end = from + (to - from) * (0.25 + 0.75 * scatter(i));
            let start = from * (1.0 + 0.12 * scatter(i + 57));
            let ray = curve(12, |t| polar(start + (end - start) * t, 0.0));
            d.fading(ink, &ray, |t| (t / 0.2).min(1.0) * (1.0 - t));
        });
    }

    /// A small body in a ring of its own.
    fn planet(&mut self, ink: Ink, radius: f32, turn: f32, size: f32) {
        let at = polar(radius, turn);
        let fine = Ink { width: 1.4, ..ink };
        self.disc(ink, at, size * 0.45);
        self.placed(Affine3A::from_translation(at), |d| d.ring(fine, size));
    }
}

/// Nothing but circles and squares, flat, for the main menu. Each turns the other way than those next to it.
fn dial() -> (Drawing, View) {
    let mut d = Drawing::default();
    // How far the corners of a square are that has a circle of this radius inside.
    let around = |radius: f32| radius * 2.0_f32.sqrt();

    // Nothing in the middle, which is behind the menu.
    d.ring(ink(2.6, 0.6, 1.0, 20), 318.0);
    d.ticks(ink(1.4, 0.45, 1.0, 20), 60, 318.0, 330.0);
    d.closed(ink(2.0, 0.55, 0.0, -16), &polygon(4, around(330.0), 0.0));
    d.ring(ink(3.0, 0.65, 0.0, 14), 468.0);
    d.around(12, |d, _| {
        d.planet(ink(0.0, 0.8, 0.0, 14), 468.0, 0.0, 13.0);
    });

    // Two squares that turn against each other.
    for (turn, tint, spin) in [(0.0, 1.0, -12), (0.125, 0.0, 12)] {
        d.closed(ink(2.0, 0.6, tint, spin), &polygon(4, around(482.0), turn));
        d.around(4, |d, _| {
            let corner = polar(around(482.0), turn);
            d.diamond(ink(0.0, 0.9, 1.0, spin), corner, 11.0);
        });
    }
    d.ring(ink(1.4, 0.5, 1.0, 10), 694.0);
    d.ring(ink(3.0, 0.65, 1.0, 10), 708.0);

    // Small circles and squares in turn.
    d.around(16, |d, i| {
        let paint = |light, tint| ink(1.7, light, tint, -9);
        d.placed(Affine3A::from_translation(polar(764.0, 0.0)), |d| {
            if i % 2 == 0 {
                d.closed(paint(0.6, 0.0), &polygon(4, 40.0, 0.0));
                d.diamond(paint(0.8, 1.0), Vec3::ZERO, 9.0);
            } else {
                d.ring(paint(0.6, 0.0), 28.0);
                d.disc(paint(0.8, 0.0), Vec3::ZERO, 6.0);
            }
        });
    });
    d.ring(ink(3.4, 0.7, 0.0, 8), 820.0);
    d.ticks(ink(1.5, 0.5, 0.0, 8), 96, 820.0, 836.0);

    // Large ones, which reach the corners of the window.
    for (turn, tint, spin) in [(0.0, 0.0, -7), (0.125, 1.0, 7)] {
        d.closed(ink(2.2, 0.6, tint, spin), &polygon(4, around(840.0), turn));
        d.closed(
            ink(1.4, 0.35, tint, spin),
            &polygon(4, around(840.0) - 40.0, turn),
        );
        d.around(4, |d, _| {
            d.planet(ink(0.0, 0.8, 1.0, spin), around(840.0) - 90.0, turn, 17.0);
        });
    }
    // Farther away, and so a little out of focus.
    d.placed(lift(-260.0), |d| {
        d.ring(ink(3.4, 0.5, 1.0, -5), 1390.0);
        d.ring(ink(1.6, 0.4, 1.0, -5), 1440.0);
        d.closed(ink(2.6, 0.4, 0.0, 5), &polygon(4, around(1440.0), 0.0));
    });

    let view = View {
        roll: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        zoom: 1.0,
        eye: 1700.0,
        focus: 1.0,
        blur: 50.0,
        light: 0.42,
        // Blue and white.
        colors: ["#4878bc", "#8c939e"],
        edge_blur: 34.0,
        landscape: Vec2::ZERO,
        portrait: Vec2::ZERO,
    };
    (d, view)
}

fn astrolabe() -> (Drawing, View) {
    let mut d = Drawing::default();
    // A cut gem in the middle, seen from above.
    let core = ink(2.2, 0.9, 1.0, -20);
    d.placed(lift(40.0), |d| {
        d.closed(core, &polygon(8, 34.0, 1.0 / 16.0));
        d.closed(core, &star(8, 3, 78.0, 0.0));
        d.closed(core, &polygon(8, 78.0, 0.0));
        d.ring(ink(1.2, 0.5, 1.0, -20), 92.0);
    });
    for turn in [0.0, 1.0 / 12.0, 2.0 / 12.0] {
        d.closed(ink(1.6, 0.6, 1.0, 14), &polygon(4, 138.0, turn));
    }
    d.ring(ink(1.4, 0.5, 1.0, 14), 146.0);

    // Two strands that cross twice between the middle and the tip.
    let petal = ink(2.4, 0.85, 0.0, -10);
    d.around(16, |d, i| {
        let length = if i % 2 == 0 { 455.0 } else { 400.0 };
        for side in [-1.0, 1.0] {
            let strand = curve(30, |t| {
                let sway = (TAU * t.powf(1.25)).sin() * (0.012 + 0.024 * (1.0 - t));
                polar(152.0 + (length - 152.0) * t, side * sway)
            });
            d.fading(petal, &strand, |t| 0.35 + 0.65 * t);
        }
        d.diamond(ink(0.0, 1.0, 1.0, -10), polar(length + 8.0, 0.0), 9.0);
        let between = polar(212.0, 1.0 / 32.0);
        d.disc(ink(0.0, 0.9, 1.0, -10), between, 3.5);
        d.placed(Affine3A::from_translation(between), |d| {
            d.ring(ink(1.2, 0.6, 1.0, -10), 9.0);
        });
    });
    d.rays(ink(1.1, 0.35, 1.0, 14), 96, 150.0, 470.0);

    // Hanging arches, with a fan where they meet.
    let arch = ink(1.6, 0.6, 0.0, 10);
    d.around(8, |d, _| {
        for inset in [0.0, 13.0] {
            let hanging = curve(20, |t| {
                let drop = 74.0 * (PI * t).sin().max(0.0).powf(0.6);
                polar(520.0 - inset - drop, t / 8.0)
            });
            d.open(arch, &hanging);
        }
        for spread in [-0.018, -0.008, 0.008, 0.018] {
            d.open(arch, &[polar(462.0, 0.0), polar(520.0, spread)]);
        }
        d.open(arch, &[polar(430.0, 0.0), polar(520.0, 0.0)]);
    });
    d.ring(ink(1.4, 0.7, 0.0, 10), 520.0);
    d.ring(ink(3.6, 0.8, 0.0, 10), 548.0);
    d.around(72, |d, i| {
        let (radius, size) = (534.0, if i % 3 == 0 { 6.0 } else { 2.5 });
        d.diamond(ink(0.0, 0.8, 1.0, 10), polar(radius, 0.0), size);
    });

    // A net of waves between the rings.
    d.around(24, |d, _| {
        for side in [-1.0, 1.0] {
            let wave = curve(18, |t| {
                polar(
                    548.0 + 192.0 * t,
                    side * (1.0 - (PI * t * 2.0).cos()) / 96.0,
                )
            });
            d.open(ink(1.3, 0.45, 0.0, -8), &wave);
        }
    });
    d.ring(ink(4.0, 0.85, 0.0, 8), 740.0);
    d.ring(ink(1.4, 0.6, 0.0, 8), 752.0);

    // The points of the star, one inside the other.
    d.around(8, |d, i| {
        let is_long = i % 2 == 0;
        let tip = if is_long { 1010.0 } else { 900.0 };
        for (inset, light) in [(0.0, 0.7), (46.0, 0.35)] {
            let foot = 1.0 / 16.0 - inset / 5000.0;
            let point = [
                polar(752.0, -foot),
                polar(tip - inset, 0.0),
                polar(752.0, foot),
            ];
            d.open(ink(1.8, light, 0.0, 8), &point);
        }
        d.open(
            ink(1.5, 0.6, 0.0, 8),
            &[polar(560.0, 0.0), polar(tip - 70.0, 0.0)],
        );
        d.diamond(ink(0.0, 1.0, 1.0, 8), polar(tip - 100.0, 0.0), 13.0);
        d.planet(ink(0.0, 1.0, 0.0, 8), 746.0, 0.0, 16.0);
    });
    d.rays(ink(1.4, 0.4, 1.0, -6), 80, 760.0, 2400.0);
    // Another band around all of it, which reaches the corners of the window.
    d.ring(ink(3.4, 0.6, 1.0, -7), 1130.0);
    d.ring(ink(1.4, 0.45, 1.0, -7), 1150.0);
    d.ring(ink(1.4, 0.45, 1.0, -7), 1400.0);
    d.around(32, |d, i| {
        for side in [-1.0, 1.0] {
            let wave = curve(18, |t| {
                polar(1150.0 + 250.0 * t, side * (1.0 - (TAU * t).cos()) / 128.0)
            });
            d.open(ink(1.5, 0.4, 0.0, -7), &wave);
        }
        let size = if i % 4 == 0 { 15.0 } else { 7.0 };
        d.diamond(ink(0.0, 0.7, 1.0, -7), polar(1140.0, 0.0), size);
    });

    // Bodies that go their own way.
    d.placed(lift(30.0), |d| {
        d.planet(ink(0.0, 0.9, 1.0, 22), 640.0, 0.62, 24.0);
        d.planet(ink(0.0, 0.9, 1.0, -18), 548.0, 0.12, 20.0);
        d.planet(ink(0.0, 0.9, 1.0, -16), 860.0, 0.81, 30.0);
        d.planet(ink(0.0, 0.9, 1.0, 20), 470.0, 0.35, 16.0);
    });
    let view = View {
        roll: 12.0,
        pitch: -30.0,
        yaw: -12.0,
        zoom: 1.2,
        eye: 1700.0,
        focus: 0.98,
        blur: 62.0,
        light: 0.5,
        // Green and yellow.
        colors: ["#36986e", "#b8983e"],
        edge_blur: 0.0,
        landscape: Vec2::new(-120.0, 20.0),
        portrait: Vec2::new(0.0, 420.0),
    };
    (d, view)
}

fn quadrature() -> (Drawing, View) {
    let mut d = Drawing::default();
    // Each square touches the sides of the one around it, which makes the arms of a spiral.
    const SQUARES: usize = 22;
    const STEP: f32 = 0.028;
    let shrink = 1.0 / ((STEP * TAU).sin() + (STEP * TAU).cos());
    for (spin, way, light) in [(10, 1.0, 0.8), (-8, -1.0, 0.38)] {
        for i in 0..SQUARES {
            let radius = 900.0 * shrink.powi(i as i32);
            let turn = way * STEP * i as f32;
            let depth = -260.0 * (1.0 - radius / 900.0);
            let is_strong = i % 4 == 0;
            let width = if is_strong { 3.2 } else { 1.7 };
            // The strong ones stand out from their own spiral.
            let tint = if is_strong == (way > 0.0) { 1.0 } else { 0.0 };
            d.placed(lift(depth), |d| {
                d.closed(ink(width, light, tint, spin), &polygon(4, radius, turn));
                if is_strong && way > 0.0 {
                    d.around(4, |d, _| {
                        d.diamond(ink(0.0, 1.0, tint, spin), polar(radius, turn), 11.0);
                    });
                }
            });
        }
    }
    d.placed(lift(-250.0), |d| {
        d.diamond(ink(0.0, 0.9, 0.0, -24), Vec3::ZERO, 16.0);
        d.closed(ink(1.8, 0.8, 0.0, -24), &polygon(4, 34.0, 0.0));
    });

    // A frame around it, with a scale along its sides.
    let frame = ink(1.6, 0.55, 1.0, -6);
    for (radius, width) in [(1010.0, 1.6), (1046.0, 3.4)] {
        d.closed(Ink { width, ..frame }, &polygon(4, radius, 0.125));
    }
    let side = 1010.0 / 2.0_f32.sqrt();
    d.around(4, |d, _| {
        for i in 0..=40 {
            let x = side * (i as f32 / 20.0 - 1.0);
            let length = if i % 5 == 0 { 25.0 } else { 12.0 };
            d.open(
                frame,
                &[Vec3::new(x, side, 0.0), Vec3::new(x, side + length, 0.0)],
            );
        }
        // Smaller ones turn in the corners, joined to it by long diagonals.
        let corner = polar(1240.0, 0.125);
        d.open(frame, &[polar(1046.0, 0.125), polar(1120.0, 0.125)]);
        d.placed(lift(60.0) * Affine3A::from_translation(corner), |d| {
            for i in 0..7 {
                let radius = 120.0 * 0.8_f32.powi(i);
                let square = polygon(4, radius, 0.125 + 0.035 * i as f32);
                d.closed(ink(1.8, 0.6, 1.0, -6), &square);
            }
        });
        // Steps that lead away.
        for i in 0..6 {
            let (y, half) = (side + 70.0 + 46.0 * i as f32, 330.0 - 55.0 * i as f32);
            let light = 0.6 - 0.07 * i as f32;
            let step = [Vec3::new(-half, y, 0.0), Vec3::new(half, y, 0.0)];
            d.open(ink(1.8, light, 0.0, -6), &step);
            for end in step {
                d.diamond(ink(0.0, light, 1.0, -6), end, 6.0);
            }
        }
    });
    // Wide squares that reach the corners of the window.
    for (i, radius) in [1500.0, 1560.0, 1900.0, 2150.0].into_iter().enumerate() {
        for turn in [0.0, 0.125] {
            let width = if i == 1 { 3.2 } else { 1.7 };
            d.closed(
                ink(width, 0.4, 8.0 * turn, if i % 2 == 0 { 5 } else { -5 }),
                &polygon(4, radius, turn),
            );
        }
    }
    d.rays(ink(1.2, 0.3, 0.0, 8), 64, 640.0, 2400.0);

    let view = View {
        roll: 20.0,
        pitch: -22.0,
        yaw: 16.0,
        zoom: 1.3,
        eye: 1700.0,
        focus: 0.92,
        blur: 58.0,
        light: 0.5,
        // Magenta and orange.
        colors: ["#9a4cb4", "#c07438"],
        edge_blur: 0.0,
        landscape: Vec2::new(-150.0, 20.0),
        portrait: Vec2::new(0.0, 380.0),
    };
    (d, view)
}

fn armillary() -> (Drawing, View) {
    let mut d = Drawing::default();
    const RADIUS: f32 = 560.0;
    let tilted = |x: f32, y: f32| {
        Affine3A::from_quat(Quat::from_euler(EulerRot::ZXY, y * TAU, x * TAU, 0.0))
    };
    // The meridians, which meet at the poles.
    for i in 0..6 {
        let is_strong = i % 3 == 0;
        let (width, light) = if is_strong { (3.2, 0.75) } else { (1.4, 0.45) };
        d.placed(tilted(0.25, i as f32 / 12.0), |d| {
            d.ring(ink(width, light, 0.0, 14), RADIUS);
            if is_strong {
                d.ring(ink(1.3, 0.5, 0.0, 14), RADIUS - 20.0);
            }
        });
    }
    // The parallels.
    for i in [-3, -2, -1, 1, 2, 3] {
        let latitude = i as f32 * TAU / 16.0;
        d.placed(lift(RADIUS * latitude.sin()), |d| {
            d.ring(ink(1.4, 0.45, 0.0, 14), RADIUS * latitude.cos());
        });
    }
    // The band of the sun, like a ladder bent around it.
    d.placed(tilted(0.09, 0.0), |d| {
        for z in [-26.0, 26.0] {
            d.placed(lift(z), |d| d.ring(ink(2.6, 0.8, 1.0, -18), RADIUS + 34.0));
        }
        d.around(72, |d, i| {
            let half = if i % 6 == 0 { 26.0 } else { 9.0 };
            let at = polar(RADIUS + 34.0, 0.0);
            let rung = [at - Vec3::Z * half, at + Vec3::Z * half];
            d.open(ink(1.5, 0.7, 1.0, -18), &rung);
            if i % 6 == 3 {
                d.diamond(ink(0.0, 1.0, 1.0, -18), at, 9.0);
            }
        });
    });
    // The axis.
    let pole = Vec3::Z * (RADIUS + 190.0);
    d.open(ink(1.8, 0.7, 0.0, 14), &[-pole, pole]);
    for end in [-pole, pole] {
        d.disc(ink(0.0, 0.9, 0.0, 14), end, 10.0);
    }

    // A gem in the middle: an octahedron in a cube, each with its own way of turning.
    let gem = 170.0;
    let equator = polygon(4, gem, 0.0);
    d.closed(ink(2.4, 0.95, 1.0, -36), &equator);
    for corner in equator {
        let edge = [Vec3::Z * gem, corner, -Vec3::Z * gem];
        d.open(ink(2.4, 0.95, 1.0, -36), &edge);
    }
    let cube = ink(1.8, 0.65, 0.0, 24);
    for z in [-150.0, 150.0] {
        d.placed(lift(z), |d| d.closed(cube, &polygon(4, 212.0, 0.125)));
    }
    d.around(4, |d, _| {
        let corner = polar(212.0, 0.125);
        d.open(cube, &[corner - Vec3::Z * 150.0, corner + Vec3::Z * 150.0]);
    });

    // The horizon, in a square table.
    d.ring(ink(3.4, 0.7, 0.0, 8), 700.0);
    d.ring(ink(1.4, 0.55, 0.0, 8), 760.0);
    d.ticks(ink(1.3, 0.5, 0.0, 8), 120, 700.0, 716.0);
    d.ticks(ink(1.8, 0.65, 0.0, 8), 24, 700.0, 760.0);
    for (radius, light) in [(1075.0, 0.6), (1110.0, 0.4)] {
        d.closed(ink(2.0, light, 0.0, -6), &polygon(4, radius, 0.125));
        d.closed(ink(1.6, 0.8 * light, 1.0, 6), &polygon(4, radius, 0.0));
    }
    d.around(8, |d, _| {
        d.planet(ink(0.0, 0.9, 1.0, -6), 935.0, 1.0 / 16.0, 20.0);
        d.diamond(ink(0.0, 0.9, 1.0, 6), polar(1040.0, 0.0), 14.0);
        d.open(
            ink(1.4, 0.45, 0.0, 6),
            &[polar(760.0, 0.0), polar(1020.0, 0.0)],
        );
    });
    d.rays(ink(1.3, 0.35, 0.0, -5), 72, 780.0, 2400.0);
    // A dial around the table, in a larger one.
    d.ring(ink(3.0, 0.55, 0.0, -7), 1230.0);
    d.ring(ink(1.4, 0.45, 0.0, -7), 1300.0);
    d.ticks(ink(1.4, 0.4, 0.0, -7), 144, 1230.0, 1250.0);
    d.ticks(ink(1.8, 0.5, 0.0, -7), 36, 1230.0, 1300.0);
    for turn in [0.0, 0.125] {
        d.closed(ink(2.0, 0.4, 1.0, 5), &polygon(4, 1840.0, turn));
    }

    let view = View {
        roll: 0.0,
        pitch: -42.0,
        yaw: 14.0,
        zoom: 1.15,
        eye: 2100.0,
        focus: 1.12,
        blur: 48.0,
        light: 0.42,
        // Blue and yellow.
        colors: ["#4878bc", "#b8983e"],
        edge_blur: 0.0,
        landscape: Vec2::new(-170.0, 0.0),
        portrait: Vec2::new(0.0, 420.0),
    };
    (d, view)
}

/// A pointed arch over the part of a circle between `-half` and `half`, from `foot` to `tip`.
fn lancet(foot: f32, tip: f32, half: f32) -> Vec<Vec3> {
    // The sides are straight for a while, and then bend to meet.
    let side = |t: f32| {
        let bend = ((t - 0.45) / 0.55).max(0.0);
        polar(foot + (tip - foot) * t, half * (1.0 - bend.powf(1.7)))
    };
    let mirrored = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let right = curve(22, |t| side(t));
    let left = right.iter().rev().skip(1).copied().map(mirrored);
    right.iter().copied().chain(left).collect()
}

/// A ring with `lobes` round lobes inside.
fn foil(d: &mut Drawing, ink: Ink, radius: f32, lobes: usize) {
    d.ring(ink, radius);
    let outline = curve(lobes * 12, |t| {
        polar(
            radius * (0.42 + 0.46 * (PI * t * lobes as f32).sin().abs()),
            t,
        )
    });
    d.closed(
        Ink {
            width: 0.7 * ink.width,
            ..ink
        },
        &outline[1..],
    );
}

fn rose() -> (Drawing, View) {
    let mut d = Drawing::default();
    let stone = |light, tint, spin| ink(2.0, light, tint, spin);
    d.placed(lift(40.0), |d| {
        foil(d, ink(2.4, 0.9, 0.0, -20), 96.0, 8);
        d.closed(ink(1.4, 0.7, 1.0, -20), &star(8, 3, 36.0, 0.0));
    });
    d.ring(ink(3.2, 0.8, 1.0, 10), 118.0);

    // Three tiers of arches, twice as many in each, with a smaller arch inside every one.
    let tiers = [
        (12, 118.0, 340.0, 1.0),
        (24, 356.0, 600.0, 0.0),
        (48, 616.0, 820.0, 1.0),
    ];
    for (tier, (n, foot, tip, tint)) in tiers.into_iter().enumerate() {
        let half = 0.5 / n as f32;
        let spin = if tier % 2 == 0 { 10 } else { -10 };
        let height = tip - foot;
        d.around(n, |d, _| {
            d.open(stone(0.8, tint, spin), &lancet(foot, tip, half));
            let inner = lancet(foot + 0.1 * height, tip - 0.14 * height, 0.68 * half);
            d.open(ink(1.3, 0.5, tint, spin), &inner);
            // In the gap above where two of them meet.
            let gap = polar(tip - 0.13 * height, half);
            let size = 0.62 * TAU * half * tip * 0.5;
            d.placed(Affine3A::from_translation(gap), |d| {
                if tier < 2 {
                    foil(d, ink(1.5, 0.65, 1.0 - tint, spin), size, 4);
                } else {
                    d.ring(ink(1.3, 0.5, 1.0 - tint, spin), size);
                }
            });
            d.diamond(
                ink(0.0, 0.85, 1.0 - tint, spin),
                polar(foot + 0.55 * height, 0.0),
                6.0,
            );
        });
        d.ring(ink(1.6, 0.6, tint, spin), tip);
        d.ring(ink(3.4, 0.8, tint, spin), tip + 16.0);
    }
    d.around(96, |d, _| {
        d.disc(ink(0.0, 0.6, 0.0, -8), polar(828.0, 0.0), 2.6);
    });

    // Crossed squares hold it, with smaller windows in the corners.
    let wall = |light| ink(2.0, light, 0.0, -6);
    for (radius, light) in [(1182.0, 0.7), (1222.0, 0.4)] {
        d.closed(wall(light), &polygon(4, radius, 0.0));
        d.closed(wall(light), &polygon(4, radius, 0.125));
    }
    d.around(8, |d, _| {
        let corner = Affine3A::from_translation(polar(985.0, 0.0));
        d.placed(corner, |d| {
            foil(d, wall(0.7), 92.0, 6);
            d.closed(wall(0.5), &star(3, 1, 34.0, 0.0));
        });
        d.open(wall(0.5), &[polar(1077.0, 0.0), polar(1182.0, 0.0)]);
    });
    // The arches go on beyond the wall.
    d.ring(ink(3.4, 0.6, 1.0, 7), 1250.0);
    d.around(48, |d, _| {
        let half = 0.5 / 48.0;
        d.open(ink(2.0, 0.55, 1.0, 7), &lancet(1250.0, 1540.0, half));
        d.open(ink(1.3, 0.35, 0.0, 7), &lancet(1280.0, 1500.0, 0.66 * half));
        d.diamond(ink(0.0, 0.6, 0.0, 7), polar(1410.0, 0.0), 8.0);
    });
    d.ring(ink(3.0, 0.5, 1.0, 7), 1556.0);
    d.rays(ink(1.4, 0.35, 0.0, -6), 96, 850.0, 2400.0);

    let view = View {
        roll: -8.0,
        pitch: 24.0,
        yaw: 16.0,
        zoom: 1.2,
        eye: 1700.0,
        focus: 1.02,
        blur: 62.0,
        light: 0.5,
        // Magenta and red.
        colors: ["#9a4cb4", "#b8404c"],
        edge_blur: 0.0,
        landscape: Vec2::new(-190.0, -40.0),
        portrait: Vec2::new(-80.0, 420.0),
    };
    (d, view)
}

fn shaft() -> (Drawing, View) {
    let mut d = Drawing::default();
    const FLOORS: usize = 8;
    const NEAR: f32 = 420.0;
    const DEEP: f32 = 3600.0;
    const RADIUS: f32 = 640.0;
    let depth = |floor: f32| NEAR - (NEAR + DEEP) * (floor / (FLOORS - 1) as f32).powf(1.35);
    // Rails from the mouth to the bottom.
    d.around(8, |d, i| {
        let rail = curve(40, |t| {
            polar(RADIUS, 0.0) + Vec3::Z * depth(t * (FLOORS - 1) as f32)
        });
        let width = if i % 2 == 0 { 3.0 } else { 1.8 };
        d.fading(ink(width, 0.7, 0.0, 10), &rail, |t| 0.9 - 0.55 * t);
    });
    for floor in 0..FLOORS {
        let along = floor as f32 / (FLOORS - 1) as f32;
        let tint = (floor % 2) as f32;
        let light = 0.85 - 0.5 * along;
        let way = if floor % 2 == 0 { 1 } else { -1 };
        d.placed(lift(depth(floor as f32)), |d| {
            d.closed(ink(3.0, light, tint, 10), &polygon(8, RADIUS, 0.0));
            d.around(8, |d, _| {
                d.diamond(ink(0.0, light, tint, 10), polar(RADIUS, 0.0), 15.0);
            });
            let inner = |width, light: f32| ink(width, 0.7 * light, 1.0 - tint, way * 24);
            match floor % 3 {
                // The mouth is left open.
                _ if floor == 0 => {}
                0 => {
                    d.closed(inner(2.0, light), &star(8, 3, 585.0, 0.0));
                    d.ring(inner(1.4, 0.7 * light), 597.0);
                }
                1 => {
                    for turn in [0.0, 0.125] {
                        d.closed(inner(2.0, light), &polygon(4, 585.0, turn));
                        d.closed(inner(1.3, 0.6 * light), &polygon(4, 540.0, turn));
                    }
                }
                _ => {
                    d.closed(inner(2.0, light), &star(12, 5, 585.0, 0.0));
                    d.ticks(inner(1.4, 0.7 * light), 48, 585.0, 610.0);
                }
            }
        });
    }
    // The ground around the mouth.
    d.placed(lift(120.0), |d| {
        for (radius, light) in [
            (800.0, 0.6),
            (830.0, 0.4),
            (1080.0, 0.5),
            (1110.0, 0.35),
            (1420.0, 0.45),
            (1460.0, 0.3),
        ] {
            d.closed(ink(2.2, light, 1.0, -8), &polygon(8, radius, 0.0));
        }
        d.around(8, |d, _| {
            d.closed(
                ink(1.6, 0.5, 0.0, -8),
                &[
                    polar(830.0, 0.0),
                    polar(945.0, 0.05),
                    polar(1080.0, 0.0),
                    polar(945.0, -0.05),
                ],
            );
            d.diamond(ink(0.0, 0.9, 1.0, -8), polar(945.0, 0.0), 14.0);
            // Struts between the outer rims.
            for turn in [-1.0 / 16.0, 1.0 / 16.0] {
                let middle = 1420.0 * (TAU / 16.0).cos();
                d.open(
                    ink(1.6, 0.4, 1.0, -8),
                    &[polar(1110.0, 0.0), polar(middle, turn)],
                );
            }
            d.diamond(ink(0.0, 0.7, 1.0, -8), polar(1440.0, 0.0), 18.0);
        });
        d.rays(ink(1.6, 0.4, 0.0, 8), 72, 840.0, 2400.0);
    });

    let view = View {
        roll: 0.0,
        pitch: -7.0,
        yaw: 10.0,
        zoom: 1.1,
        eye: 1500.0,
        focus: 0.62,
        blur: 44.0,
        light: 0.42,
        // Green and white.
        colors: ["#36986e", "#8c939e"],
        edge_blur: 0.0,
        landscape: Vec2::new(-90.0, 20.0),
        portrait: Vec2::new(0.0, 380.0),
    };
    (d, view)
}

fn nautilus() -> (Drawing, View) {
    let mut d = Drawing::default();
    d.disc(ink(0.0, 0.9, 1.0, 18), Vec3::ZERO, 12.0);
    d.ring(ink(1.6, 0.6, 1.0, 18), 28.0);
    d.ring(ink(3.2, 0.8, 0.0, 18), 62.0);
    d.ticks(ink(1.5, 0.6, 0.0, 18), 28, 44.0, 56.0);

    // Each chamber is a little larger and farther round than the last.
    const ARMS: usize = 7;
    const CHAMBERS: usize = 11;
    let radius = |along: f32| 68.0 * 1.36_f32.powf(along);
    let turn = |along: f32, across: f32| 0.057 * along + across / ARMS as f32;
    let shell = |along, across| polar(radius(along), turn(along, across));
    d.around(ARMS, |d, _| {
        for (across, width, light) in [(0.0, 3.6, 0.85), (0.055, 1.5, 0.55)] {
            let arm = curve(12 * CHAMBERS, |t| shell(CHAMBERS as f32 * t, across));
            d.open(ink(width, light, 0.0, -8), &arm);
        }
        // Arched ribs meet the next arm a chamber closer to the middle.
        for i in 1..=CHAMBERS {
            let rib = curve(24, |t| {
                let bow = 0.45 * (PI * t).sin();
                shell(i as f32 - t + bow, t)
            });
            d.open(ink(1.8, 0.6, 1.0, -8), &rib);
            if i >= 4 {
                let along = i as f32 - 0.5;
                let r = radius(along);
                d.planet(ink(0.0, 0.9, 1.0, -8), r, turn(along, 0.22), 0.024 * r);
            }
        }
    });

    // Two thin scales turn over the shell.
    for (radius, spin) in [(362.0, 12), (814.0, 6)] {
        d.ring(ink(2.0, 0.55, 0.0, spin), radius);
        d.ticks(ink(1.4, 0.4, 0.0, spin), 112, radius, radius + 12.0);
        d.around(14, |d, _| {
            d.diamond(ink(0.0, 0.9, 1.0, spin), polar(radius, 0.0), 9.0);
        });
    }

    let view = View {
        roll: 15.0,
        pitch: -18.0,
        yaw: 12.0,
        zoom: 1.12,
        eye: 1900.0,
        focus: 1.0,
        blur: 52.0,
        light: 0.48,
        // Blue and green.
        colors: ["#4878bc", "#36986e"],
        edge_blur: 0.0,
        landscape: Vec2::new(-430.0, 30.0),
        portrait: Vec2::new(0.0, 580.0),
    };
    (d, view)
}

fn corona() -> (Drawing, View) {
    let mut d = Drawing::default();
    d.closed(ink(2.2, 0.8, 0.0, -18), &star(12, 5, 108.0, 0.0));
    d.ring(ink(3.6, 0.9, 0.0, -18), 108.0);
    d.ring(ink(1.6, 0.6, 1.0, -18), 122.0);
    d.ticks(ink(1.6, 0.65, 1.0, -18), 96, 128.0, 150.0);
    d.ring(ink(3.0, 0.85, 1.0, -18), 156.0);

    // The long points and the shorter ones between them share a shoulder.
    d.around(16, |d, i| {
        let (length, tint) = if i % 2 == 0 {
            (790.0, 0.0)
        } else {
            (520.0, 1.0)
        };
        let foot = polar(156.0, 0.0);
        let tip = polar(length, 0.0);
        let left = polar(268.0, -1.0 / 32.0);
        let right = polar(268.0, 1.0 / 32.0);
        d.closed(ink(2.8, 0.8, tint, 8), &[foot, left, tip, right]);
        d.open(ink(1.5, 0.65, tint, 8), &[foot, tip]);
        d.open(ink(1.5, 0.55, tint, 8), &[left, polar(360.0, 0.0), right]);
        d.diamond(ink(0.0, 1.0, 1.0 - tint, 8), polar(268.0, 0.0), 13.0);
        d.planet(ink(0.0, 0.9, tint, 8), length + 28.0, 0.0, 14.0);

        // A narrow fan of light in the gap between points.
        for j in -2..=2 {
            let turn = 1.0 / 32.0 + j as f32 * 0.005;
            let end = 980.0 - 240.0 * (j as f32).abs();
            let ray = curve(14, |t| right.lerp(polar(end, turn), t));
            d.fading(ink(1.6, 0.6, 0.0, 8), &ray, |t| 1.0 - t);
        }
    });

    // Broken rings, with a diamond in each break.
    for (radius, spin, n) in [(620.0, -9, 12), (920.0, -6, 24), (1340.0, 5, 32)] {
        let gap = 24.0 / (TAU * radius);
        d.around(n, |d, _| {
            for (r, width) in [(radius, 3.2), (radius + 22.0, 1.6)] {
                let band = arc(r, gap, 1.0 / n as f32 - gap);
                d.open(ink(width, 0.6, 1.0, spin), &band);
            }
            d.diamond(ink(0.0, 0.8, 0.0, spin), polar(radius + 11.0, 0.0), 14.0);
        });
    }
    d.rays(ink(1.8, 0.5, 0.0, 6), 128, 840.0, 2400.0);

    let view = View {
        roll: -8.0,
        pitch: 20.0,
        yaw: -14.0,
        zoom: 1.12,
        eye: 1850.0,
        focus: 1.02,
        blur: 54.0,
        light: 0.45,
        // Yellow and orange.
        colors: ["#b8983e", "#c07438"],
        edge_blur: 0.0,
        landscape: Vec2::new(-430.0, 15.0),
        portrait: Vec2::new(0.0, 430.0),
    };
    (d, view)
}

fn guilloche() -> (Drawing, View) {
    let mut d = Drawing::default();
    foil(&mut d, ink(2.8, 0.8, 1.0, 16), 112.0, 10);
    d.diamond(ink(0.0, 0.9, 0.0, 16), Vec3::ZERO, 18.0);

    // Two ribbons weave over and under one another. Each has a fine line along its inside edge.
    let bands = [
        (228.0, 74.0, 5, -12),
        (470.0, 112.0, 8, 9),
        (788.0, 148.0, 12, -7),
        (1210.0, 200.0, 16, 5),
    ];
    for (radius, swing, waves, spin) in bands {
        for (side, tint) in [(1.0, 0.0), (-1.0, 1.0)] {
            for (inset, width, light) in [(0.0, 3.0, 0.8), (16.0, 1.4, 0.5)] {
                let ribbon = curve(64 * waves, |t| {
                    let angle = TAU * waves as f32 * t;
                    let r = radius + side * swing * angle.cos() - inset;
                    polar(r, t) + Vec3::Z * (side * 24.0 * angle.sin())
                });
                d.closed(ink(width, light, tint, spin), &ribbon[1..]);
            }
        }
        // A small cut stone at the widest part of each loop.
        d.around(2 * waves, |d, i| {
            let tint = (i % 2) as f32;
            let at = polar(radius - 8.0, 0.0);
            d.placed(Affine3A::from_translation(at), |d| {
                let size = swing * 0.4;
                d.closed(ink(1.8, 0.65, tint, spin), &polygon(4, size, 0.0));
                d.diamond(ink(0.0, 0.9, 1.0 - tint, spin), Vec3::ZERO, size * 0.35);
            });
        });

        let rim = radius + swing + 28.0;
        d.ring(ink(2.2, 0.6, 0.0, spin), rim);
        d.around(8 * waves, |d, i| {
            let size = if i % 4 == 0 { 6.0 } else { 2.5 };
            d.disc(ink(0.0, 0.75, 1.0, spin), polar(rim, 0.0), size);
        });
    }

    let view = View {
        roll: 10.0,
        pitch: -24.0,
        yaw: -10.0,
        zoom: 1.18,
        eye: 1750.0,
        focus: 0.96,
        blur: 50.0,
        light: 0.46,
        // Magenta and white.
        colors: ["#9a4cb4", "#8c939e"],
        edge_blur: 0.0,
        landscape: Vec2::new(-380.0, -25.0),
        portrait: Vec2::new(40.0, 390.0),
    };
    (d, view)
}
