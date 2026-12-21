use super::*;
use crate::course::Body;
use std::f64::consts::FRAC_PI_2;

impl Canvas<'_> {
    pub(super) fn raft(&mut self, b: Body, y: f64, speed: f64, time: u64) {
        let x = b.x;
        let at = self.project(x, y, 0.);
        let half = b.len * 0.5 * self.span(y) + 9.;
        if at.0 + half < -19. || at.0 - half > 379. || at.1 < -21. || at.1 > self.height + 38. {
            return;
        }
        if speed == 0. {
            let kind = (b.paint % 3) as u8;
            self.figure(at, y, Asset::Stone(kind), Rect(-26., -25., 52., 43.), |m| {
                let p = Pose::new();
                m.taper(
                    p.at(0., 0., 0.06),
                    (0.966, 0.905, 0.175),
                    (0.898, 0.812),
                    0.178,
                    0x80afba,
                );
                m.solid(p.at(0., 0., 0.161), (0.891, 0.783, 0.113), 0.147, 0xd8dfc9);
                let moss = p.at(-0.253 + 0.188 * kind as f64, 0.147, 0.22);
                m.solid(moss, (0.213, 0.194, 0.038), 0.052, 0x85c96f);
                m.solid(
                    moss.at(0.104, -0.117, 0.),
                    (0.098, 0.078, 0.028),
                    0.017,
                    0x99d954,
                );
                m.solid(
                    p.at(0.211, -0.213, 0.215),
                    (0.148, 0.057, 0.021),
                    0.021,
                    0xacc1b4,
                )
            });
            return;
        }
        let dir = speed.signum();
        let end = b.len * 0.5;
        for side in [-1., 1.] {
            for i in 0..3 {
                let t = ((time + 300 * i + (b.paint % 633) as u64) % 900) as f64 / 900.;
                self.tile(
                    x - dir * (end + 0.532 * t),
                    y + side * (0.215 + t * 0.182),
                    0.,
                    0.242 - 0.182 * t,
                    0.079 - 0.048 * t,
                    0xaafaf0,
                );
            }
            self.tile(
                x + dir * (end - 0.303),
                y + side * 0.377,
                0.,
                0.567,
                0.049,
                0x7feeeb,
            );
        }
        // Reuse the exact cut length. Rounding the key to a standard size
        // would move a log end relative to the simulation's landing test.
        let id = Asset::Log {
            length: b.len.to_bits(),
            grain: b.paint,
        };
        let half = end * 33.5 + 9.;
        self.figure(at, y, id, Rect(-half, -40., half * 2., 74.), |m| {
            timber(m, b)
        });
    }
}

fn timber(m: &mut Model, b: Body) {
    let end = b.len * 0.5;
    let p = Pose::new();
    let bark = if b.paint & 1 == 0 { 0xb7643c } else { 0xa05035 };
    m.solid(p.at(0., 0., 0.062), (b.len, 0.739, 0.274), 0.091, bark);
    m.solid(
        p.at(0., 0., 0.183),
        (b.len - 0.065, 0.559, 0.137),
        0.052,
        0xe59d59,
    );
    m.solid(
        p.at(0., -0.365, 0.083),
        (b.len - 0.208, 0.022, 0.056),
        0.014,
        0x8a4937,
    );
    let knot = p.at((b.paint % 19) as f64 * 0.054 - 0.486, 0.026, 0.251);
    m.solid(knot, (0.25, 0.132, 0.013), 0.046, 0xaf5839);
    m.solid(
        knot.at(0.022, 0., 0.007),
        (0.13, 0.061, 0.012),
        0.019,
        0xffcb7d,
    );
    for side in [-1., 1.] {
        m.solid(
            p.at(side * (end - 0.127), 0., 0.25),
            (0.106, 0.517, 0.023),
            0.01,
            0xffc378,
        );
        m.solid(
            p.at(side * 0.25, side * 0.145, 0.251),
            (b.len * 0.366, 0.037, 0.016),
            0.012,
            0xb9613b,
        );
        let cut = p.at(side * (end - 0.013), 0., 0.086).roll(side * FRAC_PI_2);
        m.solid(cut, (0.248, 0.599, 0.055), 0.059, 0xffc278);
        m.solid(cut.at(0., 0., 0.03), (0.135, 0.395, 0.012), 0.047, 0xbd6437);
        m.solid(cut.at(0., 0., 0.04), (0.064, 0.245, 0.017), 0.019, 0xffb265);
    }
}
