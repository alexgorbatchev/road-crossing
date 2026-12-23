//! Compact, subpixel-positioned copies of pre-rendered rigid solids.
//! Translation preserves the sampling grid. All pixels in a figure share
//! one pair of subpixel weights, including the parts drawn by other bands.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct PreparedStamp {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    fx: u16,
    fy: u16,
}

const RUN_SOLID: u16 = 0;
const RUN_ALPHA: u16 = 1 << 14;
const RUN_BILINEAR: u16 = 2 << 14;
const RUN_KIND_MASK: u16 = 3 << 14;
const RUN_START_MASK: u16 = (1 << 14) - 1;

// Reuse the actual subpixel vehicle stamps to mask a hidden courier.
// This buffer covers only the courier's columns in the current band.
#[derive(Default)]
pub(super) struct TrafficMask {
    pixels: Vec<u32>,
    left: usize,
    width: usize,
}

impl TrafficMask {
    pub fn clear(&mut self, left: u16, right: u16, height: usize) {
        self.left = left as usize;
        self.width = (right - left) as usize;
        self.pixels.clear();
        self.pixels.resize(self.width * height, 0);
    }

    pub fn add(&mut self, image: &Figure, mut prep: PreparedStamp, y: usize, height: usize) {
        prep.x0 -= self.left as i32;
        prep.x1 -= self.left as i32;
        draw_band(&mut self.pixels, self.width, y, height, image, &prep);
    }

    pub fn alpha(&self, x: usize, y: usize) -> u32 {
        self.pixels[y * self.width + (x - self.left)] >> 24
    }
}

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
fn blend_edges(prep: &PreparedStamp, row0: &[u32], row1: &[u32], dst: &mut [u32]) {
    let fx = u64::from(prep.fx);
    let fy = u64::from(prep.fy);
    for (k, pixel) in dst.iter_mut().enumerate() {
        let a = row0[k];
        let b = row0[k + 1];
        let c = row1[k];
        let d = row1[k + 1];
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

pub(super) fn prepare(image: &Figure, offset: Point) -> PreparedStamp {
    // Round the destination up so that each corresponding source coordinate
    // is the top-left tap of its 2×2 neighbourhood, even at negative offsets.
    let x = offset.0.ceil();
    let y = offset.1.ceil();
    let x0 = x as i32 + image.u0 as i32;
    let y0 = y as i32 + image.v0 as i32;
    PreparedStamp {
        x0,
        x1: x0 + image.u_len as i32,
        y0,
        y1: y0 + image.v_len as i32,
        fx: ((x - offset.0) * 256.).round() as u16,
        fy: ((y - offset.1) * 256.).round() as u16,
    }
}

pub(super) fn draw(screen: &mut Pixmap, image: &Figure, prep: &PreparedStamp) {
    let w = screen.width() as usize;
    let h = screen.height() as usize;
    let pixels: &mut [u32] = bytemuck::cast_slice_mut(screen.data_mut());
    draw_band(pixels, w, 0, h, image, prep);
}

pub(super) fn draw_band(
    dst: &mut [u32],
    width: usize,
    y_offset: usize,
    band_height: usize,
    image: &Figure,
    prep: &PreparedStamp,
) {
    let top = y_offset as i32;
    let bottom = (y_offset + band_height) as i32;
    for y in top.max(prep.y0)..bottom.min(prep.y1) {
        let v = (y - prep.y0) as usize;
        let at = (y - top) as usize * width;
        let start = image.row_offsets[v] as usize;
        let end = image.row_offsets[v + 1] as usize;
        for run in &image.runs[start..end] {
            let u = run.kind_start & RUN_START_MASK;
            let x = prep.x0 + i32::from(u);
            let left = x.max(0);
            let right = (prep.x0 + i32::from(run.end)).min(width as i32);
            if left >= right {
                continue;
            }
            let pixels = &mut dst[at + left as usize..at + right as usize];
            match run.kind_start & RUN_KIND_MASK {
                RUN_SOLID => pixels.fill(run.payload),
                RUN_ALPHA => blend_run(pixels, run.payload),
                _ => {
                    let stride = (run.end - u) as usize + 1;
                    let off = run.payload as usize;
                    let (a, b) = image.edge_pixels[off..off + 2 * stride].split_at(stride);
                    let skip = (left - x) as usize;
                    blend_edges(prep, &a[skip..], &b[skip..], pixels);
                }
            }
        }
    }
}
