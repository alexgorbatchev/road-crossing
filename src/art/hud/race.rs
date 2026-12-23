use super::*;
use crate::input::RaceStage;

impl Canvas<'_> {
    pub(super) fn race_numbers(&mut self, g: &Game, side: usize, y: f64) {
        let accent = [MINT, GOLD][side];
        self.panel(Rect(11., y, 85., 41.), 11., accent);
        self.label(
            53.5,
            y + 20.5,
            12.,
            68.,
            ["PLAYER 1", "PLAYER 2"][side],
            INK,
        );
        self.score_panel(g, 103., y, accent);
    }

    fn standings(&mut self, race: &Race, y: f64, width: f64) {
        let gap = width * 0.04;
        let w = width * 0.5 - gap;
        for (side, game) in race.players.iter().enumerate() {
            let x = if side == 0 {
                180. - gap - w
            } else {
                180. + gap
            };
            self.rounded(Rect(x, y - 15., w, 30.), 9., [MINT, GOLD][side], 255);
            self.label(x + w * 0.22, y, 10., w * 0.31, ["P1", "P2"][side], INK);
            self.label(x + w * 0.68, y, 15., w * 0.51, &game.score.to_string(), INK);
        }
    }

    pub(in crate::art) fn race_hud(&mut self, race: &Race, side: usize, l: Layout, split: bool) {
        use RaceStage::*;
        let g = &race.players[side];
        let other = &race.players[1 - side];
        let accent = [MINT, GOLD][side];
        let stage = race.stage;
        let bottom = l.bottom * self.scale;
        self.dim(0., l.top * self.scale, 185);
        self.dim(self.height - bottom, self.height, 185);
        let pause = self.logical(l.pause());
        let y = pause.1;
        if split {
            let edge = if side == 0 { 358. } else { 0. };
            self.rect(edge, 0., 2., self.height, SHADOW);
            self.header(g, pause);
        }
        let m = self.height / 2.;
        let unit = self.scale * l.menu_scale();
        let width = self.logical(l.menu_header()).2 - 39.;
        if !split && stage != Confirm {
            self.dim(0., self.height, 135);
            self.menu_card(l, "Two players", false);
            self.label(180., m - 2. * unit, 15., width, "Unfold to continue", INK);
            self.standings(race, m + 42. * unit, width);
            self.button(l, 2, "EXIT TO SOLO", GOLD, Symbol::Back);
            return;
        }
        match stage {
            Lobby => {
                self.panel(pause, 12., INK);
                self.label(
                    pause.0 + pause.2 * 0.5,
                    y + pause.3 * 0.5,
                    10.,
                    pause.2 - 8.,
                    "SOLO",
                    CREAM,
                );
                // On an inner display Android can float its three navigation
                // buttons above the reported bottom inset.
                let base = (self.height * 0.81).min(self.height - bottom - 80. - 48. * self.scale);
                self.panel(Rect(57., base, 246., 75.), 17., INK);
                self.label(
                    180.,
                    base + 18.,
                    11.,
                    216.,
                    "One life. Highest score wins.",
                    CREAM,
                );
                let text = if race.ready[side] {
                    "READY!"
                } else {
                    "TAP WHEN READY"
                };
                self.rounded(Rect(65., base + 34., 230., 33.), 11., accent, 255);
                self.label(180., base + 50.5, 14., 191., text, INK);
            }
            Running | Finishing => {
                if matches!(g.mode, Mode::Result(_)) {
                    self.dim(0., self.height, 100);
                    self.panel(Rect(86., m - 26., 188., 52.), 14., INK);
                    self.label(180., m, 17., 162., &format!("Out at {}", g.score), CREAM);
                } else if stage == Running && matches!(other.mode, Mode::Result(_)) {
                    let y = self.height - bottom - 43. - 48. * self.scale;
                    self.panel(Rect(91., y, 178., 38.), 14., INK);
                    self.label(
                        180.,
                        y + 19.,
                        14.,
                        158.,
                        &format!("Reach {} to win", other.score + 1),
                        accent,
                    );
                } else if g.started && g.mode == Mode::Play {
                    self.live(g, pause, bottom);
                }
                if stage == Running {
                    self.pause_button(pause, g.bloody);
                }
            }
            Countdown(left) => {
                self.dim(0., self.height, 135);
                self.countdown(left);
            }
            Paused => {
                self.dim(0., self.height, 135);
                self.menu_card(l, "Race paused", g.bloody);
                self.pause_controls(l, g.settings.muted);
                self.button(l, 2, "EXIT TO SOLO", INK, Symbol::Back);
            }
            Confirm => {
                self.dim(0., self.height, 135);
                self.menu_card(l, "Leave race?", false);
                self.label(180., m - 6. * unit, 13., width, "This ends both runs.", INK);
                self.button(l, 1, "CANCEL", MINT, Symbol::Back);
                self.button(l, 2, "EXIT TO SOLO", GOLD, Symbol::Play);
            }
            Finished => {
                self.dim(0., self.height, 135);
                let title = match g.score.cmp(&other.score) {
                    std::cmp::Ordering::Greater => "You win!",
                    std::cmp::Ordering::Equal => "Draw!",
                    std::cmp::Ordering::Less => "You lose",
                };
                self.menu_card(l, title, false);
                self.standings(race, m - 2. * unit, width);
                self.button(l, 1, "REMATCH", accent, Symbol::Restart);
                self.button(l, 2, "SOLO", INK, Symbol::Back);
            }
        }
    }
}
