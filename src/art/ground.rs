//! Leaf, plank and lane paint produce thousands of small convex faces. The
//! general path renderer allocates and sorts edges for each. Walk their two
//! boundaries directly, filling the shared interior with a single slice fill.
use super::*;

#[inline(always)]
fn blend(background: Color, foreground: Color, amount: u32) -> Color {
    let inv = 256 - amount;
    let rb = (((background & 0xff00ff) * inv + (foreground & 0xff00ff) * amount) >> 8) & 0xff00ff;
    let g = (((background & 0xff00) * inv + (foreground & 0xff00) * amount) >> 8) & 0xff00;
    0xff000000 | rb | g
}

#[derive(Clone, Copy)]
pub(super) struct Edge {
    first: f32,
    last: f32,
    x: f32,
    slope: f32,
}
impl Edge {
    #[inline]
    fn new(mut a: Point, mut b: Point, ratio: f64) -> Self {
        if b.1 < a.1 {
            std::mem::swap(&mut a, &mut b)
        }
        let slope = ((b.0 - a.0) / (b.1 - a.1)) as f32;
        Self {
            first: (a.1 * ratio) as f32,
            last: (b.1 * ratio) as f32,
            x: (a.0 * ratio) as f32,
            slope,
        }
    }
}

/// Precomputed polygon edges and screen-clipped Y bounds so band workers never
/// repeat edge slopes or horizontal screen clipping across bands.
#[derive(Clone, Copy)]
pub(super) struct PreparedPolygon {
    pub edges: [Edge; 8],
    pub edge_count: u8,
    pub y_start: u16,
    pub y_end: u16,
    pub x0: u16,
    pub x1: u16,
}

pub(super) fn prepare_polygon(
    points: &[Point],
    ratio: f64,
    width: usize,
    height: usize,
) -> Option<PreparedPolygon> {
    debug_assert!(points.len() <= 8);
    let n = points.len();
    if n < 3 || width == 0 || height == 0 {
        return None;
    }

    let wf = width as f32;
    let mut px = [0f32; 8];
    let mut py = [0f32; 8];
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut first = f32::INFINITY;
    let mut last = f32::NEG_INFINITY;
    for i in 0..n {
        let x = (points[i].0 * ratio) as f32;
        let y = (points[i].1 * ratio) as f32;
        px[i] = x;
        py[i] = y;
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        first = first.min(y);
        last = last.max(y);
    }

    if max_x <= 0. || min_x >= wf || last <= 0. || first >= height as f32 {
        return None;
    }

    // When a slanted polygon extends past the left or right screen edges
    // (common for full-width lane strips), tighten the vertical scan range
    // to rows that actually intersect x in [0, width].
    let mut y_lo_f = first;
    let mut y_hi_f = last;
    if min_x < 0. || max_x > wf {
        let mut c_min = f32::INFINITY;
        let mut c_max = f32::NEG_INFINITY;
        for i in 0..n {
            if px[i] >= 0. && px[i] <= wf {
                c_min = c_min.min(py[i]);
                c_max = c_max.max(py[i]);
            }
            let j = (i + 1) % n;
            let (x0, y0) = (px[i], py[i]);
            let (x1, y1) = (px[j], py[j]);
            let dx = x1 - x0;
            if dx != 0. {
                let dy = y1 - y0;
                if (x0 < 0.) != (x1 < 0.) {
                    let y = y0 + (-x0) * dy / dx;
                    c_min = c_min.min(y);
                    c_max = c_max.max(y);
                }
                if (x0 < wf) != (x1 < wf) {
                    let y = y0 + (wf - x0) * dy / dx;
                    c_min = c_min.min(y);
                    c_max = c_max.max(y);
                }
            }
        }
        if c_min > c_max {
            return None;
        }
        y_lo_f = y_lo_f.max((c_min - 1.).floor());
        y_hi_f = y_hi_f.min((c_max + 1.).ceil());
    }

    let y_start = y_lo_f.max(0.) as usize;
    let y_end = (y_hi_f.ceil().max(0.) as usize).min(height);
    if y_start >= y_end {
        return None;
    }

    let mut edges = [Edge {
        first: 0.,
        last: 0.,
        x: 0.,
        slope: 0.,
    }; 8];
    let mut edge_count = 0usize;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        if a.1 != b.1 {
            edges[edge_count] = Edge::new(a, b, ratio);
            edge_count += 1;
        }
    }
    if edge_count == 0 {
        return None;
    }

    let x0 = (min_x.floor() as i32).clamp(0, width as i32) as u16;
    let x1 = (max_x.ceil() as i32).clamp(0, width as i32) as u16;
    if x0 >= x1 {
        return None;
    }

    Some(PreparedPolygon {
        edges,
        edge_count: edge_count as u8,
        y_start: y_start as u16,
        y_end: y_end as u16,
        x0,
        x1,
    })
}

/// Rasterize a precomputed convex polygon directly into a band slice covering
/// scanlines `y_offset .. y_offset + band_height` of a `width`-wide surface.
pub(super) fn raster_prepared_polygon_band(
    pixels: &mut [u32],
    width: usize,
    y_offset: usize,
    band_height: usize,
    poly: &PreparedPolygon,
    color: Color,
    alpha: u8,
) {
    let band_end = y_offset + band_height;
    let y_start = (poly.y_start as usize).max(y_offset);
    let y_end = (poly.y_end as usize).min(band_end);
    if y_start >= y_end {
        return;
    }
    let active_edges = &poly.edges[..poly.edge_count as usize];
    let amount = if alpha == 255 { 256 } else { alpha as u32 };
    let opaque = 0xff000000 | color;
    let amount_q = amount as f32 * 0.25;

    for y in y_start..y_end {
        let mut lo = [f32::INFINITY; 4];
        let mut hi = [f32::NEG_INFINITY; 4];
        let top = y as f32 + 0.125;
        let bot = top + 0.75;
        for e in active_edges {
            if e.first > bot || e.last <= top {
                continue;
            }
            if top >= e.first && bot < e.last {
                let x0 = e.x + (top - e.first) * e.slope;
                let x1 = e.x + ((top + 0.25) - e.first) * e.slope;
                let x2 = e.x + ((top + 0.5) - e.first) * e.slope;
                let x3 = e.x + ((top + 0.75) - e.first) * e.slope;
                lo[0] = lo[0].min(x0);
                hi[0] = hi[0].max(x0);
                lo[1] = lo[1].min(x1);
                hi[1] = hi[1].max(x1);
                lo[2] = lo[2].min(x2);
                hi[2] = hi[2].max(x2);
                lo[3] = lo[3].min(x3);
                hi[3] = hi[3].max(x3);
            } else {
                for sample in 0..4 {
                    let v = top + sample as f32 * 0.25;
                    if v >= e.first && v < e.last {
                        let x = e.x + (v - e.first) * e.slope;
                        lo[sample] = lo[sample].min(x);
                        hi[sample] = hi[sample].max(x);
                    }
                }
            }
        }
        let wf = width as f32;
        let lo_min = lo[0].min(lo[1]).min(lo[2]).min(lo[3]);
        let lo_max = lo[0].max(lo[1]).max(lo[2]).max(lo[3]);
        let hi_max = hi[0].max(hi[1]).max(hi[2]).max(hi[3]);
        let hi_min = hi[0].min(hi[1]).min(hi[2]).min(hi[3]);
        if hi_max <= 0. || lo_min >= wf {
            continue;
        }
        let l = if lo_min <= 0. { 0 } else { lo_min as usize };
        let r = if hi_max >= wf {
            width
        } else {
            (hi_max.ceil() as usize).min(width)
        };
        if l >= r {
            continue;
        }
        let begin = if lo_max <= 0. {
            l
        } else {
            (lo_max.ceil() as usize).clamp(l, r)
        };
        let end = if hi_min >= wf {
            r
        } else {
            (hi_min as usize).clamp(begin, r)
        };
        let row_off = (y - y_offset) * width;
        let scan = &mut pixels[row_off..row_off + width];
        if begin < end {
            if amount == 256 {
                scan[begin..end].fill(opaque);
            } else {
                for bg in &mut scan[begin..end] {
                    *bg = blend(*bg, color, amount);
                }
            }
        }
        for (x, pixel) in scan[l..begin].iter_mut().enumerate() {
            let xf = (l + x) as f32;
            let xf1 = xf + 1.;
            let cover = (hi[0].min(xf1) - lo[0].max(xf)).max(0.)
                + (hi[1].min(xf1) - lo[1].max(xf)).max(0.)
                + (hi[2].min(xf1) - lo[2].max(xf)).max(0.)
                + (hi[3].min(xf1) - lo[3].max(xf)).max(0.);
            *pixel = blend(*pixel, color, (cover * amount_q + 0.5) as u32);
        }
        for (x, pixel) in scan[end..r].iter_mut().enumerate() {
            let xf = (end + x) as f32;
            let xf1 = xf + 1.;
            let cover = (hi[0].min(xf1) - lo[0].max(xf)).max(0.)
                + (hi[1].min(xf1) - lo[1].max(xf)).max(0.)
                + (hi[2].min(xf1) - lo[2].max(xf)).max(0.)
                + (hi[3].min(xf1) - lo[3].max(xf)).max(0.);
            *pixel = blend(*pixel, color, (cover * amount_q + 0.5) as u32);
        }
    }
}

impl Canvas<'_> {
    pub(super) fn polygon(&mut self, points: &[Point], color: Color, alpha: u8) {
        // The fast terrain rasterizer has eight edge slots. Larger outlines
        // such as splashes can also be concave, so use a winding fill.
        if points.len() > 8 {
            let mut path = PathBuilder::new();
            path.move_to(points[0].0 as f32, points[0].1 as f32);
            for &(x, y) in &points[1..] {
                path.line_to(x as f32, y as f32);
            }
            path.close();
            self.fill_owned(path.finish().unwrap(), color, alpha);
            return;
        }
        if let Some(list) = &mut self.record {
            list.push_polygon(points, color, alpha, self.ratio);
            return;
        }
        let width = self.surface.width() as usize;
        let height = self.surface.height() as usize;
        if let Some(poly) = prepare_polygon(points, self.ratio, width, height) {
            let pixels: &mut [u32] = bytemuck::cast_slice_mut(self.surface.data_mut());
            raster_prepared_polygon_band(pixels, width, 0, height, &poly, color, alpha);
        }
    }
}
