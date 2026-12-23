//! Extract the game's Latin display glyphs once at a fixed optical weight.
//! Transform outlines directly to the screen, including fractional advances.
use super::*;
use std::sync::LazyLock;
use ttf_parser::{Face, OutlineBuilder, Tag};

struct Outline(PathBuilder);
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}

struct Glyph {
    path: Option<Path>,
    advance: f64,
}
struct Font {
    cap: f64,
    glyphs: [Glyph; 96],
}
static FONT: LazyLock<Font> = LazyLock::new(|| {
    let mut face = Face::parse(include_bytes!("../../assets/fredoka/Fredoka.ttf"), 0).unwrap();
    face.set_variation(Tag::from_bytes(b"wght"), 685.).unwrap();
    let cap = face.capital_height().unwrap() as f64;
    let glyphs = std::array::from_fn(|i| {
        let id = face.glyph_index((i + 32) as u8 as char).unwrap_or_default();
        let mut outline = Outline(PathBuilder::new());
        face.outline_glyph(id, &mut outline);
        Glyph {
            path: outline.0.finish(),
            advance: face.glyph_hor_advance(id).unwrap() as f64,
        }
    });
    Font { cap, glyphs }
});

impl Canvas<'_> {
    /// Width of a line at a given cap height, before any fitting.
    pub(super) fn measure(height: f64, s: &str) -> f64 {
        let spacing = FONT.cap * 0.033;
        let units: f64 = s
            .bytes()
            .map(|b| FONT.glyphs[(b - 32) as usize].advance + spacing)
            .sum();
        (units - spacing) * height / FONT.cap
    }
    /// A label and its value at opposite ends of one line.
    pub(super) fn entry(&mut self, (left, right): Point, y: f64, height: f64, text: [&str; 2]) {
        let [name, value] = text;
        let width = right - left;
        let a = Self::measure(height, name);
        self.label(left + a * 0.5, y, height, width, name, 0x6d6a78);
        let b = Self::measure(height, value).min(width - a - 8.);
        self.label(right - b * 0.5, y, height, b, value, INK);
    }
    pub(super) fn label(&mut self, x: f64, y: f64, height: f64, width: f64, s: &str, color: Color) {
        let glyphs = s.bytes().map(|b| &FONT.glyphs[(b - 32) as usize]);
        let spacing = FONT.cap * 0.033;
        let len = glyphs.clone().map(|g| g.advance + spacing).sum::<f64>() - spacing;
        let scale = (height / FONT.cap).min(width / len) * self.ratio;
        let mut left = x * self.ratio - len * scale * 0.5;
        let baseline = y * self.ratio + FONT.cap * scale * 0.5;
        let paint = Self::paint(color, 255);
        let f = scale as f32;
        if let Some(list) = &mut self.record {
            for g in glyphs {
                if let Some(path) = &g.path {
                    list.push_glyph(path, f, left as f32, baseline as f32, color);
                }
                left += (g.advance + spacing) * scale;
            }
            return;
        }
        for g in glyphs {
            if let Some(path) = &g.path {
                let transform = Transform::from_row(f, 0., 0., -f, left as f32, baseline as f32);
                self.surface
                    .fill_path(path, &paint, FillRule::Winding, transform, None)
            }
            left += (g.advance + spacing) * scale;
        }
    }
}
