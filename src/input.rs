//! Touch ownership and layout share logical Android dp coordinates.
use crate::course::Random;
use crate::game::{Direction, Game, Mode};
use crate::hunt::Hunt;
use crate::replay::{Replay, Tape};
use crate::update::Updates;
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
    Focus(bool),
    Insets(f64, f64),
    Update(gpui_mobile_updater::State),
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
    /// The last few seconds of a bloody solo run, ready to play back.
    tape: Tape,
    pub replay: Option<Box<Replay>>,
    pub hunt: Option<Box<Hunt>>,
    pub updates: Updates,
    exit: bool,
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
            tape: Tape::default(),
            replay: Option::None,
            hunt: Option::None,
            updates: Updates::default(),
            exit: false,
        }
    }

    pub fn resize(&mut self, w: f64, h: f64) {
        if (self.layout.w, self.layout.h) == (w, h) {
            return;
        }
        self.layout.w = w;
        self.layout.h = h;
        self.gesture.clear();
        if let Some(hunt) = &mut self.hunt {
            hunt.pause();
            return;
        }
        if let Some(duo) = &mut self.duo {
            duo.interrupt();
        } else if self.game.mode == Mode::Choose && !self.layout.supports_duo() {
            self.game.mode = Mode::Play;
        } else if self.game.started {
            self.game.pause();
        }
    }

    pub fn advance(&mut self, ms: u64) {
        if !self.active || self.updates.is_open() {
            return;
        }
        if let Some(duo) = &mut self.duo {
            if self.layout.supports_duo() {
                duo.advance(ms);
            }
            return;
        }
        if let Some(hunt) = &mut self.hunt {
            hunt.advance(ms);
            self.game.settings.kills = self.game.settings.kills.max(hunt.kills);
            return;
        }
        if let Some(replay) = &mut self.replay {
            if !replay.advance(ms) {
                self.replay = Option::None;
                self.gesture.clear();
            }
            return;
        }
        let mode = self.game.mode;
        if mode != Mode::Pause {
            self.updates.forget_answer();
        }
        if self.game.bloody {
            self.tape.record(&self.game);
        }
        self.game.advance(ms);
        if std::mem::discriminant(&mode) != std::mem::discriminant(&self.game.mode) {
            self.gesture.clear()
        }
    }
    /// A version that was found stays on offer on the solo starting field.
    pub fn offers_update(&self) -> bool {
        self.updates.is_offered()
            && !self.game.started
            && self.game.mode == Mode::Play
            && self.duo.is_none()
            && self.hunt.is_none()
            && self.replay.is_none()
    }
    /// Whether the player asked to leave the game since the last call.
    pub fn take_exit(&mut self) -> bool {
        std::mem::take(&mut self.exit)
    }
    pub fn animate(&self) -> bool {
        if self.updates.is_open() {
            return false;
        }
        if let Some(hunt) = &self.hunt {
            return self.active && hunt.running();
        }
        self.active
            && match &self.duo {
                _ if self.replay.is_some() => true,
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
    /// The board on screen outside two-player modes.
    pub fn solo_view(&self) -> &Game {
        match (&self.hunt, &self.replay) {
            (Some(hunt), _) => &hunt.stage,
            (_, Some(replay)) => replay.game(),
            _ => &self.game,
        }
    }
    #[cfg(test)]
    pub(crate) fn tape(&self) -> &Tape {
        &self.tape
    }
    fn restart(&mut self) {
        self.tape.clear();
        self.game.retry();
    }
    fn hunt_touch(&mut self, t: Touch) {
        let Some(hunt) = &mut self.hunt else {
            return;
        };
        let target = if hunt.running() {
            if self.layout.pause().contains(t.x, t.y) {
                Pause
            } else {
                Throttle
            }
        } else if hunt.over() {
            self.layout.menu_action([None, Drive, Leave], t.x, t.y)
        } else {
            self.layout.menu_action([Resume, Sound, Leave], t.x, t.y)
        };
        // The pedal is down for as long as its own finger is.
        if hunt.running() && t.phase == Phase::Down && target == Throttle {
            hunt.throttle = true;
        } else if matches!(t.phase, Phase::Cancel | Phase::Up) {
            hunt.throttle = false;
        }
        if t.phase == Phase::Additional {
            return;
        }
        match self.gesture.touch(t, target) {
            Pause => hunt.pause(),
            Resume => hunt.resume(),
            Sound => {
                let muted = !self.game.settings.muted;
                self.game.settings.muted = muted;
                hunt.stage.settings.muted = muted;
            }
            Drive => self.drive(),
            Leave => self.leave_hunt(),
            _ => {}
        }
    }
    fn leave_hunt(&mut self) {
        self.hunt = Option::None;
        self.gesture.clear();
        self.restart();
    }
    fn drive(&mut self) {
        let seed = self.duo_seeds.next_u32() as u64;
        self.gesture.clear();
        self.hunt = match &self.hunt {
            Some(old) => Some(Box::new(old.again(seed))),
            Option::None => Hunt::after(&self.game, seed).map(Box::new),
        };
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
                if let Some(hunt) = &mut self.hunt {
                    if !focused {
                        hunt.pause();
                    }
                    return;
                }
                if !focused {
                    self.replay = Option::None;
                    self.updates.forget_answer();
                }
                if let Some(duo) = duo {
                    if !focused {
                        duo.interrupt();
                    }
                } else if !focused {
                    self.game.cues.clear();
                    // Granting permission takes the player to Android's
                    // settings. Bring them back to the card, not a menu.
                    if !self.updates.is_open() {
                        self.game.pause()
                    }
                }
            }
            (_, Event::Update(state)) => {
                self.gesture.clear();
                self.updates.set(state);
            }
            (_, Event::Touch(_)) if !self.active => {}
            (_, Event::Touch(t)) if self.updates.is_open() => {
                if t.phase == Phase::Additional {
                    return;
                }
                let target = self.layout.menu_action(self.updates.actions(), t.x, t.y);
                match self.gesture.touch(t, target) {
                    AcceptUpdate => self.updates.accept(),
                    LeaveUpdate => self.updates.leave(),
                    _ => {}
                }
            }
            (Some(duo), Event::Touch(t)) => {
                let action = duo.touch(self.layout, t);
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
            (Option::None, Event::Touch(t)) if self.hunt.is_some() => self.hunt_touch(t),
            (Option::None, Event::Touch(t)) if self.replay.is_some() => {
                if self.gesture.touch(t, Skip) == Skip {
                    self.replay = Option::None;
                }
            }
            (Option::None, Event::Touch(t)) => {
                // Solo accepts only the first pointer in an Android stream.
                if t.phase == Phase::Additional {
                    return;
                }
                let offered = self.offers_update() && self.layout.update().contains(t.x, t.y);
                let g = &mut self.game;
                let target = if offered {
                    OpenUpdate
                } else {
                    self.layout.target(g, t.x, t.y)
                };
                let action = self.gesture.touch(t, target);
                match action {
                    Move(dir) => {
                        if g.bloody {
                            self.tape.command(g, dir);
                        }
                        g.command(dir)
                    }
                    NineLives => g.toggle_nine_lives(),
                    OpenUpdate => self.updates.tap(g.started),
                    Killcam => {
                        self.replay = self.tape.replay(g).map(Box::new);
                        self.gesture.clear();
                    }
                    Drive => self.drive(),
                    PauseHeader => {
                        g.bloody = !g.bloody;
                        // Only a run that began in this mode has bodies.
                        if !g.bloody && !g.started {
                            g.lives = Option::None;
                        }
                        self.tape.clear();
                    }
                    Pause => g.pause(),
                    Resume => g.resume(),
                    Sound => g.settings.muted = !g.settings.muted,
                    Restart if g.started && g.mode != Mode::Confirm => g.mode = Mode::Confirm,
                    Cancel => g.mode = Mode::Pause,
                    Exit => self.exit = true,
                    Retry | Restart => self.restart(),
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
    Exit,
    Cancel,
    Sound,
    Retry,
    NineLives,
    Killcam,
    Skip,
    Drive,
    Throttle,
    OpenUpdate,
    AcceptUpdate,
    LeaveUpdate,
    None,
}
use Action::*;
#[derive(Clone, Copy, PartialEq)]
pub struct Rect(pub f64, pub f64, pub f64, pub f64);
impl Rect {
    fn halves(self) -> [Rect; 2] {
        let Rect(x, y, w, h) = self;
        let half = (w - 8.) * 0.5;
        [Rect(x, y, half, h), Rect(x + half + 8., y, half, h)]
    }
    fn contains(self, x: f64, y: f64) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}
/// Distance between menu controls, before scaling.
pub const ROW: f64 = 59.;

impl Layout {
    pub fn pause(self) -> Rect {
        let size = 48f64.max(self.w * 0.11);
        Rect(self.w - size - 12., self.top + 12., size, size)
    }
    pub fn menu_scale(self) -> f64 {
        // A landscape inner display can be wider than it is tall. The
        // card extends 166 scaled dp below centre, plus its shadow. The
        // pause menu, the tallest, extends 113 and another row above it.
        let below = self.h * 0.5 - self.bottom - 12. - 5. * self.w / 360.;
        let above = self.h * 0.5 - self.top - 12.;
        (self.w / 440.)
            .min(below / 166.)
            .min(above / (113. + ROW))
            .max(1.)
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
        self.row(i as f64)
    }
    /// The solo pause menu has a fourth control, so it starts one row higher.
    pub fn pause_row(self, i: usize) -> Rect {
        self.row(i as f64 - 1.)
    }
    pub fn pause_header(self) -> Rect {
        let Rect(x, y, w, h) = self.menu_header();
        Rect(x, y - ROW * self.menu_scale(), w, h)
    }
    fn row(self, i: f64) -> Rect {
        let scale = self.menu_scale();
        let w = (self.w - 72.).min(250. * scale);
        Rect(
            (self.w - w) / 2.,
            self.h / 2. + (i * ROW - 22.) * scale,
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
    /// Offered on the starting field once bloody mode is on.
    pub fn nine_lives(self) -> Rect {
        let u = self.w / 360.;
        let pause = self.pause();
        let top = pause.1 + pause.3.max(41. * u) + 8.;
        // Two lines of text that grow with the width.
        Rect(11. * u, top, 126. * u, (42. * u).max(48.))
    }
    /// Across from Nine Lives, under the pause button.
    pub fn update(self) -> Rect {
        let u = self.w / 360.;
        let pause = self.pause();
        let Rect(_, y, _, h) = self.nine_lives();
        let w = 104. * u;
        Rect(pause.0 + pause.2 - w, y, w, h)
    }
    /// The middle row of the report holds up to two controls.
    pub fn report_buttons(self, drive: bool) -> [Rect; 2] {
        if drive {
            self.button(1).halves()
        } else {
            [self.button(1), Rect(0., 0., 0., 0.)]
        }
    }
    /// The third row of the solo pause menu.
    pub fn restart_or_exit(self) -> [Rect; 2] {
        self.pause_row(2).halves()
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
                } else if !game.started && game.bloody && self.nine_lives().contains(x, y) {
                    NineLives
                } else {
                    Move(Direction::Up)
                }
            }
            Mode::Choose => {
                self.menu_action([Start(DuoMode::Coop), Start(DuoMode::Race), Solo], x, y)
            }
            Mode::Pause if self.pause_header().contains(x, y) => PauseHeader,
            Mode::Pause => {
                let [restart, exit] = self.restart_or_exit();
                [
                    (self.pause_row(0), Resume),
                    (self.pause_row(1), Sound),
                    (restart, Restart),
                    (exit, Exit),
                    (self.pause_row(3), OpenUpdate),
                ]
                .into_iter()
                .find_map(|(r, a)| r.contains(x, y).then_some(a))
                .unwrap_or(None)
            }
            Mode::Result(cause) if game.bloody => {
                let [watch, drive] = self.report_buttons(cause.has_wheels());
                if watch.contains(x, y) {
                    Killcam
                } else if drive.contains(x, y) {
                    Drive
                } else {
                    self.menu_action([None, None, Retry], x, y)
                }
            }
            Mode::Confirm | Mode::Result(_) | Mode::Delivered => {
                let actions = match game.mode {
                    Mode::Confirm => [None, Cancel, Restart],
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
            // An accidental hold must not end the replay or start a mode.
            Move(_) | Ready | Skip if !tap => None,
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
impl Session {
    /// Tap whichever control pauses, resumes or steps back from this screen.
    pub(crate) fn step_back(&mut self) {
        let mut l = self.layout;
        if self.split_screen() {
            // Each racer has their own menu. Use the left one.
            l.w *= 0.5;
        }
        let Rect(x, y, w, h) = if self.updates.is_open() {
            l.button(2)
        } else if let Some(duo) = &self.duo {
            match duo.stage {
                DuoStage::Paused if self.layout.supports_duo() => l.button(0),
                DuoStage::Paused | DuoStage::Finished => l.button(2),
                DuoStage::Confirm => l.button(1),
                _ => l.pause(),
            }
        } else if let Some(hunt) = &self.hunt {
            if hunt.running() {
                l.pause()
            } else {
                l.button(if hunt.over() { 2 } else { 0 })
            }
        } else {
            match self.game.mode {
                Mode::Choose => l.button(2),
                Mode::Pause => l.pause_row(0),
                Mode::Confirm => l.button(1),
                _ => l.pause(),
            }
        };
        for phase in [Phase::Down, Phase::Up] {
            self.handle(Event::Touch(Touch {
                id: 0,
                phase,
                x: x + w * 0.5,
                y: y + h * 0.5,
                time: 0,
            }));
        }
    }
}

#[cfg(test)]
mod tests;
