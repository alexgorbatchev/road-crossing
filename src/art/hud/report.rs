//! Screens that only bloody mode can reach.
use super::*;
use crate::game::{GOAL, LIVES, pack_throw};

/// A compact car is 1.4 tiles long. Make that a 4.4 m hatchback.
const METRES: f64 = 4.4 / 1.4;
/// Everything the impact scatters, plus the courier's own head.
const PARTS: u8 = 7;

fn parcel(cause: Cause, g: &Game) -> &'static str {
    if g.wounds > 2 {
        return "Left at the scene";
    }
    match cause {
        Cause::Traffic => "Technically delivered",
        Cause::Train => "Several addresses",
        Cause::Water => "Signed for by a fish",
        Cause::Drift => "Out for delivery",
    }
}

fn recovered(cause: Cause, g: &Game) -> String {
    let count = match cause {
        // The tail and the pack may have been lost on the way.
        Cause::Traffic | Cause::Train => PARTS - g.wounds.saturating_sub(1),
        Cause::Water => 1,
        Cause::Drift => 0,
    };
    format!("{count} of {PARTS} parts")
}

impl Canvas<'_> {
    pub(super) fn nine_lives_switch(&mut self, g: &Game, r: Rect) {
        let on = g.lives.is_some();
        let Rect(x, y, w, h) = r;
        let h = h.min(41.);
        self.panel(Rect(x, y, w, h), 11., if on { CHERRY } else { INK });
        let mid = y + h * 0.5;
        // A lamp, lit while the mode is armed.
        self.circle(x + 15., mid, 6., SHADOW, 255);
        self.circle(x + 15., mid, 4.2, if on { GOLD } else { 0x47637c }, 255);
        let center = x + 26. + (w - 34.) * 0.5;
        self.label(center, y + h * 0.34, 11.5, w - 38., "NINE LIVES", CREAM);
        let goal = format!("Get one fox to row {GOAL}");
        let accent = if on { GOLD } else { MINT };
        self.label(center, y + h * 0.72, 7.5, w - 38., &goal, accent);
    }

    pub(super) fn report(&mut self, g: &Game, l: Layout, cause: Cause) {
        let unit = self.scale * l.menu_scale();
        let title = if g.lives.is_some() {
            "Out of foxes"
        } else {
            "Coroner's report"
        };
        self.tall_card(l, title, true, 25.);
        let bar = self.logical(l.menu_header());
        let ends = (bar.0 + 24. * unit, bar.0 + bar.2 - 24. * unit);
        let speed = g.impact_speed.abs() * METRES * 3.6;
        let score = if g.lives.is_some() {
            format!("Row {} of {GOAL}", g.score)
        } else if g.score > g.initial_best {
            format!("{}, a new best", g.score)
        } else {
            format!("{}, best {}", g.score, g.settings.best)
        };
        let means = match cause {
            Cause::Traffic => format!("Traffic, {speed:.0} km/h"),
            Cause::Train => format!("Train, {speed:.0} km/h"),
            Cause::Water => "One large bite".into(),
            Cause::Drift => "Many small bites".into(),
        };
        let pack = if g.wounds > 2 {
            "Lost earlier".into()
        } else if cause.has_wheels() {
            format!(
                "{:.0} m from the rest",
                pack_throw(cause, g.impact_speed) * METRES
            )
        } else {
            "Eaten".into()
        };
        for (i, (name, value)) in [
            ("Score", score.as_str()),
            ("Cause", &means),
            ("Pack", &pack),
            ("Recovered", &recovered(cause, g)),
            ("Parcel", parcel(cause, g)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = self.height * 0.5 + (i as f64 * 17.2 - 49.) * unit;
            self.entry(ends, y, 10.6 * unit, [name, value]);
        }
        let [watch, drive] = l.report_buttons(cause.has_wheels());
        self.half_button(self.logical(watch), "KILLCAM", MINT, unit);
        if cause.has_wheels() {
            self.half_button(self.logical(drive), "DRIVE IT", CHERRY, unit);
        }
        self.button(l, 2, "RETRY", GOLD, Symbol::Restart);
    }

    pub(super) fn half_button(&mut self, r: Rect, text: &str, color: Color, unit: f64) {
        let ink = if matches!(color, CHERRY | INK) {
            CREAM
        } else {
            INK
        };
        self.panel(r, 12., color);
        let Rect(x, y, w, h) = r;
        self.label(x + w * 0.5, y + h * 0.5, 13. * unit, w - 22., text, ink);
    }

    pub(super) fn delivered(&mut self, g: &Game, l: Layout) {
        let unit = self.scale * l.menu_scale();
        let used = g.foxes_used();
        self.menu_card(l, "Delivered!", true);
        let width = self.logical(l.menu_header()).2 - 48.;
        let m = self.height * 0.5;
        let count = if used == 1 {
            "First fox. Show-off.".into()
        } else {
            format!("It took {used} foxes")
        };
        self.label(180., m - 14. * unit, 20. * unit, width, &count, INK);
        // One lamp per fox, spent ones in red.
        for i in 0..LIVES {
            let x = 180. + (f64::from(i) - 4.) * 21. * unit;
            let color = match (i + 1).cmp(&used) {
                std::cmp::Ordering::Less => CHERRY,
                std::cmp::Ordering::Equal => 0x2fa36b,
                std::cmp::Ordering::Greater => 0xd9cfb8,
            };
            self.circle(x, m + 21. * unit, 6.5 * unit, color, 255);
            if i + 1 < used {
                let d = 2.7 * unit;
                let y = m + 21. * unit;
                self.line(&[(x - d, y - d), (x + d, y + d)], 1.8, CREAM);
                self.line(&[(x + d, y - d), (x - d, y + d)], 1.8, CREAM);
            }
        }
        let fewest = format!("Fewest foxes  {}", g.settings.fewest);
        self.label(180., m + 58. * unit, 13. * unit, width, &fewest, INK);
        self.button(l, 2, "AGAIN", GOLD, Symbol::Restart);
    }

    pub(in crate::art) fn killcam_hud(&mut self, l: Layout) {
        let (top, bottom) = (l.top * self.scale, l.bottom * self.scale);
        let bar = 40.;
        self.rect(0., 0., 360., top + bar, 0x0a0812);
        let edge = self.height - bottom - bar;
        self.rect(0., edge, 360., bottom + bar, 0x0a0812);
        let y = top + bar * 0.5;
        self.circle(24., y, 5., 0xff2b34, 255);
        self.label(72., y, 13., 78., "KILLCAM", CREAM);
        self.label(322., y, 11., 40., "1/2x", 0x9b94a8);
        self.label(180., edge + bar * 0.5, 11., 200., "TAP TO SKIP", CREAM);
    }

    pub(in crate::art) fn hunt_hud(&mut self, hunt: &Hunt, l: Layout) {
        self.system_bars(l, l.supports_duo());
        let pause = self.logical(l.pause());
        let y = pause.1;
        self.panel(Rect(11., y, 117., 41.), 11., CHERRY);
        self.label(40., y + 20.5, 24.5, 48., &hunt.kills.to_string(), CREAM);
        self.label(
            90.,
            y + 11.,
            8.5,
            62.,
            if hunt.kills == 1 {
                "FOX HIT"
            } else {
                "FOXES HIT"
            },
            CREAM,
        );
        let best = format!("Best {}", hunt.stage.settings.kills.max(hunt.kills));
        self.label(90., y + 27.5, 11., 62., &best, GOLD);
        let seconds = hunt.left.div_ceil(1000);
        let hurry = seconds <= 5;
        self.panel(Rect(135., y, 73., 41.), 11., if hurry { GOLD } else { INK });
        let ink = if hurry { INK } else { CREAM };
        self.label(171.5, y + 11., 8.5, 63., "SECONDS", ink);
        self.label(171.5, y + 27.5, 14., 63., &seconds.to_string(), ink);
        if hunt.running() {
            self.pause_button(pause, true);
            self.pedal(hunt, l);
            return;
        }
        self.dim(0., self.height, 135);
        let unit = self.scale * l.menu_scale();
        let width = self.logical(l.menu_header()).2 - 48.;
        let m = self.height * 0.5;
        if hunt.over() {
            self.menu_card(l, "Shift over", true);
            let text = match hunt.kills {
                0 => "A clean licence".into(),
                1 => "1 fox hit".into(),
                n => format!("{n} foxes hit"),
            };
            self.label(180., m - 13. * unit, 20. * unit, width, &text, INK);
            self.label(180., m + 18. * unit, 13. * unit, width, &best, INK);
            self.button(l, 1, "DRIVE AGAIN", MINT, Symbol::Restart);
            self.button(l, 2, "BACK TO CROSSING", GOLD, Symbol::Back);
        } else {
            self.menu_card(l, "On a break", true);
            self.pause_controls([l.button(0), l.button(1)], hunt.stage.settings.muted);
            self.button(l, 2, "QUIT DRIVING", INK, Symbol::Back);
        }
    }

    /// Shown until the driver has let go of the pedal once, then never again.
    /// The wording holds still so it cannot flicker with every press.
    fn pedal(&mut self, hunt: &Hunt, l: Layout) {
        if hunt.coached {
            return;
        }
        let limit = self.height - (l.bottom + 12.) * self.scale - 39.;
        let y = (self.height * 0.86).min(limit);
        self.panel(Rect(60., y, 240., 34.), 17., INK);
        let share = hunt.speed / hunt.top_speed();
        self.rounded(Rect(76., y + 24., 208., 4.), 2., SHADOW, 255);
        if share > 0.02 {
            self.rounded(Rect(76., y + 24., 208. * share, 4.), 2., GOLD, 255);
        }
        let text = "HOLD TO DRIVE, LET GO TO BRAKE";
        self.label(180., y + 12.5, 11., 212., text, CREAM);
    }
}
