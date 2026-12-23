//! Behind the wheel of whatever ended the run. The foxes are ordinary
//! games on a one-lane course, so they die by the ordinary collision code.
use crate::course::{Body, Course, Kind, Random, STEP};
use crate::game::{Cause, Direction, Game, Mode, Role, Settings};
use crate::sound::Cue;

/// The lane under control, far enough in to hide arrivals below the screen.
pub const ROW: i32 = 17;
const SHIFT_MS: u64 = 30_000;
const FOXES: usize = 8;
/// Least clearance a fox accepts, in seconds, and how much that varies.
const NERVE: (f64, f64) = (0.4, 0.6);
/// One fox in this many crosses without freezing in the headlights.
const FEARLESS: u32 = 4;
const STEP_MS: u64 = 8;
/// The vehicle leaves one side of the screen and returns on the other.
const EDGES: (f64, f64) = (-4., 14.);

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Running,
    Paused,
    Over,
}

struct Prey {
    game: Game,
    /// Foxes cross back and forth, so the ones that make it stay in play.
    heading: Direction,
    /// How many rows past the road this fox walks before turning back.
    stroll: i32,
    /// Hop again at this time, or look for a gap at the kerb.
    think: u64,
    /// Seconds of clearance this fox believes it needs.
    nerve: f64,
}

pub struct Hunt {
    /// Camera, clock and scenery. No character of its own.
    pub stage: Game,
    pub(crate) throttle: bool,
    pub kills: u16,
    pub left: u64,
    pub speed: f64,
    prey: Vec<Prey>,
    /// Everyone hit so far, left where they landed until the shift ends.
    remains: Vec<Game>,
    /// How long the pedal has been down, until its first release.
    practice: u64,
    /// The driver has used the pedal once and needs no more instructions.
    pub(crate) coached: bool,
    body: Body,
    direction: f64,
    cause: Cause,
    state: Stage,
    rng: Random,
}

impl Hunt {
    pub fn after(game: &Game, seed: u64) -> Option<Self> {
        let (Mode::Result(cause) | Mode::Impact(cause, _)) = game.mode else {
            return None;
        };
        if !cause.has_wheels() {
            return None;
        }
        // Climb into the very vehicle parked on top of the remains.
        let row = game.fallen_row();
        let mut nearest = Body {
            x: game.x,
            len: if cause == Cause::Train { 12. } else { 1.4 },
            paint: 0,
        };
        let at = game.time.saturating_sub(crate::game::BLOODY_MS);
        let mut distance = f64::MAX;
        for row in [row, row + 1, (row - 1).max(0)] {
            let lane = game.course.lane(row);
            let kind = if cause == Cause::Train {
                Kind::Track
            } else {
                Kind::Road
            };
            if lane.kind != kind || lane.speed.signum() != game.impact_speed.signum() {
                continue;
            }
            lane.visit(at, -4., 12., |b| {
                let gap = (b.x - game.x).abs() - b.len / 2.;
                if gap < distance {
                    distance = gap;
                    nearest = b;
                }
            });
        }
        Some(Self::new(
            nearest,
            cause,
            if game.impact_speed < 0. { -1. } else { 1. },
            game.settings,
            seed,
        ))
    }

    pub fn again(&self, seed: u64) -> Self {
        Self {
            coached: self.coached,
            ..Self::new(
                self.body,
                self.cause,
                self.direction,
                self.stage.settings,
                seed,
            )
        }
    }

    fn new(mut body: Body, cause: Cause, direction: f64, settings: Settings, seed: u64) -> Self {
        let kind = if cause == Cause::Train {
            Kind::Track
        } else {
            Kind::Road
        };
        body.x = if direction > 0. {
            EDGES.0 - body.len / 2.
        } else {
            EDGES.1 + body.len / 2.
        };
        let mut course = Course::arena(seed, ROW, kind);
        course.drive(ROW, body, 0., direction);
        let mut stage = Game::on_course(seed, settings, course, Role::Racer(0));
        stage.bloody = true;
        stage.started = true;
        let mut rng = Random(seed ^ 0x6a09_e667);
        let prey = (0..FOXES)
            .map(|i| {
                let x = [1., 4., 7., 2., 6., 3., 8., 5.][i];
                Prey::new(&stage, x, ROW - 3 - i as i32, &mut rng)
            })
            .collect();
        let mut hunt = Self {
            stage,
            throttle: false,
            kills: 0,
            left: SHIFT_MS,
            speed: 0.,
            prey,
            remains: vec![],
            practice: 0,
            coached: false,
            body,
            direction,
            cause,
            state: Stage::Running,
            rng,
        };
        hunt.stage.cues.push(Cue::Start);
        hunt
    }

    pub fn running(&self) -> bool {
        self.state == Stage::Running
    }
    pub fn over(&self) -> bool {
        self.state == Stage::Over
    }
    pub fn train(&self) -> bool {
        self.cause == Cause::Train
    }
    pub(crate) fn pause(&mut self) {
        self.throttle = false;
        self.stage.cues.clear();
        if self.running() {
            self.state = Stage::Paused;
        }
    }
    pub(crate) fn resume(&mut self) {
        if self.state == Stage::Paused {
            self.state = Stage::Running;
        }
    }
    pub(crate) fn foxes(&self) -> impl Iterator<Item = &Game> {
        self.prey.iter().map(|p| &p.game).chain(&self.remains)
    }
    #[cfg(test)]
    pub(crate) fn line_up(&mut self, row: f64) {
        for fox in &mut self.prey {
            fox.game.y = row;
        }
    }
    /// Where the vehicle is across the strip, from 0 to 1.
    pub(crate) fn pan(&self) -> f64 {
        ((self.body.x + 1.) * 0.1).clamp(0., 1.)
    }
    pub(crate) fn top_speed(&self) -> f64 {
        if self.train() { 14. } else { 8. }
    }

    pub(crate) fn advance(&mut self, mut ms: u64) {
        while ms > 0 && self.running() {
            let dt = ms.min(STEP_MS).min(self.left);
            self.tick(dt);
            ms -= dt;
            self.left -= dt;
            if self.left == 0 {
                self.state = Stage::Over;
                self.throttle = false;
                self.stage.settings.kills = self.stage.settings.kills.max(self.kills);
            }
        }
    }

    fn tick(&mut self, dt: u64) {
        let seconds = dt as f64 / 1000.;
        // A train picks up speed slowly and gives it up more slowly still.
        let (pull, brake) = if self.train() { (11., 5.) } else { (22., 16.) };
        self.speed = if self.throttle {
            (self.speed + pull * seconds).min(self.top_speed())
        } else {
            (self.speed - brake * seconds).max(0.)
        };
        let velocity = self.speed * self.direction;
        if self.throttle {
            self.practice += dt;
        } else {
            // A brush of the pedal teaches nobody anything.
            self.coached |= self.practice >= 300;
        }
        self.stage.time += dt;
        for victim in &mut self.remains {
            victim.advance(dt);
            self.stage.cues.append(&mut victim.cues);
        }
        for i in 0..self.prey.len() {
            let (body, direction) = (self.body, self.direction);
            let fox = &mut self.prey[i];
            fox.game.course.drive(ROW, body, velocity, direction);
            fox.game.advance(dt);
            if fox.game.mode == Mode::Play {
                fox.decide(body, velocity, &mut self.rng);
                // Hops of the living would drown out the engine.
                fox.game.cues.clear();
                continue;
            }
            self.kills += 1;
            self.stage
                .cues
                .extend(fox.game.cues.drain(..).filter(|c| c.is_gore()));
            // The next fox sets off at once, from below the screen.
            let taken: Vec<_> = self.prey.iter().map(|p| p.game.x as i32).collect();
            let mut col = self.rng.next_u32() as i32 & 7;
            while taken.contains(&col) {
                col = (col + 1) % 9;
            }
            let next = Prey::new(&self.stage, f64::from(col), 1, &mut self.rng);
            self.remains
                .push(std::mem::replace(&mut self.prey[i], next).game);
        }
        self.body.x += velocity * seconds;
        let half = self.body.len / 2.;
        let span = EDGES.1 - EDGES.0 + self.body.len;
        if self.body.x > EDGES.1 + half {
            self.body.x -= span;
        } else if self.body.x < EDGES.0 - half {
            self.body.x += span;
        }
        self.stage
            .course
            .drive(ROW, self.body, velocity, self.direction);
    }
}

impl Prey {
    fn new(stage: &Game, x: f64, row: i32, rng: &mut Random) -> Self {
        let mut game = stage.clone();
        game.cues.clear();
        // Every victim falls apart differently.
        game.seed = rng.next_u32().into();
        game.x = x;
        game.y = f64::from(row);
        Self {
            think: game.time,
            game,
            heading: Direction::Up,
            stroll: 2 + (rng.next_u32() % 3) as i32,
            // Crossing takes about 0.4 s. Most foxes round that down.
            nerve: NERVE.0 + f64::from(rng.next_u32() % 100) * 0.01 * NERVE.1,
        }
    }

    fn decide(&mut self, body: Body, velocity: f64, rng: &mut Random) {
        let g = &mut self.game;
        if !g.grounded() || g.time < self.think {
            return;
        }
        // Rows left to the road. Negative once it is behind.
        let ahead = if self.heading == Direction::Up {
            ROW - g.y as i32
        } else {
            g.y as i32 - ROW
        };
        let pause = rng.next_u32();
        if ahead <= -self.stroll {
            self.heading = if self.heading == Direction::Up {
                Direction::Down
            } else {
                Direction::Up
            };
            self.stroll = 2 + (pause % 3) as i32;
            self.think = g.time + 200 + u64::from(pause >> 8) % 400;
            return;
        }
        if ahead == 1 {
            // Judge the gap by the current speed. Foxes have no concept of
            // an accelerator, which is the driver's whole advantage.
            let gap = (g.x - body.x) * velocity.signum() - body.len / 2. - 0.25;
            let passed = gap < -body.len - 0.5;
            let covering = ((g.x - body.x).abs() - body.len / 2.) < 0.6;
            let clear = if velocity == 0. {
                !covering
            } else {
                passed || (gap > 0. && gap / velocity.abs() > self.nerve)
            };
            if !clear {
                self.think = g.time + 60;
                return;
            }
        }
        g.command(self.heading);
        self.think = g.time
            + STEP
            + match ahead {
                // Most of them stop to look at the headlights.
                1 if !pause.is_multiple_of(FEARLESS) => 200 + u64::from(pause >> 8) % 600,
                // Run to the scene, amble up to the kerb, then get across.
                0 | 1 | 6.. => 0,
                _ => u64::from(pause) % 140,
            };
    }
}

#[cfg(test)]
mod tests;
