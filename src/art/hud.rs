use super::*;
use crate::game::{Cause, Mode};
use tiny_skia::{LineCap, LineJoin, Stroke};

const MINT: Color = 0x76ebd0;
const SHADOW: Color = 0x0d203b;

#[derive(PartialEq)]
pub(super) struct Header {
    pause: Rect,
    score: i32,
    best: i32,
    highlight: bool,
    playing: bool,
}

enum Symbol {
    Play,
    Back,
    Speaker(bool),
    Restart,
}

impl Canvas<'_> {
    fn panel(&mut self, Rect(x, y, w, h): Rect, r: f64, c: Color) {
        self.rounded(Rect(x - 1., y + 3., w + 2., h + 2.), r + 1., SHADOW, 52);
        self.rounded(
            Rect(x, y + 2.7, w, h),
            r,
            if c == INK { SHADOW } else { shade(c, 0.74) },
            255,
        );
        self.rounded(Rect(x, y, w, h), r, shade(c, 1.22), 255);
        self.rounded(Rect(x, y + 1.1, w, h - 1.1), r, c, 255);
    }
    pub(super) fn line(&mut self, points: &[Point], width: f64, color: Color) {
        let mut p = PathBuilder::new();
        p.move_to(points[0].0 as f32, points[0].1 as f32);
        for &(x, y) in &points[1..] {
            p.line_to(x as f32, y as f32)
        }
        let s = self.ratio as f32;
        let stroke = Stroke {
            width: width as f32,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.surface.stroke_path(
            &p.finish().unwrap(),
            &Self::paint(color, 255),
            &stroke,
            Transform::from_scale(s, s),
            None,
        )
    }
    fn symbol(&mut self, x: f64, y: f64, icon: Symbol, c: Color) {
        match icon {
            Symbol::Back => {
                self.line(&[(x + 2., y - 6.), (x - 4., y), (x + 2., y + 6.)], 2.7, c);
                self.line(&[(x - 4., y), (x + 8., y)], 2.7, c)
            }
            Symbol::Play => {
                self.polygon(&[(x - 5., y - 8.), (x + 8., y), (x - 5., y + 8.)], c, 255)
            }
            Symbol::Speaker(muted) => {
                self.polygon(
                    &[
                        (x - 9., y - 3.5),
                        (x - 5., y - 3.5),
                        (x, y - 8.),
                        (x, y + 8.),
                        (x - 5., y + 3.5),
                        (x - 9., y + 3.5),
                    ],
                    c,
                    255,
                );
                if muted {
                    for s in [-1., 1.] {
                        self.line(&[(x + 4., y + 2.6 * s), (x + 9., y - 2.6 * s)], 2., c)
                    }
                } else {
                    for r in [4., 8.] {
                        self.line(
                            &[
                                (x + 0.78 * r, y - 0.65 * r),
                                (x + r, y - 0.26 * r),
                                (x + r, y + 0.26 * r),
                                (x + 0.78 * r, y + 0.65 * r),
                            ],
                            1.94,
                            c,
                        )
                    }
                }
            }
            Symbol::Restart => {
                let arc: [_; 16] = std::array::from_fn(|i| {
                    let angle = -2.32 + i as f64 * 0.325;
                    (x + 6.6 * angle.cos(), y + 6.6 * angle.sin())
                });
                self.line(&arc, 2.55, c);
                self.line(
                    &[(x - 6.9, y - 7.6), (x - 6.3, y - 2.8), (x - 1.5, y - 3.5)],
                    2.25,
                    c,
                )
            }
        }
    }
    fn logical(&self, Rect(x, y, w, h): Rect) -> Rect {
        Rect(
            x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }
    fn button(&mut self, l: Layout, i: usize, s: &str, c: Color, icon: Symbol) {
        let r = self.logical(l.button(i));
        let mid = r.1 + r.3 * 0.5;
        let fg = if c == INK { CREAM } else { INK };
        self.panel(r, 12., c);
        self.symbol(r.0 + 21., mid, icon, fg);
        self.label(186., mid, 13.5, r.2 - 68., s, fg)
    }
    fn header(&mut self, g: &Game, pause: Rect) {
        let key = Header {
            pause,
            score: g.score,
            best: g.settings.best,
            highlight: g.record_until > g.time,
            playing: g.mode == Mode::Play,
        };
        // The header is stationary between landings. Compose its native
        // glyph outlines once, including their transparent curved edges.
        if self
            .renderer
            .header
            .as_ref()
            .is_none_or(|(old, _)| *old != key)
        {
            let bottom = pause.1 + pause.3.max(41.) + 6.;
            let height = (bottom * self.ratio).ceil().max(1.) as u32;
            let mut overlay = Pixmap::new(self.surface.width(), height).unwrap();
            std::mem::swap(&mut overlay, &mut self.surface);
            self.numbers(g, pause.1);
            if key.playing {
                self.pause_button(pause);
            }
            std::mem::swap(&mut overlay, &mut self.surface);
            self.renderer.header = Some((key, overlay));
        }
        let (_, layer) = self.renderer.header.as_ref().unwrap();
        overlay(&mut self.surface, layer);
    }
    // Android reports integer insets. Snap back to the corresponding
    // physical row after converting through dp.
    pub(super) fn dim(&mut self, top: f64, bottom: f64, alpha: u8) {
        let row = |y: f64| {
            ((y * self.ratio).round() as u32).min(self.surface.height()) as usize
                * self.surface.width() as usize
        };
        let range = row(top)..row(bottom);
        let color = tiny_skia::ColorU8::from_rgba(
            SHADOW as u8,
            (SHADOW >> 8) as u8,
            (SHADOW >> 16) as u8,
            alpha,
        )
        .premultiply();
        let src = u32::from_le_bytes([color.red(), color.green(), color.blue(), alpha]);
        let pixels: &mut [u32] = bytemuck::cast_slice_mut(self.surface.data_mut());
        for p in &mut pixels[range] {
            *p = over(*p, src, false);
        }
    }
    fn numbers(&mut self, g: &Game, y: f64) {
        self.panel(Rect(11., y, 117., 41.), 11., INK);
        self.label(40., y + 20., 24.5, 48., &g.score.to_string(), CREAM);
        self.rounded(Rect(68., y + 7., 1.4, 27.), 0.7, 0x47637c, 255);
        self.label(98., y + 11., 8.5, 46., "LEVEL", MINT);
        self.label(98., y + 27.5, 14., 45., &g.level().to_string(), CREAM);
        let record = g.record_until > g.time;
        self.panel(
            Rect(135., y, 73., 41.),
            11.,
            if record { GOLD } else { INK },
        );
        let ink = if record { INK } else { GOLD };
        let mut crown = PathBuilder::new();
        let y0 = y as f32;
        crown.move_to(149., y0 + 6.3);
        for (a, b) in [
            (152.8, 10.),
            (155.4, 5.),
            (158.2, 10.),
            (162., 6.3),
            (160.6, 14.),
            (150.3, 14.),
        ] {
            crown.line_to(a, y0 + b)
        }
        crown.close();
        self.fill(&crown.finish().unwrap(), ink, 255);
        self.line(&[(151., y + 15.9), (160., y + 15.9)], 1.2, ink);
        self.label(181., y + 11., 8.5, 34., "BEST", ink);
        self.label(171.5, y + 27.5, 14., 63., &g.settings.best.to_string(), ink)
    }
    fn pause_button(&mut self, pause: Rect) {
        self.panel(pause, 12., INK);
        let mid = pause.0 + pause.2 / 2.;
        for i in [-4.6, 4.6] {
            self.rounded(
                Rect(mid + i - 2.45, pause.1 + pause.3 / 2. - 8.5, 4.9, 17.),
                1.65,
                CREAM,
                255,
            )
        }
    }
    fn live(&mut self, g: &Game, pause: Rect, bottom: f64) {
        if !g.started {
            // Include the panel's five-unit shadow in the 12dp inset.
            let limit = self.height - bottom - 12. * self.scale - 39.;
            let y = (self.height * 0.83).min(limit);
            self.panel(Rect(104., y, 152., 34.), 17., INK);
            let dot = 2. * (g.time as f64 * 0.006).sin();
            for side in [-1., 1.] {
                let x = 180. + side * (63. + dot);
                self.line(
                    &[(x, y + 13.), (x - side * 4., y + 17.), (x, y + 21.)],
                    2.75,
                    GOLD,
                )
            }
            self.label(180., y + 17., 12., 102., "TAP OR SWIPE", CREAM);
        } else if g.level_until > g.time {
            let label = format!("LEVEL {}", g.level());
            let y = pause.1 + pause.3.max(41.) + 11.;
            self.panel(Rect(125., y, 110., 30.), 12., GOLD);
            self.label(180., y + 15., 12., 90., &label, INK)
        }
    }
    pub(super) fn hud(&mut self, g: &Game, l: Layout) {
        let depth = l.bottom * self.scale;
        self.dim(0., l.top * self.scale, 185);
        self.dim(self.height - depth, self.height, 185);
        let pause = self.logical(l.pause());
        self.header(g, pause);
        if g.mode == Mode::Play {
            self.live(g, pause, depth);
            return;
        }
        if matches!(g.mode, Mode::Impact(..)) {
            return;
        }
        self.dim(0., self.height, 135);
        let m = self.height / 2.;
        if let Mode::Countdown(left) = g.mode {
            self.panel(Rect(146., m - 39., 68., 73.), 20., GOLD);
            self.label(
                180.,
                m - 7.,
                35.,
                46.,
                &left.div_ceil(1000).to_string(),
                INK,
            );
            self.rounded(Rect(159., m + 21., 42., 3.), 1.5, 0xd88831, 255);
            self.rounded(
                Rect(159., m + 21., 42. * left as f64 / 3000., 3.),
                1.5,
                INK,
                255,
            );
            return;
        }
        let unit = self.scale * l.menu_scale();
        let width = (l.button(0).2 * self.scale + 36.).min(340.);
        let x = 180. - width * 0.5;
        let y = m - 113. * unit;
        let title = match g.mode {
            Mode::Pause => "Paused",
            Mode::Confirm => "Restart?",
            Mode::Result(Cause::Drift) => "Swept away",
            Mode::Result(Cause::Traffic) => "Hit in traffic",
            Mode::Result(Cause::Water) => "Splash!",
            Mode::Result(Cause::Train) => "Hit by a train",
            _ => return,
        };
        self.panel(Rect(x, y, width, 279. * unit), 21., CREAM);
        self.rounded(Rect(x, y, width, 65. * unit), 21., INK, 255);
        self.rect(x, y + 37. * unit, width, 28. * unit, INK);
        self.label(180., y + 32. * unit, 22., width - 66., title, CREAM);
        for x in [x + 15., x + width - 15.] {
            self.circle(x, y + 33. * unit, 4.4, SHADOW, 255);
            self.circle(x, y + 32. * unit, 3.4, GOLD, 255);
        }
        match g.mode {
            Mode::Pause => {
                self.button(l, 0, "RESUME", GOLD, Symbol::Play);
                self.button(
                    l,
                    1,
                    if g.settings.muted {
                        "SOUND OFF"
                    } else {
                        "SOUND ON"
                    },
                    MINT,
                    Symbol::Speaker(g.settings.muted),
                );
                self.button(l, 2, "RESTART", INK, Symbol::Restart)
            }
            Mode::Confirm => {
                self.label(
                    180.,
                    m - 6. * unit,
                    13.,
                    width - 39.,
                    "Your best stays saved.",
                    INK,
                );
                self.button(l, 1, "CANCEL", MINT, Symbol::Back);
                self.button(l, 2, "RESTART", GOLD, Symbol::Restart)
            }
            Mode::Result(_) => {
                let record = g.score > g.initial_best;
                let center = m + if record { 0. } else { 17. * unit };
                self.label(
                    180.,
                    center - 13. * unit,
                    21.,
                    width - 48.,
                    &format!("Score  {}", g.score),
                    INK,
                );
                self.label(
                    180.,
                    center + 21. * unit,
                    13.,
                    width - 48.,
                    &format!("Best  {}", g.settings.best),
                    INK,
                );
                if record {
                    self.rounded(Rect(128., m + 42. * unit, 104., 29. * unit), 10., INK, 255);
                    self.label(180., m + 56.5 * unit, 10.5, 88., "NEW BEST", GOLD)
                }
                self.button(l, 2, "RETRY", GOLD, Symbol::Restart)
            }
            _ => {}
        }
    }
}
