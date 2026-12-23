use super::*;
use crate::input::DuoStage;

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

    fn standings(&mut self, duo: &Duo, y: f64, width: f64) {
        let gap = width * 0.04;
        let w = width * 0.5 - gap;
        for (side, game) in duo.players.iter().enumerate() {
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

    pub(in crate::art) fn duo_hud(&mut self, duo: &Duo, side: usize, l: Layout, unfolded: bool) {
        use DuoStage::*;
        let g = &duo.players[side];
        let other = &duo.players[1 - side];
        let accent = [MINT, GOLD][side];
        let stage = duo.stage;
        let coop = duo.mode == DuoMode::Coop;
        let bottom = l.bottom * self.scale;
        self.system_bars(l, unfolded);
        let pause = self.logical(l.pause());
        let y = pause.1;
        if unfolded && coop {
            // At the widest aspect ratio a six-row lead brings the ears
            // just under the header. Keep notices inside the mode badge.
            let team = duo.team_progress();
            let [fox, rabbit] = &duo.players;
            let notice = match stage {
                Running if matches!(fox.mode, Mode::Down(_)) => Some(if rabbit.hauling {
                    TeamNotice::DragFox
                } else {
                    TeamNotice::FetchFox
                }),
                Running if matches!(rabbit.mode, Mode::Down(_)) => Some(if fox.hauling {
                    TeamNotice::DragRabbit
                } else {
                    TeamNotice::FetchRabbit
                }),
                Running if fox.wait_until > fox.time => Some(TeamNotice::WaitForRabbit),
                Running if rabbit.wait_until > rabbit.time => Some(TeamNotice::WaitForFox),
                Running if team.level_until > team.time => Some(TeamNotice::LevelUp),
                _ => None,
            };
            self.header(team, pause, notice);
        } else if unfolded {
            let edge = if side == 0 { 358. } else { 0. };
            self.rect(edge, 0., 2., self.height, SHADOW);
            self.header(g, pause, None);
        }
        let m = self.height / 2.;
        let unit = self.scale * l.menu_scale();
        let width = self.logical(l.menu_header()).2 - 39.;
        if !unfolded && stage != Confirm {
            self.dim(0., self.height, 135);
            self.menu_card(l, if coop { "Co-op" } else { "Two players" }, false);
            self.label(180., m - 2. * unit, 15., width, "Unfold to continue", INK);
            if coop {
                self.team_score(duo, m + 42. * unit, width);
            } else {
                self.standings(duo, m + 42. * unit, width);
            }
            self.button(l, 2, "EXIT TO SOLO", GOLD, Symbol::Back);
            return;
        }
        match stage {
            Lobby => {
                // On an inner display Android can float its three navigation
                // buttons above the reported bottom inset. Include the shadow.
                let limit = self.height - bottom - 48. * self.scale - 5.;
                self.panel(pause, 12., INK);
                self.label(
                    pause.0 + pause.2 * 0.5,
                    y + pause.3 * 0.5,
                    10.,
                    pause.2 - 8.,
                    "SOLO",
                    CREAM,
                );
                if coop {
                    self.team_lobby(duo, l, limit);
                    return;
                }
                let base = (self.height * 0.81).min(limit - 75.);
                self.panel(Rect(57., base, 246., 75.), 17., INK);
                self.label(
                    180.,
                    base + 18.,
                    11.,
                    216.,
                    "One life. Highest score wins.",
                    CREAM,
                );
                let text = if duo.ready[side] {
                    "READY!"
                } else {
                    "TAP WHEN READY"
                };
                self.rounded(Rect(65., base + 34., 230., 33.), 11., accent, 255);
                self.label(180., base + 50.5, 14., 191., text, INK);
            }
            Running | Finishing if coop => {
                if stage == Running {
                    self.pause_button(pause, g.bloody);
                }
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
            Countdown(left) if coop => {
                // Keep the crossing visible while both players get oriented,
                // including when resuming in the middle of a jump.
                self.dim(0., self.height, 92);
                self.panel(Rect(224., y, 125., 41.), 11., GOLD);
                self.label(268., y + 17., 14., 66., "READY", INK);
                self.label(
                    324.,
                    y + 17.,
                    22.,
                    30.,
                    &left.div_ceil(1000).to_string(),
                    INK,
                );
                self.rounded(Rect(238., y + 31., 97., 3.), 1.5, 0xd88831, 255);
                self.rounded(
                    Rect(238., y + 31., 97. * left as f64 / 3000., 3.),
                    1.5,
                    INK,
                    255,
                );
            }
            Countdown(left) => {
                self.dim(0., self.height, 135);
                self.countdown(left);
            }
            Paused => {
                self.dim(0., self.height, 135);
                self.menu_card(
                    l,
                    if coop { "Co-op paused" } else { "Race paused" },
                    g.bloody,
                );
                self.pause_controls([l.button(0), l.button(1)], g.settings.muted);
                self.button(l, 2, "EXIT TO SOLO", INK, Symbol::Back);
            }
            Confirm => {
                self.dim(0., self.height, 135);
                self.menu_card(l, if coop { "Leave co-op?" } else { "Leave race?" }, false);
                self.label(
                    180.,
                    m - 6. * unit,
                    13.,
                    width,
                    if coop {
                        "This ends the team run."
                    } else {
                        "This ends both runs."
                    },
                    INK,
                );
                self.button(l, 1, "CANCEL", MINT, Symbol::Back);
                self.button(l, 2, "EXIT TO SOLO", GOLD, Symbol::Play);
            }
            Finished if coop => {
                self.dim(0., self.height, 135);
                self.menu_card(l, "Run over", false);
                self.team_score(duo, m - 2. * unit, width);
                self.button(l, 1, "TRY AGAIN", MINT, Symbol::Restart);
                self.button(l, 2, "SOLO", INK, Symbol::Back);
            }
            Finished => {
                self.dim(0., self.height, 135);
                let title = match g.score.cmp(&other.score) {
                    std::cmp::Ordering::Greater => "You win!",
                    std::cmp::Ordering::Equal => "Draw!",
                    std::cmp::Ordering::Less => "You lose",
                };
                self.menu_card(l, title, false);
                self.standings(duo, m - 2. * unit, width);
                self.button(l, 1, "REMATCH", accent, Symbol::Restart);
                self.button(l, 2, "SOLO", INK, Symbol::Back);
            }
        }
    }
}

impl Canvas<'_> {
    pub(super) fn mode_button(
        &mut self,
        l: Layout,
        i: usize,
        title: &str,
        detail: &str,
        accent: Color,
    ) {
        self.double_button(l.button(i), (title, 0.34), detail, accent, Symbol::Play)
    }

    /// A control with a line of detail under its title, whose size is a share
    /// of the control's height.
    pub(super) fn double_button(
        &mut self,
        r: Rect,
        (title, size): (&str, f64),
        detail: &str,
        accent: Color,
        icon: Symbol,
    ) {
        let r = self.logical(r);
        let Rect(x, y, w, h) = r;
        let fg = if accent == INK { CREAM } else { INK };
        self.panel(r, 12., accent);
        self.symbol(x + 21., y + h * 0.5, icon, fg);
        self.label(186., y + h * 0.32, h * size, w - 52., title, fg);
        self.label(186., y + h * 0.73, h * 0.211, w - 52., detail, fg);
    }

    pub(super) fn team_numbers(&mut self, g: &Game, y: f64, notice: Option<TeamNotice>) {
        if let Some((verb, name, color)) = match notice {
            Some(TeamNotice::FetchFox) => Some(("GO AND GET", "FOX", MINT)),
            Some(TeamNotice::FetchRabbit) => Some(("GO AND GET", "RABBIT", GOLD)),
            Some(TeamNotice::DragFox) => Some(("DRAG TO GRASS", "FOX", MINT)),
            Some(TeamNotice::DragRabbit) => Some(("DRAG TO GRASS", "RABBIT", GOLD)),
            _ => None,
        } {
            self.panel(Rect(11., y, 82., 41.), 11., CHERRY);
            self.label(52., y + 11., 8.5, 70., verb, CREAM);
            self.label(52., y + 27.5, 12., 70., name, color);
            self.score_panel(g, 100., y, GOLD);
            return;
        }
        let (label, color) = match notice {
            Some(TeamNotice::WaitForRabbit) => ("RABBIT", GOLD),
            Some(TeamNotice::WaitForFox) => ("FOX", MINT),
            Some(TeamNotice::LevelUp) => ("LEVEL UP", GOLD),
            _ => ("CO-OP", MINT),
        };
        self.panel(Rect(11., y, 82., 41.), 11., color);
        if matches!(
            notice,
            Some(TeamNotice::WaitForFox | TeamNotice::WaitForRabbit)
        ) {
            self.label(52., y + 11., 8.5, 67., "WAIT FOR", INK);
            self.label(52., y + 27.5, 12., 67., label, INK);
        } else {
            self.label(52., y + 20.5, 13., 68., label, INK);
        }
        self.score_panel(g, 100., y, GOLD);
    }

    fn team_score(&mut self, duo: &Duo, y: f64, width: f64) {
        self.label(
            180.,
            y,
            15.,
            width,
            &format!("Team score  {}", duo.team_score()),
            INK,
        );
    }

    fn team_lobby(&mut self, duo: &Duo, l: Layout, limit: f64) {
        let base = limit - 36.;
        let top = self.logical(l.pause()).1;
        let y = if base - 30. > self.height * 0.67 {
            base - 30.
        } else {
            top + 52.
        };
        self.panel(Rect(59., y, 242., 23.), 10., INK);
        self.label(
            180.,
            y + 11.5,
            9.8,
            222.,
            if duo.feud() {
                "Land on your partner to shove. Drag the dead to grass."
            } else {
                "Both cross to score. One shared life."
            },
            CREAM,
        );
        for (i, &ready) in duo.ready.iter().enumerate() {
            let x = [90., 270.][i];
            let accent = [MINT, GOLD][i];
            self.panel(
                Rect(x - 77., base, 154., 36.),
                11.,
                if ready { INK } else { accent },
            );
            let ink = if ready { accent } else { INK };
            self.label(x, base + 11., 11., 130., ["FOX", "RABBIT"][i], ink);
            self.label(
                x,
                base + 25.5,
                8.,
                130.,
                if ready { "READY!" } else { "TAP WHEN READY" },
                ink,
            );
        }
    }
}
