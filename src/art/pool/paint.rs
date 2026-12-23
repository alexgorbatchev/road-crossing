//! Full-surface vector operations and the paint loop for a single band.
use super::{DrawCmd, DrawList};
use crate::art::{Asset, Color, Figure, ground, hud::SparseLayer, model::Scratch, over, stamp};
use std::collections::HashMap;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PathSegment, Pixmap, PixmapMut,
    Point as SkPoint, Rect, Stroke, Transform,
};

pub(super) fn round_stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// Split a quadratic at a vertical extremum in screen coordinates, before
/// subtracting the band's origin. Recomputing that parameter after translation
/// can change the coverage of a sample right on a rounded stroke.
fn split_extrema(path: Path) -> Path {
    let mut prev = SkPoint::zero();
    let needs_split = path.segments().any(|part| {
        match part {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) => prev = p,
            PathSegment::QuadTo(control, end) => {
                let turn = control.y < prev.y.min(end.y) || control.y > prev.y.max(end.y);
                prev = end;
                return turn;
            }
            _ => {}
        }
        false
    });
    if !needs_split {
        return path;
    }
    let mut builder = PathBuilder::new();
    for part in path.segments() {
        match part {
            PathSegment::MoveTo(p) => {
                builder.move_to(p.x, p.y);
                prev = p;
            }
            PathSegment::LineTo(p) => {
                builder.line_to(p.x, p.y);
                prev = p;
            }
            PathSegment::QuadTo(control, end) => {
                let t = (prev.y - control.y) / (prev.y - control.y - control.y + end.y);
                if t > 0. && t < 1. {
                    let mix = |a: SkPoint, b: SkPoint| {
                        SkPoint::from_xy(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
                    };
                    let a = mix(prev, control);
                    let b = mix(control, end);
                    let mid = mix(a, b);
                    builder.quad_to(a.x, mid.y, mid.x, mid.y);
                    builder.quad_to(b.x, mid.y, end.x, end.y);
                } else {
                    builder.quad_to(control.x, control.y, end.x, end.y);
                }
                prev = end;
            }
            PathSegment::CubicTo(..) => unreachable!("cubic paths use the full surface"),
            PathSegment::Close => builder.close(),
        }
    }
    builder.finish().unwrap_or(path)
}

#[inline]
fn paint_color(color: Color, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color as u8, (color >> 8) as u8, (color >> 16) as u8, alpha);
    paint
}

pub(super) fn execute_vector_cmd(target: &mut Pixmap, cmd: &DrawCmd) {
    match cmd {
        DrawCmd::FillPath {
            path,
            color,
            alpha,
            scale,
            ..
        } => {
            target.fill_path(
                path,
                &paint_color(*color, *alpha),
                FillRule::Winding,
                Transform::from_scale(*scale, *scale),
                None,
            );
        }
        DrawCmd::FillRect {
            rect, color, alpha, ..
        } => {
            target.fill_rect(
                *rect,
                &paint_color(*color, *alpha),
                Transform::identity(),
                None,
            );
        }
        DrawCmd::StrokeLine {
            path,
            width,
            color,
            scale,
            ..
        } => {
            let stroke = round_stroke(*width);
            target.stroke_path(
                path,
                &paint_color(*color, 255),
                &stroke,
                Transform::from_scale(*scale, *scale),
                None,
            );
        }
        DrawCmd::GlyphPath {
            path,
            scale,
            left,
            baseline,
            color,
            ..
        } => {
            let transform = Transform::from_row(*scale, 0., 0., -*scale, *left, *baseline);
            target.fill_path(
                path,
                &paint_color(*color, 255),
                FillRule::Winding,
                transform,
                None,
            );
        }
        _ => {}
    }
}

pub(super) fn execute_band_batch(
    band_pixels: &mut [u32],
    y_offset: usize,
    batch: &[usize],
    list: &DrawList,
    figures: &HashMap<Asset, Figure>,
    header: Option<&SparseLayer>,
    scratch: &mut Scratch,
) {
    let width = list.width as usize;
    let band_height = band_pixels.len() / width;
    let band_y0 = y_offset as u16;
    let band_y1 = (y_offset + band_height) as u16;

    for &idx in batch {
        match &list.cmds[idx] {
            DrawCmd::Polygon {
                index,
                color,
                alpha,
                bbox,
            } => {
                if bbox.y1 <= band_y0 || bbox.y0 >= band_y1 {
                    continue;
                }
                ground::raster_prepared_polygon_band(
                    band_pixels,
                    width,
                    y_offset,
                    band_height,
                    &list.polygons[*index as usize].poly,
                    *color,
                    *alpha,
                );
            }
            DrawCmd::Stamp { asset, prep, bbox } => {
                if bbox.y1 <= band_y0 || bbox.y0 >= band_y1 {
                    continue;
                }
                if let Some(fig) = figures.get(asset) {
                    stamp::draw_band(band_pixels, width, y_offset, band_height, fig, prep);
                }
            }
            DrawCmd::Dim {
                row_start,
                row_end,
                src,
                ..
            } => {
                let lo = (*row_start).max(band_y0);
                let hi = (*row_end).min(band_y1);
                if lo >= hi {
                    continue;
                }
                let start_idx = (lo - band_y0) as usize * width;
                let end_idx = (hi - band_y0) as usize * width;
                let src_u32 = *src;
                for p in &mut band_pixels[start_idx..end_idx] {
                    *p = over(*p, src_u32, false);
                }
            }
            DrawCmd::Header { bbox } => {
                if bbox.y1 <= band_y0 {
                    continue;
                }
                if let Some(layer) = header {
                    layer.blit_band(band_pixels, width, y_offset, band_height);
                }
            }
            DrawCmd::FillPath {
                path,
                scale,
                color,
                alpha,
                bbox,
                band_local: true,
            } => {
                if bbox.y1 <= band_y0 || bbox.y0 >= band_y1 {
                    continue;
                }
                let bytes: &mut [u8] = bytemuck::cast_slice_mut(band_pixels);
                if let Some(mut pm) = PixmapMut::from_bytes(bytes, width as u32, band_height as u32)
                    && let Some(scaled) = path
                        .clone()
                        .transform(Transform::from_scale(*scale, *scale))
                {
                    let mono = split_extrema(scaled);
                    pm.fill_path(
                        &mono,
                        &paint_color(*color, *alpha),
                        FillRule::Winding,
                        Transform::from_translate(0., -(y_offset as f32)),
                        None,
                    );
                }
            }
            DrawCmd::FillRect {
                rect,
                color,
                alpha,
                bbox,
                band_local: true,
            } => {
                if bbox.y1 <= band_y0 || bbox.y0 >= band_y1 {
                    continue;
                }
                let bytes: &mut [u8] = bytemuck::cast_slice_mut(band_pixels);
                if let Some(mut pm) = PixmapMut::from_bytes(bytes, width as u32, band_height as u32)
                    && let Some(shifted) = Rect::from_xywh(
                        rect.x(),
                        rect.y() - y_offset as f32,
                        rect.width(),
                        rect.height(),
                    )
                {
                    pm.fill_rect(
                        shifted,
                        &paint_color(*color, *alpha),
                        Transform::identity(),
                        None,
                    );
                }
            }
            DrawCmd::Courier {
                index,
                bbox,
                traffic,
            } => {
                if bbox.y1 <= band_y0 || bbox.y0 >= band_y1 {
                    continue;
                }
                if !traffic.is_empty() {
                    let mask = &mut scratch.traffic;
                    mask.clear(bbox.x0, bbox.x1, band_height);
                    for cmd in &list.cmds[traffic.clone()] {
                        if let DrawCmd::Stamp {
                            asset,
                            prep,
                            bbox: vehicle,
                        } = cmd
                            && vehicle.overlaps(*bbox)
                            && let Some(fig) = figures.get(asset)
                        {
                            mask.add(fig, *prep, y_offset, band_height);
                        }
                    }
                }
                list.couriers[*index as usize].draw_band(
                    band_pixels,
                    width,
                    y_offset,
                    scratch,
                    !traffic.is_empty(),
                );
            }
            _ => {}
        }
    }
}
