//! Touch ownership and layout share logical Android dp coordinates.
use crate::course::Random;
use crate::game::{Direction, Game, Mode};
mod duo;
pub use duo::{Duo, DuoMode, DuoStage};

#[derive(Default, Clone, Copy)]
pub struct Layout {
    pub w: f64,
    pub h: f64,
    pub top: f64,
    pub bottom: f64,
}

#[derive(Clone, Copy)]
pub struct Touch {
    pub id: i32,
    pub phase: Phase,
    pub x: f64,
    pub y: f64,
    pub time: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Down,
    Additional,
    Move,
    Up,
    Cancel,
}

pub enum Event {
    Touch(Touch),
    Back,
    Focus(bool),
    Insets(f64, f64),
}

/// Apply Android events and foreground time in their original order. No
/// wall-clock duration may enter the simulation while focus is elsewhere.
pub struct Session {
    pub game: Game,
    pub layout: Layout,
    pub active: bool,
    pub duo: Option<Box<Duo>>,
    gesture: Gesture,
    duo_seeds: Random,
}
impl Session {
    pub fn new(game: Game) -> Self {
        Self {
            duo_seeds: Random(game.seed ^ 0x95d9_6f36_75c4_2b17),
            game,
            layout: Layout {
                top: 36.,
                ..Default::default()
            },
            active: true,
            duo: Option::None,
            gesture: Gesture::default(),
        }
    }

    pub fn resize(&mut self, w: f64, h: f64) {
        if (self.layout.w, self.layout.h) == (w, h) {
            return;
        }
        self.layout.w = w;
        self.layout.h = h;
        self.gesture.clear();
        if let Some(duo) = &mut self.duo {
            duo.interrupt();
        } else if self.game.mode == Mode::Choose && !self.layout.supports_duo() {
            self.game.mode = Mode::Play;
        } else if self.game.started {
            self.game.pause();
        }
    }

    pub fn advance(&mut self, ms: u64) {
        if !self.active {
            return;
        }
        if let Some(duo) = &mut self.duo {
            if self.layout.supports_duo() {
                duo.advance(ms);
            }
            return;
        }
        let mode = self.game.mode;
        self.game.advance(ms);
        if std::mem::discriminant(&mode) != std::mem::discriminant(&self.game.mode) {
            self.gesture.clear()
        }
    }
    pub fn can_leave(&self) -> bool {
        self.duo.is_none()
            && (matches!(self.game.mode, Mode::Result(_))
                || (!self.game.started && self.game.mode == Mode::Play))
    }
    pub fn animate(&self) -> bool {
        self.active
            && match &self.duo {
                Some(duo) => self.layout.supports_duo() && duo.animate(),
                Option::None => matches!(
                    self.game.mode,
                    Mode::Play | Mode::Impact(..) | Mode::Countdown(_)
                ),
            }
    }
    pub fn split_screen(&self) -> bool {
        self.layout.supports_duo() && self.duo.as_ref().is_some_and(|d| d.mode == DuoMode::Race)
    }
    fn new_duo(&mut self, mode: DuoMode) {
        self.gesture.clear();
        self.game.mode = Mode::Play;
        // Rematches and re-entering from solo both get a new course,
        // without advancing the solo course generator.
        let seed = self.duo_seeds.next_u32() as u64 | (self.duo_seeds.next_u32() as u64) << 32;
        self.duo = Some(Box::new(Duo::new(&self.game, seed, mode)));
    }
    pub fn handle(&mut self, event: Event) {
        match (&mut self.duo, event) {
            (_, Event::Insets(top, bottom)) => {
                self.layout.top = top;
                self.layout.bottom = bottom;
            }
            (duo, Event::Focus(focused)) => {
                self.gesture.clear();
                self.active = focused;
                if let Some(duo) = duo {
                    if !focused {
                        duo.interrupt();
                    }
                } else if !focused {
                    self.game.cues.clear();
                    self.game.pause()
                }
            }
            (_, Event::Touch(_)) if !self.active => {}
            (Some(duo), event) => {
                let action = match event {
                    Event::Touch(t) => duo.touch(self.layout, t),
                    _ => duo.back(self.layout),
                };
                if action == Solo {
                    self.duo = Option::None;
                    self.gesture.clear();
                } else if action == Retry {
                    let mode = duo.mode;
                    self.new_duo(mode);
                } else if action == Sound {
                    self.game.settings.muted = !self.game.settings.muted;
                    for player in &mut duo.players {
                        player.settings.muted = self.game.settings.muted;
                    }
                }
            }
            (Option::None, Event::Back) => {
                self.gesture.clear();
                match self.game.mode {
                    Mode::Choose => self.game.mode = Mode::Play,
                    Mode::Pause => self.game.resume(),
                    Mode::Confirm => self.game.mode = Mode::Pause,
                    _ => self.game.pause(),
                }
            }
            (Option::None, Event::Touch(t)) => {
                // Solo accepts only the first pointer in an Android stream.
                if t.phase == Phase::Additional {
                    return;
                }
                let g = &mut self.game;
                let action = self.gesture.touch(t, self.layout.target(g, t.x, t.y));
                match action {
                    Move(dir) => g.command(dir),
                    PauseHeader => g.bloody = !g.bloody,
                    Pause => g.pause(),
                    Resume => g.resume(),
                    Sound => g.settings.muted = !g.settings.muted,
                    Restart if g.started && g.mode != Mode::Confirm => g.mode = Mode::Confirm,
                    Cancel => g.mode = Mode::Pause,
                    Retry | Restart => g.retry(),
                    TwoPlayers => g.mode = Mode::Choose,
                    Start(mode) => self.new_duo(mode),
                    Solo => g.mode = Mode::Play,
                    _ => {}
                }
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Move(Direction),
    TwoPlayers,
    Start(DuoMode),
    Ready,
    Solo,
    Leave,
    Pause,
    PauseHeader,
    Resume,
    Restart,
    Cancel,
    Sound,
    Retry,
    None,
}
use Action::*;
#[derive(Clone, Copy, PartialEq)]
pub struct Rect(pub f64, pub f64, pub f64, pub f64);
impl Rect {
    fn contains(self, x: f64, y: f64) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}
impl Layout {
    pub fn pause(self) -> Rect {
        let size = 48f64.max(self.w * 0.11);
        Rect(self.w - size - 12., self.top + 12., size, size)
    }
    pub fn menu_scale(self) -> f64 {
        // A landscape inner display can be wider than it is tall. The
        // card extends 166 scaled dp below centre, plus its shadow.
        let available = self.h * 0.5 - self.bottom - 12. - 5. * self.w / 360.;
        (self.w / 440.).min(available / 166.).max(1.)
    }
    pub fn menu_header(self) -> Rect {
        let unit = self.menu_scale();
        let width = (self.button(0).2 + self.w * 0.1).min(self.w * 340. / 360.);
        Rect(
            (self.w - width) * 0.5,
            self.h * 0.5 - 113. * unit,
            width,
            65. * unit,
        )
    }
    pub fn button(self, i: usize) -> Rect {
        let scale = self.menu_scale();
        let w = (self.w - 72.).min(250. * scale);
        Rect(
            (self.w - w) / 2.,
            self.h / 2. + (i as f64 * 59. - 22.) * scale,
            w,
            49. * scale,
        )
    }
    pub fn supports_duo(self) -> bool {
        // GPUI rounds each dp dimension to f32. Allow their combined rounding
        // error at exactly 4:3, well below a single physical pixel.
        let short = self.w.min(self.h) * (1. + f64::from(f32::EPSILON));
        short >= 600. && short * 4. >= self.w.max(self.h) * 3.
    }
    pub fn two_players(self) -> Rect {
        let u = self.w / 360.;
        Rect(216. * u, self.pause().1, 90. * u, 41. * u)
    }
    fn menu_action(self, actions: [Action; 3], x: f64, y: f64) -> Action {
        actions
            .into_iter()
            .enumerate()
            .find_map(|(i, a)| self.button(i).contains(x, y).then_some(a))
            .unwrap_or(None)
    }
    fn target(self, game: &Game, x: f64, y: f64) -> Action {
        match game.mode {
            Mode::Play => {
                if self.pause().contains(x, y) {
                    Pause
                } else if !game.started && self.supports_duo() && self.two_players().contains(x, y)
                {
                    TwoPlayers
                } else {
                    Move(Direction::Up)
                }
            }
            Mode::Choose => {
                self.menu_action([Start(DuoMode::Coop), Start(DuoMode::Race), Solo], x, y)
            }
            Mode::Pause if self.menu_header().contains(x, y) => PauseHeader,
            Mode::Pause | Mode::Confirm | Mode::Result(_) => {
                let actions = match game.mode {
                    Mode::Confirm => [None, Cancel, Restart],
                    Mode::Pause => [Resume, Sound, Restart],
                    _ => [None, None, Retry],
                };
                self.menu_action(actions, x, y)
            }
            _ => None,
        }
    }
}

#[derive(Default)]
struct Gesture {
    owner: Option<i32>,
    finger: Option<(Action, Touch)>,
    header_taps: u8,
}
impl Gesture {
    fn clear(&mut self) {
        *self = Self::default()
    }

    fn touch(&mut self, t: Touch, target: Action) -> Action {
        if t.phase == Phase::Cancel {
            self.clear();
            return None;
        }
        if matches!(t.phase, Phase::Down | Phase::Additional) {
            if t.phase == Phase::Additional && self.owner.is_some() {
                return None;
            }
            if target != PauseHeader || self.owner.is_some() {
                self.clear();
            }
            self.owner = Some(t.id);
            self.finger = Some((target, t));
            return None;
        }
        if self.owner != Some(t.id) {
            return None;
        }
        if t.phase == Phase::Up {
            self.owner = Option::None;
        }
        let Some((action, origin)) = self.finger else {
            return None;
        };
        let (dx, dy) = (t.x - origin.x, t.y - origin.y);
        if dx * dx + dy * dy >= 24. * 24. {
            // Keep ownership after committing until the very same finger lifts.
            self.finger = Option::None;
            self.header_taps = 0;
            if !matches!(action, Move(_)) {
                return None;
            }
            return Move(if dy.abs() >= dx.abs() {
                if dy < 0. {
                    Direction::Up
                } else {
                    Direction::Down
                }
            } else if dx < 0. {
                Direction::Left
            } else {
                Direction::Right
            });
        }
        if t.phase != Phase::Up {
            return None;
        }
        self.finger = Option::None;
        if !matches!(action, Move(_)) && action != target {
            self.clear();
            return None;
        }
        let tap = t.time.saturating_sub(origin.time) <= 250;
        match action {
            Move(_) | Ready if !tap => None,
            PauseHeader => {
                self.header_taps = if tap { self.header_taps + 1 } else { 0 };
                if self.header_taps == 5 {
                    self.clear();
                    PauseHeader
                } else {
                    None
                }
            }
            _ => action,
        }
    }
}

#[cfg(test)]
mod tests;
