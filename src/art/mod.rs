//! Controls occupy a 360-unit grid. The shared camera fits both players
//! by showing a wider stretch of the course at the same viewing angle.
//! Paths, lettering and model samples all resolve in physical device pixels.
mod bank;
mod blood;
mod courier;
mod ground;
mod haunt;
mod hud;
mod model;
mod pool;
mod rabbit;
mod river;
mod stamp;
mod typeface;
mod vehicles;
mod world;

use crate::update::Updates;
use crate::{
    game::{Cause, Game, Mode},
    hunt::Hunt,
    input::{Duo, DuoMode, Layout, Rect, Session},
};
use model::{Model, Pose};
use stamp::Figure;
use std::collections::HashMap;
use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

type Point = (f64, f64);
type Color = u32;
const INK: Color = 0x17304c;
const CREAM: Color = 0xfff9e7;
const GOLD: Color = 0xffcc4a;
const RED: Color = 0xf55345;
const PITCH: f64 = 25.5;
const SLOPE: f64 = 0.266;
const RISE: f64 = 31.;
const SLANT: f64 = 12.;
// Centre the nine-column strip halfway between the two rows behind the
// player and the seven ahead. Including their outside corners takes
// 9 columns × 26.5 + 10 rows × 12 = 358.5 of the 360 design units.
const SPAN: f64 = 26.5;
const LOOK_AHEAD: f64 = 2.5;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Asset {
    Plant(u8, Color, bool),
    Stone(u8),
    WaterLanding(usize),
    Log {
        length: u64,
        grain: u32,
    },
    Post {
        bank: bool,
    },
    Sleeper,
    Cross(u8),
    Signal,
    Car {
        van: bool,
        right: bool,
        color: Color,
        trim: u32,
    },
    Train {
        nose: bool,
        right: bool,
    },
}

/// Reuse rigid geometry, compressed ground, sparse HUD layers, and a bounded
/// horizontal-band worker pool. Ripples, lights, moving objects and the rider
/// use the exact simulation instant.
#[derive(Default)]
pub struct Renderer {
    width: u32,
    world_ratio: f64,
    figures: HashMap<Asset, Figure>,
    ground: Option<pool::GroundCache>,
    header: Option<(hud::Header, hud::SparseLayer)>,
    frame: Option<Pixmap>,
    header_pixels: Option<Pixmap>,
    draw_list: pool::DrawList,
    scratch: model::Scratch,
    pool: Option<pool::BandPool>,
    pool_initialized: bool,
}
struct Canvas<'a> {
    renderer: &'a mut Renderer,
    surface: Pixmap,
    record: Option<pool::DrawList>,
    ratio: f64,
    scale: f64,
    height: f64,
    camera: f64,
    look_ahead: f64,
    /// The column in the middle of the screen on the camera's own row.
    middle: f64,
    time: u64,
    /// Several victims at once share one screen without dimming it.
    crowded: bool,
}

/// How close the killcam gets.
const CLOSE_UP: f64 = 1.85;

#[derive(Clone, Copy, Default)]
enum View<'a> {
    #[default]
    Solo,
    Offer(&'a Updates),
    Killcam,
    Hunt(&'a Hunt),
    Duo(&'a Duo, usize, bool),
}
/// Remains that have stopped moving, and what did it.
fn settled(g: &Game) -> Option<Cause> {
    match g.mode {
        Mode::Result(cause) => Some(cause),
        _ => None,
    }
}
fn shade(c: Color, f: f64) -> Color {
    let channel = |s: u32| ((((c >> s) & 255) as f64 * f).min(255.) as u32) << s;
    channel(16) | channel(8) | channel(0)
}

// One 16-bit lane per channel leaves room for the 8-bit weight.
const CHANNELS: u64 = 0x00ff00ff00ff00ff;
#[inline(always)]
fn wide(pixel: u32) -> u64 {
    let c = u64::from(pixel);
    (c | (c << 24)) & CHANNELS
}

// Match tiny-skia's source-over rounding. Its sampled images use full
// precision (round to nearest /255), uniform fills use the 8-bit pipeline.
#[inline(always)]
fn over(dst: u32, src: u32, sampled: bool) -> u32 {
    let remaining = 255 - u64::from(src >> 24);
    let product = wide(dst) * remaining;
    let rounded = if sampled {
        let t = product + 0x0080008000800080;
        t + ((t >> 8) & CHANNELS)
    } else {
        product + CHANNELS
    };
    let color = (rounded >> 8) & CHANNELS;
    src + (color | (color >> 24)) as u32
}

#[cfg(test)]
fn overlay(screen: &mut Pixmap, layer: &Pixmap) {
    debug_assert_eq!(screen.width(), layer.width());
    let screen: &mut [u32] = bytemuck::cast_slice_mut(screen.data_mut());
    let src: &[u32] = bytemuck::cast_slice(layer.data());
    for (dst, &color) in screen.iter_mut().zip(src) {
        if color != 0 {
            *dst = over(*dst, color, true);
        }
    }
}

impl Renderer {
    /// Render directly into a reused internal BGRA framebuffer and return a
    /// borrowed slice, avoiding per-frame full-screen heap allocations.
    pub fn frame(&mut self, g: &Game, layout: Layout, w: u32, h: u32) -> &[u8] {
        self.frame_with_hud(g, layout, w, h, View::Solo)
    }

    /// Each board has a separate cache and renders at its actual pixel width.
    pub fn board(&mut self, session: &Session, side: usize, w: u32, h: u32) -> &[u8] {
        let mut layout = session.layout;
        let Some(duo) = &session.duo else {
            let view = match &session.hunt {
                Some(hunt) => View::Hunt(hunt),
                None if session.replay.is_some() => View::Killcam,
                None if session.offers_update() => View::Offer(&session.updates),
                None => View::Solo,
            };
            return self.frame_with_hud(session.solo_view(), layout, w, h, view);
        };
        if session.split_screen() {
            layout.w *= 0.5;
        }
        // The survivor stops at contact. Keep the world on that same clock
        // so a moving log cannot slide out from underneath their feet.
        let side = if duo.mode == DuoMode::Coop {
            usize::from(duo.players[1].time < duo.players[0].time)
        } else {
            side
        };
        self.frame_with_hud(
            &duo.players[side],
            layout,
            w,
            h,
            View::Duo(duo, side, session.layout.supports_duo()),
        )
    }

    fn frame_with_hud(&mut self, g: &Game, layout: Layout, w: u32, h: u32, view: View) -> &[u8] {
        let recycled = self
            .frame
            .take()
            .filter(|f| f.width() == w && f.height() == h);
        let target = self.render_into_pixmap(g, layout, w, h, recycled, view);
        self.frame.insert(target).data()
    }

    /// Render directly into a fresh owned BGRA `Vec<u8>` with no extra copy.
    pub fn render(&mut self, g: &Game, layout: Layout, w: u32, h: u32) -> Vec<u8> {
        self.render_into_pixmap(g, layout, w, h, None, View::Solo)
            .take()
    }

    /// The platform retains the displayed image while gameplay is suspended.
    pub fn release_frame(&mut self) {
        self.frame = None;
        self.ground = None;
        self.header_pixels = None;
    }

    fn render_into_pixmap(
        &mut self,
        g: &Game,
        layout: Layout,
        w: u32,
        h: u32,
        recycled: Option<Pixmap>,
        view: View,
    ) -> Pixmap {
        let reused_surface = recycled.is_some();
        let surface =
            recycled.unwrap_or_else(|| Pixmap::new(w, h).expect("non-empty Android surface"));
        let partner = match view {
            View::Duo(d, i, _) if d.mode == DuoMode::Coop => Some(&d.players[1 - i]),
            _ => None,
        };
        let hud_ratio = w as f64 / 360.;
        let (ratio, camera, still) = if let Some(other) = partner {
            // Half a hop of camera travel per player. At the extremes of
            // a six-row crossing keep both the ears and the feet in frame.
            let center = |y: f64| {
                let t = y.fract();
                y.floor() + t * t * (3. - 2. * t)
            };
            let camera = (center(g.y) + center(other.y)) * 0.5 - 1.;
            let ratio = (w as f64 / 412.).min(h as f64 / 440.);
            (ratio, camera, g.y.fract() == 0. && other.y.fract() == 0.)
        } else if matches!(view, View::Killcam) {
            // Follow the courier, not the course, and leave the sky out.
            (hud_ratio * CLOSE_UP, g.y - 0.5, false)
        } else {
            let camera = g.camera();
            (hud_ratio, camera, camera == g.course.focus() as f64)
        };
        if self.width != w || self.world_ratio != ratio {
            self.figures.clear();
            self.header = None;
            self.ground = None;
            self.width = w;
            self.world_ratio = ratio;
        }
        let crowd: Vec<&Game> = match view {
            View::Hunt(hunt) => hunt.foxes().collect(),
            _ => vec![],
        };
        let resting = crowd.iter().filter(|p| settled(p).is_some()).count();
        let key = (g.seed, camera.to_bits(), resting, w, h);
        let num_bands = pool::band_count(h);
        let has_cached_ground = self
            .ground
            .as_ref()
            .is_some_and(|cache| still && cache.key == key && cache.bands.len() == num_bands);

        let mut list = std::mem::take(&mut self.draw_list);
        list.reset(w, h);

        let height_units = h as f64 / ratio;

        let mut c = Canvas {
            renderer: self,
            surface,
            record: Some(list),
            ratio,
            scale: w as f64 / ratio / layout.w.max(1.),
            height: height_units,
            camera,
            // Start the pair on opposite sides of the centre fold.
            look_ahead: match view {
                View::Killcam => 0.5,
                _ if partner.is_some() => 1.,
                _ => LOOK_AHEAD,
            },
            middle: if matches!(view, View::Killcam) {
                g.x
            } else {
                4.
            },
            time: g.time,
            crowded: matches!(view, View::Hunt(_)),
        };

        if !has_cached_ground {
            c.terrain(g);
            c.litter(g, &crowd);
        }
        if let Some(rec) = &mut c.record {
            rec.terrain_end = rec.cmds.len();
        }
        c.world(g, layout, partner, &crowd);
        c.ratio = hud_ratio;
        c.height = h as f64 / hud_ratio;
        c.scale = 360. / layout.w.max(1.);
        match view {
            View::Duo(duo, side, unfolded) => c.duo_hud(duo, side, layout, unfolded),
            View::Hunt(hunt) => c.hunt_hud(hunt, layout),
            View::Killcam => c.killcam_hud(layout),
            View::Offer(updates) => {
                c.hud(g, layout);
                c.update_hud(updates, layout);
            }
            View::Solo => c.hud(g, layout),
        }

        let mut list = c.record.take().unwrap();
        let mut target = c.surface;
        // Traffic can leave the screen for most of one loop. Keep a model
        // warm for its next pass, then evict it when its lane has scrolled out.
        // Log lengths are continuous, so keep only the currently visible logs.
        let recent = g.time.saturating_sub(crate::course::PERIOD)..=g.time;
        c.renderer.figures.retain(|id, figure| {
            if matches!(id, Asset::Log { .. } | Asset::WaterLanding(_)) {
                figure.last_seen.take().is_some()
            } else {
                figure.last_seen.is_some_and(|t| recent.contains(&t))
            }
        });
        let renderer = c.renderer;

        let ground_op = if has_cached_ground {
            pool::GroundOp::RestoreCached
        } else if still {
            if renderer
                .ground
                .as_ref()
                .is_none_or(|g| g.bands.len() != num_bands)
            {
                renderer.ground = Some(pool::GroundCache::new(key, num_bands));
            } else if let Some(cache) = &mut renderer.ground {
                cache.key = key;
            }
            pool::GroundOp::DrawAndCapture {
                clear_first: reused_surface,
            }
        } else {
            // Keep the storage for the next landing. A moving camera always
            // repaints terrain and never samples the stationary view.
            pool::GroundOp::DrawMoving {
                clear_first: reused_surface,
            }
        };

        let use_pool = w as usize * h as usize >= 256 * 256 && num_bands > 1;
        if use_pool && !renderer.pool_initialized {
            let count = std::thread::available_parallelism()
                .map_or(1, |n| n.get().div_ceil(2))
                .min(10);
            if count > 1 {
                renderer.pool = rayon_core::ThreadPoolBuilder::new()
                    .num_threads(count - 1)
                    .thread_name(|n| format!("paint-{n}"))
                    .build()
                    .ok();
            }
            renderer.pool_initialized = true;
        }

        let header_ref = renderer.header.as_ref().map(|(_, layer)| layer);
        let ground_bands = renderer.ground.as_mut().map(|g| g.bands.as_mut_slice());
        let active_pool = if use_pool {
            renderer.pool.as_ref()
        } else {
            None
        };

        pool::Frame {
            pool: active_pool,
            target: &mut target,
            list: &mut list,
            figures: &renderer.figures,
            header: header_ref,
            ground_bands,
            scratch: &mut renderer.scratch,
        }
        .draw(ground_op);

        for courier in list.couriers.drain(..) {
            courier.recycle_into(&mut renderer.scratch);
        }
        renderer.draw_list = list;
        target
    }
}
impl Canvas<'_> {
    fn width(&self) -> f64 {
        self.target_width() as f64 / self.ratio
    }
    fn target_width(&self) -> u32 {
        self.record
            .as_ref()
            .map_or(self.surface.width(), |r| r.width)
    }
    fn target_height(&self) -> u32 {
        self.record
            .as_ref()
            .map_or(self.surface.height(), |r| r.height)
    }
    // GPUI uploads BGRA. Select that channel order at paint time to avoid
    // converting the entire screen on every frame.
    fn paint(color: Color, alpha: u8) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(color as u8, (color >> 8) as u8, (color >> 16) as u8, alpha);
        paint
    }
    fn fill(&mut self, path: &Path, color: Color, alpha: u8) {
        if let Some(list) = &mut self.record {
            list.push_fill_path(path.clone(), color, alpha, self.ratio);
            return;
        }
        let s = self.ratio as f32;
        self.surface.fill_path(
            path,
            &Self::paint(color, alpha),
            FillRule::Winding,
            Transform::from_scale(s, s),
            None,
        );
    }
    fn fill_owned(&mut self, path: Path, color: Color, alpha: u8) {
        if let Some(list) = &mut self.record {
            list.push_fill_path(path, color, alpha, self.ratio);
            return;
        }
        let s = self.ratio as f32;
        self.surface.fill_path(
            &path,
            &Self::paint(color, alpha),
            FillRule::Winding,
            Transform::from_scale(s, s),
            None,
        );
    }
    fn rounded(&mut self, Rect(x, y, w, h): Rect, radius: f64, color: Color, alpha: u8) {
        if radius == 0. {
            let [x, y, w, h] = [x, y, w, h].map(|v| (v * self.ratio) as f32);
            if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
                if let Some(list) = &mut self.record {
                    list.push_fill_rect(r, color, alpha);
                    return;
                }
                self.surface
                    .fill_rect(r, &Self::paint(color, alpha), Transform::identity(), None);
            }
            return;
        }
        let (a, b, c, d) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
        let r = radius.min(w.min(h) * 0.5) as f32;
        let mut path = PathBuilder::new();
        path.move_to(a + r, b);
        path.line_to(c - r, b);
        path.quad_to(c, b, c, b + r);
        path.line_to(c, d - r);
        path.quad_to(c, d, c - r, d);
        path.line_to(a + r, d);
        path.quad_to(a, d, a, d - r);
        path.line_to(a, b + r);
        path.quad_to(a, b, a + r, b);
        self.fill_owned(path.finish().unwrap(), color, alpha)
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color) {
        self.rounded(Rect(x, y, w, h), 0., color, 255)
    }
    fn circle(&mut self, x: f64, y: f64, r: f64, color: Color, alpha: u8) {
        if let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) {
            self.fill_owned(path, color, alpha)
        }
    }
    // An orthographic camera translates the whole course. Neither basis
    // vector can depend on distance or landmarks slip as the camera eases.
    fn project(&self, x: f64, row: f64, z: f64) -> Point {
        let d = row - self.camera;
        let dx = (x - self.middle) * SPAN + SLANT * (d - self.look_ahead);
        (
            self.width() * 0.5 + dx,
            self.height * 0.665 + SLOPE * dx - PITCH * d - RISE * z,
        )
    }
    fn center_column(&self, row: f64) -> f64 {
        self.middle - SLANT * (row - self.camera - self.look_ahead) / SPAN
    }
    // Keep origins locked to the world grid as the visible part of an
    // oblique row changes. Two extra tiles cover shadows and overhangs.
    fn columns(&self, row: f64, spacing: f64) -> std::ops::RangeInclusive<i32> {
        let center = self.center_column(row);
        let radius = self.width() * 0.5 / SPAN + 2.;
        ((center - radius) / spacing).ceil() as i32..=((center + radius) / spacing).floor() as i32
    }
    fn stripe(&mut self, row: f64, z: f64, depth: f64, color: Color) {
        self.tile(
            self.center_column(row),
            row,
            z,
            self.width() / SPAN + 2.,
            depth,
            color,
        )
    }
    fn tile(&mut self, x: f64, y: f64, z: f64, w: f64, d: f64, c: Color) {
        let (a, b, l, r) = (x - w / 2., x + w / 2., y - d / 2., y + d / 2.);
        self.polygon(
            &[
                self.project(a, l, z),
                self.project(b, l, z),
                self.project(b, r, z),
                self.project(a, r, z),
            ],
            c,
            255,
        )
    }
}

#[cfg(test)]
mod tests;
