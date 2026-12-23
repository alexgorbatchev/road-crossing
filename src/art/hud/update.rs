//! The update button and its card.
use super::*;
use crate::update::Updates;

const CAP: f64 = 10.2;
const LEADING: f64 = 18.;
/// Space above and below the text together, in lines.
const MARGIN: f64 = 1.3;

struct Line {
    text: String,
    bullet: bool,
    indent: bool,
}

/// Fill lines up to `width`, measured at the given cap height.
fn wrap(text: &str, width: f64) -> Vec<Line> {
    let mut lines = vec![];
    for paragraph in text.lines().map(str::trim).filter(|p| !p.is_empty()) {
        let item = paragraph.strip_prefix("- ");
        let indent = item.is_some();
        let room = if indent { width - 12. } else { width };
        let mut line = String::new();
        let mut bullet = indent;
        for word in item.unwrap_or(paragraph).split_whitespace() {
            let longer = format!("{line} {word}");
            if !line.is_empty() && Canvas::measure(CAP, &longer) > room {
                let text = std::mem::replace(&mut line, word.into());
                lines.push(Line {
                    text,
                    bullet: std::mem::take(&mut bullet),
                    indent,
                });
            } else {
                line = longer.trim_start().into();
            }
        }
        lines.push(Line {
            text: line,
            bullet,
            indent,
        });
    }
    lines
}

impl Canvas<'_> {
    pub(in crate::art) fn update_hud(&mut self, updates: &Updates, l: Layout) {
        if updates.is_open() {
            self.update_card(updates, l);
            return;
        }
        let Rect(x, y, w, h) = self.logical(l.update());
        let h = h.min(41.);
        self.panel(Rect(x, y, w, h), 11., MINT);
        let mid = y + h * 0.5;
        let arrow = x + 18.;
        self.line(&[(arrow, mid - 7.), (arrow, mid + 3.)], 2.4, INK);
        let head = [(arrow - 4.5, mid - 1.), (arrow, mid + 3.5)];
        self.line(&[head[0], head[1], (arrow + 4.5, mid - 1.)], 2.4, INK);
        self.line(&[(arrow - 6., mid + 8.), (arrow + 6., mid + 8.)], 2.4, INK);
        let left = x + 30.;
        self.label(
            left + (x + w - 11. - left) * 0.5,
            mid,
            12.,
            w - 41.,
            "UPDATE",
            INK,
        );
    }

    fn update_card(&mut self, updates: &Updates, l: Layout) {
        let card = updates.card();
        self.dim(0., self.height, 135);
        let unit = self.scale * l.menu_scale();
        let header = self.logical(l.menu_header());
        let width = header.2 - 48. * unit;
        let m = self.height * 0.5;
        // Text fills the space between the heading and the first control.
        let floor = match (card.accept, card.leave) {
            (Some(_), _) => m + 37. * unit,
            (None, Some(_)) => m + 96. * unit,
            (None, None) => m + 166. * unit,
        };
        let natural = floor - (header.1 + header.3);
        let ceiling = header.1 - (l.top + 12.) * self.scale;
        let mut lines = wrap(&card.text, width / unit);
        let fits = ((natural + ceiling.max(0.)) / unit / LEADING - MARGIN).max(1.) as usize;
        if lines.len() > fits {
            lines.truncate(fits);
            if let Some(last) = lines.last_mut() {
                last.text.push_str("...");
            }
        }
        let tall = (lines.len() as f64 + MARGIN) * LEADING;
        let extra = (tall - natural / unit).max(0.);
        self.tall_card(l, &card.title, false, extra);
        let top = header.1 + header.3 - extra * unit;
        let below = if card.progress.is_some() { 38. } else { 0. };
        let first =
            (top + floor) * 0.5 + (below - (lines.len() as f64 - 1.) * LEADING) * 0.5 * unit;
        let notes = lines.iter().any(|line| line.indent);
        for (i, line) in lines.iter().enumerate() {
            let y = first + i as f64 * LEADING * unit;
            let length = (Self::measure(CAP, &line.text) * unit).min(width);
            let mut x = 180.;
            if notes {
                let left = header.0 + (24. + if line.indent { 12. } else { 0. }) * unit;
                if line.bullet {
                    self.circle(left - 8. * unit, y, 2.2 * unit, 0xd88831, 255);
                }
                x = left + length * 0.5;
            }
            self.label(x, y, CAP * unit, length, &line.text, INK);
        }
        if let Some((done, size)) = card.progress {
            let share = (done as f64 / size.max(1) as f64).min(1.);
            // The text goes under the bar.
            let y = first - 30. * unit;
            let megabytes = |n: u64| n as f64 / 1e6;
            let text = format!("{:.1} of {:.1} MB", megabytes(done), megabytes(size));
            self.label(180., y - 16. * unit, 13. * unit, width, &text, INK);
            let bar = Rect(180. - width * 0.5, y + 8. * unit, width, 10. * unit);
            self.rounded(bar, 5. * unit, 0xd9cfb8, 255);
            let fill = Rect(bar.0, bar.1, (bar.2 * share).max(bar.3), bar.3);
            self.rounded(fill, 5. * unit, GOLD, 255);
        }
        if let Some(label) = card.accept {
            self.button(l, 1, label, GOLD, Symbol::Play);
        }
        if let Some(label) = card.leave {
            self.button(l, 2, label, INK, Symbol::Back);
        }
    }
}
