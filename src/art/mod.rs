//! The view is 360 design units wide. Only the projection uses design units.
//! Paths, lettering and model samples all resolve in physical device pixels.
mod bank;
mod fox;
mod ground;
mod hud;
mod model;
mod river;
mod typeface;
mod vehicles;
mod world;

use crate::{
    game::Game,
    input::{Layout, Rect},
};
use model::{Figure, Model, Pose};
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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Asset {
    Plant(u8, Color, bool),
    Stone(u8),
    Log {
        length: u64,
        grain: u32,
    },
    Post {
        bank: bool,
    },
    Sleeper,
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

/// Reuse rigid geometry and the ground under a stationary camera. Ripples,
/// lights, moving objects and the rider use the exact simulation instant.
#[derive(Default)]
pub struct Renderer {
    width: u32,
    figures: HashMap<Asset, Figure>,
    ground: Option<((u64, i32, u32, u32), Pixmap)>,
    header: Option<(hud::Header, Pixmap)>,
}
struct Canvas<'a> {
    renderer: &'a mut Renderer,
    surface: Pixmap,
    ratio: f64,
    scale: f64,
    height: f64,
    camera: f64,
}
fn shade(c: Color, f: f64) -> Color {
    let channel = |s: u32| ((((c >> s) & 255) as f64 * f).min(255.) as u32) << s;
    channel(16) | channel(8) | channel(0)
}

// One 16-bit lane per channel leaves room for the 8-bit weight.
const CHANNELS: u64 = 0x00ff00ff00ff00ff;
fn wide(pixel: u32) -> u64 {
    let c = u64::from(pixel);
    (c | (c << 24)) & CHANNELS
}

// Match tiny-skia's source-over rounding. Its sampled images use full
// precision (round to nearest /255), uniform fills use the 8-bit pipeline.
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
    pub fn render(&mut self, g: &Game, layout: Layout, w: u32, h: u32) -> Vec<u8> {
        if self.width != w {
            self.figures.clear();
            self.header = None;
            self.width = w;
        }
        let ratio = w as f64 / 360.;
        let camera = g.camera();
        let still = camera == g.score as f64;
        let key = (g.seed, g.score, w, h);
        let cached = self.ground.as_ref().filter(|(old, _)| still && *old == key);
        let draw_ground = cached.is_none();
        let surface = match cached {
            Some((_, image)) => image.clone(),
            None => Pixmap::new(w, h).expect("non-empty Android surface"),
        };
        let mut c = Canvas {
            renderer: self,
            surface,
            ratio,
            scale: 360. / layout.w.max(1.),
            height: h as f64 / ratio,
            camera,
        };
        if draw_ground {
            c.terrain(g);
            c.renderer.ground = still.then(|| (key, c.surface.clone()));
        }
        c.world(g, layout);
        c.hud(g, layout);
        // Cars and trees have a finite palette. Log lengths are continuous,
        // so only keep the ones that are still on screen.
        c.renderer.figures.retain(|id, figure| {
            !matches!(id, Asset::Log { .. }) || std::mem::take(&mut figure.visible)
        });
        c.surface.take()
    }
}
impl Canvas<'_> {
    // GPUI uploads BGRA. Select that channel order at paint time to avoid
    // converting the entire screen on every frame.
    fn paint(color: Color, alpha: u8) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(color as u8, (color >> 8) as u8, (color >> 16) as u8, alpha);
        paint
    }
    fn fill(&mut self, path: &Path, color: Color, alpha: u8) {
        let s = self.ratio as f32;
        self.surface.fill_path(
            path,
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
        self.fill(&path.finish().unwrap(), color, alpha)
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color) {
        self.rounded(Rect(x, y, w, h), 0., color, 255)
    }
    fn circle(&mut self, x: f64, y: f64, r: f64, color: Color, alpha: u8) {
        if let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) {
            self.fill(&path, color, alpha)
        }
    }
    fn span(&self, row: f64) -> f64 {
        33.5 - 6. * ((row - self.camera).abs() / 9.).min(1.)
    }
    fn project(&self, x: f64, row: f64, z: f64) -> Point {
        let d = row - self.camera;
        // Limit the lateral drift at the horizon to keep all nine columns
        // visible. The first step retains its full projected displacement.
        let dx = (x - 4.) * self.span(row) + SLANT * d / (1. + 0.28 * (d.abs() - 1.).max(0.));
        (
            180. + dx,
            self.height * 0.665 + SLOPE * dx - PITCH * d - RISE * z,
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
