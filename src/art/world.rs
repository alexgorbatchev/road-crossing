use super::*;
use crate::course::{CLEAR, Kind, WARNING};
use crate::game::Mode;
// Decor is stable when the camera moves. Avalanche neighbouring tile IDs
// to avoid diagonal bands of identical trees and flowers.
pub(super) fn scatter(seed: u32, tile: u32) -> u32 {
    let n = seed ^ tile.wrapping_mul(0x9e3779b9);
    let n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n ^ (n >> 15)
}

/// Tile coordinates in the plane of the track. The camera changes the
/// projected span with depth. Use one tangent for both rails and rotate
/// that tangent a quarter turn for the timbers, including their end faces.
struct Track {
    origin: Point,
    along: Point,
    across: Point,
}

impl Track {
    fn new(canvas: &Canvas<'_>, row: f64) -> Self {
        let origin = canvas.project(4., row, 0.);
        let next = canvas.project(5., row, 0.);
        let (dx, dy) = (next.0 - origin.0, next.1 - origin.1);
        // The two sides of the track bed are PITCH apart vertically.
        let depth = PITCH * dx / (dx * dx + dy * dy);
        Self {
            origin,
            along: (dx, dy),
            across: (-dy * depth, dx * depth),
        }
    }

    fn piece(&self, c: &mut Canvas<'_>, (u, v): Point, (w, h): Point, color: Color) {
        let point = |x: f64, y: f64| {
            (
                self.origin.0 + self.along.0 * x + self.across.0 * y,
                self.origin.1 + self.along.1 * x + self.across.1 * y,
            )
        };
        let (l, r, t, b) = (u - w * 0.5, u + w * 0.5, v - h * 0.5, v + h * 0.5);
        c.polygon(
            &[point(l, t), point(r, t), point(r, b), point(l, b)],
            color,
            255,
        );
    }
}

impl Canvas<'_> {
    fn visible_rows(&self, g: &Game) -> (i32, i32) {
        // Android may briefly report a very narrow surface during resize.
        // Keep a neighbour for the shore and verge checks in both directions.
        let first =
            ((self.camera - (self.height * 0.36 + 90.) / PITCH).floor() as i32).max(g.score - 31);
        let last =
            ((self.camera + (self.height * 0.67 + 110.) / PITCH).ceil() as i32).min(g.score + 47);
        (first, last)
    }
    pub(super) fn terrain(&mut self, g: &Game) {
        let (first, last) = self.visible_rows(g);
        for row in first..=last {
            let y = row as f64;
            let lane = g.course.lane(row.max(0));
            let hash = lane.decor ^ (row as u32).wrapping_mul(2654435761);
            let ground = match lane.kind {
                Kind::Road => {
                    if row % 2 == 0 {
                        0x49536c
                    } else {
                        0x414960
                    }
                }
                Kind::Logs | Kind::Stones => {
                    if row % 2 == 0 {
                        0x219fbe
                    } else {
                        0x1794b8
                    }
                }
                Kind::Track => 0x545361,
                _ => [0x90d763, 0x9bda64, 0x87d162, 0x96d861][hash as usize % 4],
            };
            self.tile(4., y, 0., 24., 1.02, ground);
            // Mark the two verges with a change in value. A continuous
            // guide line through grass or water reads as a seam under
            // overhanging trees and stepping stones.
            if lane.kind != Kind::Bank {
                for x in [-4.25, 12.25] {
                    self.tile(x, y, 0., 7.5, 1., shade(ground, 0.82));
                }
            }
            match lane.kind {
                Kind::Bank => self.meadow(row, hash, ground),
                Kind::Road => {
                    for edge in [-1, 1] {
                        let v = y + edge as f64 * 0.475;
                        if g.course.lane(row + edge).kind == Kind::Road {
                            if edge == -1 {
                                for i in -4..14 {
                                    self.tile(i as f64 * 1.5, y - 0.5, 0., 0.69, 0.064, 0xb2bec9)
                                }
                            }
                        } else {
                            self.tile(4., v, 0., 24., 0.055, 0x273750);
                            self.tile(4., v - edge as f64 * 0.07, 0., 24., 0.035, 0xffe9b7)
                        }
                    }
                    for offset in [-0.235, 0.235] {
                        self.tile(4., y + offset, 0., 24., 0.078, shade(ground, 0.966));
                    }
                }
                Kind::Track => self.sleepers(y),
                Kind::Logs | Kind::Stones => {
                    if !matches!(g.course.lane(row + 1).kind, Kind::Logs | Kind::Stones) {
                        self.tile(4., y + 0.434, 0., 24., 0.133, 0x15688b);
                        self.tile(4., y + 0.379, 0., 24., 0.044, 0x64d9d8);
                    }
                    if !matches!(g.course.lane(row - 1).kind, Kind::Logs | Kind::Stones) {
                        self.tile(4., y - 0.456, 0., 24., 0.088, 0x7eebe0);
                    }
                }
            }
        }
    }
    fn sleepers(&mut self, row: f64) {
        let track = Track::new(self, row);
        // Leave ballast visible around all four edges of each timber.
        for i in -18..=18 {
            let u = i as f64 * 0.5;
            track.piece(self, (u, 0.), (0.22, 0.90), 0x824737);
            track.piece(self, (u, -0.02), (0.22, 0.86), 0xd98d53);
            track.piece(self, (u - 0.097, -0.02), (0.026, 0.86), 0xffbd78);
        }
    }

    pub(super) fn rails(&mut self, row: f64, phase: u64) {
        let track = Track::new(self, row);
        let warning = phase < WARNING - 250;
        for v in [-0.215, 0.215] {
            if warning {
                let glow = ((WARNING - 250 - phase) as f64 / 175.).min(1.);
                track.piece(self, (0., v), (20., 0.12 + 0.16 * glow), 0xff493e);
                track.piece(self, (0., v), (20., 0.12 + 0.04 * glow), 0xff9b56);
            }
            let steel = if warning { CREAM } else { 0xb9c9ce };
            track.piece(self, (0., v), (20., 0.12), INK);
            track.piece(self, (0., v - 0.025), (20., 0.074), steel);
        }
    }

    pub(super) fn world(&mut self, g: &Game, layout: Layout) {
        let (first, last) = self.visible_rows(g);
        for row in first.max(0)..=last {
            let lane = g.course.lane(row);
            let y = row as f64;
            match lane.kind {
                Kind::Track => self.rails(y, lane.clock(g.time)),
                Kind::Logs | Kind::Stones => {
                    let hash = lane.decor ^ (row as u32).wrapping_mul(2654435761);
                    for j in 0..28u32 {
                        let n = scatter(hash, j);
                        let x = ((n % 200) as f64 * 0.1
                            + g.time as f64 * 0.001 * (lane.speed + 0.1))
                            .rem_euclid(20.)
                            - 6.;
                        let v = y - 0.45 + (n.rotate_left(10) % 90) as f64 * 0.01;
                        self.tile(
                            x,
                            v,
                            0.,
                            0.14 + (n % 5) as f64 / 10.,
                            0.06,
                            if j % 3 == 0 { 0x66e4de } else { 0x167ba4 },
                        );
                    }
                }
                _ => {}
            }
        }
        // Sort the rider with the supporting lane. A nearer van can mask
        // the paws, but the shadow must never land on its roof.
        let pause = layout.pause();
        let header = pause.1 * self.scale + (pause.3 * self.scale).max(41.) + 6.;
        let mut signals = Vec::new();
        let impact = matches!(g.mode, Mode::Impact(..) | Mode::Result(_));
        for row in (first..=last).rev() {
            let y = row as f64;
            let lane = g.course.lane(row.max(0));
            if lane.kind == Kind::Bank {
                let ahead = g.course.lane((row + 1).max(0));
                for i in -5i32..=14 {
                    if ahead.kind == Kind::Track
                        && ((i < 0 && ahead.speed > 0.) || (i >= 9 && ahead.speed < 0.))
                    {
                        continue;
                    }
                    let n = scatter(lane.decor, i.wrapping_add(row.wrapping_mul(7)) as u32);
                    if lane.blocked(i)
                        || (!(0..9).contains(&i) && n % 5 < 3)
                        || (row < -1 && n.is_multiple_of(5))
                    {
                        self.plant(i as f64, y, scatter(n, 761));
                    }
                }
            }
            lane.visit(g.time, -5., 14., |b| match lane.kind {
                Kind::Road | Kind::Track => self.vehicle(b, y, lane.speed),
                Kind::Logs | Kind::Stones => self.raft(b, y, lane.speed, g.time),
                _ => {}
            });
            if lane.kind == Kind::Track {
                let bank = g.course.lane(row - 1).kind == Kind::Bank;
                let head = self.post(y, lane.speed, bank);
                signals.push((head, y, lane.clock(g.time), lane.speed));
            }
            if !impact && row == g.y.round() as i32 {
                self.fox(g);
            }
        }
        if impact {
            self.fox(g);
        }
        // A vehicle in the foreground can hide the foot of a post, but
        // the elevated warning must stay readable above its roof.
        let status = layout.top * self.scale;
        // The level banner ends at x=235. This strip stays clear of it,
        // the score and the pause target throughout a camera move.
        let gap_x = (235. + pause.0 * self.scale) * 0.5;
        for (head, row, phase, speed) in signals {
            if self.project(8.5, row - 0.27, 0.).1 < status {
                continue;
            }
            let track = self.height * 0.665 + (gap_x - 180.) * SLOPE - PITCH * (row - self.camera);
            // Let the sign emerge with the track. Never push the centre
            // farther than the near edge of its own sleepers.
            let repeat = (gap_x, (track + 10.).min(track.max(status + 17.)));
            self.signal(head, row, phase, speed, header, repeat);
        }
        if g.edge != 0 {
            let (x, y) = self.project(g.x, g.y, g.height());
            self.direction_sign(x, y - 58., g.edge as f64, INK, GOLD)
        }
    }
    fn post(&mut self, row: f64, speed: f64, bank: bool) -> Point {
        // Keep the entire footing beyond the sleepers. Between two busy
        // lanes use the narrow shoulder and raise the lamp over traffic.
        let x = if speed > 0. { -0.94 } else { 8.94 };
        let y = row - if bank { 0.76 } else { 0.53 };
        let (origin, v) = self.project(x, y, 0.);
        let u = origin.clamp(13., 347.);
        let v = v + (u - origin) * SLOPE;
        let lift = if bank { 0. } else { 0.42 };
        self.figure(
            (u, v),
            y,
            Asset::Post { bank },
            Rect(-12., -42., 24., 51.),
            |m| {
                let p = Pose::new();
                let depth = if bank { 0.26 } else { 0.10 };
                m.solid(
                    p.at(0., 0., 0.092),
                    (0.375, depth, 0.184),
                    depth * 0.15,
                    0x778b98,
                );
                let bands = if bank { 5 } else { 9 };
                let step = (0.66 + lift) / bands as f64;
                for i in 0..bands {
                    m.solid(
                        p.at(0., 0., 0.178 + step * (i as f64 + 0.5)),
                        (0.11, depth.min(0.116), step + 0.002),
                        0.006,
                        if i % 2 == 0 { GOLD } else { INK },
                    )
                }
            },
        );
        (u, v - RISE * lift)
    }
    fn signal(
        &mut self,
        (u, v): Point,
        y: f64,
        phase: u64,
        speed: f64,
        header: f64,
        repeat: Point,
    ) {
        self.figure((u, v), y, Asset::Signal, Rect(-17., -49., 34., 35.), |m| {
            let p = Pose::new();
            m.solid(p.at(0., 0., 1.026), (0.535, 0.285, 0.524), 0.07, 0x101b35);
            m.solid(
                p.at(0., -0.068, 1.297),
                (0.538, 0.398, 0.073),
                0.051,
                0x425871,
            );
            m.cylinder(
                p.at(0., -0.163, 1.041).tilt(std::f64::consts::FRAC_PI_2),
                0.203,
                0.122,
                0x586985,
            );
        });
        let (cx, cy) = (u - 2.6, v - 27.6);
        let on = phase < CLEAR;
        let bright = phase % 360 < 210;
        let lamp = if !on {
            0x49ed9e
        } else if bright {
            0xff261f
        } else {
            0xa42e34
        };
        self.lens((cx, cy), lamp, on && bright);
        let top = header + 13.;
        if on && cy < top {
            self.track_sign(repeat, lamp, bright, speed);
            return;
        }
        if on {
            // As the track comes into view, sweep the arrow from beside
            // the lamp to overhead without crossing the score or pause.
            let dy = (cy - top).clamp(0., 30.);
            let slide = (1. - (dy / 30.).powi(2)).sqrt();
            let x = u + (speed.signum() * 28. - 2.6) * slide;
            self.direction_sign(x, cy - dy, speed, 0xc92244, CREAM);
        }
    }
    // A distant mast can be above the screen or behind the HUD.
    // Put both the light and chevrons on a single inclined board on
    // its own rails, even with several active approaches in view.
    fn track_sign(&mut self, (x, y): Point, lamp: Color, bright: bool, speed: f64) {
        let d = speed.signum();
        let at = |t: f64| (x + d * t, y + d * t * SLOPE);
        self.line(&[at(-16.), at(16.)], 23., INK);
        self.line(&[at(4.), at(16.)], 20., 0xc92244);
        let light = at(-16.);
        self.circle(light.0, light.1, 7.4, 0x586985, 255);
        self.lens(light, lamp, bright);
        for i in [5.75, 14.25] {
            let (u, v) = at(i);
            let dx = 2. * d;
            self.line(
                &[
                    (u - dx + 4. * SLOPE, v - 4. - dx * SLOPE),
                    (u + dx, v + dx * SLOPE),
                    (u - dx - 4. * SLOPE, v + 4. - dx * SLOPE),
                ],
                2.8,
                CREAM,
            );
        }
    }
    fn lens(&mut self, (cx, cy): Point, lamp: Color, bright: bool) {
        if bright {
            self.circle(cx, cy, 15., 0xff4a2c, 42);
            self.circle(cx, cy, 9., 0xff4a2c, 100);
        }
        self.circle(cx, cy, 5.12, lamp, 255);
        self.circle(cx - 1.5, cy - 1.8, 1.79, CREAM, 180);
    }
    fn direction_sign(&mut self, x: f64, y: f64, direction: f64, board: Color, ink: Color) {
        let x = x.clamp(18., 342.);
        let d = direction.signum();
        self.rounded(Rect(x - 15., y - 8., 30., 21.), 7., INK, 220);
        self.rounded(Rect(x - 15., y - 10., 30., 21.), 7., board, 255);
        for start in [-4.25, 4.25] {
            self.line(
                &[
                    (x + start - 2. * d, y - 4.),
                    (x + start + 2. * d, y),
                    (x + start - 2. * d, y + 4.),
                ],
                2.8,
                ink,
            )
        }
    }
}
