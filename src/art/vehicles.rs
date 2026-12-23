use super::*;
use crate::course::Body;
use std::f64::consts::{FRAC_PI_2, PI};

const PAINT: [Color; 8] = [
    0xfe5136, 0xffbd22, 0x20c7ce, 0xfff5d5, 0x6d8ffe, 0xfa6489, 0x91d93b, 0x3793e9,
];
const TIRE: Color = 0x202037;
const HUB: Color = 0xd7e2df;
const GLASS: Color = 0x284766;
const GLINT: Color = 0x7ad2e4;

impl Canvas<'_> {
    pub(super) fn vehicle(&mut self, b: Body, y: f64, speed: f64) {
        let dir = speed.signum();
        let pose = Pose::new().yaw(if dir > 0. { 0. } else { PI });
        let rail = b.len > 5.;
        let truck = !rail && b.len > 2.;
        let cars = if rail { 4 } else { 1 };
        let w = b.len / cars as f64;
        for i in 0..cars {
            let x = b.x + dir * (b.len * 0.5 - (i as f64 + 0.5) * w);
            let at = self.project(x, y, 0.);
            let half = w * 0.5 * SPAN + 8.;
            let h = if rail || truck { 59. } else { 42. };
            // The sun projects a roof up to 21 units beyond the body on
            // the right. Keep its penumbra until it exits the left edge.
            if at.0 + half < -24.
                || at.0 - half > self.width()
                || at.1 + 30. < 0.
                || at.1 - h > self.height
            {
                continue;
            }
            let right = dir > 0.;
            let bounds = Rect(-half, -h, half * 2., h + 26.);
            if rail {
                let nose = i == 0;
                self.figure(at, Asset::Train { nose, right }, bounds, |m| {
                    express(m, pose, nose)
                });
            } else {
                let color = PAINT[b.paint as usize % PAINT.len()];
                let trim = (b.paint >> 11) % 4;
                let asset = Asset::Car {
                    van: truck,
                    right,
                    color,
                    trim,
                };
                self.figure(at, asset, bounds, |m| {
                    chassis(m, pose, w, color);
                    if truck {
                        van(m, pose, color, trim)
                    } else {
                        compact(m, pose, color, trim)
                    }
                });
            }
        }
    }
}

fn chassis(m: &mut Model, p: Pose, width: f64, c: Color) {
    let end = width / 2.;
    m.solid(
        p.at(0., 0., 0.17),
        (width - 0.04, 0.755, 0.155),
        0.047,
        TIRE,
    );
    m.solid(p.at(0., 0., 0.292), (width, 0.776, 0.235), 0.067, c);
    m.solid(
        p.at(end - 0.014, 0., 0.207),
        (0.052, 0.665, 0.064),
        0.02,
        HUB,
    );
    m.solid(
        p.at(end - 0.005, 0., 0.297),
        (0.026, 0.248, 0.081),
        0.015,
        TIRE,
    );
    m.solid(
        p.at(-end + 0.002, 0., 0.269),
        (0.022, 0.158, 0.074),
        0.012,
        CREAM,
    );
    for side in [-1., 1.] {
        m.solid(
            p.at(end - 0.027, side * 0.247, 0.345),
            (0.092, 0.165, 0.111),
            0.03,
            0xffffc7,
        );
        m.solid(
            p.at(-end + 0.032, side * 0.265, 0.335),
            (0.088, 0.154, 0.123),
            0.025,
            0xff212e,
        );
        for position in [-1., 1.] {
            let axle = p
                .at((end - 0.29) * position, side * 0.351, 0.143)
                .tilt(-side * FRAC_PI_2);
            m.cylinder(axle, 0.148, 0.13, TIRE);
            m.cylinder(axle.at(0., 0., 0.068), 0.077, 0.012, HUB);
            m.cylinder(axle.at(0., 0., 0.078), 0.036, 0.015, 0x66778b);
        }
    }
}

fn pale(paint: Color) -> bool {
    matches!(paint, 0xfff5d5 | 0xffbd22 | 0x91d93b | 0x20c7ce)
}

fn compact(m: &mut Model, p: Pose, c: Color, style: u32) {
    let cab = p.at(-0.065, 0., 0.402);
    let roof = if style == 3 { 0.77 } else { 0.65 };
    m.taper(
        cab.at(0., 0., 0.134),
        (0.987, 0.707, 0.288),
        (roof, 0.62),
        0.054,
        GLASS,
    );
    m.solid(
        cab.at(-0.018, 0., 0.286),
        (roof + 0.014, 0.654, 0.077),
        0.047,
        c,
    );
    // Wraparound glass slopes toward the roof. Its highlight is parallel
    // to the windscreen, with visible paint pillars on both sides.
    let rake = ((0.987 - roof) * 0.5f64 / 0.272).atan();
    let glass = cab.at(0.455, 0., 0.066).roll(-rake);
    m.solid(glass, (0.024, 0.583, 0.061), 0.008, GLINT);
    for side in [-1., 1.] {
        let window = cab.at(-0.037, side * 0.338, 0.119).tilt(side * 0.16);
        m.solid(window, (0.077, 0.044, 0.268), 0.014, c);
        m.solid(window.at(0.297, 0., 0.055), (0.092, 0.094, 0.069), 0.014, c);
        m.solid(
            p.at(0.003, side * 0.389, 0.337),
            (0.103, 0.023, 0.025),
            0.008,
            HUB,
        );
    }
    if c == PAINT[1] {
        m.solid(cab.at(0., 0., 0.363), (0.283, 0.227, 0.093), 0.026, INK);
        m.solid(
            cab.at(0., 0., 0.411),
            (0.212, 0.158, 0.024),
            0.014,
            0xffec86,
        );
        for i in -2..=2 {
            for side in [-1., 1.] {
                m.solid(
                    p.at(i as f64 * 0.155, side * 0.388, 0.31),
                    (0.08, 0.018, 0.082),
                    0.007,
                    INK,
                )
            }
        }
    } else if style == 1 {
        let ink = if pale(c) { INK } else { CREAM };
        for stripe in [-0.121, 0.121] {
            m.solid(
                cab.at(-0.018, stripe, 0.325),
                (roof - 0.04, 0.09, 0.012),
                0.007,
                ink,
            );
            m.solid(p.at(0.536, stripe, 0.41), (0.235, 0.09, 0.013), 0.007, ink)
        }
    } else if style == 2 {
        m.solid(
            cab.at(-0.04, 0., 0.326),
            (0.439, 0.455, 0.019),
            0.034,
            GLASS,
        );
        m.solid(
            cab.at(0.085, 0., 0.337),
            (0.058, 0.415, 0.009),
            0.012,
            GLINT,
        );
    }
}

fn van(m: &mut Model, p: Pose, c: Color, style: u32) {
    let cab = p.at(0.915, 0., 0.);
    m.taper(
        cab.at(0., 0., 0.569),
        (0.683, 0.726, 0.35),
        (0.554, 0.67),
        0.045,
        GLASS,
    );
    m.solid(cab.at(-0.015, 0., 0.751), (0.623, 0.747, 0.095), 0.055, c);
    m.solid(
        cab.at(0.319, 0., 0.552).roll(-0.21),
        (0.019, 0.6, 0.083),
        0.006,
        GLINT,
    );
    for side in [-1., 1.] {
        m.solid(
            cab.at(-0.17, side * 0.347, 0.567),
            (0.123, 0.054, 0.335),
            0.014,
            c,
        );
        m.solid(
            cab.at(0.225, side * 0.391, 0.559),
            (0.076, 0.105, 0.106),
            0.016,
            INK,
        );
    }
    let deck = p.at(-0.389, 0., 0.38);
    let body = [0xfff0c9, 0xffeedc, 0xa0dbe3, 0xa1b6d7][style as usize];
    // Keep the livery legible against all four pale cargo bodies.
    let mark = if pale(c) { 0x176381 } else { shade(c, 0.67) };
    m.solid(deck.at(0., 0., 0.298), (1.792, 0.797, 0.643), 0.04, body);
    for side in [-1., 1.] {
        m.solid(
            deck.at(0., side * 0.4, 0.238),
            (1.73, 0.018, 0.117),
            0.006,
            mark,
        );
        m.solid(
            deck.at(-0.902, side * 0.179, 0.294),
            (0.024, 0.028, 0.497),
            0.008,
            0x9cafb8,
        );
    }
    for bar in [-0.682, -0.54, 0.54, 0.682] {
        m.solid(
            deck.at(bar, 0., 0.622),
            (0.036, 0.689, 0.013),
            0.003,
            shade(body, 0.82),
        );
    }
    let emblem = deck.at(0.081, 0., 0.624);
    m.solid(emblem, (0.364, 0.392, 0.013), 0.028, mark);
    m.solid(
        emblem.at(0., 0., 0.008),
        (0.072, 0.384, 0.014),
        0.006,
        CREAM,
    );
    for v in [-0.086, 0.086] {
        m.solid(emblem.at(-0.325, v, 0.), (0.192, 0.064, 0.013), 0.011, mark)
    }
}

fn express(m: &mut Model, p: Pose, nose: bool) {
    m.solid(p.at(0., 0., 0.139), (2.988, 0.78, 0.27), 0.064, TIRE);
    m.solid(p.at(0., 0., 0.396), (2.95, 0.899, 0.36), 0.06, RED);
    m.solid(p.at(0., 0., 0.678), (2.92, 0.888, 0.39), 0.055, CREAM);
    m.solid(p.at(0., 0., 0.874), (2.91, 0.89, 0.103), 0.072, 0xffe4c6);
    for side in [-1., 1.] {
        for j in 0..6 {
            m.solid(
                p.at(-1.167 + 0.46 * j as f64, side * 0.44, 0.665),
                (0.366, 0.039, 0.25),
                0.017,
                GLASS,
            );
        }
        m.solid(
            p.at(0., side * 0.451, 0.342),
            (2.77, 0.025, 0.05),
            0.012,
            GOLD,
        );
    }
    m.solid(
        p.at(-0.185, 0., 0.956),
        (1.612, 0.566, 0.155),
        0.039,
        0x8fabb7,
    );
    for vent in [-0.76, -0.628, -0.495, 0.139, 0.27, 0.402] {
        m.solid(
            p.at(vent, 0., 1.034),
            (0.066, 0.423, 0.021),
            0.009,
            0x455d6f,
        )
    }
    if nose {
        m.taper(
            p.at(1.231, 0., 0.757),
            (0.492, 0.807, 0.431),
            (0.349, 0.697),
            0.047,
            GLASS,
        );
        m.solid(p.at(1.26, 0., 0.979), (0.076, 0.6, 0.02), 0.009, GLINT);
        for side in [-1., 1.] {
            m.solid(
                p.at(1.46, side * 0.285, 0.421),
                (0.077, 0.194, 0.133),
                0.03,
                0xffef9b,
            );
        }
    }
}
