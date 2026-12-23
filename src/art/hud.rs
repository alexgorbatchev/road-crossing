mod duo;
mod report;
mod update;
use super::*;
use crate::{
    game::{Cause, Mode, Role},
    input::ROW,
    update::Updates,
};
use tiny_skia::{LineCap, LineJoin, Stroke};

const MINT: Color = 0x76ebd0;
const SHADOW: Color = 0x0d203b;
const CHERRY: Color = 0xab1234;

#[derive(Clone, Copy, PartialEq)]
enum TeamNotice {
    WaitForFox,
    WaitForRabbit,
    LevelUp,
    FetchFox,
    FetchRabbit,
    DragFox,
    DragRabbit,
}

#[derive(PartialEq)]
pub(super) struct Header {
    pause: Rect,
    score: i32,
    best: i32,
    highlight: bool,
    playing: bool,
    bloody: bool,
    role: Role,
    notice: Option<TeamNotice>,
    lives: Option<u8>,
}

#[derive(Clone, Copy)]
struct LayerRun {
    /// High bit 1 = solid opaque fill (color in payload); 0 = blended slice (offset in payload).
    x0_solid: u16,
    x1: u16,
    payload: u32,
}

const LAYER_SOLID_BIT: u16 = 1 << 15;
const LAYER_X_MASK: u16 = !LAYER_SOLID_BIT;

/// Compact row-sparse encoding of the static HUD header layer.
/// Skips transparent background pixels and fills solid panel interiors directly.
#[derive(Default)]
pub(super) struct SparseLayer {
    pub height: u32,
    runs: Vec<LayerRun>,
    row_offsets: Vec<u32>,
    pixels: Vec<u32>,
}

impl SparseLayer {
    fn encode(&mut self, layer: &Pixmap) {
        let w = layer.width() as usize;
        let h = layer.height() as usize;
        let src: &[u32] = bytemuck::cast_slice(layer.data());
        self.height = layer.height();
        let Self {
            runs,
            row_offsets,
            pixels,
            ..
        } = self;
        runs.clear();
        row_offsets.clear();
        pixels.clear();
        row_offsets.push(0);
        for y in 0..h {
            let row = &src[y * w..(y + 1) * w];
            let mut x = 0;
            while x < w {
                let c = row[x];
                if c == 0 {
                    x += 1;
                    continue;
                }
                if (c >> 24) == 255 {
                    let start = x;
                    x += 1;
                    while x < w && row[x] == c {
                        x += 1;
                    }
                    if x - start >= 4 {
                        runs.push(LayerRun {
                            x0_solid: LAYER_SOLID_BIT | (start as u16),
                            x1: x as u16,
                            payload: c,
                        });
                        continue;
                    }
                    // Short opaque run: emit as blended slice.
                    let off = pixels.len() as u32;
                    pixels.extend_from_slice(&row[start..x]);
                    runs.push(LayerRun {
                        x0_solid: start as u16,
                        x1: x as u16,
                        payload: off,
                    });
                } else {
                    let start = x;
                    x += 1;
                    while x < w && row[x] != 0 {
                        if (row[x] >> 24) == 255
                            && x + 3 < w
                            && row[x + 1] == row[x]
                            && row[x + 2] == row[x]
                            && row[x + 3] == row[x]
                        {
                            break;
                        }
                        x += 1;
                    }
                    let off = pixels.len() as u32;
                    pixels.extend_from_slice(&row[start..x]);
                    runs.push(LayerRun {
                        x0_solid: start as u16,
                        x1: x as u16,
                        payload: off,
                    });
                }
            }
            row_offsets.push(runs.len() as u32);
        }
    }

    pub fn blit_band(
        &self,
        band_pixels: &mut [u32],
        width: usize,
        y_offset: usize,
        band_height: usize,
    ) {
        let y_end = (y_offset + band_height).min(self.height as usize);
        if y_offset >= y_end {
            return;
        }
        for y in y_offset..y_end {
            let r0 = self.row_offsets[y] as usize;
            let r1 = self.row_offsets[y + 1] as usize;
            if r0 == r1 {
                continue;
            }
            let dst_row = &mut band_pixels[(y - y_offset) * width..(y - y_offset + 1) * width];
            for run in &self.runs[r0..r1] {
                let x0 = (run.x0_solid & LAYER_X_MASK) as usize;
                let x1 = run.x1 as usize;
                if (run.x0_solid & LAYER_SOLID_BIT) != 0 {
                    dst_row[x0..x1].fill(run.payload);
                } else {
                    let off = run.payload as usize;
                    let src = &self.pixels[off..off + (x1 - x0)];
                    for (dst, &color) in dst_row[x0..x1].iter_mut().zip(src) {
                        *dst = over(*dst, color, true);
                    }
                }
            }
        }
    }
}

enum Symbol {
    Play,
    Back,
    Speaker(bool),
    Restart,
    Download,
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
        let path = p.finish().unwrap();
        if let Some(list) = &mut self.record {
            list.push_stroke_line(path, width as f32, color, self.ratio);
            return;
        }
        let s = self.ratio as f32;
        let stroke = Stroke {
            width: width as f32,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.surface.stroke_path(
            &path,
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
            Symbol::Download => {
                self.line(&[(x, y - 7.), (x, y + 3.)], 2.4, c);
                self.line(
                    &[(x - 4.5, y - 1.), (x, y + 3.5), (x + 4.5, y - 1.)],
                    2.4,
                    c,
                );
                self.line(&[(x - 6., y + 8.), (x + 6., y + 8.)], 2.4, c)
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
        self.button_at(l.button(i), s, c, icon)
    }
    fn button_at(&mut self, r: Rect, s: &str, c: Color, icon: Symbol) {
        let r = self.logical(r);
        let mid = r.1 + r.3 * 0.5;
        let fg = if c == INK { CREAM } else { INK };
        self.panel(r, 12., c);
        self.symbol(r.0 + 21., mid, icon, fg);
        self.label(186., mid, 13.5, r.2 - 68., s, fg)
    }
    fn header(&mut self, g: &Game, pause: Rect, notice: Option<TeamNotice>) {
        let key = Header {
            pause,
            score: g.score,
            best: g.settings.best,
            highlight: g.record_until > g.time,
            playing: g.role == Role::Solo && g.mode == Mode::Play,
            role: g.role,
            bloody: g.bloody,
            notice,
            lives: g.lives,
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
            let width = self.target_width();
            let mut layer_pixmap = self
                .renderer
                .header_pixels
                .take()
                .filter(|p| p.width() == width && p.height() == height)
                .map(|mut p| {
                    p.data_mut().fill(0);
                    p
                })
                .unwrap_or_else(|| Pixmap::new(width, height).unwrap());
            let saved_record = self.record.take();
            std::mem::swap(&mut layer_pixmap, &mut self.surface);
            match key.role {
                Role::Racer(side) => self.race_numbers(g, side, pause.1),
                Role::Fox | Role::Rabbit => self.team_numbers(g, pause.1, notice),
                Role::Solo => self.numbers(g, pause.1),
            }
            if key.playing {
                self.pause_button(pause, g.bloody);
            }
            std::mem::swap(&mut layer_pixmap, &mut self.surface);
            self.record = saved_record;
            let mut layer = self
                .renderer
                .header
                .take()
                .map(|(_, layer)| layer)
                .unwrap_or_default();
            layer.encode(&layer_pixmap);
            self.renderer.header_pixels = Some(layer_pixmap);
            self.renderer.header = Some((key, layer));
        }
        let (_, layer) = self.renderer.header.as_ref().unwrap();
        if let Some(list) = &mut self.record {
            list.push_header(layer.height);
        } else {
            let w = self.surface.width() as usize;
            let h = self.surface.height() as usize;
            let pixels: &mut [u32] = bytemuck::cast_slice_mut(self.surface.data_mut());
            layer.blit_band(pixels, w, 0, h);
        }
    }
    // Android reports integer insets. Snap back to the corresponding
    // physical row after converting through dp.
    pub(super) fn dim(&mut self, top: f64, bottom: f64, alpha: u8) {
        let row = |y: f64| ((y * self.ratio).round() as u32).min(self.target_height()) as usize;
        let r0 = row(top);
        let r1 = row(bottom);
        if r0 >= r1 {
            return;
        }
        let color = tiny_skia::ColorU8::from_rgba(
            SHADOW as u8,
            (SHADOW >> 8) as u8,
            (SHADOW >> 16) as u8,
            alpha,
        )
        .premultiply();
        let src = u32::from_le_bytes([color.red(), color.green(), color.blue(), alpha]);
        if let Some(list) = &mut self.record {
            list.push_dim(r0, r1, src);
            return;
        }
        let w = self.surface.width() as usize;
        let pixels: &mut [u32] = bytemuck::cast_slice_mut(self.surface.data_mut());
        for p in &mut pixels[r0 * w..r1 * w] {
            *p = over(*p, src, false);
        }
    }
    fn score_panel(&mut self, g: &Game, x: f64, y: f64, accent: Color) {
        self.panel(Rect(x, y, 117., 41.), 11., INK);
        self.label(x + 29., y + 20., 24.5, 48., &g.score.to_string(), CREAM);
        self.rounded(Rect(x + 57., y + 7., 1.4, 27.), 0.7, 0x47637c, 255);
        self.label(x + 87., y + 11., 8.5, 46., "LEVEL", accent);
        self.label(x + 87., y + 27.5, 14., 45., &g.level().to_string(), CREAM);
    }
    fn numbers(&mut self, g: &Game, y: f64) {
        self.score_panel(g, 11., y, MINT);
        if let Some(left) = g.lives {
            self.panel(Rect(135., y, 73., 41.), 11., CHERRY);
            self.label(171.5, y + 11., 8.5, 63., "FOXES LEFT", CREAM);
            self.label(171.5, y + 27.5, 14., 63., &left.to_string(), CREAM);
            return;
        }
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
    fn pause_button(&mut self, pause: Rect, bloody: bool) {
        self.panel(pause, 12., if bloody { CHERRY } else { INK });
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
    fn bloody_trim(&mut self, Rect(x, y, w, h): Rect) {
        let mid = y + h * 0.49;
        for cx in [x + 18., x + w - 18.] {
            self.rounded(Rect(cx - 9., mid - 9., 18., 15.), 7., CREAM, 255);
            for dx in [-3.6, 0., 3.6] {
                self.rounded(Rect(cx + dx - 1.35, mid + 4., 2.7, 5.), 1., CREAM, 255);
            }
            for dx in [-3.7, 3.7] {
                self.circle(cx + dx, mid - 0.8, 2.8, CHERRY, 255);
            }
            self.circle(cx, mid + 3.3, 1.15, CHERRY, 255);
        }
        // Let the drips flow into the gutter above the first control.
        for (position, length, radius) in [
            (0.075, 0.16, 3.5),
            (0.13, 0.08, 2.5),
            (0.27, 0.24, 4.2),
            (0.61, 0.1, 3.),
            (0.81, 0.2, 3.8),
            (0.91, 0.09, 2.6),
        ] {
            let (cx, cy) = (x + w * position, y + h);
            let end = cy + h * length;
            let mut path = PathBuilder::new();
            let (u, v, bottom, r) = (cx as f32, cy as f32, end as f32, radius as f32);
            path.move_to(u - r * 2.5, v - 1.);
            path.quad_to(u - r * 0.7, v, u - r, bottom - r);
            path.cubic_to(
                u - r,
                bottom + r * 0.4,
                u + r,
                bottom + r * 0.4,
                u + r,
                bottom - r,
            );
            path.quad_to(u + r * 0.7, v, u + r * 2.5, v - 1.);
            path.close();
            self.fill_owned(path.finish().unwrap(), CHERRY, 255);
            self.circle(
                cx - radius * 0.35,
                end - radius,
                radius * 0.28,
                0xff8272,
                255,
            );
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
    fn system_bars(&mut self, l: Layout, unfolded: bool) {
        self.dim(0., l.top * self.scale, 185);
        let edge = self.height - l.bottom * self.scale;
        self.dim(edge, self.height, 185);
        if unfolded && l.bottom >= 48. {
            // Three-button navigation can float above a tablet taskbar.
            // Fade into the course beyond the glyphs' 30 dp footprint.
            self.dim(edge - 30. * self.scale, edge, 162);
            for i in 0..18 {
                let y = edge - (48 - i) as f64 * self.scale;
                self.dim(y, y + self.scale, 5 + i * 9);
            }
        }
    }
    pub(super) fn hud(&mut self, g: &Game, l: Layout, updates: &Updates) {
        let depth = l.bottom * self.scale;
        self.system_bars(l, l.supports_duo());
        let pause = self.logical(l.pause());
        self.header(g, pause, None);
        if g.mode == Mode::Play {
            if !g.started && l.supports_duo() {
                let r = self.logical(l.two_players());
                self.panel(r, 11., GOLD);
                self.label(
                    r.0 + r.2 / 2.,
                    r.1 + r.3 / 2.,
                    12.,
                    r.2 - 14.,
                    "2 PLAYERS",
                    INK,
                );
            }
            if !g.started && g.bloody {
                self.nine_lives_switch(g, self.logical(l.nine_lives()));
            }
            self.live(g, pause, depth);
            if updates.is_open() {
                self.update_card(updates, l);
            } else if !g.started && updates.is_offered() {
                self.update_button(l);
            }
            return;
        }
        if updates.is_open() {
            self.update_card(updates, l);
            return;
        }
        if matches!(g.mode, Mode::Impact(..)) {
            return;
        }
        self.dim(0., self.height, 135);
        let m = self.height / 2.;
        if let Mode::Countdown(left) = g.mode {
            self.countdown(left);
            return;
        }
        let unit = self.scale * l.menu_scale();
        let width = self.logical(l.menu_header()).2;
        let title = match g.mode {
            Mode::Choose => {
                self.menu_card(l, "Two players", false);
                self.mode_button(l, 0, "CO-OP", "Share one score", MINT);
                self.mode_button(l, 1, "RACE", "Highest score wins", GOLD);
                self.button(l, 2, "SOLO", INK, Symbol::Back);
                return;
            }
            Mode::Result(cause) if g.bloody => {
                self.report(g, l, cause);
                return;
            }
            Mode::Delivered => {
                self.delivered(g, l);
                return;
            }
            Mode::Pause => {
                self.pause_menu(g, l, updates);
                return;
            }
            Mode::Confirm => "Restart?",
            Mode::Result(Cause::Drift) => "Swept away",
            Mode::Result(Cause::Traffic) => "Hit in traffic",
            Mode::Result(Cause::Water) => "Splash!",
            Mode::Result(Cause::Train) => "Hit by a train",
            _ => return,
        };
        self.menu_card(l, title, g.bloody);
        match g.mode {
            Mode::Confirm => {
                self.label(
                    180.,
                    m - 6. * unit,
                    13.,
                    width - 39.,
                    if g.lives.is_some() {
                        "All nine foxes start over."
                    } else {
                        "Your best stays saved."
                    },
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

    fn pause_menu(&mut self, g: &Game, l: Layout, updates: &Updates) {
        let title = if g.bloody { "Bloody mode" } else { "Paused" };
        self.tall_card(l, title, g.bloody, ROW);
        self.pause_controls([l.pause_row(0), l.pause_row(1)], g.settings.muted);
        let unit = self.scale * l.menu_scale();
        let [restart, exit] = l.restart_or_exit();
        self.half_button(self.logical(restart), "RESTART", INK, unit);
        self.half_button(self.logical(exit), "EXIT", INK, unit);
        let entry = updates.entry();
        let color = if entry.offered { MINT } else { INK };
        self.double_button(
            l.pause_row(3),
            // Small enough that every answer fits at the same size.
            (&entry.title, 0.245),
            &entry.detail,
            color,
            Symbol::Download,
        );
    }

    fn pause_controls(&mut self, [resume, sound]: [Rect; 2], muted: bool) {
        self.button_at(resume, "RESUME", GOLD, Symbol::Play);
        self.button_at(
            sound,
            if muted { "SOUND OFF" } else { "SOUND ON" },
            MINT,
            Symbol::Speaker(muted),
        );
    }

    fn countdown(&mut self, left: u64) {
        let m = self.height / 2.;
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
    }

    fn menu_card(&mut self, l: Layout, title: &str, bloody: bool) {
        self.tall_card(l, title, bloody, 0.);
    }

    /// Raise the heading by `extra` to make room for more text.
    fn tall_card(&mut self, l: Layout, title: &str, bloody: bool, extra: f64) {
        let unit = self.scale * l.menu_scale();
        let Rect(x, y, width, h) = self.logical(l.menu_header());
        let y = y - extra * unit;
        let bar = Rect(x, y, width, h);
        self.panel(Rect(x, y, width, (279. + extra) * unit), 21., CREAM);
        let color = if bloody { CHERRY } else { INK };
        self.rounded(bar, 21., color, 255);
        self.rect(x, y + 37. * unit, width, 28. * unit, color);
        self.label(180., y + 32. * unit, 22., width - 66., title, CREAM);
        if bloody {
            self.bloody_trim(bar);
        } else {
            for x in [x + 15., x + width - 15.] {
                self.circle(x, y + 33. * unit, 4.4, SHADOW, 255);
                self.circle(x, y + 32. * unit, 3.4, GOLD, 255);
            }
        }
    }
}
