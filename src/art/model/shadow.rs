//! The articulated model and rigid figures share a separable box blur.
//! A moving model computes the mask once, then each worker blends just
//! the scanlines within its band. Static figures bake it into their stamp.
use super::*;

pub(super) struct ShadowRaster {
    dst_x: i32,
    dst_y: i32,
    width: usize,
    height: usize,
    alphas: Vec<u8>,
    lut: [u32; 256],
}

pub(super) struct ShadowJob {
    dst_x: i32,
    dst_y: i32,
    width: u32,
    height: u32,
    path: Path,
    transform: Transform,
    radius: usize,
    alpha: u32,
}

fn shadow_lut(alpha: u32) -> [u32; 256] {
    let mut lut = [0u32; 256];
    let max_a = (alpha as usize).min(255);
    for (a, slot) in lut.iter_mut().enumerate().take(max_a + 1).skip(1) {
        let color = ((wide(0x112449) * a as u64) >> 8) & CHANNELS;
        *slot = ((a as u32) << 24) | (color | (color >> 24)) as u32;
    }
    lut
}

impl ShadowJob {
    pub(super) fn courier(shadow: Shadow, offset: (i32, i32), ratio: f64) -> Option<Self> {
        let margin = 2. + ratio * 3.;
        let path = shadow.cast.finish()?;
        let bounds = path.bounds();
        let left = (bounds.left() as f64 - margin).floor();
        let top = (bounds.top() as f64 - margin).floor();
        let width = (bounds.width() as f64 + 2. * margin + 1.).ceil() as u32;
        let height = (bounds.height() as f64 + 2. * margin + 1.).ceil() as u32;
        let radius = (ratio * (0.95 + 1.6 * shadow.lift)).round().max(1.) as usize;
        if width as usize <= 2 * radius || height as usize <= 2 * radius {
            return None;
        }
        Some(Self {
            dst_x: offset.0 + left as i32,
            dst_y: offset.1 + top as i32,
            width,
            height,
            radius,
            path,
            transform: Transform::from_translate(-left as f32, -top as f32),
            alpha: 84,
        })
    }

    pub(super) fn fixed(path: Path, width: u32, height: u32, radius: usize, alpha: u32) -> Self {
        Self {
            dst_x: 0,
            dst_y: 0,
            width,
            height,
            path,
            transform: Transform::identity(),
            radius,
            alpha,
        }
    }

    pub(super) fn bounds(&self) -> (i32, i32, i32, i32) {
        let margin = self.radius as i32;
        (
            self.dst_x + margin,
            self.dst_x + self.width as i32 - margin,
            self.dst_y + margin,
            self.dst_y + self.height as i32 - margin,
        )
    }

    pub(super) fn draw(&self, pixels: &mut [u32], width: usize, scratch: &mut Scratch) {
        if let Some(shadow) = self.rasterize(scratch) {
            shadow.draw_band(pixels, width, 0);
            shadow.recycle(scratch);
        }
    }

    pub(super) fn rasterize(&self, scratch: &mut Scratch) -> Option<ShadowRaster> {
        let &Self {
            dst_x,
            dst_y,
            width,
            height,
            ref path,
            transform,
            radius,
            alpha,
        } = self;
        let (w, h) = prepare_shadow_blur(width, height, path, transform, radius, scratch)?;
        let win = 2 * radius + 1;
        let samples = (win * win) as u32;
        let half = samples * 127;
        let denom = samples * 255;
        let out_w = w - 2 * radius;
        let out_h = h - 2 * radius;
        let mut alphas = std::mem::take(&mut scratch.shadow_alphas);
        alphas.clear();
        alphas.resize(out_w * out_h, 0);
        let rows = &scratch.blur_rows[..w * h];
        let col_sums = &mut scratch.col_sums[..w];

        // Use a fixed-point reciprocal for `((sum * alpha + half) / denom) as u8`.
        // For these blur radii the numerator times the denominator fits in 48
        // bits, so rounding the reciprocal up preserves the integer quotient.
        let d64 = u64::from(denom);
        let recip = (1u64 << 48).div_ceil(d64);

        for y in radius..h - radius {
            let out_row = &mut alphas[(y - radius) * out_w..(y - radius + 1) * out_w];
            for (ox, x) in (radius..w - radius).enumerate() {
                let sum = col_sums[x];
                if sum != 0 {
                    let num = u64::from(sum * alpha + half);
                    out_row[ox] = ((num * recip) >> 48) as u8;
                }
            }
            if y + 1 < h - radius {
                let sub = &rows[(y - radius) * w..];
                let add = &rows[(y + radius + 1) * w..];
                for x in radius..w - radius {
                    col_sums[x] = col_sums[x] + add[x] as u32 - sub[x] as u32;
                }
            }
        }
        Some(ShadowRaster {
            dst_x: dst_x + radius as i32,
            dst_y: dst_y + radius as i32,
            width: out_w,
            height: out_h,
            alphas,
            lut: shadow_lut(alpha),
        })
    }
}

impl ShadowRaster {
    pub(super) fn recycle(mut self, scratch: &mut Scratch) {
        if self.alphas.capacity() > scratch.shadow_alphas.capacity() {
            self.alphas.clear();
            scratch.shadow_alphas = self.alphas;
        }
    }

    pub(super) fn draw_band(&self, band_pixels: &mut [u32], width: usize, y_offset: usize) {
        let band_height = band_pixels.len() / width;
        let y_lo = (y_offset as i32).max(self.dst_y);
        let y_hi = ((y_offset + band_height) as i32).min(self.dst_y + self.height as i32);
        let x_lo = 0i32.max(self.dst_x);
        let x_hi = (width as i32).min(self.dst_x + self.width as i32);
        if y_lo < y_hi && x_lo < x_hi {
            for ty in y_lo..y_hi {
                let sy = (ty - self.dst_y) as usize;
                let src_row = &self.alphas[sy * self.width..(sy + 1) * self.width];
                let dst_row = &mut band_pixels[(ty as usize - y_offset) * width..];
                for tx in x_lo..x_hi {
                    let a = src_row[(tx - self.dst_x) as usize] as usize;
                    if a != 0 {
                        let idx = tx as usize;
                        dst_row[idx] = over(dst_row[idx], self.lut[a], true);
                    }
                }
            }
        }
    }
}

fn prepare_shadow_blur(
    width: u32,
    height: u32,
    path: &Path,
    transform: Transform,
    radius: usize,
    scratch: &mut Scratch,
) -> Option<(usize, usize)> {
    let (w, h) = (width as usize, height as usize);
    if w <= 2 * radius || h <= 2 * radius {
        return None;
    }
    let size = w * h;
    let needs_grow = scratch
        .mask
        .as_ref()
        .is_none_or(|m| m.width() < width || m.height() < height);
    if needs_grow {
        let mw = scratch
            .mask
            .as_ref()
            .map_or(width, |m| m.width().max(width));
        let mh = scratch
            .mask
            .as_ref()
            .map_or(height, |m| m.height().max(height));
        scratch.mask = tiny_skia::Mask::new(mw, mh);
    }
    let mask = scratch.mask.as_mut().unwrap();
    let mw = mask.width() as usize;
    {
        let data = mask.data_mut();
        for y in 0..h {
            data[y * mw..y * mw + w].fill(0);
        }
    }
    mask.fill_path(path, FillRule::Winding, true, transform);
    let mask_data = mask.data();

    if scratch.blur_rows.len() < size {
        scratch.blur_rows.resize(size, 0);
    }
    let rows = &mut scratch.blur_rows[..size];
    let win = 2 * radius + 1;
    for y in 0..h {
        let m_row = &mask_data[y * mw..y * mw + w];
        let r_row = &mut rows[y * w..(y + 1) * w];
        let mut acc = 0u16;
        for &v in &m_row[..win] {
            acc += v as u16;
        }
        r_row[radius] = acc;
        for x in (radius + 1)..(w - radius) {
            acc = acc + m_row[x + radius] as u16 - m_row[x - radius - 1] as u16;
            r_row[x] = acc;
        }
    }

    if scratch.col_sums.len() < w {
        scratch.col_sums.resize(w, 0);
    }
    let col_sums = &mut scratch.col_sums[..w];
    col_sums[radius..w - radius].fill(0);
    for row in 0..win {
        let r_row = &rows[row * w..(row + 1) * w];
        for x in radius..w - radius {
            col_sums[x] += r_row[x] as u32;
        }
    }
    Some((w, h))
}
