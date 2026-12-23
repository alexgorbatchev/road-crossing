//! Simulation time is measured in milliseconds of foreground play.
use crate::course::*;
use crate::sound::Cue;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cause {
    Traffic,
    Water,
    Train,
    Drift,
}
pub(crate) const IMPACT_MS: u64 = 500;
pub(crate) const BLOODY_MS: u64 = 1200;
impl Cause {
    /// The sound and the debris use the same contact, bite or suction beat.
    pub(crate) fn burst_ms(self) -> u64 {
        match self {
            Self::Traffic => 65,
            Self::Train => 20,
            Self::Water => 250,
            Self::Drift => 340,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Play,
    Choose,
    Pause,
    Confirm,
    Countdown(u64),
    Impact(Cause, u64),
    Result(Cause),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Solo,
    Racer(usize),
    Fox,
    Rabbit,
}
#[derive(Clone, Copy, Debug)]
struct Hop {
    facing_at_takeoff: Option<Direction>,
    start: u64,
    from: (f64, f64),
    to: (f64, f64),
}
impl Hop {
    fn position(self, time: u64, stumble_at: Option<u64>) -> (f64, f64) {
        // Reverse just the ground path. Keep the original arc, landing
        // instant and input window even when taking off from a moving log.
        let t = if let Some(at) = stumble_at {
            let landing = self.start + HOP;
            let contact = (at - self.start) as f64 / HOP as f64;
            contact * (landing - time) as f64 / (landing - at) as f64
        } else {
            (time - self.start) as f64 / HOP as f64
        };
        (
            self.from.0 + (self.to.0 - self.from.0) * t,
            self.from.1 + (self.to.1 - self.from.1) * t,
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Contact {
    Side,
    Fatal(Cause, f64),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub best: i32,
    pub muted: bool,
}
impl Settings {
    pub fn load(s: &str) -> Self {
        let mut words = s.split_whitespace();
        let best = words
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or_default()
            .max(0);
        Self {
            best,
            muted: words.next() == Some("off"),
        }
    }
    pub fn save(self) -> String {
        format!("{} {}\n", self.best, if self.muted { "off" } else { "on" })
    }
}

pub struct Game {
    pub course: Course,
    pub time: u64,
    pub x: f64,
    pub y: f64,
    pub score: i32,
    pub initial_best: i32,
    pub settings: Settings,
    pub bloody: bool,
    pub(crate) role: Role,
    pub(crate) wait_until: u64,
    pub(crate) impact_speed: f64,
    pub mode: Mode,
    pub facing: Direction,
    pub started: bool,
    pub edge: i32,
    pub cues: Vec<Cue>,
    pub bump_until: u64,
    pub level_until: u64,
    pub record_until: u64,
    hop: Option<Hop>,
    water_landing: Option<WaterLanding>,
    stumble_at: Option<u64>,
    ready: u64,
    queued: Option<Direction>,
    camera_start: f64,
    camera_time: u64,
    pub(crate) seed: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct WaterLanding {
    pub row: i32,
    pub x: f64,
    pub time: u64,
}

impl Game {
    pub fn new(seed: u64, settings: Settings) -> Self {
        Self {
            course: Course::new(seed),
            time: 0,
            x: 4.,
            y: 0.,
            score: 0,
            initial_best: settings.best,
            settings,
            bloody: false,
            role: Role::Solo,
            wait_until: 0,
            impact_speed: 0.,
            mode: Mode::Play,
            facing: Direction::Up,
            started: false,
            edge: 0,
            cues: vec![],
            bump_until: 0,
            level_until: 0,
            record_until: 0,
            hop: None,
            water_landing: None,
            stumble_at: None,
            ready: 0,
            queued: None,
            camera_start: 0.,
            camera_time: 0,
            seed,
        }
    }
    pub fn retry(&mut self) {
        let mut seeds = Random(self.seed);
        let seed = seeds.next_u32() as u64 | (seeds.next_u32() as u64) << 32;
        *self = Self {
            bloody: self.bloody,
            ..Self::new(seed, self.settings)
        }
    }
    pub fn pause(&mut self) {
        if matches!(self.mode, Mode::Play | Mode::Countdown(_)) {
            self.queued = None;
            self.cues.clear();
            self.mode = Mode::Pause;
        }
    }
    pub fn resume(&mut self) {
        self.mode = if self.started {
            Mode::Countdown(3000)
        } else {
            Mode::Play
        };
    }
    pub fn camera(&self) -> f64 {
        let t = ((self.time - self.camera_time) as f64 / 350.).min(1.);
        self.camera_start + (self.course.focus() as f64 - self.camera_start) * t * t * (3. - 2. * t)
    }
    pub fn level(&self) -> i32 {
        1 + self.score / 15
    }
    pub(crate) fn takeoff(&self) -> Option<(Option<Direction>, u64)> {
        self.hop.map(|h| (h.facing_at_takeoff, self.time - h.start))
    }
    pub(crate) fn water_landing(&self) -> Option<WaterLanding> {
        // The previous support can still be moving after a buffered takeoff.
        // Two landings are always at least one step apart.
        let at = self.hop.map_or(self.time, |hop| hop.start);
        self.water_landing.filter(|hit| at - hit.time < STEP)
    }
    pub(crate) fn footing(&self) -> (f64, i32, u64) {
        self.hop.map_or((self.x, self.y as i32, self.time), |h| {
            (h.from.0, h.from.1 as i32, h.start)
        })
    }
    pub(crate) fn stumble_progress(&self) -> Option<f64> {
        self.stumble_at
            .map(|at| (self.time - at) as f64 / (self.ready - at) as f64)
    }
    pub fn height(&self) -> f64 {
        self.hop.map_or(0., |h| {
            let t = (self.time - h.start) as f64 / HOP as f64;
            2. * t * (1. - t)
        })
    }
    pub fn squash(&self) -> f64 {
        if self.hop.is_none() && self.ready > self.time {
            (self.ready - self.time) as f64 / (STEP - HOP) as f64
        } else {
            0.
        }
    }
    pub fn command(&mut self, dir: Direction) {
        self.command_with(dir, None)
    }
    pub(crate) fn command_with(&mut self, dir: Direction, partner: Option<&Game>) {
        if self.mode != Mode::Play {
            return;
        }
        if self.time < self.ready {
            if self.ready - self.time <= 100 && self.queued.is_none() {
                self.queued = Some(dir)
            }
            return;
        }
        let row = self.y as i32;
        // Integrating a current in differently sized frames can leave a
        // half-column tie a few ulps from the mathematical midpoint.
        let col = (self.x - 0.5 - 1e-10).ceil().clamp(0., 8.);
        let (x, y) = match dir {
            Direction::Up => (col, row + 1),
            Direction::Down => (col, row - 1),
            Direction::Left => (self.x - 1., row),
            Direction::Right => (self.x + 1., row),
        };
        if !(LEFT - 1e-10..=RIGHT + 1e-10).contains(&x)
            || y < 0
            || self.course.lane(y).blocked(x as i32)
        {
            self.bump_until = self.time + 120;
            self.cues.push(Cue::Bump);
            return;
        }
        if row != y
            && let Some(other) = partner
            && !self.can_cross(row, y, other)
        {
            self.wait_until = self.time + 1000;
            self.bump_until = self.time + 120;
            self.cues.push(Cue::Bump);
            return;
        }
        self.wait_until = 0;
        self.hop = Some(Hop {
            facing_at_takeoff: self.started.then_some(self.facing),
            start: self.time,
            from: (self.x, self.y),
            to: (x.clamp(LEFT, RIGHT), y as f64),
        });
        self.started = true;
        self.facing = dir;
        self.edge = 0;
        self.ready = self.time + STEP;
        self.cues.push(if self.role == Role::Rabbit {
            Cue::RabbitHop
        } else {
            Cue::Hop
        });
    }
    // Reserve both banks before anyone enters a crossing. The widest group
    // has four hazards. Neither partner can use up the other's escape route
    // during a hop, a buffered move, or a deflection back to the near bank.
    fn can_cross(&self, from: i32, to: i32, other: &Game) -> bool {
        if self.course.lane(from).kind != Kind::Bank {
            return true;
        }
        let dir = (to - from).signum();
        let bank = |mut row, step| {
            while self.course.lane(row).kind != Kind::Bank {
                row += step;
            }
            row
        };
        let near = other.hop.map_or(other.y, |h| {
            if dir > 0 {
                h.from.1.min(h.to.1)
            } else {
                h.from.1.max(h.to.1)
            }
        });
        (bank(to, dir) - bank(near as i32, -dir)) * dir <= 6
    }

    fn lose(&mut self, cause: Cause, speed: f64) {
        self.hop = None;
        self.stumble_at = None;
        self.edge = 0;
        self.queued = None;
        // A mid-hop hit can belong to either lane, even the one further
        // away from the courier's centre. Retain the actual collider's motion.
        self.impact_speed = speed;
        let (duration, cue) = if self.bloody {
            (BLOODY_MS, Cue::Gore(cause))
        } else {
            (IMPACT_MS, Cue::Loss(cause))
        };
        self.mode = Mode::Impact(cause, duration);
        self.cues.clear();
        self.cues.push(cue);
    }
    fn touchdown(&mut self) {
        let row = self.y as i32;
        let lane = self.course.lane(row);
        if matches!(lane.kind, Kind::Logs | Kind::Stones) {
            if !lane.supports(self.time, self.x) {
                self.lose(Cause::Water, lane.speed);
                return;
            }
            self.water_landing = Some(WaterLanding {
                row,
                x: self.x,
                time: self.time,
            });
        }
        self.cues.push(match lane.kind {
            Kind::Logs => Cue::Wood,
            Kind::Stones => Cue::Click,
            _ => Cue::Step,
        });
        // Allow a one-row dodge without scrolling. A longer retreat
        // keeps the next landing visible, even in the leftmost column.
        let focus = self.course.focus().clamp(row, row + 1);
        if focus != self.course.focus() {
            self.camera_start = self.camera();
            self.camera_time = self.time;
            self.course.prepare(focus);
        }
        if row > self.score {
            self.score = row;
            if self.score % 15 == 0 {
                self.level_until = self.time + 950
            }
            if self.role == Role::Solo && self.score > self.settings.best {
                if self.settings.best == self.initial_best {
                    self.record_until = self.time + 1000;
                    self.cues.push(Cue::Best)
                }
                self.settings.best = self.score;
            }
        }
    }
    pub(crate) fn warning_rows(&self) -> std::ops::RangeInclusive<i32> {
        let focus = self.course.focus();
        (focus - 2).max(0)..=focus + 7
    }
    fn warn(&mut self, previous: u64) {
        for row in self.warning_rows() {
            let lane = self.course.lane(row);
            if lane.kind != Kind::Track {
                continue;
            }
            let a = lane.clock(previous);
            let b = lane.clock(self.time);
            if b < a || (a < 500 && b >= 500) {
                self.cues.push(Cue::Bell)
            }
        }
        let lane = self.course.lane(self.y as i32);
        let edge = if self.hop.is_some() || lane.kind != Kind::Logs {
            0
        } else if lane.speed > 0. && self.x >= RIGHT - 1. {
            1
        } else if lane.speed < 0. && self.x <= LEFT + 1. {
            -1
        } else {
            0
        };
        if self.edge == 0 && edge != 0 {
            self.cues.push(Cue::Tick)
        }
        self.edge = edge;
    }
    fn vehicle_contact(&self, x: f64, y: f64, dt: u64) -> Option<(f64, Contact)> {
        let mut first: Option<(f64, Contact)> = None;
        for row in self.y.min(y).floor() as i32..=self.y.max(y).ceil() as i32 {
            let lane = self.course.lane(row);
            let (cause, depth) = match lane.kind {
                Kind::Road => (Cause::Traffic, 0.65),
                Kind::Track => (Cause::Train, 0.70),
                _ => continue,
            };
            let entering = self
                .hop
                .is_some_and(|h| h.from.1 != h.to.1 && h.to.1 == row as f64);
            // Once deflected at the lane boundary, the courier only moves
            // away from it. Keep sweeping traffic in the takeoff lane.
            if entering && self.stumble_at.is_some() {
                continue;
            }
            let dx = lane.speed * dt as f64 / 1000.;
            lane.visit(self.time, -2., 10., |b| {
                let start = (self.x - b.x, self.y - row as f64);
                let end = (x - b.x - dx, y - row as f64);
                let half = (b.len / 2. + 0.25, depth);
                let Some(t) = sweep(start, end, half) else {
                    return;
                };
                // Only a crossing of the long edge with the two footprints
                // already overlapping along the road is a side bump. A bumper
                // arriving at the same instant wins, even in the other lane.
                let along = start.0 + (end.0 - start.0) * t;
                let contact = if entering && lane.kind == Kind::Road && along.abs() < half.0 - 1e-10
                {
                    Contact::Side
                } else {
                    Contact::Fatal(cause, lane.speed)
                };
                if first.is_none_or(|(old, kind)| {
                    t < old - 1e-10 || ((t - old).abs() < 1e-10 && kind == Contact::Side)
                }) {
                    first = Some((t, contact))
                }
            });
        }
        first
    }
    pub fn advance(&mut self, ms: u64) {
        self.advance_with(ms, None)
    }
    pub(crate) fn advance_with(&mut self, mut ms: u64, partner: Option<&Game>) {
        while ms > 0 {
            match self.mode {
                Mode::Play => {}
                Mode::Impact(cause, left) => {
                    self.time += ms.min(left);
                    self.mode = if ms >= left {
                        Mode::Result(cause)
                    } else {
                        Mode::Impact(cause, left - ms)
                    };
                    break;
                }
                Mode::Countdown(left) => {
                    if ms < left {
                        self.mode = Mode::Countdown(left - ms);
                        break;
                    }
                    self.mode = Mode::Play;
                    ms -= left;
                    continue;
                }
                _ => break,
            }
            let mut dt = ms.min(32);
            if let Some(h) = self.hop {
                dt = dt.min(h.start + HOP - self.time)
            } else if self.ready > self.time {
                dt = dt.min(self.ready - self.time)
            }
            let before = self.time;
            let (mut x, y) = if let Some(h) = self.hop {
                h.position(before + dt, self.stumble_at)
            } else {
                let lane = self.course.lane(self.y as i32);
                let speed = if lane.kind == Kind::Logs {
                    lane.speed
                } else {
                    0.
                };
                (self.x + speed * dt as f64 / 1000., self.y)
            };
            let first = if self.hop.is_none() && !(LEFT - 1e-10..=RIGHT + 1e-10).contains(&x) {
                Some((
                    (x.clamp(LEFT, RIGHT) - self.x) / (x - self.x),
                    Contact::Fatal(Cause::Drift, self.course.lane(self.y as i32).speed),
                ))
            } else {
                self.vehicle_contact(x, y, dt)
            };
            if let Some((t, contact)) = first {
                self.x += (x - self.x) * t;
                self.y += (y - self.y) * t;
                // A relative sweep can put an exact millisecond a few ulps
                // above an integer. Don't add a frame-dependent millisecond
                // to the effect clock in that case.
                let elapsed = (dt as f64 * t - 1e-8).ceil() as u64;
                self.time += elapsed;
                ms -= elapsed;
                match contact {
                    Contact::Side => {
                        self.stumble_at = Some(self.time);
                        self.cues.push(Cue::Bump);
                        self.warn(before);
                    }
                    Contact::Fatal(cause, speed) => self.lose(cause, speed),
                }
                continue;
            }
            if self.hop.is_none() {
                x = x.clamp(LEFT, RIGHT)
            }
            self.x = x;
            self.y = y;
            self.time += dt;
            ms -= dt;
            if self.hop.is_some_and(|h| h.start + HOP == self.time) {
                self.hop = None;
                self.touchdown();
            }
            if self.mode == Mode::Play {
                self.warn(before);
                if self.time == self.ready {
                    self.stumble_at = None;
                    if let Some(dir) = self.queued.take() {
                        self.command_with(dir, partner)
                    }
                }
            }
        }
    }
}

// Open slabs in relative ground coordinates. A single shared instant of
// tangency is safe, including at the end of the step.
fn sweep(start: (f64, f64), end: (f64, f64), half: (f64, f64)) -> Option<f64> {
    let (mut near, mut far) = (0f64, 1f64);
    for (a, b, r) in [(start.0, end.0, half.0), (start.1, end.1, half.1)] {
        let v = b - a;
        if v.abs() < 1e-12 {
            if a.abs() >= r - 1e-12 {
                return None;
            }
        } else {
            let (t, u) = ((-r - a) / v, (r - a) / v);
            near = near.max(t.min(u));
            far = far.min(t.max(u));
        }
    }
    (near + 1e-12 < far).then_some(near)
}

#[cfg(test)]
mod tests;
