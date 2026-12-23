use super::*;
use crate::course::{CLEAR, Kind, WARNING};
use crate::game::{Cause, Mode};
// Decor is stable when the camera moves. Avalanche neighbouring tile IDs
// to avoid diagonal bands of identical trees and flowers.
pub(super) fn scatter(seed: u32, tile: u32) -> u32 {
    let n = seed ^ tile.wrapping_mul(0x9e3779b9);
    let n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n ^ (n >> 15)
}

const TIMBER_HEIGHT: f64 = 0.04;

impl Canvas<'_> {
    fn visible_rows(&self, g: &Game) -> (i32, i32) {
        // Android may briefly report a very narrow surface during resize.
        // Keep a neighbour for the shore and verge checks in both directions.
        let first = ((self.camera - (self.height * 0.36 + 90.) / PITCH).floor() as i32)
            .max(g.course.focus() - 31);
        let last = ((self.camera + (self.height * 0.67 + 110.) / PITCH).ceil() as i32)
            .min(g.course.focus() + 47);
        (first, last)
    }
    pub(super) fn terrain(&mut self, g: &Game) {
        let (first, last) = self.visible_rows(g);
        let rows = (first..=last).map(|row| {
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
            (row, lane.kind, hash, ground)
        });
        // Overlap neighbouring rows by at least one device pixel. The
        // antialiased edges of a verge should blend with the adjacent
        // verge, never with a bright strip of grass underneath.
        let depth = 1. + (1.35 / (self.ratio * PITCH)).max(0.02);
        for (row, kind, _, ground) in rows.clone() {
            let shade = shade(ground, if kind == Kind::Bank { 0.86 } else { 0.82 });
            self.stripe(row as f64, 0., depth, shade);
        }
        for (row, kind, hash, ground) in rows.clone() {
            let y = row as f64;
            self.tile(4., y, 0., 9., depth, ground);
            match kind {
                Kind::Bank => {
                    for i in 0..9 {
                        if scatter(hash, i).is_multiple_of(4) {
                            self.tile(i as f64, y, 0., 1., 1., shade(ground, 1.034));
                        }
                    }
                }
                Kind::Road => {
                    for edge in [-1, 1] {
                        let v = y + edge as f64 * 0.475;
                        if g.course.lane(row + edge).kind == Kind::Road {
                            if edge == -1 {
                                for i in self.columns(y - 0.5, 1.5) {
                                    self.tile(i as f64 * 1.5, y - 0.5, 0., 0.69, 0.064, 0xb2bec9)
                                }
                            }
                        } else {
                            self.stripe(v, 0., 0.055, 0x273750);
                            self.stripe(v - edge as f64 * 0.07, 0., 0.035, 0xffe9b7)
                        }
                    }
                    for offset in [-0.235, 0.235] {
                        self.stripe(y + offset, 0., 0.078, shade(ground, 0.966));
                    }
                }
                Kind::Track => self.sleepers(y),
                Kind::Logs | Kind::Stones => self.shoreline(g, row),
            }
        }
        // Blooms and grass blades can extend past the far edge of a cell.
        for (row, kind, hash, ground) in rows {
            if kind == Kind::Bank {
                self.meadow(row, hash, ground);
            }
        }
    }
    fn sleepers(&mut self, row: f64) {
        // A sleeper and a train axle share the same world-space axes.
        for i in self.columns(row, 0.5) {
            let at = self.project(i as f64 * 0.5, row, 0.);
            if !(-16.0..self.width() + 16.).contains(&at.0)
                || at.1 < -18.
                || at.1 > self.height + 18.
            {
                continue;
            }
            self.figure(at, Asset::Sleeper, Rect(-14., -17., 28., 34.), |m| {
                let board = Pose::new().at(0., 0., TIMBER_HEIGHT / 2.);
                m.solid(board, (0.206, 0.87, TIMBER_HEIGHT), 0.009, 0xce844e);
            });
        }
    }

    pub(super) fn rails(&mut self, row: f64, phase: u64) {
        let warning = phase < WARNING - 250;
        for y in [row - 0.215, row + 0.215] {
            if warning {
                let glow = ((WARNING - 250 - phase) as f64 / 175.).min(1.);
                self.stripe(y, TIMBER_HEIGHT, 0.12 + 0.16 * glow, 0xff493e);
                self.stripe(y, TIMBER_HEIGHT, 0.12 + 0.04 * glow, 0xff9b56);
            }
            let steel = if warning { CREAM } else { 0xb9c9ce };
            self.stripe(y, TIMBER_HEIGHT, 0.12, INK);
            self.stripe(y + 0.025, TIMBER_HEIGHT, 0.074, steel);
        }
    }
    /// A shift behind the wheel can leave dozens of remains. None of them
    /// moves again, so they join the ground instead of every frame.
    pub(super) fn litter(&mut self, g: &Game, crowd: &[&Game]) {
        if crowd.is_empty() {
            return;
        }
        let (first, last) = self.visible_rows(g);
        for row in first.max(0)..=last {
            let lane = g.course.lane(row);
            if lane.hunted() && lane.kind == Kind::Track {
                self.rails(f64::from(row), lane.clock(g.time));
            }
        }
        for p in crowd {
            if let Some(cause) = settled(p) {
                self.spill(p, cause);
            }
        }
    }
    pub(super) fn world(
        &mut self,
        g: &Game,
        layout: Layout,
        partner: Option<&Game>,
        crowd: &[&Game],
    ) {
        let (first, last) = self.visible_rows(g);
        for row in first.max(0)..=last {
            let lane = g.course.lane(row);
            let y = row as f64;
            match lane.kind {
                Kind::Track if !lane.hunted() => self.rails(y, lane.clock(g.time)),
                Kind::Logs | Kind::Stones => self.current(g, row, lane),
                _ => {}
            }
        }
        if g.bloody {
            self.fish(g, (first, last));
            self.stains(g, (first, last));
            for p in crowd.iter().copied().chain(partner) {
                self.stains(p, (first, last));
            }
        }
        // Sort the rider with the supporting lane. A nearer van can mask
        // the paws, but the shadow must never land on its roof.
        let pause = layout.pause();
        let header =
            pause.1 * self.scale + (pause.3 * self.scale).max(41. * self.width() / 360.) + 6.;
        let mut signals = Vec::new();
        let landings = [g.water_landing(), partner.and_then(Game::water_landing)];
        let mut riders = [Some((g, partner)), partner.map(|p| (p, Some(g)))];
        if partner.is_some_and(|p| p.y > g.y) {
            riders.swap(0, 1);
        }
        // Behind the wheel the courier is not on the course. Its foxes are.
        let riders: Vec<(&Game, Option<&Game>)> = if crowd.is_empty() {
            riders.into_iter().flatten().collect()
        } else {
            crowd
                .iter()
                .filter(|p| settled(p).is_none())
                .map(|&p| (p, None))
                .collect()
        };
        let riders = riders.iter().copied();
        let impact = |p: &Game| matches!(p.mode, Mode::Impact(..) | Mode::Result(_));
        let splash = |p: &Game| match p.mode {
            Mode::Impact(cause @ (Cause::Water | Cause::Drift), _) => Some(cause),
            _ => None,
        };
        for (p, _) in riders.clone() {
            if p.bloody
                && let Mode::Impact(cause, _) | Mode::Result(cause) = p.mode
            {
                self.spill(p, cause);
            }
        }
        // Blood pools on the asphalt, under every wheel that follows.
        if g.bloody {
            self.pools(g, (first, last));
        }
        for (p, other) in riders.clone() {
            if matches!(p.mode, Mode::Down(_)) {
                self.pool(g, haunt::resting_place(p, other), 0);
            }
        }
        let mut far_riders = 0..0;
        for row in (first..=last).rev() {
            let y = row as f64;
            let lane = g.course.lane(row.max(0));
            let columns = self.columns(y, 1.);
            if lane.kind == Kind::Bank {
                let ahead = g.course.lane((row + 1).max(0));
                for i in columns.clone() {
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
            if g.bloody && lane.kind == Kind::Bank && row >= 0 {
                self.crosses(g, row);
            }
            // Spray can rise in front of the far bank. The floating
            // supports and everything nearer must occlude the splash.
            let here = riders.clone().filter(|(p, _)| row == p.y.round() as i32);
            for (p, _) in here.clone() {
                if let Some(cause) = splash(p) {
                    if p.bloody {
                        self.bloody_splash(p, cause);
                    } else {
                        self.courier(p, None);
                    }
                }
            }
            lane.visit(
                g.time,
                *columns.start() as f64,
                *columns.end() as f64,
                |b| match lane.kind {
                    Kind::Road | Kind::Track => self.vehicle(b, y, lane.speed),
                    Kind::Logs | Kind::Stones => self.raft(b, row, lane, landings),
                    _ => {}
                },
            );
            if g.bloody && row >= 0 {
                self.bodies(g, row);
            }
            if partner.is_some()
                && matches!(lane.kind, Kind::Road | Kind::Track)
                && let Some(list) = &mut self.record
            {
                list.reveal_behind_traffic(far_riders);
            }
            if lane.kind == Kind::Track {
                let bank = g.course.lane(row - 1).kind == Kind::Bank;
                let head = self.post(y, lane.speed, bank);
                signals.push((head, y, lane.clock(g.time), lane.speed));
            }
            let start = self.record.as_ref().map_or(0, |list| list.cmds.len());
            for (p, other) in here {
                if matches!(p.mode, Mode::Down(_)) {
                    self.body(p, haunt::resting_place(p, other), 0);
                } else if !impact(p) {
                    self.courier(p, other);
                }
            }
            far_riders = start..self.record.as_ref().map_or(0, |list| list.cmds.len());
        }
        for (p, _) in riders.clone() {
            if impact(p) && (splash(p).is_none() || p.bloody) {
                self.courier(p, None);
            }
        }
        // A vehicle in the foreground can hide the foot of a post, but
        // the elevated warning must stay readable above its roof.
        let status = layout.top * self.scale;
        // The level banner ends at x=235. This strip stays clear of it,
        // the score and the pause target throughout a camera move.
        let gap_x = (235. * self.width() / 360. + pause.0 * self.scale) * 0.5;
        for (head, row, phase, speed) in signals {
            let track = self.height * 0.665 + (gap_x - self.width() * 0.5) * SLOPE
                - PITCH * (row - self.camera);
            // At the horizon an extrapolated end of the track can be far
            // offscreen. Wait until the sign fits below the status bar and
            // its centre still lies over the sleepers in the visible gap.
            if track + 10. < status + 17. {
                continue;
            }
            let repeat = (gap_x, track.max(status + 17.));
            self.signal(head, phase, speed, header, repeat);
        }
        for (p, _) in riders {
            if p.edge != 0 {
                let (x, y) = self.project(p.x, p.y, p.height());
                self.direction_sign(x, y - 58., p.edge as f64, INK, GOLD)
            }
        }
    }
    fn post(&mut self, row: f64, speed: f64, bank: bool) -> Point {
        // Keep the entire footing beyond the sleepers. Between two busy
        // lanes use the narrow shoulder and raise the lamp over traffic.
        let x = if speed > 0. { -0.94 } else { 8.94 };
        let y = row - if bank { 0.76 } else { 0.53 };
        let (u, v) = self.project(x, y, 0.);
        let lift = if bank { 0. } else { 0.42 };
        self.figure(
            (u, v),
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
    fn signal(&mut self, (u, v): Point, phase: u64, speed: f64, header: f64, repeat: Point) {
        self.figure((u, v), Asset::Signal, Rect(-17., -49., 34., 35.), |m| {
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
        if on && (cy < top || !(13.0..=self.width() - 13.).contains(&u)) {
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
        let x = x.clamp(18., self.width() - 18.);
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
