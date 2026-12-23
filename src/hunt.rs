//! Behind the wheel of whatever ended the run. The foxes are ordinary
//! games on a one-lane course, so they die by the ordinary collision code.
use crate::course::{Body, Course, Kind, Random, STEP};
use crate::game::{Cause, Direction, Game, Mode, Role, Settings};
use crate::sound::Cue;

/// The lane under control, far enough in to hide arrivals below the screen.
pub const ROW: i32 = 12;
const SHIFT_MS: u64 = 30_000;
const FOXES: usize = 8;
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
        Self::new(
            self.body,
            self.cause,
            self.direction,
            self.stage.settings,
            seed,
        )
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
        let prey = (0..FOXES)
            .map(|i| {
                Prey {
                    game: stage.clone(),
                    think: 0,
                    nerve: 0.,
                }
                .placed(i, 9 - i as i32)
            })
            .collect();
        let mut hunt = Self {
            stage,
            throttle: false,
            kills: 0,
            left: SHIFT_MS,
            speed: 0.,
            prey,
            body,
            direction,
            cause,
            state: Stage::Running,
            rng: Random(seed ^ 0x6a09_e667),
        };
        for fox in &mut hunt.prey {
            fox.nerve = nerve(&mut hunt.rng);
        }
        hunt.stage.cues.push(Cue::Start);
        hunt
    }

    pub fn running(&self) -> bool {
        self.state == Stage::Running
    }
    /// Milliseconds since the shift began.
    pub fn age(&self) -> u64 {
        SHIFT_MS - self.left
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
        self.prey.iter().map(|p| &p.game)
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
        self.stage.time += dt;
        for i in 0..self.prey.len() {
            let (body, direction) = (self.body, self.direction);
            let fox = &mut self.prey[i];
            fox.game.course.drive(ROW, body, velocity, direction);
            let alive = fox.game.mode == Mode::Play;
            fox.game.advance(dt);
            if alive && matches!(fox.game.mode, Mode::Impact(..)) {
                self.kills += 1;
            }
            fox.decide(body, velocity, &mut self.rng);
            // Hops of the living would drown out the engine.
            for cue in fox.game.cues.drain(..) {
                if cue.is_gore() || matches!(cue, Cue::Rip | Cue::Bump) {
                    self.stage.cues.push(cue);
                }
            }
            let gone = matches!(fox.game.mode, Mode::Result(_)) || fox.game.y > f64::from(ROW + 9);
            if gone {
                let taken: Vec<_> = self.prey.iter().map(|p| p.game.x as i32).collect();
                let mut col = self.rng.next_u32() as i32 & 7;
                while taken.contains(&col) {
                    col = (col + 1) % 9;
                }
                let mut game = self.stage.clone();
                game.cues.clear();
                let mut fox = Prey {
                    game,
                    think: self.stage.time,
                    nerve: nerve(&mut self.rng),
                }
                .placed(i, 1);
                fox.game.x = f64::from(col);
                self.prey[i] = fox;
            }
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

fn nerve(rng: &mut Random) -> f64 {
    // Crossing takes about 0.4 s. The boldest foxes round that down.
    0.24 + f64::from(rng.next_u32() % 100) * 0.006
}

impl Prey {
    fn placed(mut self, i: usize, row: i32) -> Self {
        self.game.x = [1., 4., 7., 2., 6., 3., 8., 5.][i];
        self.game.y = f64::from(row.max(1));
        self
    }

    fn decide(&mut self, body: Body, velocity: f64, rng: &mut Random) {
        let g = &mut self.game;
        if !g.grounded() || g.time < self.think {
            return;
        }
        if g.y as i32 == ROW - 1 {
            // Judge the gap by the current speed. Foxes have no concept of
            // an accelerator, which is the driver's whole advantage.
            let ahead = (g.x - body.x) * velocity.signum() - body.len / 2. - 0.25;
            let passed = ahead < -body.len - 0.5;
            let covering = ((g.x - body.x).abs() - body.len / 2.) < 0.6;
            let clear = if velocity == 0. {
                !covering
            } else {
                // A speeding driver earns extra respect. A slow one, contempt.
                let caution = self.nerve + 0.14 * (velocity.abs() - 2.).max(0.);
                passed || (ahead > 0. && ahead / velocity.abs() > caution)
            };
            if !clear {
                self.think = g.time + 60;
                return;
            }
        }
        let kerb = g.y as i32 == ROW - 1;
        g.command(Direction::Up);
        // Amble up to the kerb, then get out of there. Every other fox
        // stops to look at the headlights first.
        let pause = rng.next_u32();
        self.think = g.time
            + STEP
            + match g.y as i32 {
                _ if kerb && pause.is_multiple_of(2) => 200 + u64::from(pause >> 8) % 500,
                ROW.. => 0,
                _ if kerb => 0,
                _ => u64::from(pause) % 140,
            };
    }
}

#[cfg(test)]
mod tests;
