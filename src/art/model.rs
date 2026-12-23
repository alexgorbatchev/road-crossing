//! Small articulated solids. A local multisampled depth buffer keeps differently
//! oriented parts intersecting correctly without a full-screen depth texture.
mod shadow;
use super::*;
use euclid::default::Vector3D;
use shadow::{ShadowJob, ShadowRaster};

type V = Vector3D<f64>;
const SUN: V = V::new(-0.52, -0.16, 1.);
type Triple = (f64, f64, f64);

const BAND_ROWS: usize = 16;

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
    pub fn scaled(self, size: f64) -> Self {
        Self {
            right: self.right * size,
            back: self.back * size,
            up: self.up * size,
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
struct FaceEdge {
    y_min: f64,
    y_max: f64,
    last_x: f64,
    last_y: f64,
    du: f64,
    dv: f64,
}

#[derive(Clone, Copy)]
struct Face {
    y_start: usize,
    y_end: usize,
    edge_start: u32,
    edge_end: u32,
    ox: f64,
    oy: f64,
    oz: f64,
    step: f64,
    dy: f64,
    dz: f64,
    color: u32,
}

/// Reuse depth, color and shadow storage across model draws.
#[derive(Default)]
pub(super) struct Scratch {
    faces: Vec<Face>,
    edges: Vec<FaceEdge>,
    depth: Vec<f32>,
    colors: Vec<u32>,
    mask: Option<tiny_skia::Mask>,
    blur_rows: Vec<u16>,
    col_sums: Vec<u32>,
    fig_pixels: Vec<u32>,
    pub traffic: stamp::TrafficMask,
    shadow_alphas: Vec<u8>,
}

/// Recorded articulated courier (lazy shadow blur + projected faces) for
/// band-parallel execution without blocking the main thread on shadow blur.
pub(super) struct CourierSnapshot {
    pub x_min: i32,
    pub x_max: i32,
    pub y_min: i32,
    pub y_max: i32,
    model: Model,
    shadow_job: Option<ShadowJob>,
    shadow: std::sync::OnceLock<Option<ShadowRaster>>,
}

impl CourierSnapshot {
    fn shadow(&self, scratch: &mut Scratch) -> Option<&ShadowRaster> {
        let job = self.shadow_job.as_ref()?;
        self.shadow.get_or_init(|| job.rasterize(scratch)).as_ref()
    }

    pub fn ensure_shadow(&self, scratch: &mut Scratch) {
        self.shadow(scratch);
    }

    pub fn recycle_into(self, scratch: &mut Scratch) {
        if self.model.faces.capacity() > scratch.faces.capacity() {
            scratch.faces = self.model.faces;
        }
        if self.model.edges.capacity() > scratch.edges.capacity() {
            scratch.edges = self.model.edges;
        }
        if let Some(Some(shadow)) = self.shadow.into_inner() {
            shadow.recycle(scratch);
        }
    }

    pub fn draw_band(
        &self,
        pixels: &mut [u32],
        width: usize,
        y_offset: usize,
        scratch: &mut Scratch,
        through_traffic: bool,
    ) {
        if !through_traffic && let Some(shadow) = self.shadow(scratch) {
            shadow.draw_band(pixels, width, y_offset);
        }
        self.model
            .resolve(pixels, width, y_offset, scratch, through_traffic);
    }
}

pub(super) struct Model {
    offset: (i32, i32),
    origin: Point,
    stride: usize,
    rows: usize,
    ss: usize,
    faces: Vec<Face>,
    edges: Vec<FaceEdge>,
    pixels: f64,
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
    #[cfg(test)]
    pub fn new(c: &Canvas, point: Point, bounds: Rect, ss: usize) -> Self {
        Self::with_scale(point, bounds, ss, c.ratio, Vec::new(), Vec::new())
    }
    #[cfg(test)]
    pub(super) fn depth_storage(mut self) -> (usize, usize) {
        let mut data = vec![0u32; (self.stride / self.ss) * (self.rows / self.ss)];
        let mut scratch = Scratch::default();
        self.offset = (0, 0);
        self.resolve(&mut data, self.stride / self.ss, 0, &mut scratch, false);
        (
            (scratch.colors.capacity() + scratch.depth.capacity()) * 4
                + self.faces.capacity() * size_of::<Face>()
                + self.edges.capacity() * size_of::<FaceEdge>(),
            self.stride * self.rows * 8,
        )
    }
    pub fn for_canvas(c: &mut Canvas, point: Point, bounds: Rect, ss: usize) -> Self {
        let ratio = c.ratio;
        let mut faces = std::mem::take(&mut c.renderer.scratch.faces);
        let mut edges = std::mem::take(&mut c.renderer.scratch.edges);
        faces.clear();
        edges.clear();
        Self::with_scale(point, bounds, ss, ratio, faces, edges)
    }
    fn with_scale(
        point: Point,
        bounds: Rect,
        ss: usize,
        ratio: f64,
        faces: Vec<Face>,
        edges: Vec<FaceEdge>,
    ) -> Self {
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
            rows,
            ss,
            faces,
            edges,
            pixels: ratio * ss as f64,
            vertical: 1.,
            shadow: None,
        }
    }
    pub fn compress(&mut self, scale: f64) {
        self.vertical = scale
    }
    fn screen(&self, p: V) -> V {
        let dx = SPAN * p.x + SLANT * p.y;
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
                    let dx = SPAN * (p.x - light.x * height) + SLANT * row;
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
        let eye = V::new(SLANT / SPAN, -1., PITCH / (RISE * self.vertical));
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
        let y_start = min.round() as usize;
        let y_end = (max.round() as usize).min(self.rows);
        if y_start >= y_end {
            return;
        }
        let edge_start = self.edges.len() as u32;
        let mut last = pts[N - 1];
        for p in pts {
            if last.y != p.y {
                self.edges.push(FaceEdge {
                    y_min: last.y.min(p.y),
                    y_max: last.y.max(p.y),
                    last_x: last.x,
                    last_y: last.y,
                    du: p.x - last.x,
                    dv: p.y - last.y,
                });
            }
            last = p;
        }
        let edge_end = self.edges.len() as u32;
        self.faces.push(Face {
            y_start,
            y_end,
            edge_start,
            edge_end,
            ox: o.x,
            oy: o.y,
            oz: o.z,
            step,
            dy: plane.y,
            dz: plane.z,
            color,
        });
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
        let shadow_job = self
            .shadow
            .take()
            .and_then(|s| ShadowJob::courier(s, self.offset, c.ratio));
        if let Some(list) = &mut c.record {
            let (mut x_min, mut x_max, mut y_min, mut y_max) = shadow_job
                .as_ref()
                .map_or((i32::MAX, i32::MIN, i32::MAX, i32::MIN), ShadowJob::bounds);
            if !self.faces.is_empty() {
                x_min = x_min.min(self.offset.0);
                x_max = x_max.max(self.offset.0 + self.stride.div_ceil(self.ss) as i32);
            }
            for f in &self.faces {
                y_min = y_min.min(self.offset.1 + (f.y_start / self.ss) as i32);
                y_max = y_max.max(self.offset.1 + f.y_end.div_ceil(self.ss) as i32);
            }
            if x_min < x_max && y_min < y_max {
                list.push_courier(CourierSnapshot {
                    x_min,
                    x_max,
                    y_min,
                    y_max,
                    model: self,
                    shadow_job,
                    shadow: std::sync::OnceLock::new(),
                });
            } else {
                c.renderer.scratch.faces = self.faces;
                c.renderer.scratch.edges = self.edges;
            }
            return;
        }
        let width = c.surface.width() as usize;
        let pixels: &mut [u32] = bytemuck::cast_slice_mut(c.surface.data_mut());
        if let Some(job) = shadow_job {
            job.draw(pixels, width, &mut c.renderer.scratch);
        }
        self.resolve(pixels, width, 0, &mut c.renderer.scratch, false);
        c.renderer.scratch.faces = self.faces;
        c.renderer.scratch.edges = self.edges;
    }
}

impl Model {
    fn resolve(
        &self,
        pixels: &mut [u32],
        width: usize,
        y_offset: usize,
        scratch: &mut Scratch,
        through_traffic: bool,
    ) {
        match self.ss {
            3 => self.resolve_samples::<3>(pixels, width, y_offset, scratch, through_traffic),
            4 => self.resolve_samples::<4>(pixels, width, y_offset, scratch, through_traffic),
            1 => self.resolve_samples::<1>(pixels, width, y_offset, scratch, through_traffic),
            _ => unreachable!("unsupported supersampling grid"),
        }
    }

    fn resolve_samples<const S: usize>(
        &self,
        band_pixels: &mut [u32],
        width: usize,
        y_offset: usize,
        scratch: &mut Scratch,
        through_traffic: bool,
    ) {
        let &Self {
            offset,
            stride,
            rows,
            ref faces,
            ref edges,
            ..
        } = self;
        let band_height = band_pixels.len() / width;
        if faces.is_empty() || band_height == 0 {
            return;
        }
        let s = S;
        let pixels: &mut [u8] = bytemuck::cast_slice_mut(band_pixels);

        let mut min_sy = rows;
        let mut max_sy = 0usize;
        for f in faces {
            min_sy = min_sy.min(f.y_start);
            max_sy = max_sy.max(f.y_end);
        }
        let clip_j0 = (y_offset as i32 - offset.1).max(0) as usize;
        let clip_j1 = ((y_offset + band_height) as i32 - offset.1).max(0) as usize;
        let j_min = (min_sy / s).max(clip_j0);
        let j_max = max_sy.div_ceil(s).min(rows / s).min(clip_j1);
        if j_min >= j_max {
            return;
        }

        let band_samples = stride * BAND_ROWS * s;
        if scratch.depth.len() < band_samples {
            scratch.depth.resize(band_samples, f32::NEG_INFINITY);
            scratch.colors.resize(band_samples, 0);
        }
        let depth = &mut scratch.depth[..band_samples];
        let colors = &mut scratch.colors[..band_samples];
        let count = (S * S) as u32;
        let half_count = count / 2;

        let mut j0 = j_min;
        while j0 < j_max {
            let band_j = (j_max - j0).min(BAND_ROWS);
            let sy0 = j0 * s;
            let sy1 = (j0 + band_j) * s;
            let mut covered = [(stride, 0usize); BAND_ROWS];

            for f in faces {
                if f.y_end <= sy0 || f.y_start >= sy1 {
                    continue;
                }
                let y_lo = f.y_start.max(sy0);
                let y_hi = f.y_end.min(sy1);
                let face_edges = &edges[f.edge_start as usize..f.edge_end as usize];
                let step_f32 = f.step as f32;
                for y in y_lo..y_hi {
                    let scan = y as f64 + 0.5;
                    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                    for e in face_edges {
                        if scan > e.y_min && scan <= e.y_max {
                            let x = e.last_x + e.du * (scan - e.last_y) / e.dv;
                            lo = lo.min(x);
                            hi = hi.max(x);
                        }
                    }
                    let start = lo.round() as usize;
                    let end = (hi.round() as usize).min(stride);
                    if start >= end {
                        continue;
                    }
                    let local_y = y - sy0;
                    let span = &mut covered[local_y / s];
                    span.0 = span.0.min(start);
                    span.1 = span.1.max(end);
                    let mut z = (f.oz + f.step * (start as f64 + 0.5 - f.ox)
                        - (scan - f.oy) * f.dy / f.dz) as f32;
                    let row = local_y * stride;
                    let d_slice = &mut depth[row + start..row + end];
                    let c_slice = &mut colors[row + start..row + end];
                    for (d, c) in d_slice.iter_mut().zip(c_slice.iter_mut()) {
                        if z >= *d {
                            *d = z;
                            *c = f.color;
                        }
                        z += step_f32;
                    }
                }
            }

            for (dj, &(span_start, span_end)) in covered.iter().take(band_j).enumerate() {
                if span_start >= span_end {
                    continue;
                }
                let j = j0 + dj;
                let y = (offset.1 + j as i32) as usize;
                let i_start = span_start / s;
                let i_end = span_end.div_ceil(s);
                let band_row_base = dj * s * stride;
                if y >= y_offset && y < y_offset + band_height {
                    let row_offset = (y - y_offset) * width;
                    for i in i_start..i_end {
                        let x = (offset.0 + i as i32) as usize;
                        if x >= width {
                            continue;
                        }
                        let mut r0 = 0u32;
                        let mut r1 = 0u32;
                        let mut r2 = 0u32;
                        let mut missing = 0u32;
                        let col_base = i * s;
                        for sub in 0..S {
                            let base = band_row_base + sub * stride + col_base;
                            let d_sub = &depth[base..base + S];
                            let c_sub = &colors[base..base + S];
                            for k in 0..S {
                                missing += (d_sub[k] == f32::NEG_INFINITY) as u32;
                                let col = c_sub[k];
                                r0 += col & 255;
                                r1 += (col >> 8) & 255;
                                r2 += (col >> 16) & 255;
                            }
                        }
                        if missing == count {
                            continue;
                        }
                        let index = (row_offset + x) * 4;
                        if through_traffic {
                            // Tint only the part inside the vehicle silhouette.
                            // The navy cutaway separates white fur from white roofs.
                            let alpha = scratch.traffic.alpha(x, y - y_offset);
                            if alpha == 0 {
                                continue;
                            }
                            let covered = count - missing;
                            let total = 4 * count * 255;
                            for (k, (sum, ink)) in
                                [(r0, 87), (r1, 46), (r2, 23)].into_iter().enumerate()
                            {
                                let bg = pixels[index + k] as u32;
                                let tint = sum + (bg + 2 * ink) * covered;
                                let keep = total - 4 * covered * alpha;
                                pixels[index + k] =
                                    ((alpha * tint + keep * bg + total / 2) / total) as u8;
                            }
                        } else if missing == 0 {
                            pixels[index] = ((r0 + half_count) / count) as u8;
                            pixels[index + 1] = ((r1 + half_count) / count) as u8;
                            pixels[index + 2] = ((r2 + half_count) / count) as u8;
                            pixels[index + 3] = 255;
                        } else {
                            let bg0 = pixels[index] as u32;
                            let bg1 = pixels[index + 1] as u32;
                            let bg2 = pixels[index + 2] as u32;
                            let bg3 = pixels[index + 3] as u32;
                            pixels[index] = ((r0 + missing * bg0 + half_count) / count) as u8;
                            pixels[index + 1] = ((r1 + missing * bg1 + half_count) / count) as u8;
                            pixels[index + 2] = ((r2 + missing * bg2 + half_count) / count) as u8;
                            pixels[index + 3] = (255 - missing * (255 - bg3) / count) as u8;
                        }
                    }
                }
                let clear_start = i_start * s;
                let clear_end = (i_end * s).min(stride);
                for sub in 0..S {
                    let base = band_row_base + sub * stride;
                    depth[base + clear_start..base + clear_end].fill(f32::NEG_INFINITY);
                    colors[base + clear_start..base + clear_end].fill(0);
                }
            }
            j0 += band_j;
        }
    }
}
impl Canvas<'_> {
    pub(super) fn figure(
        &mut self,
        at: Point,
        id: Asset,
        bounds: Rect,
        build: impl FnOnce(&mut Model),
    ) {
        let Rect(x, y, w, h) = bounds;
        let ratio = self.ratio;
        if !self.renderer.figures.contains_key(&id) {
            let mut faces = std::mem::take(&mut self.renderer.scratch.faces);
            let mut edges = std::mem::take(&mut self.renderer.scratch.edges);
            faces.clear();
            edges.clear();
            let mut model = Model::with_scale((-x, -y), bounds, 3, ratio, faces, edges);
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
            let iw = width as usize;
            let ih = height as usize;
            let pixel_len = iw * ih;
            let mut fig_pixels = std::mem::take(&mut self.renderer.scratch.fig_pixels);
            fig_pixels.clear();
            fig_pixels.resize(pixel_len, 0);
            for (path, alpha) in [(shadow, 85), (contact, 92)] {
                if let Some(path) = path {
                    ShadowJob::fixed(path, width, height, blur as usize, alpha).draw(
                        &mut fig_pixels,
                        iw,
                        &mut self.renderer.scratch,
                    );
                }
            }
            model.resolve(&mut fig_pixels, iw, 0, &mut self.renderer.scratch, false);
            let fig = Figure::from_pixels(&fig_pixels, iw, ih);
            self.renderer.scratch.fig_pixels = fig_pixels;
            self.renderer.scratch.faces = model.faces;
            self.renderer.scratch.edges = model.edges;
            self.renderer.figures.insert(id, fig);
        }
        let picture = self.renderer.figures.get_mut(&id).unwrap();
        picture.last_seen = Some(self.time);
        let offset = ((at.0 + x) * ratio, (at.1 + y) * ratio);
        let prep = stamp::prepare(picture, offset);
        if let Some(list) = &mut self.record {
            list.push_stamp(id, prep);
        } else {
            stamp::draw(&mut self.surface, picture, &prep);
        }
    }
}
