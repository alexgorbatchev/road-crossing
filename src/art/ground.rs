//! Leaf, plank and lane paint produce thousands of small convex faces. The
//! general path renderer allocates and sorts edges for each. Walk their two
//! boundaries directly, filling the shared interior with a single slice fill.
use super::*;

fn blend(background: Color, foreground: Color, amount: u32) -> Color {
    let part = |mask: u32| {
        (((background & mask) * (256 - amount) + (foreground & mask) * amount) >> 8) & mask
    };
    0xff000000 | part(0xff00ff) | part(0xff00)
}

#[derive(Clone, Copy)]
struct Edge {
    first: f32,
    last: f32,
    x: f32,
    slope: f32,
}
impl Edge {
    fn new(mut a: Point, mut b: Point, ratio: f64) -> Self {
        if b.1 < a.1 {
            std::mem::swap(&mut a, &mut b)
        }
        Self {
            first: (a.1 * ratio) as f32,
            last: (b.1 * ratio) as f32,
            x: (a.0 * ratio) as f32,
            slope: ((b.0 - a.0) / (b.1 - a.1)) as f32,
        }
    }
}
impl Canvas<'_> {
    pub(super) fn polygon(&mut self, points: &[Point], color: Color, alpha: u8) {
        debug_assert!(points.len() <= 8);
        let mut edges = [Edge {
            first: 0.,
            last: 0.,
            x: 0.,
            slope: 0.,
        }; 8];
        let mut first = self.surface.height() as f32;
        let mut last = 0f32;
        for (i, &a) in points.iter().enumerate() {
            let edge = Edge::new(a, points[(i + 1) % points.len()], self.ratio);
            first = first.min(edge.first);
            last = last.max(edge.last);
            edges[i] = edge;
        }
        let width = self.surface.width() as usize;
        let height = self.surface.height() as usize;
        let pixels: &mut [u32] = bytemuck::cast_slice_mut(self.surface.data_mut());
        let amount = if alpha == 255 { 256 } else { alpha as u32 };
        for y in (first as usize)..(last.ceil() as usize).min(height) {
            let mut lo = [f32::INFINITY; 4];
            let mut hi = [f32::NEG_INFINITY; 4];
            let top = y as f32 + 0.125;
            for e in &edges[..points.len()] {
                if e.first > top + 0.75 || e.last <= top {
                    continue;
                }
                for sample in 0..4 {
                    let v = top + sample as f32 * 0.25;
                    if v >= e.first && v < e.last {
                        let x = e.x + (v - e.first) * e.slope;
                        lo[sample] = lo[sample].min(x);
                        hi[sample] = hi[sample].max(x);
                    }
                }
            }
            let l = lo.into_iter().fold(f32::INFINITY, f32::min) as usize;
            let r = (hi.into_iter().fold(f32::NEG_INFINITY, f32::max).ceil() as usize).min(width);
            if l >= r {
                continue;
            }
            let begin = (lo.into_iter().fold(0., f32::max).ceil() as usize).clamp(l, r);
            let end = (hi.into_iter().fold(f32::INFINITY, f32::min) as usize).clamp(begin, r);
            let scan = &mut pixels[y * width..(y + 1) * width];
            if amount == 256 {
                scan[begin..end].fill(0xff000000 | color)
            } else {
                for bg in &mut scan[begin..end] {
                    *bg = blend(*bg, color, amount)
                }
            }
            for x in (l..begin).chain(end..r) {
                let mut cover = 0.;
                for sample in 0..4 {
                    cover += (hi[sample].min(x as f32 + 1.) - lo[sample].max(x as f32)).max(0.);
                }
                scan[x] = blend(scan[x], color, (cover * amount as f32 * 0.25 + 0.5) as u32)
            }
        }
    }
}
