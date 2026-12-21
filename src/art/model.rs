//! Small articulated solids. A local multisampled depth buffer keeps differently
//! oriented parts intersecting correctly without a full-screen depth texture.
use super::*;
use euclid::default::Vector3D;

type V = Vector3D<f64>;
const SUN: V = V::new(-0.52, -0.16, 1.);
type Triple = (f64, f64, f64);

#[derive(Clone, Copy)]
pub(super) struct Pose {
    origin: V,
    right: V,
    back: V,
    up: V,
}
impl Pose {
    pub fn new() -> Self {
        Self {
            origin: V::zero(),
            right: V::new(1., 0., 0.),
            back: V::new(0., 1., 0.),
            up: V::new(0., 0., 1.),
        }
    }
    pub fn at(self, x: f64, y: f64, z: f64) -> Self {
        Self {
            origin: self.point(x, y, z),
            ..self
        }
    }
    pub fn yaw(self, angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            right: self.right * c + self.back * s,
            back: self.back * c - self.right * s,
            ..self
        }
    }
    pub fn tilt(self, angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            back: self.back * c + self.up * s,
            up: self.up * c - self.back * s,
            ..self
        }
    }
    pub fn roll(self, angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self {
            right: self.right * c - self.up * s,
            up: self.up * c + self.right * s,
            ..self
        }
    }
    fn point(self, x: f64, y: f64, z: f64) -> V {
        self.origin + self.right * x + self.back * y + self.up * z
    }
}

#[derive(Clone, Copy)]
struct Sample {
    depth: f32,
    color: u32,
}

pub(super) struct Model {
    offset: (i32, i32),
    origin: Point,
    stride: usize,
    ss: usize,
    surface: Vec<Sample>,
    // Union of covered sample columns per output row, including subpixel
    // edges. Empty space around a turning model needs no downsampling.
    covered: Vec<std::ops::Range<usize>>,
    pixels: f64,
    span: f64,
    vertical: f64,
    // Project the same closed solids onto the ground from the light's
    // point of view. A single winding fill gives the union, including
    // intersections between the trunk, branches and fruit.
    shadow: Option<Shadow>,
}

struct Shadow {
    cast: PathBuilder,
    contact: PathBuilder,
    lift: f64,
}
impl Shadow {
    fn new(lift: f64) -> Self {
        Self {
            cast: PathBuilder::new(),
            contact: PathBuilder::new(),
            lift,
        }
    }
}

fn lit(c: Color, n: V) -> Color {
    // Warm key from high on the left, cool reflected skylight on the far faces.
    let k = 0.54 + 0.09 * n.z + 0.56 * n.dot(V::new(-0.48, -0.49, 0.78)).max(0.);
    let bounce = (1. - k).max(0.);
    let channel = |shift: u32, light: f64| {
        let value = ((c >> shift) & 255) as f64 * k + light * bounce;
        (value.min(255.) as u32) << shift
    };
    channel(16, 13.) | channel(8, 27.) | channel(0, 56.)
}

impl Model {
    pub fn new(c: &Canvas, point: Point, row: f64, bounds: Rect, ss: usize) -> Self {
        Self::with_scale(point, c.span(row), bounds, ss, c.ratio)
    }
    fn with_scale(point: Point, span: f64, bounds: Rect, ss: usize, ratio: f64) -> Self {
        let Rect(x, y, w, h) = bounds;
        let left = ((point.0 + x) * ratio).floor();
        let top = ((point.1 + y) * ratio).floor();
        let stride = ((w * ratio).ceil() as usize + 1) * ss;
        let rows = ((h * ratio).ceil() as usize + 1) * ss;
        Self {
            offset: (left as i32, top as i32),
            origin: (
                (point.0 * ratio - left) * ss as f64,
                (point.1 * ratio - top) * ss as f64,
            ),
            stride,
            ss,
            covered: vec![stride..0; rows / ss],
            surface: vec![
                Sample {
                    depth: f32::NEG_INFINITY,
                    color: 0
                };
                stride * rows
            ],
            pixels: ratio * ss as f64,
            span,
            vertical: 1.,
            shadow: None,
        }
    }
    pub fn compress(&mut self, scale: f64) {
        self.vertical = scale
    }
    fn screen(&self, p: V) -> V {
        let dx = self.span * p.x + SLANT * p.y;
        V::new(
            self.origin.0 + dx * self.pixels,
            self.origin.1 + (dx * SLOPE - PITCH * p.y - RISE * p.z * self.vertical) * self.pixels,
            p.z,
        )
    }
    // Faces are planar, convex and wound outwards. At a fixed screen sample
    // the greatest world height is always nearest the orthographic camera.
    fn face<const N: usize>(&mut self, world: [V; N], color: Color) {
        let normal = (world[1] - world[0]).cross(world[N - 1] - world[0]);
        if let Some(shadow) = &mut self.shadow {
            let scale = self.pixels / self.ss as f64;
            let lift = shadow.lift;
            let project = |path: &mut PathBuilder, light: V| {
                for (i, p) in world.iter().enumerate() {
                    let height = (p.z * self.vertical + lift).max(0.);
                    let row = p.y - light.y * height;
                    let dx = self.span * (p.x - light.x * height) + SLANT * row;
                    let x = self.origin.0 / self.ss as f64 + scale * dx;
                    let y = self.origin.1 / self.ss as f64
                        + scale * (SLOPE * dx - PITCH * row + lift * RISE);
                    if i == 0 {
                        path.move_to(x as f32, y as f32)
                    } else {
                        path.line_to(x as f32, y as f32)
                    }
                }
                path.close();
            };
            if normal.dot(SUN) > 1e-10 {
                project(&mut shadow.cast, SUN)
            }
            // Only low undersides darken the area touching the ground.
            if normal.z < -1e-10 && world.iter().any(|p| p.z * self.vertical < 0.12) {
                project(&mut shadow.contact, V::zero())
            }
        }
        let eye = V::new(SLANT / self.span, -1., PITCH / (RISE * self.vertical));
        if normal.dot(eye) < 1e-10 {
            return;
        }
        let color = lit(color, normal.normalize());
        let pts = world.map(|v| self.screen(v));
        let o = pts[0];
        let plane = (pts[1] - o).cross(pts[N - 1] - o);
        let step = -plane.x / plane.z;
        let (mut min, mut max) = (o.y, o.y);
        for p in pts {
            min = min.min(p.y);
            max = max.max(p.y);
        }
        let rows = self.surface.len() / self.stride;
        for y in (min.round() as usize)..(max.round() as usize).min(rows) {
            let scan = y as f64 + 0.5;
            let mut last = pts[N - 1];
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in pts {
                if (last.y < scan) != (p.y < scan) {
                    let x = last.x + (p.x - last.x) * (scan - last.y) / (p.y - last.y);
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
                last = p
            }
            let start = lo.round() as usize;
            let end = (hi.round() as usize).min(self.stride);
            if start >= end {
                continue;
            }
            let span = &mut self.covered[y / self.ss];
            span.start = span.start.min(start);
            span.end = span.end.max(end);
            let mut z =
                (o.z + step * (start as f64 + 0.5 - o.x) - (scan - o.y) * plane.y / plane.z) as f32;
            let row = y * self.stride;
            for sample in &mut self.surface[row + start..row + end] {
                if z >= sample.depth {
                    *sample = Sample { depth: z, color };
                }
                z += step as f32;
            }
        }
    }
    fn join<const N: usize>(&mut self, a: [V; N], b: [V; N], color: Color) {
        for i in 0..N {
            let j = (i + 1) % N;
            self.face([a[i], a[j], b[j], b[i]], color);
        }
    }
    pub fn cylinder(&mut self, pose: Pose, radius: f64, thickness: f64, color: Color) {
        const N: usize = 12;
        let section = |z: f64| -> [V; N] {
            std::array::from_fn(|i| {
                let (s, c) = (std::f64::consts::TAU * i as f64 / N as f64).sin_cos();
                pose.point(c * radius, s * radius, z)
            })
        };
        let mut base = section(-thickness * 0.5);
        let top = section(thickness * 0.5);
        self.join(base, top, color);
        self.face(top, color);
        base.reverse();
        self.face(base, color)
    }
    pub fn solid(&mut self, pose: Pose, size: Triple, bevel: f64, color: Color) {
        self.taper(pose, size, (size.0, size.1), bevel, color)
    }
    pub fn taper(&mut self, pose: Pose, size: Triple, cap: Point, bevel: f64, color: Color) {
        let (w, d, h) = size;
        let section = |width: f64, depth: f64, z: f64| {
            let a = width * 0.5;
            let b = depth * 0.5;
            let r = bevel.min(a.min(b) * 0.95);
            [
                (-a + r, -b),
                (a - r, -b),
                (a, -b + r),
                (a, b - r),
                (a - r, b),
                (-a + r, b),
                (-a, b - r),
                (-a, -b + r),
            ]
            .map(|(x, y)| pose.point(x, y, z))
        };
        let mut base = section(w, d, -h * 0.5);
        let rim = bevel.min(h * 0.35).min(cap.0.min(cap.1) * 0.25) * 0.55;
        let edge = section(cap.0, cap.1, h * 0.5 - rim);
        let top = section(cap.0 - 2. * rim, cap.1 - 2. * rim, h * 0.5);
        self.join(base, edge, color);
        self.join(edge, top, color);
        self.face(top, color);
        base.reverse();
        self.face(base, color)
    }
    pub fn cast(&mut self, lift: f64) {
        self.shadow = Some(Shadow::new(lift))
    }
    pub fn draw(mut self, c: &mut Canvas) {
        if let Some(shadow) = self.shadow.take() {
            // Only the courier articulates each frame. Limit the temporary
            // layer to the projected silhouette, even at high screen density.
            let margin = 2. + c.ratio * 3.;
            let body = shadow.cast.finish().unwrap();
            let bounds = body.bounds();
            let left = (bounds.left() as f64 - margin).floor();
            let top = (bounds.top() as f64 - margin).floor();
            let width = (bounds.width() as f64 + 2. * margin + 1.).ceil() as u32;
            let height = (bounds.height() as f64 + 2. * margin + 1.).ceil() as u32;
            let mut layer = Pixmap::new(width, height).unwrap();
            let shift = Transform::from_translate(-left as f32, -top as f32);
            let blur = (c.ratio * (0.95 + 1.6 * shadow.lift)).round().max(1.) as usize;
            cast_shadow(&mut layer, &body, shift, blur, 84);
            c.surface.draw_pixmap(
                self.offset.0 + left as i32,
                self.offset.1 + top as i32,
                layer.as_ref(),
                &Default::default(),
                Transform::identity(),
                None,
            );
        }
        self.resolve(&mut c.surface)
    }
    fn resolve(&self, target: &mut Pixmap) {
        let s = self.ss;
        let width = target.width() as usize;
        let height = target.height() as usize;
        let pixels = target.data_mut();
        for (j, rows) in self.surface.chunks_exact(self.stride * s).enumerate() {
            let y = (self.offset.1 + j as i32) as usize;
            if y >= height {
                continue;
            }
            let span = &self.covered[j];
            for i in span.start / s..span.end.div_ceil(s) {
                let x = (self.offset.0 + i as i32) as usize;
                if x >= width {
                    continue;
                }
                let index = (y * width + x) * 4;
                let mut rgb = [0u32; 3];
                let mut missing = 0;
                for row in rows.chunks_exact(self.stride) {
                    for sample in &row[i * s..i * s + s] {
                        missing += (sample.depth == f32::NEG_INFINITY) as u32;
                        rgb[0] += sample.color & 255;
                        rgb[1] += (sample.color >> 8) & 255;
                        rgb[2] += (sample.color >> 16) & 255;
                    }
                }
                let count = (s * s) as u32;
                if missing == count {
                    continue;
                }
                for k in 0..3 {
                    let bg = pixels[index + k] as u32;
                    pixels[index + k] = ((rgb[k] + missing * bg + count / 2) / count) as u8;
                }
                pixels[index + 3] = (255 - missing * (255 - pixels[index + 3] as u32) / count) as u8
            }
        }
    }
}

pub(super) struct Figure {
    pixels: Vec<u32>,
    height: usize,
    spans: Vec<std::ops::Range<usize>>,
    pub visible: bool,
}

impl Figure {
    // Store columns contiguously, in the same order the shear visits them.
    // Each sample mixes four neighbours. Bound their union once here so we
    // don't walk transparent margins for every tree and car in every frame.
    pub(super) fn new(image: Pixmap) -> Self {
        let w = image.width() as usize;
        let height = image.height() as usize;
        let src: &[u32] = bytemuck::cast_slice(image.data());
        let pixels: Vec<_> = (0..w)
            .flat_map(|x| src[x..].iter().step_by(w).copied())
            .collect();
        let spans = (1..w)
            .map(|x| {
                let i = (x - 1) * height;
                let occupied = |y: &usize| pixels[i + y] | pixels[i + height + y] != 0;
                let mut rows = (0..height).filter(occupied);
                let start = rows.next().unwrap_or(height);
                let end = rows.next_back().unwrap_or(start);
                start.saturating_sub(1)..(end + 1).min(height - 1)
            })
            .collect();
        Self {
            pixels,
            height,
            spans,
            visible: false,
        }
    }
}

impl Canvas<'_> {
    pub(super) fn figure(
        &mut self,
        at: Point,
        row: f64,
        id: Asset,
        bounds: Rect,
        build: impl FnOnce(&mut Model),
    ) {
        let Rect(x, y, w, h) = bounds;
        let ratio = self.ratio;
        let span = self.span(row) / 33.5;
        let picture = self.renderer.figures.entry(id).or_insert_with(|| {
            let mut model = Model::with_scale((-x, -y), 33.5, bounds, 3, ratio);
            if !matches!(id, Asset::Signal | Asset::Post { .. }) {
                model.cast(0.);
            }
            build(&mut model);
            let mut width = (w * ratio).ceil() as u32;
            let mut height = (h * ratio).ceil() as u32;
            let (shadow, contact) = match model.shadow.take() {
                Some(s) => (s.cast.finish(), s.contact.finish()),
                None => (None, None),
            };
            let blur = (ratio * 0.95).round().max(1.) as u32;
            if let Some(path) = &shadow {
                let extent = path.bounds();
                width = width.max(extent.right().ceil() as u32 + blur + 2);
                height = height.max(extent.bottom().ceil() as u32 + blur + 2);
            }
            let mut image = Pixmap::new(width, height).unwrap();
            if let Some(shadow) = shadow {
                cast_shadow(
                    &mut image,
                    &shadow,
                    Transform::identity(),
                    blur as usize,
                    85,
                );
            }
            if let Some(foot) = contact {
                cast_shadow(&mut image, &foot, Transform::identity(), blur as usize, 92);
            }
            model.resolve(&mut image);
            Figure::new(image)
        });
        picture.visible = true;
        // Compress only the along-lane axis. Preserve the road incline and
        // full object height all the way to the top of the view.
        let shear = SLOPE * (span - 1.);
        let offset = ((at.0 + x * span) * ratio, (at.1 + y + x * shear) * ratio);
        stamp(&mut self.surface, picture, offset, span, shear);
    }
}

// Soften the shadow on the cached layer, before resolving the solid
// above it. The subpixel transform then moves the two as one.
fn cast_shadow(image: &mut Pixmap, path: &Path, transform: Transform, radius: usize, alpha: u32) {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let mut mask = tiny_skia::Mask::new(image.width(), image.height()).unwrap();
    mask.fill_path(path, FillRule::Winding, true, transform);
    let mask = mask.data();
    let mut rows = vec![0u16; w * h];
    for y in 0..h {
        for x in radius..w - radius {
            let i = y * w + x;
            rows[i] = mask[i - radius..=i + radius]
                .iter()
                .map(|a| *a as u16)
                .sum();
        }
    }
    let samples = (2 * radius + 1).pow(2) as u32;
    let pixels: &mut [u32] = bytemuck::cast_slice_mut(image.data_mut());
    for y in radius..h - radius {
        for x in 0..w {
            let sum: u32 = (y - radius..=y + radius)
                .map(|row| rows[row * w + x] as u32)
                .sum();
            let a = (sum * alpha + samples * 127) / (samples * 255);
            if a == 0 {
                continue;
            }
            let color = ((wide(0x112449) * u64::from(a)) >> 8) & CHANNELS;
            let src = (a << 24) | (color | (color >> 24)) as u32;
            pixels[y * w + x] = over(pixels[y * w + x], src, true);
        }
    }
}

// A projected model only shears along the lane. The source column and both
// bilinear weights stay constant down an entire output column. Skip empty
// samples before blending premultiplied colour with the opaque terrain.
pub(super) fn stamp(screen: &mut Pixmap, image: &Figure, offset: Point, span: f64, shear: f64) {
    let (width, height) = (screen.width() as usize, screen.height() as usize);
    let (w, h) = (image.spans.len() + 1, image.height);
    let dst: &mut [u32] = bytemuck::cast_slice_mut(screen.data_mut());
    let source = &image.pixels;
    let left = (offset.0 + 0.5 * span - 0.5).ceil() as usize;
    let right = ((offset.0 + (w as f64 - 0.5) * span - 0.5).ceil() as usize).min(width);
    for x in left..right {
        let sx = (x as f64 + 0.5 - offset.0) / span;
        let sy = -offset.1 - shear * sx;
        let u = (sx - 0.5) as usize;
        if u + 1 >= w {
            continue;
        }
        let fx = ((sx - 0.5 - u as f64) * 256.).round() as u64;
        let fy = ((sy - sy.floor()) * 256.).round() as u64;
        let top = -sy.floor() as isize;
        let rows = &image.spans[u];
        let first = (top + rows.start as isize).max(0) as usize;
        let last = (top + rows.end as isize).clamp(0, height as isize) as usize;
        for y in first..last {
            let i = u * h + (y as isize - top) as usize;
            let [a, b] = [source[i], source[i + h]];
            let [c, d] = [source[i + 1], source[i + h + 1]];
            if a | b | c | d == 0 {
                continue;
            }
            let pixel = &mut dst[y * width + x];
            if a == b && b == c && c == d && (a >> 24) == 255 {
                *pixel = a;
                continue;
            }
            let ab = wide(a) * (256 - fx) + wide(b) * fx;
            let cd = wide(c) * (256 - fx) + wide(d) * fx;
            let round = |v| ((v + 0x0080008000800080u64) >> 8) & CHANNELS;
            let color = round(round(ab) * (256 - fy) + round(cd) * fy);
            let src = (color | (color >> 24)) as u32;
            *pixel = over(*pixel, src, true);
        }
    }
}
