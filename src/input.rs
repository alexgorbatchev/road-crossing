//! Touch ownership and layout share logical Android dp coordinates.
use crate::game::{Direction, Game, Mode};
#[derive(Default, Clone, Copy)]
pub struct Layout {
    pub w: f64,
    pub h: f64,
    pub top: f64,
    pub bottom: f64,
}

pub enum Event {
    Touch {
        phase: i32,
        x: f64,
        y: f64,
        time: u64,
    },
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
    gesture: Gesture,
}
impl Session {
    pub fn new(game: Game) -> Self {
        Self {
            game,
            layout: Layout {
                top: 36.,
                ..Default::default()
            },
            active: true,
            gesture: Gesture::default(),
        }
    }
    pub fn advance(&mut self, ms: u64) {
        let mode = self.game.mode;
        if self.active {
            self.game.advance(ms)
        }
        if std::mem::discriminant(&mode) != std::mem::discriminant(&self.game.mode) {
            self.gesture.clear()
        }
    }
    pub fn can_leave(&self) -> bool {
        matches!(self.game.mode, Mode::Result(_))
            || (!self.game.started && self.game.mode == Mode::Play)
    }
    pub fn animate(&self) -> bool {
        self.active
            && matches!(
                self.game.mode,
                Mode::Play | Mode::Impact(..) | Mode::Countdown(_)
            )
    }
    pub fn handle(&mut self, event: Event) {
        let g = &mut self.game;
        match event {
            Event::Back => {
                self.gesture.clear();
                match g.mode {
                    Mode::Pause => g.resume(),
                    Mode::Confirm => g.mode = Mode::Pause,
                    _ => g.pause(),
                }
            }
            Event::Focus(focused) => {
                self.gesture.clear();
                self.active = focused;
                if !focused {
                    g.cues.clear();
                    g.pause()
                }
            }
            Event::Insets(top, bottom) => {
                self.layout.top = top;
                self.layout.bottom = bottom;
            }
            Event::Touch { phase, x, y, time } if self.active => {
                self.gesture.touch(g, self.layout, phase, x, y, time)
            }
            Event::Touch { .. } => {}
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Move,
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
        (self.w / 440.).max(1.)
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
    fn target(self, mode: Mode, x: f64, y: f64) -> Action {
        match mode {
            Mode::Play => {
                if self.pause().contains(x, y) {
                    Pause
                } else {
                    Move
                }
            }
            Mode::Pause if self.menu_header().contains(x, y) => PauseHeader,
            Mode::Pause | Mode::Confirm | Mode::Result(_) => {
                let actions = match mode {
                    Mode::Confirm => [None, Cancel, Restart],
                    Mode::Pause => [Resume, Sound, Restart],
                    _ => [None, None, Retry],
                };
                actions
                    .into_iter()
                    .enumerate()
                    .find_map(|(i, a)| self.button(i).contains(x, y).then_some(a))
                    .unwrap_or(None)
            }
            _ => None,
        }
    }
}
#[derive(Default)]
struct Gesture {
    finger: Option<(Action, f64, f64, u64)>,
    header_taps: u8,
}
impl Gesture {
    fn clear(&mut self) {
        *self = Self::default()
    }
    fn touch(&mut self, g: &mut Game, l: Layout, phase: i32, x: f64, y: f64, t: u64) {
        if phase == 0 {
            let action = l.target(g.mode, x, y);
            if action != PauseHeader || self.finger.is_some() {
                self.clear();
            }
            self.finger = Some((action, x, y, t));
            return;
        }
        if !matches!(phase, 1 | 2) {
            self.clear();
            return;
        }
        let Some((action, u, v, start)) = self.finger else {
            return;
        };
        let (dx, dy) = (x - u, y - v);
        if dx * dx + dy * dy >= 24. * 24. {
            self.clear();
            if action == Move {
                g.command(if dy.abs() >= dx.abs() {
                    if dy < 0. {
                        Direction::Up
                    } else {
                        Direction::Down
                    }
                } else if dx < 0. {
                    Direction::Left
                } else {
                    Direction::Right
                })
            }
        } else if phase == 1 {
            self.finger = Option::None;
            if action != Move && action != l.target(g.mode, x, y) {
                self.clear();
                return;
            }
            let tap = t.saturating_sub(start) <= 250;
            match action {
                Move if tap => g.command(Direction::Up),
                PauseHeader if tap => {
                    self.header_taps += 1;
                    if self.header_taps == 5 {
                        g.bloody = !g.bloody;
                        self.clear();
                    }
                }
                PauseHeader => self.clear(),
                Pause => g.pause(),
                Resume => g.resume(),
                Sound => g.settings.muted = !g.settings.muted,
                Restart if g.started && g.mode != Mode::Confirm => g.mode = Mode::Confirm,
                Cancel => g.mode = Mode::Pause,
                Retry | Restart => g.retry(),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
