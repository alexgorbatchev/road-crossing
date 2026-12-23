use super::*;
use crate::{
    course::Kind,
    game::{Cause, Direction, IMPACT_MS, Mode, Role},
};

const FUR: Color = 0xff7526;
const LIGHT: Color = 0xff983c;
const RUST: Color = 0xc44729;
const PAW: Color = 0x472136;
const BLACK: Color = 0x1c152a;
pub(super) fn uniform(g: &Game) -> (Color, Color, Color) {
    if matches!(g.role, Role::Racer(1) | Role::Rabbit) {
        (GOLD, 0x8b3461, 0xe48320)
    } else {
        (0x32e2d4, 0x147d98, 0x19b9c1)
    }
}

impl Canvas<'_> {
    fn impact(&mut self, (u, v): Point, cause: Cause, t: f64) {
        if t >= 1. {
            return;
        }
        let water = matches!(cause, Cause::Water | Cause::Drift);
        let fade = ((1. - t) * 1.7).min(1.);
        if water {
            // Flatten the wave fronts into the same plane as the river.
            for delay in [0., 0.16] {
                let a = t - delay;
                if a < 0. {
                    continue;
                }
                let front = 5. + 27. * a.sqrt();
                let rear = front - 2.6 * (1. - a);
                // Reverse the inner rim so the whole ring blends once,
                // without seams where translucent segments would meet.
                let mut path = PathBuilder::new();
                for (radius, depth) in [(front, 0.26), (rear, -0.26)] {
                    let rim = PathBuilder::from_circle(0., 0., radius as f32)
                        .unwrap()
                        .transform(Transform::from_row(
                            1.,
                            SLOPE as f32,
                            0.,
                            depth,
                            u as f32,
                            v as f32,
                        ))
                        .unwrap();
                    path.push_path(&rim);
                }
                self.fill_owned(path.finish().unwrap(), 0xdaffff, (228. * fade) as u8);
            }
        }
        for i in 0..19 {
            let theta = i as f64 * 2.40;
            let velocity = 14. + (i * 7 % 29) as f64;
            let duration = 0.71 + (i * 3 % 11) as f64 * 0.029;
            let a = t / duration;
            if a >= 1. {
                continue;
            }
            let r = 2. + velocity * a;
            let arc = a * (1. - a);
            let x = u + theta.cos() * r;
            let y = v + theta.sin() * r * 0.47;
            let size = (1. - a).sqrt() * (3. + (i % 3) as f64);
            match cause {
                Cause::Train => {
                    let puff = (1. - a) * 5. + 23. * arc;
                    let y = y - 15. * a - 32. * arc;
                    let alpha = ((1. - a).sqrt() * 228.) as u8;
                    self.circle(x, y, puff, 0xbf7d59, alpha);
                    self.circle(
                        x - 1.,
                        y - 2.,
                        puff,
                        [0xe2b18a, 0xffdeb1, CREAM][i % 3],
                        alpha,
                    );
                }
                Cause::Water | Cause::Drift => {
                    // Land the spray in the same river row. Project the
                    // horizontal spread along the current before adding lift.
                    let depth = theta.sin() * r * 0.19;
                    let y = v + (x - u) * SLOPE + depth - (83. + velocity) * arc;
                    self.circle(x, y, size, [0x84e8fb, 0x2cb9e2, 0xc2fbff][i % 3], 238);
                    self.circle(x - size * 0.26, y - size * 0.37, size * 0.43, 0xf6ffff, 242);
                }
                Cause::Traffic => {
                    let y = y - (41. + velocity) * arc;
                    let point = |angle: f64, length: f64| {
                        let d = theta + angle + 5. * a;
                        (x + d.cos() * size * length, y + d.sin() * size * length)
                    };
                    let q = std::f64::consts::FRAC_PI_2;
                    self.polygon(
                        &[
                            point(0., 1.3),
                            point(q, 0.56),
                            point(q * 2., 1.3),
                            point(q * 3., 0.56),
                        ],
                        [CREAM, GOLD, RED][i % 3],
                        255,
                    );
                }
            }
        }
    }
    pub(super) fn courier(&mut self, g: &Game, partner: Option<&Game>) {
        let (x, y) = (g.x, g.y);
        // Share narrow stepping stones. Separate silhouettes as feet converge,
        // leaving the actual contact points and collision tests untouched.
        let offset = partner.map_or(0., |other| {
            let amount = (1. - (x - other.x).abs()).max(0.) * (1. - (y - other.y).abs()).max(0.);
            if g.role == Role::Fox {
                -9.6 * amount
            } else {
                9.6 * amount
            }
        });
        let deck = |row: f64| match g.course.lane(row as i32).kind {
            Kind::Logs => 0.25,
            Kind::Stones => 0.21,
            _ => 0.,
        };
        // Project the feet continuously over supports of different heights.
        let floor = deck(y.floor())
            + (deck(y.ceil()) - deck(y.floor())) * y.fract()
            + river::rider_lift(g, partner);
        let mut scale = 1. - 0.13 * g.squash();
        let mut height = g.height() + floor;
        if let Mode::Impact(cause, _) | Mode::Result(cause) = g.mode {
            if g.bloody {
                self.bloody_impact(g, cause);
                return;
            }
            let left = if let Mode::Impact(_, t) = g.mode {
                t
            } else {
                0
            };
            let t = 1. - left as f64 / IMPACT_MS as f64;
            self.impact(self.project(x, y, 0.), cause, t);
            if cause != Cause::Traffic {
                return;
            }
            scale = (1. - t * 6.).max(0.15);
            height = 0.;
        }
        let (u, v) = self.project(x, y, floor);
        let u = u + offset;
        // The soft patch under the feet remains at the landing point.
        // The projected ears, pack and tail move independently of it.
        let patch = tiny_skia::Rect::from_xywh(u as f32 - 10., v as f32 - 5., 20., 11.).unwrap();
        self.fill(
            &PathBuilder::from_oval(patch).unwrap(),
            0x16223f,
            (102. - 130. * g.height()) as u8,
        );
        let (mut u, v) = self.project(x, y, height);
        u += offset;
        if g.bump_until > g.time {
            u += ((g.bump_until - g.time) as f64 / 14.).sin() * 2.
        }
        self.courier_model(g, (u, v), scale).draw(self);
        self.wound(g, (u, v));
        if let Some(progress) = g.stumble_progress()
            && progress < 0.8
        {
            // Short rays keep a side bump readable over traffic with sound off.
            let t = progress / 0.8;
            for angle in [-0.72_f64, 0., 0.72] {
                let (dx, dy) = angle.sin_cos();
                let point = |r| (u + r * dx, v - 21. - r * dy);
                let ray = [point(17. + 11. * t), point(24. + 4. * t)];
                self.line(&ray, 4. * (1. - t * t), INK);
                self.line(&ray, 2.4 * (1. - t * t), GOLD);
            }
        }
    }

    pub(super) fn courier_model(&mut self, g: &Game, at: Point, scale: f64) -> Model {
        let bounds = if g.role == Role::Rabbit {
            Rect(-37., -61., 74., 85.)
        } else {
            Rect(-37., -53., 74., 77.)
        };
        let mut m = Model::for_canvas(self, at, bounds, 4);
        m.compress(scale);
        m.cast(g.height());
        draw_courier(&mut m, g);
        m
    }
}

// Turn about the feet while travelling. The head leads the pack and
// the tail trails it, including the first half-turn away from the camera.
fn turn(g: &Game, t: f64) -> (f64, f64, f64) {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    let yaw = |heading| match heading {
        None => 0.09,
        Some(Direction::Up) => PI,
        Some(Direction::Right) => FRAC_PI_2,
        Some(Direction::Down) => 0.,
        Some(Direction::Left) => -FRAC_PI_2,
    };
    let idle = 0.145 * (t * 1.6).sin();
    let target = yaw(g.started.then_some(g.facing));
    let Some((heading, elapsed)) = g.takeoff() else {
        return (target, if g.started { 0. } else { idle }, 0.);
    };
    let start = yaw(heading);
    let arc = (target - start + PI).rem_euclid(TAU) - PI;
    let duration = 76. + 54. * arc.abs() / PI;
    let ease = |time: f64| {
        let u = (elapsed as f64 / time).min(1.);
        u * u * (3. - 2. * u)
    };
    let body = ease(duration);
    let head = ease(duration * 0.85);
    let tail = ease(duration * 1.19);
    let look = if heading.is_none() {
        idle * (1. - head)
    } else {
        0.
    };
    (
        start + arc * body,
        arc * (head - body) + look,
        arc * (tail - body),
    )
}

fn draw_courier(m: &mut Model, g: &Game) {
    let t = g.time as f64 * 0.001;
    let lift = 2. * g.height();
    // Throw the shoulders back and spread the paws. Peak one third of
    // the way through the recoil, then ease upright through the landing.
    let recoil = g
        .stumble_progress()
        .map_or(0., |u| 6.75 * u * (1. - u).powi(2));
    let (angle, look, trail) = turn(g, t);
    let hips = Pose::new().yaw(angle);
    draw_body(m, hips, g, lift, recoil, look, trail);
}

/// Flat on the back, limbs loose, with nobody home.
pub(super) fn draw_fallen(m: &mut Model, g: &Game, spin: f64) {
    let hips = Pose::new()
        .at(0., 0., 0.12)
        // Across the screen. Along the line of sight it would seem to stand.
        .yaw(std::f64::consts::FRAC_PI_2 * spin.signum() + spin)
        .tilt(-std::f64::consts::FRAC_PI_2 * 0.93)
        .at(0., 0., -0.28);
    draw_figure(m, hips, g, [0.35, 0.2, 0.2, 0.], true);
}

/// A loose ear, seen from the front.
pub(super) fn draw_ear(m: &mut Model, p: Pose, g: &Game) {
    let bunny = g.role == Role::Rabbit;
    let (fur, tip, length) = if bunny {
        (rabbit::FUR, rabbit::SHADE, 0.42)
    } else {
        (FUR, PAW, 0.25)
    };
    m.taper(p, (0.212, 0.14, length), (0.09, 0.08), 0.022, fur);
    m.solid(p.at(0., 0., length * 0.45), (0.11, 0.1, 0.08), 0.02, tip);
    m.solid(p.at(0., 0., -length * 0.5), (0.19, 0.13, 0.06), 0.02, STUMP);
}

const STUMP: Color = 0xc20f30;
const GAUZE: Color = 0xfff6e6;

/// Gauze around the head, soaked through over the missing ear.
fn bandage(m: &mut Model, head: Pose, bunny: bool) {
    let (w, d, top) = if bunny {
        (0.565, 0.465, 0.12)
    } else {
        (0.592, 0.468, 0.105)
    };
    m.solid(head.at(0., 0., top).roll(-0.09), (w, d, 0.085), 0.03, GAUZE);
    m.solid(
        head.at(0.19, 0.05, top + 0.075).roll(0.12),
        (0.2, 0.18, 0.07),
        0.03,
        GAUZE,
    );
    m.solid(
        head.at(0.2, 0.03, top + 0.11),
        (0.115, 0.115, 0.03),
        0.014,
        STUMP,
    );
    m.solid(head.at(0.2, -d * 0.5, top), (0.1, 0.02, 0.06), 0.008, STUMP);
}

pub(super) fn draw_body(
    m: &mut Model,
    hips: Pose,
    g: &Game,
    lift: f64,
    recoil: f64,
    look: f64,
    trail: f64,
) {
    draw_figure(m, hips, g, [lift, recoil, look, trail], false);
}

fn draw_figure(
    m: &mut Model,
    hips: Pose,
    g: &Game,
    [lift, recoil, look, trail]: [f64; 4],
    dead: bool,
) {
    let bunny = g.role == Role::Rabbit;
    let (fur, belly, paw) = if bunny {
        (rabbit::FUR, rabbit::SHADE, rabbit::PAW)
    } else {
        (FUR, RUST, PAW)
    };
    let time = g.time;
    let (scarf, pack, trim) = uniform(g);
    let t = time as f64 * 0.001;
    let breath = (t * 3.9).sin();
    let body = hips
        .at(0., 0., 0.19)
        .tilt(0.21 * lift - 0.64 * recoil)
        .roll(0.19 * recoil);
    let spine = body.at(0., 0., 0.135 + 0.012 * breath);
    // Tucked legs and opposite arm swing keep the paws clear of the pack.
    for side in [-1., 1.] {
        let leg = hips
            .at(side * 0.104, 0., 0.18)
            .tilt(side * lift * 0.83 - 0.52 * recoil);
        m.solid(leg.at(0., 0., -0.045), (0.137, 0.15, 0.17), 0.025, belly);
        m.solid(
            leg.at(0., -0.042, -0.115),
            (0.158, if bunny { 0.285 } else { 0.22 }, 0.132),
            0.035,
            paw,
        );
        let arm = spine
            .at(side * 0.19, 0., 0.063)
            .tilt(-side * lift * 0.87 - 0.24)
            .roll(-side * (0.15 + 0.45 * lift + 0.81 * recoil));
        m.solid(arm.at(0., 0., -0.057), (0.102, 0.14, 0.176), 0.025, fur);
        m.solid(arm.at(0., 0., -0.143), (0.109, 0.14, 0.088), 0.022, paw);
    }
    m.taper(spine, (0.36, 0.31, 0.32), (0.3, 0.28), 0.043, belly);
    m.solid(spine.at(0., -0.146, 0.), (0.224, 0.054, 0.25), 0.02, CREAM);

    if g.wounds > 1 {
        // Just the bandaged stump.
        let stump = hips.at(0., 0.17, 0.19);
        m.solid(stump, (0.15, 0.1, 0.14), 0.03, GAUZE);
        m.solid(stump.at(0., 0.055, 0.), (0.085, 0.03, 0.085), 0.012, STUMP);
    } else if bunny {
        rabbit::tail(m, hips.at(0., 0.19, 0.155).tilt(-1.51 + 0.24 * lift));
    } else {
        // Three tapered sections share a pivot. The light tip moves independently.
        let wag = (t * 4.4).sin();
        let tail = hips
            .at(0.048, 0.09, 0.18)
            .yaw(-0.86 + 0.3 * wag + trail - 0.48 * recoil)
            .tilt(-1.42 + lift * 0.35 - 0.33 * recoil);
        draw_tail(m, tail, wag);
    }

    if g.wounds < 3 {
        m.solid(
            spine.at(0., 0.181, 0.008),
            (0.301, 0.16, 0.297),
            0.04,
            0x17455d,
        );
        m.solid(
            spine.at(0., 0.212, 0.032),
            (0.276, 0.148, 0.227),
            0.024,
            pack,
        );
        m.solid(
            spine.at(0., 0.237, 0.093),
            (0.299, 0.14, 0.102),
            0.017,
            scarf,
        );
        m.solid(
            spine.at(0., 0.313, 0.047),
            (0.073, 0.021, 0.075),
            0.01,
            GOLD,
        );
    } else {
        // A strip of gauze where the straps were.
        m.solid(
            spine.at(0., 0.02, 0.01).roll(0.42),
            (0.37, 0.31, 0.07),
            0.02,
            GAUZE,
        );
        m.solid(spine.at(0.05, 0.17, 0.03), (0.1, 0.03, 0.08), 0.01, STUMP);
    }
    let collar = spine.at(0., 0., 0.129);
    m.solid(collar, (0.46, 0.396, 0.112), 0.035, scarf);
    m.solid(
        collar
            .at(-0.2, 0.05, 0.)
            .roll(0.53 + 0.46 * lift)
            .at(0., 0., -0.09),
        (0.112, 0.113, 0.238),
        0.017,
        trim,
    );

    let head = collar
        .at(0., -0.035, 0.232)
        .yaw(look)
        .tilt(-0.24 + 0.19 * lift);
    draw_head(m, head, g, lift, recoil, dead);
    if g.wounds > 0 {
        bandage(m, head, bunny);
    }
}

pub(super) fn draw_tail(m: &mut Model, tail: Pose, wag: f64) {
    m.taper(
        tail.at(0., 0., 0.126),
        (0.119, 0.118, 0.26),
        (0.19, 0.2),
        0.04,
        RUST,
    );
    let tuft = tail.at(0., 0., 0.203).tilt(0.62 + 0.18 * wag);
    m.taper(
        tuft.at(0., 0., 0.115),
        (0.184, 0.19, 0.275),
        (0.218, 0.201),
        0.049,
        FUR,
    );
    m.taper(
        tuft.at(0., 0., 0.315).tilt(0.18),
        (0.221, 0.20, 0.172),
        (0.105, 0.11),
        0.034,
        CREAM,
    );
}

pub(super) fn draw_head(
    m: &mut Model,
    head: Pose,
    g: &Game,
    lift: f64,
    recoil: f64,
    severed: bool,
) {
    if g.role == Role::Rabbit {
        rabbit::head(m, head, g, lift, recoil, severed);
        return;
    }
    let time = g.time;
    m.taper(head, (0.614, 0.479, 0.376), (0.557, 0.445), 0.069, FUR);
    m.solid(
        head.at(0., -0.054, -0.113),
        (0.657, 0.399, 0.15),
        0.049,
        CREAM,
    );
    for side in [-1., 1.] {
        let torn = side > 0. && g.wounds > 0;
        let turn = if (time + 120 * (side > 0.) as u64) % 3900 < 180 {
            0.22
        } else {
            0.
        };
        let ear = head
            .at(side * 0.19, 0.088, 0.127)
            .roll(side * (0.15 + turn + 0.34 * recoil));
        if !torn {
            m.taper(
                ear.at(0., 0., 0.105),
                (0.212, 0.153, 0.232),
                (0.087, 0.086),
                0.022,
                PAW,
            );
            m.taper(
                ear.at(0., -0.038, 0.081),
                (0.193, 0.14, 0.177),
                (0.069, 0.078),
                0.02,
                FUR,
            );
            m.taper(
                ear.at(0., -0.085, 0.083),
                (0.127, 0.066, 0.133),
                (0.05, 0.027),
                0.011,
                0xffae89,
            );
        }
        m.solid(
            head.at(side * 0.24, -0.178, -0.049).roll(-side * 0.18),
            (0.201, 0.14, 0.107),
            0.03,
            CREAM,
        );
        let eye = head.at(side * 0.151, -0.236, 0.016);
        if severed {
            if side > 0. {
                for angle in [-0.76, 0.76] {
                    m.solid(eye.roll(angle), (0.035, 0.047, 0.15), 0.009, BLACK);
                }
            } else {
                m.solid(eye, (0.128, 0.051, 0.125), 0.041, 0x580822);
                m.solid(eye.at(0., -0.02, 0.), (0.088, 0.043, 0.078), 0.025, BLACK);
                m.solid(
                    eye.at(-0.016, -0.026, -0.096),
                    (0.042, 0.035, 0.135),
                    0.009,
                    0xde0734,
                );
            }
            continue;
        }
        let closed = recoil > 0.55 || (time % 2980 > 2875 && lift == 0.);
        m.solid(
            eye,
            (0.088, 0.042, if closed { 0.017 } else { 0.112 }),
            0.017,
            BLACK,
        );
        if !closed {
            m.solid(
                eye.at(-0.012, -0.024, 0.023),
                (0.032, 0.01, 0.037),
                0.004,
                0xffffff,
            );
        }
        m.solid(
            head.at(side * 0.15, -0.213, 0.105).roll(0.16 * side),
            (0.094, 0.049, 0.026),
            0.01,
            LIGHT,
        );
    }
    m.solid(
        head.at(0., -0.264, -0.082),
        (0.232, 0.17, 0.148),
        0.049,
        CREAM,
    );
    m.solid(
        head.at(0., -0.332, -0.028),
        (0.115, 0.092, 0.077),
        0.023,
        BLACK,
    );
}
