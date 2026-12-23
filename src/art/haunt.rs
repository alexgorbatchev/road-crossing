//! What earlier deaths leave on the course: stains, crosses, bodies in the
//! road and a river that remembers how you taste.
use super::*;
use crate::course::Kind;
use crate::game::{BLOODY_MS, Direction, Grave, Mode, Role};
use std::f64::consts::TAU;

const CHALK: Color = 0xf4f1e4;
const DRIED: Color = 0x7a1a2c;
const BLOOD: Color = 0xc80d2f;
/// Once the river has eaten this often, something larger moves in.
const LEVIATHAN: u16 = 8;

fn wet(kind: Kind) -> bool {
    matches!(kind, Kind::Logs | Kind::Stones)
}

/// Deaths on a road are remembered on the bank before it.
fn cemetery(g: &Game, grave: Grave) -> i32 {
    let mut row = i32::from(grave.row);
    while row > 0 && g.course.lane(row).kind != Kind::Bank {
        row -= 1;
    }
    row
}

/// A fallen partner lies still, or half a tile behind whoever hauls it.
pub(super) fn resting_place(p: &Game, partner: Option<&Game>) -> Point {
    const BACK: f64 = 0.62;
    let (dx, dy) = match partner.filter(|o| o.hauling).map(|o| o.facing) {
        None => (0., 0.),
        Some(Direction::Up) => (0.12, -BACK),
        Some(Direction::Down) => (0.12, 0.35),
        Some(Direction::Left) => (BACK, -0.05),
        Some(Direction::Right) => (-BACK, -0.05),
    };
    (p.x + dx, p.y + dy)
}

impl Canvas<'_> {
    /// Marks on the ground itself, below every wheel, raft and paw.
    pub(super) fn stains(&mut self, g: &Game, rows: (i32, i32)) {
        for (i, grave) in g.haunts.iter().enumerate() {
            if g.role != Role::Solo {
                break;
            }
            let row = i32::from(grave.row);
            if !(rows.0.max(0)..=rows.1).contains(&row) {
                continue;
            }
            let (x, y) = (f64::from(grave.col), f64::from(row));
            let kind = g.course.lane(row).kind;
            if wet(kind) {
                self.wreath(x, y, g.time + 700 * i as u64);
                continue;
            }
            let n = world::scatter(i as u32, grave.row.into());
            self.puddle((x, y), 0.36 + f64::from(n % 9) * 0.012, n, DRIED);
            if kind != Kind::Bank {
                self.chalk(x, y, n.is_multiple_of(2));
            }
        }
        for p in &g.prints {
            if (rows.0..=rows.1).contains(&p.row) {
                self.paw_prints(p.x, f64::from(p.row), p.facing);
            }
        }
    }

    fn puddle(&mut self, (x, y): Point, size: f64, n: u32, color: Color) {
        let pts: [Point; 14] = std::array::from_fn(|i| {
            let a = TAU * i as f64 / 14.;
            let r = size * (0.78 + 0.22 * (a * 3. + f64::from(n % 7)).sin());
            self.project(x + r * a.cos(), y + 0.62 * r * a.sin(), 0.)
        });
        self.polygon(&pts, color, 170);
    }

    fn chalk(&mut self, x: f64, y: f64, mirrored: bool) {
        // Head with two ears, one arm up, one down, legs apart and a tail.
        const SHAPE: [Point; 18] = [
            (-0.13, 0.12),
            (-0.17, 0.24),
            (-0.16, 0.41),
            (-0.07, 0.33),
            (0.05, 0.33),
            (0.14, 0.41),
            (0.16, 0.24),
            (0.12, 0.13),
            (0.35, 0.22),
            (0.38, 0.12),
            (0.14, 0.),
            (0.12, -0.12),
            (0.29, -0.36),
            (0.16, -0.39),
            (0., -0.17),
            (-0.16, -0.40),
            (-0.27, -0.35),
            (-0.14, -0.08),
        ];
        let side = if mirrored { -1. } else { 1. };
        let mut outline: Vec<_> = SHAPE
            .iter()
            .map(|&(dx, dy)| self.project(x + side * dx * 1.1, y + dy, 0.))
            .collect();
        outline.push(outline[0]);
        self.line(&outline, 1.35, CHALK);
    }

    fn wreath(&mut self, x: f64, y: f64, time: u64) {
        let bob = 0.8 * (time as f64 * 0.0021).sin();
        let ring: [Point; 13] = std::array::from_fn(|i| {
            let a = TAU * i as f64 / 12.;
            let (u, v) = self.project(x + 0.25 * a.cos(), y + 0.23 * a.sin(), 0.05);
            (u, v + bob)
        });
        self.line(&ring, 5., 0x1d5a3c);
        self.line(&ring, 2.6, 0x3f9a53);
        for (i, &(u, v)) in ring[..12].iter().enumerate().step_by(2) {
            self.circle(u, v - 0.6, 2., if i % 4 == 0 { RED } else { CREAM }, 255);
        }
    }

    fn paw_prints(&mut self, x: f64, y: f64, facing: Direction) {
        let (fx, fy) = match facing {
            Direction::Up => (0., 1.),
            Direction::Down => (0., -1.),
            Direction::Left => (-1., 0.),
            Direction::Right => (1., 0.),
        };
        for side in [-1., 1.] {
            // The left foot always lands a little ahead of the right.
            let lead = -0.06 * side;
            let at = |forward: f64, across: f64| {
                let (a, f) = (0.13 * side + across, lead + forward);
                (x + fx * f + fy * a, y + fy * f - fx * a)
            };
            let (px, py) = at(-0.03, 0.);
            let (u, v) = self.project(px, py, 0.);
            self.circle(u, v, 2.1, BLOOD, 225);
            for toe in [-0.065_f64, 0., 0.065] {
                let (px, py) = at(0.085 - toe.abs() * 0.4, toe);
                let (u, v) = self.project(px, py, 0.);
                self.circle(u, v, 0.95, BLOOD, 225);
            }
        }
    }

    /// Crosses stand between columns, so they never look like an obstacle.
    pub(super) fn crosses(&mut self, g: &Game, row: i32) {
        if g.role != Role::Solo {
            return;
        }
        let mut taken = [0u8; 10];
        for (i, grave) in g.haunts.iter().enumerate() {
            // A hazard group is at most four rows deep.
            if !(row..=row + 4).contains(&i32::from(grave.row)) || cemetery(g, grave) != row {
                continue;
            }
            // Bury later neighbours in the nearest free plot.
            let want = usize::from(grave.col) + i % 2;
            let slot = (0..10)
                .min_by_key(|&s| (taken[s], s.abs_diff(want)))
                .unwrap_or(want);
            if taken[slot] == 2 {
                return;
            }
            let x = slot as f64 - 0.5;
            let y = f64::from(row) + 0.27 - 0.42 * f64::from(taken[slot]);
            taken[slot] += 1;
            let at = self.project(x, y, 0.);
            let lean = (world::scatter(i as u32, 91) % 3) as u8;
            self.figure(at, Asset::Cross(lean), Rect(-9., -20., 27., 29.), |m| {
                let p = Pose::new().roll([-0.13, 0.04, 0.17][usize::from(lean)]);
                m.solid(p.at(0., 0., 0.22), (0.075, 0.06, 0.46), 0.012, 0xf3e6c8);
                m.solid(p.at(0., 0., 0.31), (0.25, 0.062, 0.075), 0.012, 0xfff5dc);
                m.solid(
                    Pose::new().at(0., -0.02, 0.025),
                    (0.24, 0.17, 0.06),
                    0.02,
                    0x7d5a3c,
                );
            });
        }
    }

    /// Fins circle through the rivers in proportion to what they were fed.
    pub(super) fn fish(&mut self, g: &Game, rows: (i32, i32)) {
        let fed = g.settings.fed;
        if fed == 0 || !matches!(g.role, Role::Solo) {
            return;
        }
        let t = g.time as f64 * 0.001;
        let size = 0.72 + 0.075 * f64::from(fed.min(LEVIATHAN));
        let mut lair: Option<(f64, i32)> = None;
        for row in rows.0.max(0)..=rows.1 {
            let lane = g.course.lane(row);
            if !wet(lane.kind) {
                continue;
            }
            let distance = (g.y - f64::from(row)).abs();
            if distance <= 3. && lair.is_none_or(|(d, _)| distance < d) {
                lair = Some((distance, row));
            }
            // They patrol the lane until dinner comes within two rows.
            let interest = (1. - (distance - 0.5).max(0.) / 2.).clamp(0., 1.);
            for i in 0..fed.min(5) {
                let n = world::scatter(lane.decor, u32::from(i) + 40);
                let phase = f64::from(n % 628) * 0.01;
                let rate = 0.45 + f64::from(n >> 28) * 0.02;
                let turn = t * rate + phase;
                let swim = (4. + 4.6 * turn.sin(), turn.cos());
                let circle = t * (1.9 + rate) + phase;
                let near = (g.x + 1.05 * circle.cos(), -circle.sin());
                let x = swim.0 + (near.0 - swim.0) * interest;
                let heading = swim.1 + (near.1 - swim.1) * interest;
                let y = f64::from(row) + 0.2 * (circle * 0.7 + phase).sin();
                self.fin((x, y), heading, size);
            }
        }
        if fed >= LEVIATHAN
            && let Some((_, row)) = lair
        {
            self.leviathan(g, row, t);
        }
    }

    fn fin(&mut self, (x, y): Point, heading: f64, size: f64) {
        let d = if heading < 0. { -1. } else { 1. };
        let (u, v) = self.project(x, y, 0.);
        let at = |dx: f64, dy: f64| (u + d * dx * size, v + (d * dx * SLOPE - dy) * size);
        // A long body just below the surface, down to the forked tail.
        self.polygon(
            &[
                at(14., -0.5),
                at(8., 3.6),
                at(-3., 3.4),
                at(-12., 0.8),
                at(-18., 4.),
                at(-15.5, -0.6),
                at(-18., -4.6),
                at(-12., -1.8),
                at(-3., -4.6),
                at(8., -4.4),
            ],
            0x062b49,
            200,
        );
        // Swept back, with a hollow trailing edge.
        self.polygon(
            &[
                at(6., 0.),
                at(2.6, 6.4),
                at(-2.2, 10.6),
                at(-5.6, 12.),
                at(-4., 7.6),
                at(-3.8, 3.4),
                at(-5., 0.),
            ],
            0x2b3f58,
            255,
        );
        self.polygon(
            &[
                at(6., 0.),
                at(2.6, 6.4),
                at(-2.2, 10.6),
                at(-0.6, 4.),
                at(0., 0.),
            ],
            0x5a7690,
            255,
        );
        self.line(&[at(9., -1.6), at(6., 0.), at(9.5, 1.4)], 1.1, 0xc8f6f6);
        self.line(&[at(-5., 0.), at(-11., 1.6)], 1.1, 0x9ff0f2);
        self.line(&[at(-5., 0.), at(-10.5, -2.4)], 1.1, 0x9ff0f2);
    }

    fn leviathan(&mut self, g: &Game, row: i32, t: f64) {
        let lane = g.course.lane(row);
        let dir = if lane.speed < 0. { -1. } else { 1. };
        // Keep pace with the log, one tile behind it.
        let x = (g.x - dir * (1.7 + 0.25 * (t * 0.8).sin())).clamp(0.4, 7.6);
        let (u, v) = self.project(x, f64::from(row), 0.);
        let oval = |rx: f64, ry: f64, cx: f64, cy: f64| -> [Point; 20] {
            std::array::from_fn(|i| {
                let a = TAU * i as f64 / 20.;
                let dx = cx + rx * a.cos();
                (u + dx, v + SLOPE * dx + cy + ry * a.sin())
            })
        };
        self.polygon(&oval(33., 8.4, -4. * dir, 0.), 0x062b49, 185);
        self.polygon(&oval(25., 6.4, -3. * dir, -0.4), 0x041c33, 205);
        // A slow blink every few seconds. The pupil never looks away.
        let lid = (((t % 4.3) - 4.05).abs() / 0.12).min(1.);
        let open = 5.6 * lid.max(0.08);
        let cx = 8. * dir;
        self.polygon(&oval(8.8, open + 1.1, cx, -0.6), 0x35091d, 255);
        self.polygon(&oval(7.6, open, cx, -0.6), 0xffd13b, 255);
        let look = ((g.x - x) * 1.5).clamp(-3., 3.);
        self.polygon(&oval(1.9, open * 0.92, cx + look, -0.6), 0x1c0715, 255);
        self.polygon(&oval(1., open * 0.24, cx + look - 1.6, -2.4), CREAM, 255);
    }

    pub(super) fn pools(&mut self, g: &Game, rows: (i32, i32)) {
        for (i, w) in g.course.wrecks().iter().enumerate() {
            if (rows.0..=rows.1).contains(&w.row) && g.time >= w.time.saturating_add(BLOODY_MS) {
                self.pool(g, (w.x, f64::from(w.row)), i as u32);
            }
        }
    }

    pub(super) fn pool(&mut self, g: &Game, (x, y): Point, n: u32) {
        if wet(g.course.lane(y.round() as i32).kind) {
            return;
        }
        self.puddle((x, y - 0.05), 0.7, n, BLOOD);
        // The body's own shadow, long side across the lane.
        let shade: [Point; 16] = std::array::from_fn(|i| {
            let a = TAU * i as f64 / 16.;
            self.project(x + 0.5 * a.cos(), y - 0.04 + 0.24 * a.sin(), 0.)
        });
        self.polygon(&shade, 0x10182f, 110);
    }

    /// Earlier foxes in Nine Lives, or a partner waiting to be fetched.
    pub(super) fn bodies(&mut self, g: &Game, row: i32) {
        for (i, w) in g.course.wrecks().iter().enumerate() {
            // Until the impact is over its own debris stands in.
            if w.row != row || g.time < w.time.saturating_add(BLOODY_MS) {
                continue;
            }
            self.body(g, (w.x, f64::from(row)), i as u32);
        }
    }

    pub(super) fn body(&mut self, g: &Game, (x, y): Point, n: u32) {
        let row = y.round() as i32;
        let lane = g.course.lane(row);
        let floating = wet(lane.kind);
        let height = if floating {
            let mut log = 0f64;
            lane.visit(g.time, x - 0.3, x + 0.3, |_| log = 0.22);
            log + 0.02 + 0.012 * (g.time as f64 * 0.003 + f64::from(n)).sin()
        } else {
            0.
        };
        let at = self.project(x, y, height);
        let mut m = Model::for_canvas(self, at, Rect(-40., -40., 80., 72.), 3);
        let spin = [0.2, -0.3, 0.35, -0.12][n as usize % 4];
        courier::draw_fallen(&mut m, g, spin);
        m.draw(self);
    }

    /// The part a side bump just took, on its way out of the story.
    pub(super) fn wound(&mut self, g: &Game, (u, v): Point) {
        const FLIGHT: f64 = 620.;
        let Some(age) = g.wound_age().filter(|&t| (t as f64) < FLIGHT) else {
            return;
        };
        if !matches!(g.mode, Mode::Play | Mode::Pause | Mode::Countdown(_)) {
            return;
        }
        let t = age as f64 / FLIGHT;
        let arc = 4. * t * (1. - t);
        let side = if u > self.width() * 0.5 { -1. } else { 1. };
        for i in 0..14 {
            let n = world::scatter(g.wounds.into(), i);
            let p = t * (1.2 + f64::from(n % 7) * 0.1);
            if p >= 1. {
                continue;
            }
            let a = TAU * f64::from(n % 97) / 97.;
            let reach = 9. + f64::from(n >> 8 & 15);
            let x = u + (a.cos() * reach + side * 7.) * p;
            let y = v - 18. + a.sin() * reach * 0.5 * p - 52. * p * (1. - p) + 18. * p;
            self.circle(
                x,
                y,
                2.1 * (1. - p) + 0.4,
                [BLOOD, 0xff292e][i as usize % 2],
                255,
            );
        }
        let at = (u + side * 44. * t, v - 22. * (1. - t) - 38. * arc);
        self.lost_part(g, at, t * 9. * side);
    }
}
