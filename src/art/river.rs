use super::*;
use crate::{
    course::{Body, HOP, Kind, Lane, supported},
    game::WaterLanding,
};
use std::f64::consts::{FRAC_PI_2, TAU};

fn lift(kind: Kind, age: u64) -> f64 {
    let (duration, depth) = if kind == Kind::Logs {
        (252, 0.17)
    } else {
        (190, 0.105)
    };
    if age >= duration {
        return 0.;
    }
    // One dip and a smaller rebound, easing to rest before the next landing.
    let t = age as f64 / duration as f64;
    -depth * (TAU * t).sin() * (1. - t)
}

type Landings = [Option<WaterLanding>; 2];

fn displacement(hits: Landings, row: i32, lane: &Lane, b: Body, now: u64) -> Option<(usize, f64)> {
    // A landing travels with its particular log. When both players ride it,
    // the most recent contact drives one shared displacement.
    hits.into_iter()
        .enumerate()
        .filter_map(|(i, hit)| {
            let hit = hit.filter(|h| h.row == row)?;
            let age = now.checked_sub(hit.time)?;
            let x = hit.x + lane.speed * age as f64 / 1000.;
            supported(x, b).then_some((i, age))
        })
        .min_by_key(|&(_, age)| age)
        .map(|(i, age)| (i, lift(lane.kind, age)))
}

pub(super) fn rider_lift(g: &Game, partner: Option<&Game>) -> f64 {
    let hits = [g.water_landing(), partner.and_then(Game::water_landing)];
    if hits.iter().all(Option::is_none) {
        return 0.;
    }
    // Once airborne, blend away the height at takeoff. The springing
    // support can no longer push the rider around mid-hop.
    let (x, row, start) = g.footing();
    let lane = g.course.lane(row);
    let mut offset = 0.;
    lane.visit(start, x, x, |b| {
        if supported(x, b)
            && let Some((_, dy)) = displacement(hits, row, lane, b, start)
        {
            offset = dy;
        }
    });
    offset * (1. - (g.time - start) as f64 / HOP as f64).powi(2)
}

const NEAR_RIM: f64 = 0.088;
const FAR_RIM: f64 = 0.044;

// Offsets from the row centre to the inside of each painted bank.
// Adjacent river rows share the whole channel, with no rim between them.
fn channel(g: &Game, row: i32) -> (f64, f64) {
    let wet = |i| matches!(g.course.lane(i).kind, Kind::Logs | Kind::Stones);
    let near = if wet(row - 1) { 0.5 } else { 0.5 - NEAR_RIM };
    let far = if wet(row + 1) {
        0.5
    } else {
        0.379 - FAR_RIM / 2.
    };
    (near, far)
}

impl Canvas<'_> {
    pub(super) fn shoreline(&mut self, g: &Game, row: i32) {
        let y = row as f64;
        let (near, far) = channel(g, row);
        if far < 0.5 {
            self.stripe(y + 0.434, 0., 0.133, 0x15688b);
            self.stripe(y + far + FAR_RIM / 2., 0., FAR_RIM, 0x64d9d8);
        }
        if near < 0.5 {
            self.stripe(y - near - NEAR_RIM / 2., 0., NEAR_RIM, 0x7eebe0);
        }
    }

    pub(super) fn current(&mut self, g: &Game, row: i32, lane: &Lane) {
        let (near, far) = channel(g, row);
        let y = row as f64;
        let hash = lane.decor ^ (row as u32).wrapping_mul(2654435761);
        // Wrap outside either edge. Leave the half-thickness of the
        // streak plus a small gap for the filtered edge of each bank.
        let span = (self.width() / SPAN + 4.).ceil().max(20.);
        let left = self.center_column(y) - span * 0.5;
        for j in 0..(1.4 * span) as u32 {
            let n = world::scatter(hash, j);
            let x = ((n % (span * 10.) as u32) as f64 * 0.1
                + g.time as f64 * 0.001 * (lane.speed + 0.1)
                - 6.
                - left)
                .rem_euclid(span)
                + left;
            let fraction = (n.rotate_left(10) % 90) as f64 / 90.;
            let v = y - near + 0.05 + fraction * (near + far - 0.1);
            self.tile(
                x,
                v,
                0.,
                0.14 + (n % 5) as f64 / 10.,
                0.06,
                if j % 3 == 0 { 0x66e4de } else { 0x167ba4 },
            );
        }
        if lane.kind == Kind::Logs {
            let columns = self.columns(y, 1.);
            lane.visit(
                g.time,
                *columns.start() as f64,
                *columns.end() as f64,
                |b| {
                    self.wake(b, y, lane.speed, near, far);
                },
            );
        }
    }

    pub(super) fn raft(&mut self, b: Body, row: i32, lane: &Lane, hits: Landings) {
        let y = row as f64;
        let at = self.project(b.x, y, 0.);
        let half = b.len * 0.5 * SPAN + 9.;
        if at.0 + half < -19.
            || at.0 - half > self.width() + 19.
            || at.1 < -21.
            || at.1 > self.height + 38.
        {
            return;
        }
        let (asset, bounds) = if lane.kind == Kind::Stones {
            (
                Asset::Stone((b.paint % 3) as u8),
                Rect(-26., -25., 52., 43.),
            )
        } else {
            // The exact length keeps the cut ends aligned with the landing test.
            let asset = Asset::Log {
                length: b.len.to_bits(),
                grain: b.paint,
            };
            (asset, Rect(-half, -40., half * 2., 74.))
        };
        let (slot, offset) = displacement(hits, row, lane, b, self.time).unwrap_or_default();
        // Each player can displace a different support in the same frame.
        let key = if offset == 0. {
            asset
        } else {
            let key = Asset::WaterLanding(slot);
            self.renderer.figures.remove(&key);
            key
        };
        self.figure(at, key, bounds, |m| match asset {
            Asset::Stone(moss) => stone(m, moss, offset),
            _ => timber(m, b, offset),
        });
    }

    fn wake(&mut self, b: Body, y: f64, speed: f64, near: f64, far: f64) {
        let x = b.x;
        let time = self.time;
        let dir = speed.signum();
        let end = b.len * 0.5;
        for (side, limit) in [(-1., near), (1., far)] {
            let reach = (limit - 0.04).min(0.397);
            for i in 0..3 {
                let t = ((time + 300 * i + (b.paint % 633) as u64) % 900) as f64 / 900.;
                self.tile(
                    x - dir * (end + 0.532 * t),
                    y + side * (0.215 + t * (reach - 0.215)),
                    0.,
                    0.242 - 0.182 * t,
                    0.079 - 0.048 * t,
                    0xaafaf0,
                );
            }
            self.tile(
                x + dir * (end - 0.303),
                y + side * (reach - 0.02),
                0.,
                0.567,
                0.049,
                0x7feeeb,
            );
        }
    }
}

fn stone(m: &mut Model, kind: u8, offset: f64) {
    // Only the visible depth of the base changes. Move the rigid cap,
    // growths and markings together, leaving the waterline in place.
    let p = Pose::new().at(0., 0., offset);
    m.taper(
        p.at(0., 0., 0.06 - offset * 0.5),
        (0.966, 0.905, 0.175 + offset),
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
}

fn timber(m: &mut Model, b: Body, offset: f64) {
    let end = b.len * 0.5;
    let p = Pose::new().at(0., 0., offset);
    let bark = if b.paint & 1 == 0 { 0xb7643c } else { 0xa05035 };
    m.solid(
        p.at(0., 0., 0.062 - offset * 0.5),
        (b.len, 0.739, 0.274 + offset),
        0.091,
        bark,
    );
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
        // The lower parts of the rings disappear under water as the log
        // sinks. Their upper edges follow the same motion as the bark.
        const DIAMETER: f64 = 0.248;
        for (out, height, width, depth, bevel, color) in [
            (0., DIAMETER, 0.599, 0.055, 0.059, 0xffc278),
            (0.03, 0.135, 0.395, 0.012, 0.047, 0xbd6437),
            (0.04, 0.064, 0.245, 0.017, 0.019, 0xffb265),
        ] {
            let submerged = ((height - DIAMETER) * 0.5 - offset).max(0.);
            let cut = p
                .at(side * (end - 0.013), 0., 0.086 + submerged * 0.5)
                .roll(side * FRAC_PI_2)
                .at(0., 0., out);
            m.solid(cut, (height - submerged, width, depth), bevel, color);
        }
    }
}
