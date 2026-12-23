//! Simulation time is measured in milliseconds of foreground play.
use crate::course::*;
pub use crate::settings::{Grave, Graves, Settings};
use crate::sound::Cue;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    Traffic,
    Water,
    Train,
    Drift,
}
pub(crate) const IMPACT_MS: u64 = 500;
pub(crate) const BLOODY_MS: u64 = 1200;
impl Cause {
    pub fn has_wheels(self) -> bool {
        matches!(self, Self::Traffic | Self::Train)
    }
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
    /// Nine Lives finished.
    Delivered,
    /// Lost in co-op, but the partner can still bring the body back.
    Down(Cause),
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
    /// Survivable. Moving bodywork draws blood in bloody mode.
    Side {
        moving: bool,
    },
    Fatal(Cause, f64),
}
/// Nine Lives ends on the bank after the third level.
pub const GOAL: i32 = 45;
pub const LIVES: u8 = 9;
/// Side bumps cost an ear, the tail and the pack, in that order.
pub const WOUNDS: u8 = 3;
const PRINTS: usize = 40;

/// How far the pack flies, in tiles. The report quotes what the screen shows.
pub(crate) fn pack_throw(cause: Cause, speed: f64) -> f64 {
    match cause {
        Cause::Traffic => 1.5 + 0.43 * speed.abs(),
        Cause::Train => 4.8,
        Cause::Water | Cause::Drift => 2.6,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Print {
    pub x: f64,
    pub row: i32,
    pub facing: Direction,
}

#[derive(Clone)]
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
    /// Foxes left in Nine Lives, counting the one in play.
    pub lives: Option<u8>,
    pub(crate) wounds: u8,
    pub(crate) wounded_at: u64,
    pub(crate) prints: Vec<Print>,
    /// Graves from before this run.
    pub(crate) haunts: Graves,
    /// Standing on a floating body instead of the log beside it.
    perched: bool,
    /// Dragging a partner. Every hop takes twice as long.
    pub(crate) hauling: bool,
    /// The row a co-op partner has to be dragged out of.
    pub(crate) fell_at: i32,
    /// The end of the latest hop that got anywhere.
    landed_at: Option<u64>,
}

#[derive(Clone, Copy)]
pub(crate) struct WaterLanding {
    pub row: i32,
    pub x: f64,
    pub time: u64,
}

impl Game {
    pub fn new(seed: u64, settings: Settings) -> Self {
        Self::on_course(seed, settings, Course::new(seed), Role::Solo)
    }
    pub(crate) fn on_course(seed: u64, settings: Settings, course: Course, role: Role) -> Self {
        Self {
            camera_start: course.focus() as f64,
            course,
            time: 0,
            x: 4.,
            y: 0.,
            score: 0,
            initial_best: settings.best,
            settings,
            bloody: false,
            role,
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
            camera_time: 0,
            seed,
            lives: None,
            wounds: 0,
            wounded_at: 0,
            prints: vec![],
            haunts: settings.graves,
            perched: false,
            hauling: false,
            fell_at: 0,
            landed_at: None,
        }
    }
    pub fn retry(&mut self) {
        let mut seeds = Random(self.seed);
        let seed = seeds.next_u32() as u64 | (seeds.next_u32() as u64) << 32;
        *self = Self {
            bloody: self.bloody,
            lives: self.lives.map(|_| LIVES),
            ..Self::new(seed, self.settings)
        }
    }
    pub fn toggle_nine_lives(&mut self) {
        if self.bloody && !self.started {
            self.lives = if self.lives.is_none() {
                Some(LIVES)
            } else {
                None
            };
        }
    }
    pub(crate) fn foxes_used(&self) -> u8 {
        self.lives.map_or(0, |left| LIVES + 1 - left)
    }
    pub(crate) fn grounded(&self) -> bool {
        self.mode == Mode::Play && self.hop.is_none()
    }
    pub(crate) fn landed_now(&self) -> bool {
        self.grounded() && self.landed_at == Some(self.time)
    }
    fn recovery(&self) -> u64 {
        if self.hauling {
            2 * STEP - HOP
        } else {
            STEP - HOP
        }
    }
    pub(crate) fn wound_age(&self) -> Option<u64> {
        (self.wounds > 0).then(|| self.time - self.wounded_at)
    }
    /// Back to the start of the same course, with the clock still running.
    fn send_next_fox(&mut self, left: u8) {
        self.lives = Some(left);
        self.mode = Mode::Play;
        self.x = 4.;
        self.y = 0.;
        self.facing = Direction::Up;
        self.wounds = 0;
        self.ready = self.time;
        self.water_landing = None;
        self.bump_until = 0;
        self.course.prepare(0);
        self.camera_start = 0.;
        self.camera_time = self.time;
        self.cues.push(Cue::Start);
    }
    fn finish_impact(&mut self, cause: Cause) {
        self.mode = match (self.role, self.lives) {
            (Role::Fox | Role::Rabbit, _) if self.bloody => Mode::Down(cause),
            (Role::Solo, Some(left)) if left > 1 => {
                self.send_next_fox(left - 1);
                return;
            }
            _ => Mode::Result(cause),
        };
    }
    /// Knock a standing character one tile, ready or not.
    pub(crate) fn shove(&mut self, dir: Direction, by: &Game) {
        if !self.grounded() {
            return;
        }
        self.queued = None;
        self.ready = self.time;
        self.command_with(dir, Some(by));
        self.cues.push(Cue::Shove);
    }
    /// Stand up again beside the partner who made it to the bank.
    pub(crate) fn revive(&mut self, by: &Game) {
        self.mode = Mode::Play;
        self.x = by.x;
        self.y = by.y;
        self.facing = by.facing;
        self.ready = self.time;
        self.water_landing = None;
        self.perched = false;
        self.bump_until = 0;
        let row = by.y as i32;
        self.course.prepare(by.course.focus());
        if row > self.score {
            self.score = row;
        }
        self.cues.push(Cue::Revive);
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
            ((self.ready - self.time) as f64 / (STEP - HOP) as f64).min(1.)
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
        self.perched = false;
        self.ready = self.time + HOP + self.recovery();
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
        if self.role == Role::Solo {
            let row = self.fallen_row();
            if self.lives.is_some() {
                self.course.leave_body(row, self.x, self.time);
            } else {
                self.settings.bury(row, self.x, cause);
            }
        }
        self.perched = false;
        let (duration, cue) = if self.bloody {
            (BLOODY_MS, Cue::Gore(cause))
        } else {
            (IMPACT_MS, Cue::Loss(cause))
        };
        self.mode = Mode::Impact(cause, duration);
        self.cues.clear();
        self.cues.push(cue);
    }
    /// A bumper can catch a hop closer to the bank than to its own lane.
    pub(crate) fn fallen_row(&self) -> i32 {
        let near = self.y.round() as i32;
        let far = self.y.floor() as i32 + self.y.ceil() as i32 - near;
        if self.course.lane(near).kind == Kind::Bank {
            far
        } else {
            near
        }
    }
    fn touchdown(&mut self) {
        let row = self.y as i32;
        let lane = self.course.lane(row);
        if matches!(lane.kind, Kind::Logs | Kind::Stones) {
            if !lane.supports(self.time, self.x) {
                if !self.course.floats(row, self.x) {
                    self.lose(Cause::Water, lane.speed);
                    return;
                }
                self.perched = true;
            }
            self.water_landing = Some(WaterLanding {
                row,
                x: self.x,
                time: self.time,
            });
        }
        self.cues.push(match lane.kind {
            _ if self.perched => Cue::Squelch,
            Kind::Logs => Cue::Wood,
            Kind::Stones => Cue::Click,
            _ => Cue::Step,
        });
        if self.wounds > 0 && matches!(lane.kind, Kind::Bank | Kind::Road | Kind::Track) {
            if self.prints.len() == PRINTS {
                self.prints.remove(0);
            }
            self.prints.push(Print {
                x: self.x,
                row,
                facing: self.facing,
            });
        }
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
            if self.role == Role::Solo && self.lives.is_none() && self.score > self.settings.best {
                if self.settings.best == self.initial_best {
                    self.record_until = self.time + 1000;
                    self.cues.push(Cue::Best)
                }
                self.settings.best = self.score;
            }
        }
        if self.lives.is_some() && row >= GOAL {
            let used = self.foxes_used();
            if self.settings.fewest == 0 || used < self.settings.fewest {
                self.settings.fewest = used;
            }
            self.queued = None;
            self.mode = Mode::Delivered;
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
        let edge = if self.hop.is_some() || self.perched || lane.kind != Kind::Logs {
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
            lane.visit_moving(self.time, -2., 10., |b, speed| {
                let parked = speed == 0.;
                if parked && (self.hop.is_none() || self.stumble_at.is_some()) {
                    return;
                }
                let dx = speed * dt as f64 / 1000.;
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
                let contact = if parked
                    || (entering
                        && lane.kind == Kind::Road
                        && !lane.hunted()
                        && along.abs() < half.0 - 1e-10)
                {
                    Contact::Side { moving: !parked }
                } else {
                    Contact::Fatal(cause, speed)
                };
                if first.is_none_or(|(old, kind)| {
                    t < old - 1e-10
                        || ((t - old).abs() < 1e-10 && matches!(kind, Contact::Side { .. }))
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
                    if ms < left {
                        self.mode = Mode::Impact(cause, left - ms);
                        break;
                    }
                    self.finish_impact(cause);
                    ms -= left;
                    continue;
                }
                Mode::Down(_) => {
                    self.time += ms;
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
                let speed = if lane.kind == Kind::Logs && !self.perched {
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
                    Contact::Side { moving } => {
                        self.stumble_at = Some(self.time);
                        self.cues.push(Cue::Bump);
                        if self.bloody && moving && self.wounds < WOUNDS {
                            self.wounds += 1;
                            self.wounded_at = self.time;
                            self.cues.push(Cue::Rip);
                        }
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
                if self.stumble_at.is_none() {
                    self.landed_at = Some(self.time);
                }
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
