//! Two local players with independent gestures and collision state.
//! Both lane generators and clocks start together in either mode.
use super::{Action, Action::*, Gesture, Layout, Phase, Touch};
use crate::game::{Direction, Game, Mode, Role};
use crate::sound::Cue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuoMode {
    Coop,
    Race,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuoStage {
    Lobby,
    Countdown(u64),
    Running,
    Paused,
    Confirm,
    Finishing,
    Finished,
}
use DuoStage::*;

pub struct Duo {
    pub mode: DuoMode,
    pub players: [Game; 2],
    pub stage: DuoStage,
    pub ready: [bool; 2],
    gestures: [Gesture; 2],
    accepting_pointers: bool,
}

impl Duo {
    pub(super) fn new(solo: &Game, seed: u64, mode: DuoMode) -> Self {
        let players = [0, 1].map(|side| {
            let mut player = Game::new(seed, solo.settings);
            player.bloody = solo.bloody;
            player.role = match mode {
                DuoMode::Race => Role::Racer(side),
                DuoMode::Coop => {
                    player.x = [3., 5.][side];
                    [Role::Fox, Role::Rabbit][side]
                }
            };
            player
        });
        Self {
            mode,
            players,
            stage: Lobby,
            ready: [false; 2],
            gestures: Default::default(),
            accepting_pointers: false,
        }
    }

    pub fn team_score(&self) -> i32 {
        self.team_progress().score
    }

    /// Use the last player to reach the shared milestone for its level banner.
    pub(crate) fn team_progress(&self) -> &Game {
        let [fox, rabbit] = &self.players;
        if fox.score < rabbit.score
            || (fox.score == rabbit.score && fox.level_until >= rabbit.level_until)
        {
            fox
        } else {
            rabbit
        }
    }

    fn clear_input(&mut self) {
        self.gestures = Default::default();
        self.accepting_pointers = false;
    }

    fn transition(&mut self, stage: DuoStage) {
        self.clear_input();
        self.stage = stage;
    }

    pub(super) fn animate(&self) -> bool {
        matches!(self.stage, Lobby | Countdown(_) | Running | Finishing)
    }

    pub(super) fn interrupt(&mut self) {
        self.clear_input();
        for player in &mut self.players {
            player.cues.clear();
        }
        if self.stage == Lobby {
            self.ready = [false; 2];
        } else if matches!(self.stage, Running | Countdown(_)) {
            for player in &mut self.players {
                player.pause();
            }
            self.stage = Paused;
        }
    }

    fn start_countdown(&mut self) {
        self.transition(Countdown(3000));
        self.start_cue(Cue::Count);
    }

    fn start_cue(&mut self, cue: Cue) {
        for player in &mut self.players {
            player.cues.clear();
            player.cues.push(cue);
        }
    }

    pub(super) fn advance(&mut self, mut ms: u64) {
        if let Countdown(left) = self.stage {
            if ms < left {
                if left.div_ceil(1000) != (left - ms).div_ceil(1000) {
                    self.start_cue(Cue::Count);
                }
                self.stage = Countdown(left - ms);
                return;
            }
            ms -= left;
            for player in &mut self.players {
                if player.mode == Mode::Pause {
                    player.mode = Mode::Play;
                }
            }
            self.transition(Running);
            self.start_cue(Cue::Start);
        }
        if self.stage == Lobby {
            for player in &mut self.players {
                player.advance(ms);
            }
            return;
        }
        // Evaluate both sides at the same simulation millisecond. Even in
        // a long frame, a player can't die after already winning the race.
        while self.stage == Running && ms > 0 {
            let coop = self.mode == DuoMode::Coop;
            let [left, right] = &mut self.players;
            left.advance_with(1, coop.then_some(right));
            right.advance_with(1, coop.then_some(left));
            ms -= 1;
            let out = |g: &Game| matches!(g.mode, Mode::Impact(..) | Mode::Result(_));
            if (coop && (out(left) || out(right)))
                || (out(left) && out(right))
                || (out(left) && right.score > left.score)
                || (out(right) && left.score > right.score)
            {
                self.transition(Finishing);
            }
        }
        if self.stage == Finishing {
            for player in &mut self.players {
                if matches!(player.mode, Mode::Impact(..)) {
                    player.advance(ms);
                }
            }
            if !self
                .players
                .iter()
                .any(|g| matches!(g.mode, Mode::Impact(..)))
            {
                self.transition(Finished);
            }
        }
    }

    pub(super) fn back(&mut self, layout: Layout) -> Action {
        match self.stage {
            Lobby | Finished => return Solo,
            Paused if layout.supports_duo() => self.start_countdown(),
            Paused => self.transition(Confirm),
            Confirm => self.transition(Paused),
            _ => self.interrupt(),
        }
        None
    }

    fn target(&self, side: usize, l: Layout, x: f64, y: f64, unfolded: bool) -> Action {
        let actions = match self.stage {
            Confirm => [None, Cancel, Solo],
            _ if !unfolded => [None, None, if self.stage == Paused { Leave } else { Solo }],
            Lobby => {
                return if l.pause().contains(x, y) {
                    Solo
                } else {
                    Ready
                };
            }
            Running if l.pause().contains(x, y) => return Pause,
            Running if self.players[side].mode == Mode::Play => return Move(Direction::Up),
            Paused => [Resume, Sound, Leave],
            Finished => [None, Retry, Solo],
            _ => return None,
        };
        l.menu_action(actions, x, y)
    }

    pub(super) fn touch(&mut self, layout: Layout, mut t: Touch) -> Action {
        let unfolded = layout.supports_duo();
        let split = unfolded && self.mode == DuoMode::Race;
        let mut board = layout;
        if split {
            board.w *= 0.5;
        }
        let side = match t.phase {
            Phase::Cancel => {
                self.clear_input();
                return None;
            }
            Phase::Down | Phase::Additional => {
                if t.phase == Phase::Down {
                    self.gestures = Default::default();
                    self.accepting_pointers = unfolded && matches!(self.stage, Running | Lobby);
                } else if !self.accepting_pointers {
                    return None;
                }
                usize::from(unfolded && t.x >= layout.w * 0.5)
            }
            _ => {
                let Some(index) = self.gestures.iter().position(|g| g.owner == Some(t.id)) else {
                    return None;
                };
                index
            }
        };
        if split {
            t.x -= board.w * side as f64;
        }
        let target = self.target(side, board, t.x, t.y, unfolded);
        match self.gestures[side].touch(t, target) {
            Ready if !self.ready[side] => {
                self.players[side].cues.push(Cue::Click);
                self.ready[side] = true;
                if self.ready == [true; 2] {
                    self.start_countdown();
                }
            }
            Move(dir) => {
                let [left, right] = &mut self.players;
                let (player, partner) = if side == 0 {
                    (left, right)
                } else {
                    (right, left)
                };
                player.command_with(dir, (self.mode == DuoMode::Coop).then_some(partner));
            }
            Pause => self.interrupt(),
            Resume => self.start_countdown(),
            Leave => self.transition(Confirm),
            Cancel => self.transition(Paused),
            action => return action,
        }
        None
    }
}

#[cfg(test)]
mod tests;
