//! Record in painter's order, then divide the screen into disjoint horizontal
//! bands. Paths that need full-surface coordinates run on the caller. Flush
//! them only when a later draw overlaps their bounds or the pass ends.
mod paint;

use super::{
    Asset, Color, Point,
    ground::{self, PreparedPolygon},
    hud::SparseLayer,
    model::{CourierSnapshot, Scratch},
    stamp::{Figure, PreparedStamp},
};
use paint::{execute_band_batch, execute_vector_cmd, round_stroke};
pub(super) use rayon_core::ThreadPool as BandPool;
use std::{cell::RefCell, collections::HashMap, ops::Range};
use tiny_skia::{Path, PathSegment, Pixmap, Rect};

pub(super) const MAX_BANDS: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct BBox {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
}

impl BBox {
    #[inline]
    fn overlaps(self, other: Self) -> bool {
        self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }
}

pub(super) struct PolygonData {
    pts: [Point; 8],
    len: u8,
    poly: PreparedPolygon,
    ratio: f64,
}

pub(super) enum DrawCmd {
    Polygon {
        index: u32,
        color: Color,
        alpha: u8,
        bbox: BBox,
    },
    Stamp {
        asset: Asset,
        prep: PreparedStamp,
        bbox: BBox,
    },
    FillPath {
        path: Path,
        scale: f32,
        color: Color,
        alpha: u8,
        bbox: BBox,
        band_local: bool,
    },
    FillRect {
        rect: Rect,
        color: Color,
        alpha: u8,
        bbox: BBox,
        band_local: bool,
    },
    StrokeLine {
        path: Path,
        scale: f32,
        width: f32,
        color: Color,
        bbox: BBox,
    },
    GlyphPath {
        path: &'static Path,
        scale: f32,
        left: f32,
        baseline: f32,
        color: Color,
        bbox: BBox,
    },
    Dim {
        row_start: u16,
        row_end: u16,
        src: u32,
        bbox: BBox,
    },
    Header {
        bbox: BBox,
    },
    Courier {
        index: u16,
        bbox: BBox,
        traffic: Range<usize>,
    },
}

impl DrawCmd {
    #[inline]
    fn bbox(&self) -> BBox {
        match *self {
            Self::Polygon { bbox, .. }
            | Self::Stamp { bbox, .. }
            | Self::FillPath { bbox, .. }
            | Self::FillRect { bbox, .. }
            | Self::StrokeLine { bbox, .. }
            | Self::GlyphPath { bbox, .. }
            | Self::Dim { bbox, .. }
            | Self::Header { bbox }
            | Self::Courier { bbox, .. } => bbox,
        }
    }

    #[inline]
    fn overlaps_bbox(&self, db: BBox, polygons: &[PolygonData]) -> bool {
        if !self.bbox().overlaps(db) {
            return false;
        }
        if let Self::Polygon { index, .. } = *self {
            let p = &polygons[index as usize];
            return polygon_overlaps_bbox(&p.pts[..p.len as usize], p.ratio, db);
        }
        true
    }

    #[inline]
    fn is_deferred_vector(&self) -> bool {
        match *self {
            Self::FillPath { band_local, .. } | Self::FillRect { band_local, .. } => !band_local,
            Self::StrokeLine { .. } => true,
            Self::GlyphPath { .. } => true,
            _ => false,
        }
    }

    #[inline]
    fn needs_fixed_bands(&self) -> bool {
        matches!(
            *self,
            Self::FillPath {
                band_local: true,
                ..
            } | Self::FillRect {
                band_local: true,
                ..
            }
        )
    }
}

#[derive(Default)]
pub(super) struct DrawList {
    pub cmds: Vec<DrawCmd>,
    pub polygons: Vec<PolygonData>,
    pub couriers: Vec<CourierSnapshot>,
    /// Reusable batch scratch buffers so scheduling allocates zero memory.
    band_batch: Vec<usize>,
    deferred: Vec<(usize, BBox)>,
    /// Index in `cmds` where terrain commands end and world/HUD begin.
    pub terrain_end: usize,
    pub width: u32,
    pub height: u32,
}

impl DrawList {
    pub fn reset(&mut self, width: u32, height: u32) {
        self.cmds.clear();
        self.polygons.clear();
        self.couriers.clear();
        self.band_batch.clear();
        self.deferred.clear();
        self.terrain_end = 0;
        self.width = width;
        self.height = height;
    }

    #[inline]
    fn clamp_bbox(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<BBox> {
        let w = self.width as i32;
        let h = self.height as i32;
        let ax = (x0.floor() as i32).clamp(0, w);
        let bx = (x1.ceil() as i32).clamp(0, w);
        let ay = (y0.floor() as i32).clamp(0, h);
        let by = (y1.ceil() as i32).clamp(0, h);
        (ax < bx && ay < by).then_some(BBox {
            x0: ax as u16,
            y0: ay as u16,
            x1: bx as u16,
            y1: by as u16,
        })
    }

    #[inline]
    fn clamp_bbox_i32(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<BBox> {
        let w = self.width as i32;
        let h = self.height as i32;
        let ax = x0.clamp(0, w);
        let bx = x1.clamp(0, w);
        let ay = y0.clamp(0, h);
        let by = y1.clamp(0, h);
        (ax < bx && ay < by).then_some(BBox {
            x0: ax as u16,
            y0: ay as u16,
            x1: bx as u16,
            y1: by as u16,
        })
    }

    pub fn push_polygon(&mut self, points: &[Point], color: Color, alpha: u8, ratio: f64) {
        let Some(poly) =
            ground::prepare_polygon(points, ratio, self.width as usize, self.height as usize)
        else {
            return;
        };
        let mut pts = [(0., 0.); 8];
        for (i, &p) in points.iter().enumerate() {
            pts[i] = p;
        }
        let index = self.polygons.len() as u32;
        self.polygons.push(PolygonData {
            pts,
            len: points.len() as u8,
            poly,
            ratio,
        });
        let bbox = BBox {
            x0: poly.x0,
            y0: poly.y_start,
            x1: poly.x1,
            y1: poly.y_end,
        };
        self.cmds.push(DrawCmd::Polygon {
            index,
            color,
            alpha,
            bbox,
        });
    }

    pub fn push_stamp(&mut self, asset: Asset, prep: PreparedStamp) {
        if let Some(bbox) = self.clamp_bbox_i32(prep.x0, prep.y0, prep.x1, prep.y1) {
            self.cmds.push(DrawCmd::Stamp { asset, prep, bbox });
        }
    }

    #[inline]
    fn inside_single_fixed_band(&self, top: f32, bottom: f32) -> bool {
        if top < 0. || bottom > self.height as f32 || top >= bottom {
            return false;
        }
        let nb = band_count(self.height);
        let h = self.height as usize;
        let b = (top.floor() as usize * nb) / h;
        if b >= nb {
            return false;
        }
        let by0 = (b * h) / nb;
        let by1 = ((b + 1) * h) / nb;
        top >= by0 as f32 && bottom <= by1 as f32
    }

    pub fn push_fill_path(&mut self, path: Path, color: Color, alpha: u8, ratio: f64) {
        let b = path.bounds();
        let s = ratio as f32;
        let top = b.top() * s;
        let bottom = b.bottom() * s;
        if let Some(bbox) =
            self.clamp_bbox(b.left() * s - 2., top - 2., b.right() * s + 2., bottom + 2.)
        {
            // Keep the curve inside its band. Text and general cubic paths
            // stay in screen space so subdivision cannot shift their edges.
            let band_local = self.inside_single_fixed_band(top - 1., bottom + 1.)
                && !path
                    .segments()
                    .any(|v| matches!(v, PathSegment::CubicTo(..)));
            self.cmds.push(DrawCmd::FillPath {
                path,
                scale: s,
                color,
                alpha,
                bbox,
                band_local,
            });
        }
    }

    pub fn push_fill_rect(&mut self, rect: Rect, color: Color, alpha: u8) {
        if let Some(bbox) = self.clamp_bbox(
            rect.left() - 1.,
            rect.top() - 1.,
            rect.right() + 1.,
            rect.bottom() + 1.,
        ) {
            let band_local = self.inside_single_fixed_band(rect.top(), rect.bottom());
            self.cmds.push(DrawCmd::FillRect {
                rect,
                color,
                alpha,
                bbox,
                band_local,
            });
        }
    }

    pub fn push_stroke_line(&mut self, path: Path, width: f32, color: Color, ratio: f64) {
        let b = path.bounds();
        let s = ratio as f32;
        let pad = width * s * 0.5 + 3.;
        let top = b.top() * s - pad;
        let bottom = b.bottom() * s + pad;
        if let Some(bbox) = self.clamp_bbox(b.left() * s - pad, top, b.right() * s + pad, bottom) {
            // Wide strokes are filled outlines. Share the fill pipeline and
            // leave subpixel hairlines to the original screen-space stroker.
            if width * s > 1.
                && self.inside_single_fixed_band(top, bottom)
                && let Some(outline) = path.stroke(&round_stroke(width), s)
            {
                self.push_fill_path(outline, color, 255, ratio);
            } else {
                self.cmds.push(DrawCmd::StrokeLine {
                    path,
                    scale: s,
                    width,
                    color,
                    bbox,
                });
            }
        }
    }

    pub fn push_glyph(
        &mut self,
        path: &'static Path,
        scale: f32,
        left: f32,
        baseline: f32,
        color: Color,
    ) {
        let b = path.bounds();
        let x0 = left + b.left() * scale - 2.;
        let x1 = left + b.right() * scale + 2.;
        let y0 = baseline - b.bottom() * scale - 2.;
        let y1 = baseline - b.top() * scale + 2.;
        if let Some(bbox) = self.clamp_bbox(x0, y0, x1, y1) {
            self.cmds.push(DrawCmd::GlyphPath {
                path,
                scale,
                left,
                baseline,
                color,
                bbox,
            });
        }
    }

    pub fn push_dim(&mut self, row_start: usize, row_end: usize, src: u32) {
        if row_start < row_end {
            let bbox = BBox {
                x0: 0,
                y0: row_start as u16,
                x1: self.width as u16,
                y1: row_end as u16,
            };
            self.cmds.push(DrawCmd::Dim {
                row_start: row_start as u16,
                row_end: row_end as u16,
                src,
                bbox,
            });
        }
    }

    pub fn push_header(&mut self, height: u32) {
        let y_max = height.min(self.height) as u16;
        if y_max > 0 {
            self.cmds.push(DrawCmd::Header {
                bbox: BBox {
                    x0: 0,
                    y0: 0,
                    x1: self.width as u16,
                    y1: y_max,
                },
            });
        }
    }

    pub fn push_courier(&mut self, courier: CourierSnapshot) {
        if let Some(bbox) =
            self.clamp_bbox_i32(courier.x_min, courier.y_min, courier.x_max, courier.y_max)
        {
            let index = self.couriers.len() as u16;
            self.couriers.push(courier);
            self.cmds.push(DrawCmd::Courier {
                index,
                bbox,
                traffic: 0..0,
            });
        }
    }

    // Only tall vehicles in the next row can obscure a waiting partner.
    // Replay the exact pose without the ground shadow or landing effects.
    pub fn reveal_behind_traffic(&mut self, riders: Range<usize>) {
        let traffic = riders.end..self.cmds.len();
        for i in riders {
            if let DrawCmd::Courier { index, bbox, .. } = self.cmds[i]
                && self.cmds[traffic.clone()].iter().any(|cmd| match cmd {
                    DrawCmd::Stamp {
                        asset: Asset::Car { van: true, .. } | Asset::Train { .. },
                        bbox: vehicle,
                        ..
                    } => vehicle.overlaps(bbox),
                    _ => false,
                })
            {
                self.cmds.push(DrawCmd::Courier {
                    index,
                    bbox,
                    traffic: traffic.clone(),
                });
            }
        }
    }
}

/// Lossless RLE encoding for one horizontal band of opaque terrain pixels.
/// High bit 0 in `tags`: solid fill of `len` pixels (`colors[ci]`, `ci += 1`).
/// High bit 1 in `tags`: literal run of `len` pixels (`colors[ci..ci+len]`).
#[derive(Default)]
pub(super) struct BandRle {
    tags: Vec<u32>,
    colors: Vec<u32>,
}

const RLE_LITERAL_BIT: u32 = 1 << 31;
const RLE_LEN_MASK: u32 = !RLE_LITERAL_BIT;

impl BandRle {
    pub fn encode(&mut self, pixels: &[u32]) {
        self.tags.clear();
        self.colors.clear();
        let n = pixels.len();
        let mut i = 0;
        while i < n {
            let c = pixels[i];
            let mut run = 1;
            while i + run < n && pixels[i + run] == c {
                run += 1;
            }
            if run >= 4 {
                self.tags.push(run as u32);
                self.colors.push(c);
                i += run;
            } else {
                let start = i;
                i += run;
                while i < n {
                    let next = pixels[i];
                    let mut nr = 1;
                    while i + nr < n && nr < 4 && pixels[i + nr] == next {
                        nr += 1;
                    }
                    if nr >= 4 {
                        break;
                    }
                    i += nr;
                }
                let lit_len = i - start;
                self.tags.push(RLE_LITERAL_BIT | (lit_len as u32));
                self.colors.extend_from_slice(&pixels[start..i]);
            }
        }
    }

    pub fn decode(&self, dst: &mut [u32]) {
        let mut pos = 0usize;
        let mut ci = 0usize;
        for &tag in &self.tags {
            let len = (tag & RLE_LEN_MASK) as usize;
            if (tag & RLE_LITERAL_BIT) == 0 {
                let color = self.colors[ci];
                ci += 1;
                dst[pos..pos + len].fill(color);
            } else {
                dst[pos..pos + len].copy_from_slice(&self.colors[ci..ci + len]);
                ci += len;
            }
            pos += len;
        }
        debug_assert_eq!(pos, dst.len());
    }
}

/// Course, camera, settled remains and surface size.
pub(super) type GroundKey = (u64, u64, usize, u32, u32);

pub(super) struct GroundCache {
    pub key: GroundKey,
    pub bands: Vec<BandRle>,
}

impl GroundCache {
    pub fn new(key: GroundKey, num_bands: usize) -> Self {
        let mut bands = Vec::with_capacity(num_bands);
        for _ in 0..num_bands {
            bands.push(BandRle::default());
        }
        Self { key, bands }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GroundOp {
    /// Draw terrain commands from `DrawList[..terrain_end]` (moving camera).
    DrawMoving { clear_first: bool },
    /// Draw terrain commands and encode into `ground_bands` (camera just stopped).
    DrawAndCapture { clear_first: bool },
    /// Restore terrain directly from cached `ground_bands` (stationary camera).
    RestoreCached,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BandInit {
    None,
    Clear,
    RestoreCached,
}

/// Exact separating-axis test between a convex polygon (scaled by `ratio`)
/// and an integer pixel bounding box `db`. Prevents slanted full-width lane
/// strips from falsely colliding with small flowers/signals far above or below.
fn polygon_overlaps_bbox(pts: &[Point], ratio: f64, db: BBox) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    let mut px = [0f32; 8];
    let mut py = [0f32; 8];
    for i in 0..n {
        px[i] = (pts[i].0 * ratio) as f32;
        py[i] = (pts[i].1 * ratio) as f32;
    }
    let mut area2 = 0f32;
    for i in 0..n {
        let j = (i + 1) % n;
        area2 += px[i] * py[j] - px[j] * py[i];
    }
    let sign = if area2 >= 0. { 1.0f32 } else { -1.0f32 };
    let x0 = db.x0 as f32 - 1.;
    let y0 = db.y0 as f32 - 1.;
    let x1 = db.x1 as f32 + 1.;
    let y1 = db.y1 as f32 + 1.;

    for i in 0..n {
        let j = (i + 1) % n;
        let nx = (py[j] - py[i]) * sign;
        let ny = (px[i] - px[j]) * sign;
        let qx = if nx >= 0. { x0 } else { x1 };
        let qy = if ny >= 0. { y0 } else { y1 };
        if (qx - px[i]) * nx + (qy - py[i]) * ny > 0. {
            return false;
        }
    }
    true
}

fn batch_worth_parallel(
    batch: &[usize],
    list: &DrawList,
    init: BandInit,
    encode_after: bool,
) -> bool {
    if init != BandInit::None || encode_after {
        return true;
    }
    let mut work = 0usize;
    for &idx in batch {
        work += match list.cmds[idx] {
            DrawCmd::Stamp { .. } | DrawCmd::Courier { .. } => 4,
            DrawCmd::Polygon { .. } => 1,
            DrawCmd::Dim { .. } | DrawCmd::Header { .. } => 1,
            _ => 0,
        };
        if work >= 24 {
            return true;
        }
    }
    false
}

/// Shared inputs and the exclusively borrowed destination for one frame.
pub(super) struct Frame<'a> {
    pub pool: Option<&'a BandPool>,
    pub target: &'a mut Pixmap,
    pub list: &'a mut DrawList,
    pub figures: &'a HashMap<Asset, Figure>,
    pub header: Option<&'a SparseLayer>,
    pub ground_bands: Option<&'a mut [BandRle]>,
    pub scratch: &'a mut Scratch,
}
impl Frame<'_> {
    fn dispatch(&mut self, batch: &[usize], init: BandInit, encode_after: bool) {
        let target = &mut *self.target;
        let list = &*self.list;
        let (figures, header) = (self.figures, self.header);
        let scratch = &mut *self.scratch;
        let num_bands = band_count(target.height());
        let width = target.width() as usize;
        let height = target.height() as usize;
        let has_band_local_vec = batch.iter().any(|&idx| list.cmds[idx].needs_fixed_bands());
        let fixed_full = init != BandInit::None || encode_after || has_band_local_vec;
        let (y_lo, y_hi, active_bands) = if fixed_full {
            (0, height, num_bands)
        } else {
            let mut lo = height;
            let mut hi = 0usize;
            for &idx in batch {
                let b = list.cmds[idx].bbox();
                lo = lo.min(b.y0 as usize);
                hi = hi.max(b.y1 as usize);
            }
            if lo >= hi {
                return;
            }
            let bands = num_bands.min((hi - lo).div_ceil(16)).max(1);
            (lo, hi, bands)
        };
        let pixels: &mut [u32] = bytemuck::cast_slice_mut(target.data_mut());
        let paint = |data: &mut [u32],
                     start: usize,
                     mut cache: Option<&mut BandRle>,
                     scratch: &mut Scratch| {
            match init {
                BandInit::None => {}
                BandInit::Clear => data.fill(0),
                BandInit::RestoreCached => cache.as_ref().unwrap().decode(data),
            }
            execute_band_batch(data, start, batch, list, figures, header, scratch);
            if encode_after {
                cache.take().unwrap().encode(data)
            }
        };
        let mut data = &mut pixels[y_lo * width..y_hi * width];
        let mut ground = self.ground_bands.as_deref_mut().into_iter().flatten();
        let mut start = y_lo;
        let bands = (0..active_bands).map(|b| {
            let end = y_lo + (b + 1) * (y_hi - y_lo) / active_bands;
            let (slice, rest) = std::mem::take(&mut data).split_at_mut((end - start) * width);
            data = rest;
            let top = std::mem::replace(&mut start, end);
            (slice, top, ground.next())
        });
        if let Some(pool) = self.pool
            && active_bands > 1
            && batch_worth_parallel(batch, list, init, encode_after)
        {
            // All workers and the caller take disjoint rows from the iterator.
            // Drop the lock before drawing, so the heaviest bands share the cores.
            let jobs = std::sync::Mutex::new(bands);
            let work = |s: &mut Scratch| loop {
                let next = jobs.lock().unwrap().next();
                let Some((slice, top, cache)) = next else {
                    break;
                };
                paint(slice, top, cache, s);
            };
            pool.in_place_scope(|scope| {
                for _ in 0..pool.current_num_threads().min(active_bands - 1) {
                    scope.spawn(|_| {
                        thread_local! {
                            static LOCAL: RefCell<Scratch> = RefCell::default();
                        }
                        LOCAL.with_borrow_mut(work);
                    });
                }
                for courier in &list.couriers {
                    courier.ensure_shadow(scratch);
                }
                work(scratch);
            });
        } else {
            for (slice, top, cache) in bands {
                paint(slice, top, cache, scratch)
            }
        }
    }

    /// Defer full-surface vectors until the next intersecting draw.
    fn execute_range(
        &mut self,
        range: Range<usize>,
        mut init: BandInit,
        capture_ground_after: bool,
    ) {
        let mut batch = std::mem::take(&mut self.list.band_batch);
        let mut deferred = std::mem::take(&mut self.list.deferred);
        batch.clear();
        deferred.clear();

        for idx in range {
            let cmd = &self.list.cmds[idx];
            let bbox = cmd.bbox();
            if cmd.is_deferred_vector() {
                deferred.push((idx, bbox));
            } else {
                let overlaps_pending = deferred
                    .iter()
                    .any(|&(_, db)| cmd.overlaps_bbox(db, &self.list.polygons));
                if overlaps_pending {
                    if !batch.is_empty() || init != BandInit::None {
                        self.dispatch(&batch, init, false);
                        init = BandInit::None;
                        batch.clear();
                    }
                    for &(v_idx, _) in &deferred {
                        execute_vector_cmd(self.target, &self.list.cmds[v_idx]);
                    }
                    deferred.clear();
                }
                batch.push(idx);
            }
        }

        let encode_inline = capture_ground_after && deferred.is_empty();
        if !batch.is_empty() || init != BandInit::None || encode_inline {
            self.dispatch(&batch, init, encode_inline);
        }

        if !deferred.is_empty() {
            for &(v_idx, _) in &deferred {
                execute_vector_cmd(self.target, &self.list.cmds[v_idx]);
            }
            if capture_ground_after {
                self.dispatch(&[], BandInit::None, true);
            }
        }

        self.list.band_batch = batch;
        self.list.deferred = deferred;
    }

    pub fn draw(mut self, op: GroundOp) {
        let total = self.list.cmds.len();
        let boundary = self.list.terrain_end;
        let initialize = |clear| {
            if clear {
                BandInit::Clear
            } else {
                BandInit::None
            }
        };
        match op {
            GroundOp::DrawMoving { clear_first } => {
                self.execute_range(0..total, initialize(clear_first), false)
            }
            GroundOp::DrawAndCapture { clear_first } => {
                self.execute_range(0..boundary, initialize(clear_first), true);
                self.execute_range(boundary..total, BandInit::None, false);
            }
            GroundOp::RestoreCached => {
                self.execute_range(boundary..total, BandInit::RestoreCached, false)
            }
        }
    }
}

pub(super) fn band_count(height: u32) -> usize {
    ((height as usize) / 145).clamp(1, MAX_BANDS)
}
