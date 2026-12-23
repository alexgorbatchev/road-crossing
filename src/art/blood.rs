//! Optional loss choreography. Sample each trajectory from the collision
//! clock so a skipped frame never changes where a drop or a bone lands.
mod pieces;
mod river;
use super::*;
use crate::game::{BLOODY_MS, Cause, Mode};
use std::f64::consts::{PI, TAU};

const WINE: Color = 0x79052a;
const RED: Color = 0xdd082d;
const SCARLET: Color = 0xff292e;
const GLEAM: Color = 0xff9380;

#[derive(Clone, Copy)]
struct Hit {
    at: Point,
    cause: Cause,
    age: f64,
    burst: f64,
    direction: f64,
}

impl Hit {
    fn new(c: &Canvas, g: &Game, cause: Cause) -> Self {
        let left = if let Mode::Impact(_, left) = g.mode {
            left
        } else {
            0
        };
        let age = BLOODY_MS.saturating_sub(left) as f64 * 0.001;
        Self {
            at: c.project(g.x, g.y, 0.),
            cause,
            age,
            burst: age - cause.burst_ms() as f64 * 0.001,
            direction: g.impact_speed.signum(),
        }
    }
    fn water(self) -> bool {
        matches!(self.cause, Cause::Water | Cause::Drift)
    }
    fn center(self) -> Point {
        let shift = match self.cause {
            Cause::Drift => -19. * (self.age / 0.34).min(1.),
            Cause::Train => 18. * (self.age / 0.28).min(1.),
            _ => 0.,
        } * self.direction;
        (self.at.0 + shift, self.at.1 + shift * SLOPE)
    }
    fn origin(self) -> Point {
        let (x, y) = self.center();
        let height = match self.cause {
            Cause::Water => 42.,
            Cause::Drift => 11.,
            Cause::Train => 16.,
            Cause::Traffic => 9.,
        };
        (x, y - height)
    }
}

impl Canvas<'_> {
    // Dynamic decals belong below wheels, trains and rafts.
    // Keep these out of the stationary terrain cache.
    pub(super) fn spill(&mut self, g: &Game, cause: Cause) {
        let hit = Hit::new(self, g, cause);
        if hit.water() {
            self.whirlpool(hit);
        }
        if hit.burst <= 0. {
            return;
        }
        let (u, v) = hit.center();
        let spread = (hit.burst / 0.42).min(1.).sqrt();
        let radius = match cause {
            Cause::Traffic => 35.,
            Cause::Train => 54.,
            _ => 29.,
        } * spread;
        let depth = if hit.water() { 9. } else { 13. } * spread;
        let offset = |dx: f64, dy: f64| (u + dx, v + dx * SLOPE + dy);
        for (scale, color) in [(1., WINE), (0.9, RED), (0.68, SCARLET)] {
            let pts: [Point; 48] = std::array::from_fn(|i| {
                let theta = TAU * i as f64 / 48.;
                let f = scale * (0.89 + 0.17 * (theta * 5.).cos() + 0.12 * (theta * 11.).sin());
                offset(radius * f * theta.cos(), depth * f * theta.sin())
            });
            self.polygon(&pts, color, if hit.water() { 184 } else { 255 });
        }
        let length = (g.impact_speed * SPAN * hit.burst).clamp(-94., 94.);
        // Shorter skids would bunch up into a comb.
        if !hit.water() && length.abs() > 30. {
            // Tyres stay in their lane, even if they met the fox at the kerb.
            let lane = self.project(g.x, f64::from(g.fallen_row()), 0.);
            let (du, dv) = (lane.0 - hit.at.0, lane.1 - hit.at.1);
            let offset = |dx: f64, dy: f64| {
                let (x, y) = offset(dx, dy);
                (x + du, y + dv)
            };
            for side in [-1., 1.] {
                for i in 0..7 {
                    let dx = length * i as f64 / 7.;
                    let dy = side * 6.;
                    let end = dx + length * 0.104;
                    self.polygon(
                        &[
                            offset(dx, dy),
                            offset(end, dy),
                            offset(end, dy + 2.7),
                            offset(dx, dy + 2.7),
                        ],
                        WINE,
                        221,
                    );
                }
            }
        }
        for (x, y) in [(-0.63, -0.1), (0.08, 0.36), (0.31, -0.48)] {
            self.line(
                &[
                    offset(x * radius, y * depth),
                    offset((x + 0.17) * radius, y * depth),
                ],
                1.2 * spread,
                GLEAM,
            );
        }
        self.remains(g, hit, true);
    }

    pub(super) fn bloody_impact(&mut self, g: &Game, cause: Cause) {
        let hit = Hit::new(self, g, cause);
        // Pull the action out of busy traffic without zooming or moving
        // the ground. The HUD is composed after the entire scene.
        let shade = (hit.age / 0.10).min(1.) * ((1.2 - hit.age) / 0.2).clamp(0., 1.);
        if shade > 0. && !self.crowded {
            self.dim(0., self.height, (shade * 81.) as u8);
        }
        if hit.water() {
            self.river_attack(g, hit);
        } else if hit.burst < 0. {
            let scale = 0.15 + 0.85 * (-hit.burst * 1000. / cause.burst_ms() as f64);
            self.courier_model(g, hit.at, scale).draw(self);
        }
        if hit.burst >= 0. {
            self.spray(hit);
            self.remains(g, hit, false);
        }
    }

    fn spray(&mut self, hit: Hit) {
        let (u, v) = hit.origin();
        for i in 0..64 {
            let hash = world::scatter(816, i);
            let delay = (hash % 13) as f64 * 0.008;
            let duration = 0.32 + ((hash >> 4) % 43) as f64 * 0.011;
            let t = (hit.burst - delay) / duration;
            if !(0.0..1.).contains(&t) {
                continue;
            }
            let theta = i as f64 * 2.39996;
            let speed = 13. + ((hash >> 11) % 58) as f64;
            let height = 13. + ((hash >> 18) % 68) as f64;
            let (dx, dy) = match hit.cause {
                Cause::Train => (
                    hit.direction * (1.9 * speed - 27.) + 42. * theta.cos(),
                    38. * theta.sin(),
                ),
                Cause::Traffic => (
                    speed * theta.cos() + hit.direction * 21.,
                    speed * 0.72 * theta.sin(),
                ),
                Cause::Water => (speed * theta.cos(), speed * 0.58 * theta.sin()),
                Cause::Drift => (
                    speed * theta.cos() - hit.direction * 25.,
                    speed * 0.45 * theta.sin(),
                ),
            };
            let path = |p: f64| {
                let x = dx * p * (1.42 - 0.42 * p);
                let y = dy * p + SLOPE * x + (hit.center().1 - v) * p - height * 4. * p * (1. - p);
                (u + x, v + y)
            };
            let start = path((t - (if i % 5 == 0 { 0.18 } else { 0.083 }) * (1. - t)).max(0.));
            let end = path(t);
            let r = (0.83 + (hash >> 26) as f64 * 0.052) * (1. - t * t).sqrt();
            let gold = hit.cause == Cause::Train && i % 5 == 0;
            let (edge, fill) = if gold {
                (0xff8220, 0xffea8f)
            } else if i % 3 == 0 {
                (WINE, RED)
            } else {
                (0xac0929, SCARLET)
            };
            let angle = (end.1 - start.1).atan2(end.0 - start.0);
            let (nx, ny) = angle.sin_cos();
            for (size, ink, dy) in [(r, edge, 0.), (0.81 * r, fill, -0.21 * r)] {
                let x = end.0;
                let y = end.1 + dy;
                self.polygon(
                    &[
                        start,
                        (x - nx * size, y + ny * size),
                        (x + nx * size, y - ny * size),
                    ],
                    ink,
                    255,
                );
                self.circle(x, y, size, ink, 255);
            }
            if r > 1.25 {
                self.circle(
                    end.0 - r * 0.26,
                    end.1 - r * 0.52,
                    r * 0.29,
                    if gold { CREAM } else { GLEAM },
                    247,
                );
            }
        }
    }
}
