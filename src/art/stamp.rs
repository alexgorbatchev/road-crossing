//! Compact, subpixel-positioned copies of pre-rendered rigid solids.
//! Column maps are computed once per figure and shared by disjoint bands.
use super::*;

#[derive(Clone, Copy)]
struct StampCol {
    lu: u16,
    fx: u16,
    fy: u16,
    segment: u16,
}
struct StampSeg {
    end: u16,
    top: i32,
}

/// Forward and inverse maps for a single projection of each rigid figure.
/// Shear moves adjacent columns down or up by a pixel at segment boundaries.
/// A solid run can therefore jump straight to its visible endpoints.
#[derive(Default)]
pub(super) struct StampTables {
    cols: Vec<StampCol>,
    segments: Vec<StampSeg>,
    inverse: Vec<u16>,
}
impl StampTables {
    pub fn clear(&mut self) {
        self.cols.clear();
        self.segments.clear();
        self.inverse.clear();
    }
}

#[derive(Clone, Copy)]
pub(super) struct PreparedStamp {
    columns: usize,
    segments: usize,
    inverse: usize,
    pub x0: u16,
    pub x1: u16,
    pub y0: i32,
    pub y1: i32,
}

const RUN_SOLID: u16 = 0;
const RUN_ALPHA: u16 = 1 << 14;
const RUN_BILINEAR: u16 = 2 << 14;
const RUN_KIND_MASK: u16 = 3 << 14;
const RUN_START_MASK: u16 = (1 << 14) - 1;

#[derive(Clone, Copy)]
struct Run {
    /// Top 2 bits: kind (RUN_SOLID / RUN_ALPHA / RUN_BILINEAR).
    /// Low 14 bits: `lu` start index relative to `Figure::u0`.
    kind_start: u16,
    /// Exclusive `lu` end index relative to `Figure::u0`.
    end: u16,
    /// Solid/Alpha: BGRA color. Bilinear: index into `Figure::edge_pixels`.
    payload: u32,
}

pub(super) struct Figure {
    orig_w: usize,
    u0: usize,
    u_len: usize,
    v0: usize,
    v_len: usize,
    runs: Vec<Run>,
    row_offsets: Vec<u32>,
    edge_pixels: Vec<u32>,
    pub last_seen: Option<u64>,
}

impl Figure {
    // Tightly crop transparent margins and encode each row of 2x2 bilinear
    // neighborhoods into solid, uniform-alpha, and edge-bilinear runs.
    // Flat-shaded interior faces fill directly without sampling or blending,
    // cutting both retained memory and per-frame stamp work.
    #[cfg(test)]
    pub(super) fn storage_bytes(&self) -> usize {
        self.edge_pixels.capacity() * 4
            + self.row_offsets.capacity() * 4
            + self.runs.capacity() * size_of::<Run>()
    }
    #[cfg(test)]
    pub(super) fn new(image: Pixmap) -> Self {
        let w = image.width() as usize;
        let h = image.height() as usize;
        let src: &[u32] = bytemuck::cast_slice(image.data());
        Self::from_pixels(src, w, h)
    }

    pub(super) fn from_pixels(src: &[u32], w: usize, h: usize) -> Self {
        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;
        for y in 0..h {
            let row = &src[y * w..(y + 1) * w];
            if let Some(first) = row.iter().position(|&p| p != 0) {
                let last = row.iter().rposition(|&p| p != 0).unwrap();
                min_x = min_x.min(first);
                max_x = max_x.max(last);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if min_x > max_x || w < 2 || h < 2 {
            return Self {
                orig_w: w,
                u0: 0,
                u_len: 0,
                v0: 0,
                v_len: 0,
                runs: Vec::new(),
                row_offsets: vec![0],
                edge_pixels: Vec::new(),
                last_seen: None,
            };
        }

        let u0 = min_x.saturating_sub(1);
        let u1 = (max_x + 1).min(w - 1);
        let u_len = u1.saturating_sub(u0);
        let v0 = min_y.saturating_sub(1);
        let v1 = (max_y + 1).min(h - 1);
        let v_len = v1.saturating_sub(v0);

        let mut runs = Vec::new();
        let mut row_offsets = Vec::with_capacity(v_len + 1);
        let mut edge_pixels = Vec::new();
        row_offsets.push(0);

        for lv in 0..v_len {
            let v = v0 + lv;
            let r0 = &src[v * w + u0..v * w + u0 + u_len + 1];
            let r1 = &src[(v + 1) * w + u0..(v + 1) * w + u0 + u_len + 1];
            let mut lu = 0usize;
            while lu < u_len {
                let a = r0[lu];
                let b = r0[lu + 1];
                let c = r1[lu];
                let d = r1[lu + 1];
                if a | b | c | d == 0 {
                    lu += 1;
                    continue;
                }
                if a == b && b == c && c == d {
                    let start = lu;
                    lu += 1;
                    while lu < u_len
                        && r0[lu] == a
                        && r0[lu + 1] == a
                        && r1[lu] == a
                        && r1[lu + 1] == a
                    {
                        lu += 1;
                    }
                    if lu - start >= 4 {
                        let kind = if (a >> 24) == 255 {
                            RUN_SOLID
                        } else {
                            RUN_ALPHA
                        };
                        runs.push(Run {
                            kind_start: kind | (start as u16),
                            end: lu as u16,
                            payload: a,
                        });
                        continue;
                    }
                    lu = start;
                }
                let start = lu;
                lu += 1;
                while lu < u_len {
                    let a2 = r0[lu];
                    let b2 = r0[lu + 1];
                    let c2 = r1[lu];
                    let d2 = r1[lu + 1];
                    if a2 | b2 | c2 | d2 == 0 {
                        break;
                    }
                    if a2 == b2 && b2 == c2 && c2 == d2 {
                        let mut k = lu + 1;
                        while k < u_len
                            && k - lu < 4
                            && r0[k] == a2
                            && r0[k + 1] == a2
                            && r1[k] == a2
                            && r1[k + 1] == a2
                        {
                            k += 1;
                        }
                        if k - lu >= 4 {
                            break;
                        }
                    }
                    lu += 1;
                }
                let offset = edge_pixels.len() as u32;
                edge_pixels.extend_from_slice(&r0[start..=lu]);
                edge_pixels.extend_from_slice(&r1[start..=lu]);
                runs.push(Run {
                    kind_start: RUN_BILINEAR | (start as u16),
                    end: lu as u16,
                    payload: offset,
                });
            }
            row_offsets.push(runs.len() as u32);
        }
        runs.shrink_to_fit();
        edge_pixels.shrink_to_fit();

        Self {
            orig_w: w,
            u0,
            u_len,
            v0,
            v_len,
            runs,
            row_offsets,
            edge_pixels,
            last_seen: None,
        }
    }
}

#[inline(always)]
fn blend_run(dst: &mut [u32], src: u32) {
    let rem = 255 - u64::from(src >> 24);
    for pixel in dst {
        let product = wide(*pixel) * rem;
        let t = product + 0x0080008000800080;
        let color = ((t + ((t >> 8) & CHANNELS)) >> 8) & CHANNELS;
        *pixel = src + (color | (color >> 24)) as u32;
    }
}

#[inline(always)]
fn blend_edges(cols: &[StampCol], start_lu: u16, row0: &[u32], row1: &[u32], dst: &mut [u32]) {
    for (col, pixel) in cols.iter().zip(dst.iter_mut()) {
        let k = (col.lu - start_lu) as usize;
        let a = row0[k];
        let b = row0[k + 1];
        let c = row1[k];
        let d = row1[k + 1];
        let fx = col.fx as u64;
        let fy = col.fy as u64;
        let ab = wide(a) * (256 - fx) + wide(b) * fx;
        let cd = wide(c) * (256 - fx) + wide(d) * fx;
        let ab_r = ((ab + 0x0080008000800080u64) >> 8) & CHANNELS;
        let cd_r = ((cd + 0x0080008000800080u64) >> 8) & CHANNELS;
        let color = ((ab_r * (256 - fy) + cd_r * fy + 0x0080008000800080u64) >> 8) & CHANNELS;
        let src = (color | (color >> 24)) as u32;
        if (src >> 24) == 255 {
            *pixel = src;
        } else {
            *pixel = over(*pixel, src, true);
        }
    }
}

pub(super) fn draw(screen: &mut Pixmap, image: &Figure, offset: Point, span: f64, shear: f64) {
    let mut maps = StampTables::default();
    let w = screen.width() as usize;
    let h = screen.height() as usize;
    let pixels: &mut [u32] = bytemuck::cast_slice_mut(screen.data_mut());
    if let Some(prep) = prepare(image, offset, span, shear, w, &mut maps) {
        draw_band(pixels, w, 0, h, image, &prep, &maps);
    }
}

pub(super) fn prepare(
    image: &Figure,
    offset: Point,
    span: f64,
    shear: f64,
    width: usize,
    maps: &mut StampTables,
) -> Option<PreparedStamp> {
    if image.u_len == 0 || image.v_len == 0 {
        return None;
    }
    let left = (offset.0 + 0.5 * span - 0.5).ceil() as usize;
    let right = ((offset.0 + (image.orig_w as f64 - 0.5) * span - 0.5).ceil() as usize).min(width);
    if left >= right {
        return None;
    }
    let u0 = image.u0;
    let u_end = u0 + image.u_len;
    let tight_left = ((offset.0 + (u0 as f64 + 0.5) * span - 0.5).floor() as usize).max(left);
    let tight_right = ((offset.0 + (u_end as f64 + 0.5) * span - 0.5).ceil() as usize).min(right);
    if tight_left >= tight_right {
        return None;
    }

    let StampTables {
        cols: cols_out,
        segments: segs_out,
        inverse,
    } = maps;
    let index_start = inverse.len();
    let col_start = cols_out.len();
    let seg_start = segs_out.len();
    let mut x_base = 0usize;
    let mut top_min = i32::MAX;
    let mut top_max = i32::MIN;

    for x in tight_left..tight_right {
        let sx = (x as f64 + 0.5 - offset.0) / span;
        let u = (sx - 0.5) as usize;
        if u < u0 || u >= u_end || u + 1 >= image.orig_w {
            continue;
        }
        if cols_out.len() == col_start {
            x_base = x;
        }
        let lu = (u - u0) as u16;
        let fx = ((sx - 0.5 - u as f64) * 256.).round() as u16;
        let sy = -offset.1 - shear * sx;
        let sy_floor = sy.floor();
        let fy = ((sy - sy_floor) * 256.).round() as u16;
        let top = -sy_floor as i32 + image.v0 as i32;
        let idx = cols_out.len() - col_start;
        inverse.resize(index_start + lu as usize + 1, idx as u16);
        let end = (idx + 1) as u16;
        if segs_out.len() > seg_start
            && let Some(last) = segs_out.last_mut().filter(|s| s.top == top)
        {
            last.end = end;
        } else {
            top_min = top_min.min(top);
            top_max = top_max.max(top);
            segs_out.push(StampSeg { end, top });
        }
        cols_out.push(StampCol {
            lu,
            fx,
            fy,
            segment: (segs_out.len() - seg_start - 1) as u16,
        });
    }
    let col_len = cols_out.len() - col_start;
    if col_len == 0 {
        return None;
    }

    inverse.resize(index_start + image.u_len + 1, col_len as u16);
    Some(PreparedStamp {
        columns: col_start,
        segments: seg_start,
        inverse: index_start,
        x0: x_base as u16,
        x1: (x_base + col_len).min(width) as u16,
        y0: top_min,
        y1: top_max + image.v_len as i32,
    })
}

pub(super) fn draw_band(
    dst: &mut [u32],
    width: usize,
    y_offset: usize,
    band_height: usize,
    image: &Figure,
    prep: &PreparedStamp,
    maps: &StampTables,
) {
    let top = y_offset as i32;
    let bottom = (y_offset + band_height) as i32;
    let first = (top - (prep.y1 - image.v_len as i32)).max(0) as usize;
    let last = (bottom - prep.y0).clamp(0, image.v_len as i32) as usize;
    let cols = &maps.cols[prep.columns..prep.columns + (prep.x1 - prep.x0) as usize];
    let segments = &maps.segments[prep.segments..];
    let indices = &maps.inverse[prep.inverse..=prep.inverse + image.u_len];
    for lv in first..last {
        let start = image.row_offsets[lv] as usize;
        let end = image.row_offsets[lv + 1] as usize;
        for run in &image.runs[start..end] {
            let u = run.kind_start & RUN_START_MASK;
            let mut left = indices[u as usize] as usize;
            let right = indices[run.end as usize] as usize;
            while left < right {
                let segment = &segments[cols[left].segment as usize];
                let stop = right.min(segment.end as usize);
                let y = segment.top + lv as i32;
                if (top..bottom).contains(&y) {
                    let at = (y - top) as usize * width + prep.x0 as usize;
                    let pixels = &mut dst[at + left..at + stop];
                    match run.kind_start & RUN_KIND_MASK {
                        RUN_SOLID => pixels.fill(run.payload),
                        RUN_ALPHA => blend_run(pixels, run.payload),
                        _ => {
                            let stride = (run.end - u) as usize + 1;
                            let off = run.payload as usize;
                            let (a, b) = image.edge_pixels[off..off + 2 * stride].split_at(stride);
                            blend_edges(&cols[left..stop], u, a, b, pixels);
                        }
                    }
                }
                left = stop;
            }
        }
    }
}
