use super::*;

const LEAVES: [Color; 5] = [0x4bbc7a, 0x27a97b, 0x71c744, 0xffac40, 0x8cce43];

impl Canvas<'_> {
    pub(super) fn meadow(&mut self, row: i32, hash: u32, ground: Color) {
        let y = row as f64;
        for i in -5i32..=13 {
            let n = world::scatter(hash, i as u32);
            let x = i as f64;
            let point = self.project(x, y, 0.);
            if point.0 < -28. || point.0 > 388. {
                continue;
            }
            if !(0..9).contains(&i) {
                self.tile(x, y, 0., 1.025, 1., shade(ground, 0.86))
            } else if n.is_multiple_of(4) {
                self.tile(x, y, 0., 1., 1., shade(ground, 1.034))
            }
            let v = y + (n % 61) as f64 * 0.01 - 0.3;
            let u = x + (n.rotate_left(15) % 67) as f64 * 0.01 - 0.33;
            self.tile(
                u,
                v,
                0.,
                0.092 + (n % 13) as f64 * 0.01,
                0.061,
                shade(ground, 0.88),
            );
            if n.is_multiple_of(7) {
                let flower = [CREAM, GOLD, 0xfffdb3][(n >> 10) as usize % 3];
                let (u, v) = self.project(u, v, 0.);
                self.polygon(
                    &[
                        (u - 1., v),
                        (u + 5., v + 1.2),
                        (u + 7., v - 0.4),
                        (u + 2., v - 1.7),
                    ],
                    0x135445,
                    77,
                );
                self.line(&[(u, v), (u - 0.25, v - 4.5)], 1.45, 0x439451);
                self.circle(u - 0.3, v - 4.8, 2.15, flower, 255);
                self.circle(u + 0.15, v - 5.2, 0.93, 0xffbd44, 255);
            } else if n.is_multiple_of(3) {
                self.tile(u - 0.17, v + 0.095, 0., 0.119, 0.063, shade(ground, 1.09));
                self.tile(u - 0.24, v + 0.02, 0., 0.089, 0.049, shade(ground, 0.83));
            } else if n.is_multiple_of(5) {
                let (u, v) = self.project(u, v, 0.);
                for (x, h) in [(-1.6, 3.6), (0., 4.8), (1.9, 2.8)] {
                    self.polygon(
                        &[
                            (u + x - 1., v),
                            (u + x * 1.35, v - h),
                            (u + x + 1., v + 0.5),
                        ],
                        0x61ae4e,
                        237,
                    )
                }
            }
        }
    }
    pub(super) fn plant(&mut self, x: f64, y: f64, n: u32) {
        let at = self.project(x, y, 0.);
        if at.0 < -51. || at.0 > 384. || at.1 < -18. || at.1 > self.height + 72. {
            return;
        }
        let kind = (n % 5) as u8;
        let c = LEAVES[(n >> 10) as usize % LEAVES.len()];
        let h = match kind {
            0 => 0.45,
            1 => 1.62,
            2 => 1.43,
            _ => 1.23,
        };
        // Keep the head visible behind any blocker on the playable strip.
        let sapling = kind != 0 && (0.0..=8.).contains(&x);
        let scale = if sapling { 0.93 / h } else { 1. };
        self.figure(
            at,
            y,
            Asset::Plant(kind, c, sapling),
            Rect(-25., -65., 50., 82.),
            |m| {
                let p = Pose::new();
                if kind == 0 {
                    boulders(m, p);
                    return;
                }
                m.compress(scale);
                m.taper(
                    p.at(0., 0., 0.26),
                    (0.243, 0.245, 0.548),
                    (0.174, 0.198),
                    0.031,
                    0xa66845,
                );
                m.solid(
                    p.at(0.068, -0.04, 0.204),
                    (0.144, 0.155, 0.107),
                    0.018,
                    0x815037,
                );
                match kind {
                    1 => {
                        m.taper(
                            p.at(0., 0., 0.698),
                            (0.713, 0.683, 0.587),
                            (0.655, 0.627),
                            0.088,
                            c,
                        );
                        m.taper(
                            p.at(0., 0., 1.169),
                            (0.564, 0.538, 0.533),
                            (0.487, 0.449),
                            0.075,
                            shade(c, 1.055),
                        );
                        m.solid(
                            p.at(-0.02, 0., 1.502),
                            (0.311, 0.303, 0.222),
                            0.048,
                            shade(c, 1.166),
                        );
                    }
                    2 => {
                        for (z, w, h, t) in [
                            (0.529, 0.876, 0.436, 0.84),
                            (0.866, 0.72, 0.467, 1.),
                            (1.232, 0.494, 0.479, 1.12),
                        ] {
                            m.taper(
                                p.at(0., 0., z),
                                (w, w, h),
                                (w * 0.424, w * 0.424),
                                0.048,
                                shade(c, t),
                            );
                        }
                    }
                    _ => {
                        m.solid(p.at(0., 0., 0.714), (0.877, 0.814, 0.598), 0.143, c);
                        m.solid(
                            p.at(0.03, 0.026, 1.033),
                            (0.635, 0.587, 0.371),
                            0.102,
                            shade(c, 1.095),
                        );
                        m.solid(
                            p.at(-0.277, -0.247, 0.785),
                            (0.431, 0.417, 0.428),
                            0.071,
                            shade(c, 1.025),
                        );
                        m.solid(
                            p.at(0.241, 0.21, 0.939),
                            (0.336, 0.395, 0.332),
                            0.096,
                            shade(c, 1.04),
                        );
                        if kind == 4 {
                            for (u, v, z) in [
                                (-0.245, -0.465, 0.773),
                                (0.062, -0.424, 0.626),
                                (0.264, -0.307, 0.946),
                                (0.432, 0.042, 0.77),
                            ] {
                                let fruit = p.at(u, v, z);
                                m.solid(fruit, (0.137, 0.125, 0.143), 0.036, 0xff5538);
                                m.solid(
                                    fruit.at(-0.019, 0., 0.079),
                                    (0.068, 0.047, 0.044),
                                    0.009,
                                    0x509544,
                                );
                            }
                        }
                    }
                }
            },
        )
    }
}

fn boulders(m: &mut Model, p: Pose) {
    m.taper(
        p.at(-0.057, 0.051, 0.173),
        (0.76, 0.733, 0.364),
        (0.597, 0.566),
        0.125,
        0x9cb3ac,
    );
    m.taper(
        p.at(-0.071, 0.032, 0.384),
        (0.572, 0.483, 0.159),
        (0.367, 0.357),
        0.08,
        0xc9cfc2,
    );
    m.solid(
        p.at(0.24, -0.234, 0.124),
        (0.313, 0.32, 0.263),
        0.077,
        0xa7bdb9,
    );
    m.solid(
        p.at(-0.204, -0.102, 0.454),
        (0.21, 0.164, 0.04),
        0.031,
        0x92bd62,
    );
    m.solid(
        p.at(-0.105, -0.332, 0.078),
        (0.264, 0.139, 0.161),
        0.05,
        0x86bf50,
    );
}
