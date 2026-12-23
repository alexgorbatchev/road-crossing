//! Record just enough of a run to simulate its last two seconds again.
use crate::game::{BLOODY_MS, Direction, Game, Mode};
use std::collections::VecDeque;

/// Play before the impact, in game time.
const LEAD: u64 = 2000;
/// Snapshots are cheap to keep but not free to copy.
const INTERVAL: u64 = 1000;
/// One tick of the replay covers this many ticks of the wall clock.
/// The mixer halves its pitch by the same ratio.
pub(crate) const SLOWDOWN: u64 = 2;

#[derive(Default)]
pub(crate) struct Tape {
    states: VecDeque<Game>,
    moves: VecDeque<(u64, Direction)>,
}

impl Tape {
    pub fn clear(&mut self) {
        self.states.clear();
        self.moves.clear();
    }

    /// Call with the state before each advance.
    pub fn record(&mut self, g: &Game) {
        if g.mode != Mode::Play
            || self
                .states
                .back()
                .is_some_and(|s| g.time < s.time + INTERVAL)
        {
            return;
        }
        // Keep one snapshot from before the earliest possible first frame.
        while self.states.get(1).is_some_and(|s| s.time + LEAD <= g.time) {
            self.states.pop_front();
        }
        let mut state = g.clone();
        state.cues.clear();
        self.states.push_back(state);
        let start = self.states[0].time;
        while self.moves.front().is_some_and(|m| m.0 < start) {
            self.moves.pop_front();
        }
    }

    pub fn command(&mut self, g: &Game, dir: Direction) {
        if g.mode == Mode::Play {
            // A first move can arrive before the first frame.
            self.record(g);
            self.moves.push_back((g.time, dir));
        }
    }

    /// Rebuild the end of a finished run.
    pub fn replay(&self, end: &Game) -> Option<Replay> {
        let Mode::Result(cause) = end.mode else {
            return None;
        };
        let impact = end.time.checked_sub(BLOODY_MS)?;
        let start = impact.saturating_sub(LEAD);
        let first = self
            .states
            .iter()
            .rposition(|s| s.time <= start)
            .unwrap_or(0);
        let state = self.states.get(first)?.clone();
        let from = state.time;
        let mut last = end.clone();
        last.time = impact;
        last.mode = Mode::Impact(cause, BLOODY_MS);
        last.cues.clear();
        let mut replay = Replay {
            game: state,
            end: last,
            moves: self.moves.iter().copied().filter(|m| m.0 >= from).collect(),
            carry: 0,
        };
        replay.step(start.saturating_sub(from));
        replay.game.cues.clear();
        Some(replay)
    }
}

pub struct Replay {
    game: Game,
    end: Game,
    moves: VecDeque<(u64, Direction)>,
    carry: u64,
}

impl Replay {
    pub fn game(&self) -> &Game {
        &self.game
    }
    pub(crate) fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    fn step(&mut self, mut ms: u64) {
        while ms > 0 {
            if self.game.mode != Mode::Play {
                self.game.advance(ms);
                return;
            }
            // Land exactly on each input and on the recorded impact. The
            // collision itself comes from the run, never from a second guess.
            while let Some(&(at, dir)) = self.moves.front()
                && at <= self.game.time
            {
                self.moves.pop_front();
                self.game.command(dir);
            }
            let next = self.moves.front().map_or(u64::MAX, |m| m.0);
            let until = next.min(self.end.time);
            let dt = ms.min(until.saturating_sub(self.game.time));
            self.game.advance(dt);
            ms -= dt;
            if self.game.time >= self.end.time || self.game.mode != Mode::Play {
                let mut cues = std::mem::take(&mut self.game.cues);
                cues.retain(|c| !c.is_gore());
                self.game = self.end.clone();
                self.game.cues = cues;
                if let Mode::Impact(cause, _) = self.game.mode {
                    self.game.cues.push(crate::sound::Cue::Gore(cause));
                }
            }
        }
    }

    /// Advance by wall time. Returns false once the debris has settled.
    pub fn advance(&mut self, ms: u64) -> bool {
        let ms = ms + self.carry;
        self.carry = ms % SLOWDOWN;
        self.step(ms / SLOWDOWN);
        !matches!(self.game.mode, Mode::Result(_))
    }
}

#[cfg(test)]
mod tests;
