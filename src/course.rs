//! Each group repeats as a unit. This makes a finite check cover *all* arrival times.
mod jam;
mod wreck;
use std::collections::VecDeque;
pub use wreck::Wreck;

pub const LEFT: f64 = -0.5;
pub const RIGHT: f64 = 8.5;
pub const HOP: u64 = 200;
pub const STEP: u64 = 267;
const START_WINDOW: u64 = 300;
pub const PERIOD: u64 = 6500;
pub const TRAIN_SPEED: f64 = 12.;
pub const WARNING: u64 = 1500;
pub const CLEAR: u64 = WARNING + 1750;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bank,
    Road,
    Logs,
    Stones,
    Track,
}
use Kind::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub x: f64,
    pub len: f64,
    pub paint: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub kind: Kind,
    pub speed: f64,
    pub blocks: u16,
    pub decor: u32,
    seed: u64,
    phase: u64,
    bodies: Vec<Body>,
    /// A body in the road and the moment it fell. Traffic behind it stops.
    jam: Option<(f64, u64)>,
    /// A vehicle under direct control replaces the lane's own traffic.
    driven: Option<(Body, f64)>,
}

#[derive(Clone)]
pub struct Random(pub u64);
impl Random {
    // SplitMix64. All variation comes from the attempt seed, never the frame rate.
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        (z ^ (z >> 31)) as u32
    }
    fn pick(&mut self, n: u32) -> u32 {
        ((self.next_u32() as u64 * n as u64) >> 32) as u32
    }
    fn unit(&mut self) -> f64 {
        self.next_u32() as f64 / u32::MAX as f64
    }
}

pub fn road_speed(level: u32, class: u32) -> f64 {
    1. + 0.5 * (level.min(6) + class) as f64
}
pub fn min_gap(speed: f64) -> f64 {
    2.4f64.max(0.5 + 0.7 * speed.abs())
}
pub fn supported(x: f64, body: Body) -> bool {
    (body.x - x).abs() <= body.len * 0.5 - 0.1 + 1e-10
}

impl Lane {
    pub fn bank(blocks: u16, decor: u32) -> Self {
        Self {
            kind: Bank,
            speed: 0.,
            blocks,
            decor,
            seed: 0,
            phase: 0,
            bodies: vec![],
            jam: None,
            driven: None,
        }
    }
    pub fn blocked(&self, col: i32) -> bool {
        (0..9).contains(&col) && self.blocks & (1 << col) != 0
    }
    /// Under direct control, any contact with the vehicle counts as a hit.
    pub(crate) fn hunted(&self) -> bool {
        self.driven.is_some()
    }
    pub fn clock(&self, time: u64) -> u64 {
        if self.driven.is_some() {
            // No timetable, so no warning and no lit rails either.
            return CLEAR;
        }
        (time + self.phase) % PERIOD
    }
    pub fn train_x(&self, time: u64) -> f64 {
        let d = (self.clock(time) as f64 - WARNING as f64) * TRAIN_SPEED / 1000.;
        if self.speed > 0. {
            LEFT - 6. + d
        } else {
            RIGHT + 6. - d
        }
    }
    // Enumerate copies in world space, including the offscreen margins. Objects
    // never teleport at a screen edge, even for a pattern shorter than the screen.
    pub fn visit(&self, time: u64, lo: f64, hi: f64, mut f: impl FnMut(Body)) {
        self.visit_moving(time, lo, hi, |b, _| f(b));
    }
    /// Report each body with its own velocity. Only queued traffic and a
    /// driven vehicle ever differ from the speed of the lane.
    pub fn visit_moving(&self, time: u64, lo: f64, hi: f64, mut f: impl FnMut(Body, f64)) {
        if let Some((b, speed)) = self.driven {
            if b.x + b.len / 2. >= lo && b.x - b.len / 2. <= hi {
                f(b, speed);
            }
            return;
        }
        if let Some((x, at)) = self.jam.filter(|&(_, at)| time >= at) {
            self.visit_queue(x, at, time, (lo, hi), f);
            return;
        }
        if self.kind == Track {
            let x = self.train_x(time);
            if x + 6. >= lo && x - 6. <= hi {
                f(
                    Body {
                        x,
                        len: 12.,
                        paint: self.decor,
                    },
                    self.speed,
                );
            }
            return;
        }
        let pitch = self.speed.abs() * PERIOD as f64 / 1000.;
        let travel = self.speed * self.clock(time) as f64 / 1000.;
        for b in &self.bodies {
            if self.speed == 0. {
                f(*b, 0.);
                continue;
            }
            let mut x = (b.x + travel - lo + b.len / 2.).rem_euclid(pitch) + lo - b.len / 2.;
            while x <= hi + b.len / 2. {
                f(Body { x, ..*b }, self.speed);
                x += pitch;
            }
        }
    }
    pub fn supports(&self, time: u64, x: f64) -> bool {
        let mut ok = false;
        self.visit(time, x, x, |b| ok |= supported(x, b));
        ok
    }
    fn generate(kind: Kind, level: u32, rng: &mut Random) -> Self {
        let seed = rng.0;
        let dir = if rng.pick(2) == 0 { -1. } else { 1. };
        let speed = dir
            * match kind {
                Track => TRAIN_SPEED,
                Road => road_speed(level, rng.pick(3)),
                Logs => 0.2 + level.min(6) as f64 * 0.2 + 0.4 * rng.unit(),
                _ => 0.,
            };
        let mut lane = Self {
            kind,
            seed,
            speed,
            phase: rng.pick(PERIOD as u32) as u64,
            ..Self::bank(0, rng.next_u32())
        };
        if kind == Stones {
            for i in 0..9 {
                if i % 2 == 0 || rng.pick(3) == 0 {
                    lane.bodies.push(Body {
                        x: i as f64,
                        len: 1.,
                        paint: rng.next_u32(),
                    });
                }
            }
        } else if matches!(kind, Road | Logs) {
            lane.populate(rng);
        }
        lane
    }
    fn populate(&mut self, rng: &mut Random) {
        let road = self.kind == Road;
        let distance = self.speed.abs() * PERIOD as f64 / 1000.;
        let (short, long, gap, extra) = if road {
            (1.4, 2.6, min_gap(self.speed), 1.5)
        } else {
            (2., 4., 1., 1.)
        };
        // Choose a feasible count and mix, then distribute the slack without
        // violating either gap bound at the seam of the repeating pattern.
        let mut choices = vec![];
        for n in 1..=(distance / (short + gap)).floor() as usize {
            for trucks in 0..=if road { n } else { 0 } {
                let slack = distance - n as f64 * (short + gap) - trucks as f64 * (long - short);
                if (-1e-9..=n as f64 * if road { extra } else { extra + long - short } + 1e-9)
                    .contains(&slack)
                {
                    choices.push((n, trucks, slack));
                }
            }
        }
        let (n, mut trucks, mut slack) = choices[rng.pick(choices.len() as u32) as usize];
        let mut at = 0.;
        for left in (1..=n).rev() {
            let mut take = |cap: f64, remaining: f64| {
                let low = (slack - remaining).max(0.);
                let used = low + (slack.min(cap) - low) * rng.unit();
                slack -= used;
                used
            };
            let future = (left - 1) as f64 * if road { extra } else { extra + long - short };
            let length = if road {
                short
            } else {
                short + take(long - short, future + extra)
            };
            let space = gap + take(extra, future);
            let len = if road && rng.pick(left as u32) < trucks as u32 {
                trucks -= 1;
                long
            } else {
                length
            };
            self.bodies.push(Body {
                x: -(at + len / 2.) * self.speed.signum(),
                len,
                paint: rng.next_u32(),
            });
            at += len + space;
        }
    }
}

// Certify a continuous interval of launches, not just a successful sample.
// A straight sequence snaps to the same column after each 67ms of drift.
// Bound that small horizontal excursion conservatively during vehicle entry.
fn window(lanes: &[Lane], x: f64, start: u64) -> bool {
    let mut drift = 0.;
    for (i, lane) in lanes.iter().enumerate() {
        let t = start + STEP * i as u64;
        match lane.kind {
            Stones | Logs => {
                let end = x + lane.speed * (STEP - HOP) as f64 / 1000.;
                if !(LEFT..=RIGHT).contains(&end) {
                    return false;
                }
                let mut safe = false;
                lane.visit(t + HOP, x, x, |b| {
                    safe |= supported(x, b)
                        && supported(x - lane.speed * START_WINDOW as f64 / 1000., b)
                });
                if !safe {
                    return false;
                }
                drift = (end - x).abs();
            }
            Road | Track => {
                let extent = if lane.kind == Track { 0.70 } else { 0.65 };
                let enter = t + HOP - (extent * HOP as f64).round() as u64;
                let duration =
                    (START_WINDOW + STEP - HOP) as f64 / 1000. + 2. * HOP as f64 / 1000. * extent;
                let travel = lane.speed * duration;
                let mut hit = false;
                lane.visit(
                    enter,
                    x - travel.max(0.) - 0.25 - drift,
                    x - travel.min(0.) + 0.25 + drift,
                    |_| hit = true,
                );
                // Leave the track before the final quarter-second of a warning.
                if lane.kind == Track
                    && lane.clock(enter) < WARNING
                    && lane.clock(enter) + (duration * 1000.) as u64 > WARNING - 250
                {
                    return false;
                }
                if hit {
                    return false;
                }
                drift = 0.;
            }
            Bank => return false,
        }
    }
    true
}

fn valid_group(lanes: &[Lane], approach: &Lane, exit: &Lane) -> bool {
    // Check every approach, including the worst arrival just after a window
    // closes. Sideways steps are legal only along an unbroken stretch of bank.
    const GRID: u64 = 25;
    let mut starts: [Vec<u64>; 9] = Default::default();
    for (x, times) in starts.iter_mut().enumerate() {
        if approach.blocked(x as i32) || exit.blocked(x as i32) {
            continue;
        }
        for t in (0..PERIOD).step_by(GRID as usize) {
            if window(lanes, x as f64, t) {
                times.push(t)
            }
        }
    }
    (0i32..9).all(|x| {
        if approach.blocked(x) {
            return true;
        }
        let mut arrivals = vec![];
        for (y, times) in starts.iter().enumerate() {
            let y = y as i32;
            if (x.min(y)..=x.max(y)).any(|c| approach.blocked(c)) {
                continue;
            }
            // Start the clock at touchdown, allowing for recovery on the
            // approach and the *last* launch of the 300 ms window.
            let walk = STEP - HOP + x.abs_diff(y) as u64 * STEP;
            let budget = 8000 - walk - START_WINDOW - lanes.len() as u64 * STEP - HOP;
            for &t in times {
                // Arrivals in [t - budget, t] after walking can all use
                // the whole certified window. Split at the cycle boundary.
                let end = (t + PERIOD - walk) % PERIOD;
                if budget >= PERIOD {
                    return true;
                }
                arrivals.push((end.saturating_sub(budget), end));
                if end < budget {
                    arrivals.push((PERIOD + end - budget, PERIOD))
                }
            }
        }
        arrivals.sort_unstable();
        let mut reach = 0;
        for (from, to) in arrivals {
            if from > reach {
                return false;
            }
            reach = reach.max(to);
        }
        reach == PERIOD
    })
}

// Keep only the inputs needed to rebuild a lane outside the active window.
// A track's direction can be overridden after generation to separate signals.
#[derive(Clone, Copy)]
enum Plan {
    Bank { blocks: u16, decor: u32 },
    Hazard { kind: Kind, seed: u64, east: bool },
}

impl Plan {
    fn record(lane: &Lane) -> Self {
        if lane.kind == Bank {
            Self::Bank {
                blocks: lane.blocks,
                decor: lane.decor,
            }
        } else {
            Self::Hazard {
                kind: lane.kind,
                seed: lane.seed,
                east: lane.speed > 0.,
            }
        }
    }
    fn build(self, row: i32) -> Lane {
        match self {
            Self::Bank { blocks, decor } => Lane::bank(blocks, decor),
            Self::Hazard { kind, seed, east } => {
                let mut lane = Lane::generate(kind, 1 + row as u32 / 15, &mut Random(seed));
                if kind == Track {
                    lane.speed = if east { TRAIN_SPEED } else { -TRAIN_SPEED };
                }
                lane
            }
        }
    }
}

#[derive(Clone)]
pub struct Course {
    rng: Random,
    plans: Vec<Plan>,
    focus: i32,
    base: i32,
    rows: VecDeque<Lane>,
    wrecks: Vec<Wreck>,
}
impl Course {
    pub fn new(seed: u64) -> Self {
        let mut rng = Random(seed);
        let rows: VecDeque<_> = (0..3).map(|_| Lane::bank(0, rng.next_u32())).collect();
        let plans = rows.iter().map(Plan::record).collect();
        let mut course = Self {
            rng,
            plans,
            focus: 0,
            base: 0,
            rows,
            wrecks: vec![],
        };
        course.prepare(0);
        course
    }
    pub fn lane(&self, row: i32) -> &Lane {
        &self.rows[(row - self.base) as usize]
    }
    pub fn focus(&self) -> i32 {
        self.focus
    }
    pub fn prepare(&mut self, focus: i32) {
        self.focus = focus;
        let first = (focus - 32).max(0);
        let last = focus + 48;
        // Extend before pruning so a replay can jump straight to a distant
        // row. Only new groups get to consume the course's random stream.
        while self.base + self.rows.len() as i32 <= last {
            let next = self.base + self.rows.len() as i32;
            if let Some(plan) = self.plans.get(next as usize) {
                self.rows.push_back(plan.build(next));
            } else {
                let start = self.rows.len();
                self.group();
                self.plans
                    .extend(self.rows.range(start..).map(Plan::record));
            }
        }
        while self.base < first {
            self.rows.pop_front();
            self.base += 1
        }
        while self.base > first {
            self.base -= 1;
            self.rows
                .push_front(self.plans[self.base as usize].build(self.base));
        }
        self.rows.truncate((last - first + 1) as usize);
        // Rebuilt lanes start clean. Put earlier bodies back in the road.
        self.restore_jams();
    }
    fn river_fits(&self, pending: &[Kind]) -> bool {
        // Count both accepted rows and the unfinished group. A level
        // boundary is a bank, but it doesn't reset the 15-row limit.
        let mut recent = pending
            .iter()
            .rev()
            .copied()
            .chain(self.rows.iter().rev().map(|lane| lane.kind))
            .take(14)
            .map(|kind| matches!(kind, Logs | Stones));
        if recent.clone().filter(|&wet| wet).count() >= 3 {
            return false;
        }
        if recent.next() == Some(true) {
            // A second row can finish this river.
            recent.next() != Some(true)
        } else {
            // A new river needs four intervening dry rows.
            !recent.take(3).any(|wet| wet)
        }
    }
    fn group(&mut self) {
        let row = self.base + self.rows.len() as i32;
        let level = 1 + row as u32 / 15;
        let within = row % 15;
        if within == 0 {
            self.rows.push_back(Lane::bank(0, self.rng.next_u32()));
            return;
        }
        let max = match level {
            1 | 2 => 2,
            3 | 4 => 3,
            _ => 4,
        };
        let count = (1 + self.rng.pick(max)).min((15 - within) as u32) as usize;
        let mut kinds = vec![];
        for _ in 0..count {
            let kind = match level {
                1 => Road,
                2 => [Road, Road, Road, Road, Logs, Stones][self.rng.pick(6) as usize],
                _ => match self.rng.pick(10) {
                    0 => Logs,
                    1 => Stones,
                    2 | 3 => Track,
                    _ => Road,
                },
            };
            kinds.push(match kind {
                Track if kinds.contains(&Track) => Road,
                Logs | Stones if !self.river_fits(&kinds) => Road,
                _ => kind,
            });
        }
        if level == 2 && within == 1 {
            kinds = vec![Logs, Stones]
        }
        if level == 3 && within == 1 {
            kinds = vec![Track]
        }
        let rng = &mut self.rng;
        let open = within + kinds.len() as i32 == 15 || row == 31;
        let blocks = if open {
            0
        } else {
            match rng.pick(6) {
                0 => 1,
                1 => 256,
                2 => 1 << rng.pick(9),
                _ => 0,
            }
        };
        let exit = Lane::bank(blocks, rng.next_u32());
        let approach = self.rows.back().expect("course begins on grass");
        for _ in 0..16 {
            let mut lanes: Vec<_> = kinds
                .iter()
                .map(|k| Lane::generate(*k, level, rng))
                .collect();
            // With just one bank between tracks, a second post on the same
            // side would sit under the first arrow. Choose the opposite
            // approach before validating the timing of the new group.
            let previous = &self.rows[self.rows.len() - 2];
            if lanes[0].kind == Track && previous.kind == Track {
                lanes[0].speed = -previous.speed;
            }
            if !valid_group(&lanes, approach, &exit) {
                continue;
            }
            lanes.reverse();
            if valid_group(&lanes, &exit, approach) {
                self.rows.extend(lanes.into_iter().rev());
                self.rows.push_back(exit);
                return;
            }
        }
        self.rows.push_back(Lane::bank(0, rng.next_u32()));
    }
}

#[cfg(test)]
mod tests;
