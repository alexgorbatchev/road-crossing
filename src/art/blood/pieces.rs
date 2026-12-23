use super::*;
use crate::game::pack_throw;

#[derive(Clone, Copy)]
enum Part {
    Head,
    Tail,
    Paw,
    Skull,
    Ribs,
    Bone,
    Eye,
    Pack,
}

fn bone(m: &mut Model, p: Pose) {
    m.solid(p, (0.086, 0.09, 0.45), 0.023, CREAM);
    for end in [-0.22, 0.22] {
        for side in [-0.05, 0.05] {
            m.solid(p.at(side, 0., end), (0.115, 0.137, 0.117), 0.04, CREAM);
        }
    }
}
fn skull(m: &mut Model, p: Pose) {
    m.taper(p, (0.45, 0.39, 0.32), (0.55, 0.42), 0.089, 0xffebb8);
    m.solid(p.at(0., -0.1, 0.058), (0.548, 0.27, 0.25), 0.062, CREAM);
    for side in [-1., 1.] {
        let eye = p.at(side * 0.134, -0.235, 0.046);
        m.solid(
            eye.roll(side * 0.16),
            (0.149, 0.052, 0.139),
            0.038,
            0x320f27,
        );
        m.solid(eye.at(0., 0., -0.102), (0.04, 0.039, 0.081), 0.009, RED);
        m.taper(
            p.at(side * 0.184, 0.102, 0.196).roll(side * 0.25),
            (0.135, 0.131, 0.206),
            (0.036, 0.04),
            0.01,
            CREAM,
        );
    }
    m.solid(
        p.at(0., -0.224, -0.084),
        (0.237, 0.192, 0.136),
        0.035,
        0xffefca,
    );
    m.solid(
        p.at(0., -0.325, -0.072),
        (0.078, 0.044, 0.054),
        0.015,
        0x38142a,
    );
    for i in -2..=2 {
        m.solid(
            p.at(i as f64 * 0.049, -0.286, -0.165),
            (0.037, 0.052, 0.078),
            0.007,
            CREAM,
        );
    }
}
fn ribs(m: &mut Model, p: Pose) {
    m.solid(p.at(0., 0.085, 0.), (0.09, 0.12, 0.67), 0.02, RED);
    for i in -2..=2 {
        m.solid(
            p.at(0., 0.091, i as f64 * 0.12),
            (0.14, 0.14, 0.081),
            0.022,
            CREAM,
        );
    }
    for side in [-1., 1.] {
        for i in 0..3 {
            let r = p.at(0., 0., i as f64 * 0.1 - 0.067);
            let width = 0.163 + i as f64 * 0.025;
            m.solid(
                r.at(side * width * 0.5, 0.081, 0.),
                (width, 0.071, 0.057),
                0.023,
                CREAM,
            );
            m.solid(
                r.at(side * width, 0., 0.),
                (0.056, 0.2, 0.063),
                0.019,
                CREAM,
            );
            m.solid(
                r.at(side * width * 0.67, -0.095, -0.018).roll(-side * 0.28),
                (width * 0.82, 0.055, 0.053),
                0.019,
                CREAM,
            );
        }
    }
    m.solid(
        p.at(0.056, -0.021, 0.037).roll(-0.4),
        (0.17, 0.143, 0.185),
        0.045,
        SCARLET,
    );
}
fn draw_part(m: &mut Model, g: &Game, part: Part, p: Pose) {
    let bunny = g.role == crate::game::Role::Rabbit;
    match part {
        Part::Head => {
            courier::draw_head(m, p, g, 0., 0., true);
            m.cylinder(p.at(0., 0., -0.19), 0.18, 0.097, RED);
            m.cylinder(p.at(0., 0., -0.244), 0.08, 0.078, CREAM);
        }
        Part::Tail => {
            let base = p.at(0., -0.02, -0.26);
            if bunny {
                rabbit::tail(m, p);
            } else {
                courier::draw_tail(m, base, 0.);
            }
            m.cylinder(base, 0.085, 0.06, RED);
        }
        Part::Bone => bone(m, p),
        Part::Skull => skull(m, p),
        Part::Ribs => ribs(m, p),
        Part::Paw => {
            m.solid(
                p,
                (0.192, 0.19, 0.28),
                0.041,
                if bunny { rabbit::FUR } else { 0xff7221 },
            );
            m.solid(
                p.at(0., -0.035, -0.119),
                (0.214, 0.253, 0.168),
                0.039,
                if bunny { rabbit::PAW } else { 0x452139 },
            );
            m.cylinder(p.at(0., 0., 0.144), 0.108, 0.048, RED);
            m.solid(p.at(0., 0., 0.18), (0.074, 0.076, 0.12), 0.018, CREAM);
        }
        Part::Eye => {
            m.solid(p, (0.24, 0.228, 0.24), 0.095, CREAM);
            m.solid(p.at(0., -0.107, 0.), (0.134, 0.078, 0.135), 0.038, 0x231a31);
            m.solid(
                p.at(-0.023, -0.147, 0.027),
                (0.045, 0.022, 0.049),
                0.01,
                0xffffff,
            );
            m.solid(p.at(0., 0.128, 0.), (0.073, 0.112, 0.078), 0.016, RED);
        }
        Part::Pack => {
            let (scarf, pack, _) = courier::uniform(g);
            m.solid(p, (0.31, 0.176, 0.272), 0.026, pack);
            m.solid(p.at(0., -0.03, 0.076), (0.32, 0.17, 0.12), 0.021, scarf);
            m.solid(p.at(0., -0.114, 0.), (0.077, 0.035, 0.085), 0.012, GOLD);
        }
    }
}

impl Canvas<'_> {
    pub(in crate::art) fn lost_part(&mut self, g: &Game, at: Point, spin: f64) {
        let mut m = Model::for_canvas(self, at, Rect(-30., -30., 60., 60.), 3);
        let pose = Pose::new().yaw(0.4).tilt(-0.5).roll(spin);
        match g.wounds {
            1 => courier::draw_ear(&mut m, pose, g),
            2 => draw_part(&mut m, g, Part::Tail, pose),
            _ => draw_part(&mut m, g, Part::Pack, pose),
        }
        m.draw(self);
    }
    pub(super) fn remains(&mut self, g: &Game, hit: Hit, grounded: bool) {
        use Part::*;
        // Separate silhouettes at the apex. The horizontal impulse on the
        // railway is much larger than a bumper's. Turn fragments inward near
        // the edge, where the river would otherwise hide the whole effect.
        let (u, v) = hit.origin();
        let bias = if u < 76. {
            1.
        } else if u > self.width() - 76. {
            -1.
        } else {
            hit.direction
        };
        let train = hit.cause == Cause::Train;
        // The report quotes this distance, so undo the train's extra push.
        let pack = pack_throw(hit.cause, g.impact_speed) * SPAN;
        let pack = if train { pack / 1.34 - 27. } else { pack };
        let main = match hit.cause {
            Cause::Traffic => Head,
            Cause::Water => Tail,
            Cause::Train | Cause::Drift => Skull,
        };
        let pieces = [
            (Bone, -56., -9., 28., 0.55, 1.18),
            (Pack, pack, -7., 35., 0.58, 1.34),
            (if train { Paw } else { Bone }, 28., 43., 31., 0.62, 1.3),
            (
                if hit.water() { Bone } else { Tail },
                -46.,
                21.,
                58.,
                0.69,
                1.34,
            ),
            (
                if hit.cause == Cause::Traffic {
                    Paw
                } else {
                    Ribs
                },
                5.,
                22.,
                41.,
                0.76,
                1.44,
            ),
            (Eye, -9., -8., 87., 0.79, 1.59),
            (main, 50., 16., 76., 0.86, 1.88),
        ];
        for (i, (part, dx, dy, height, duration, size)) in pieces.into_iter().enumerate() {
            // Whatever a side bump already took is not here to fly off.
            if (matches!(part, Tail) && g.wounds > 1) || (matches!(part, Pack) && g.wounds > 2) {
                continue;
            }
            if (hit.burst >= duration) != grounded {
                continue;
            }
            // Identical victims in one lane would line up like wallpaper.
            let (dx, dy) = if self.crowded {
                let n = world::scatter(g.seed as u32, i as u32);
                let (a, b) = (f64::from(n % 101) * 0.01, f64::from(n >> 8 & 127) / 127.);
                (dx * (0.35 + 1.1 * a), dy + 26. * (b - 0.5))
            } else {
                (dx, dy)
            };
            let t = (hit.burst / duration).min(1.);
            let arc = 4. * t * (1. - t);
            let distance = t * (1.44 - 0.44 * t);
            let weight = if train { 1.34 } else { 1. };
            let dx = ((dx * bias + if train { 27. * hit.direction } else { 0. }) * weight)
                .clamp(16. - u, self.width() - 16. - u);
            let fall = hit.center().1 - v + dy + dx * SLOPE;
            let at = (u + distance * dx, v + fall * t - height * arc);
            let spin = (if i % 2 == 0 { 1. } else { -1. }) * bias;
            let water = hit.water();
            let rest = ((hit.burst - duration) / 0.23).clamp(0., 1.);
            let settle = if water { 1. - rest } else { 1. };
            if settle <= 0.02 {
                continue;
            }
            let pos = (
                at.0 + spin * rest * 4.,
                at.1 - (if water { 0. } else { 6. }) * (PI * rest).sin(),
            );
            if t > 0.91 {
                self.circle(pos.0, pos.1 + 3., 5. * settle, WINE, 218);
            }
            // Leave a short wet trail behind the heavier pieces on their way up.
            if t > 0.03 && t < 0.66 && matches!(part, Head | Paw | Tail | Eye | Ribs) {
                let point = |dt: f64| {
                    let p = (t - dt).max(0.);
                    (
                        u + dx * p * (1.44 - 0.44 * p),
                        v + fall * p - height * 4. * p * (1. - p) + dt * 62.,
                    )
                };
                self.line(&[pos, point(0.039), point(0.088)], 3.2 * settle, RED);
                self.circle(point(0.12).0, point(0.12).1, 1.64, SCARLET, 255);
            }
            let scale = (1. + (size - 1.) * arc) * settle;
            let face = matches!(part, Head | Skull | Eye | Ribs);
            let pose = Pose::new()
                .scaled(scale)
                .yaw(if face {
                    0.38 + spin * 1.74 * (t - 0.46)
                } else {
                    spin * PI * t
                })
                .tilt(if face { -0.57 } else { 0.2 - 3. * t })
                .roll(if face {
                    spin * (t - 0.45) * 3.
                } else {
                    spin * (t * TAU + 0.65)
                });
            let extent = if matches!(part, Head) && g.role == crate::game::Role::Rabbit {
                58.
            } else {
                39.
            };
            let mut model = Model::for_canvas(
                self,
                pos,
                Rect(-extent, -extent, 2. * extent, 2. * extent),
                3,
            );
            draw_part(&mut model, g, part, pose);
            model.draw(self);
        }
    }
}
