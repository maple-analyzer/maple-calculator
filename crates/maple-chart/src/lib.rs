//! SVG figures for the calculators, written as text: the plot area and its data frame, round
//! ticks, the grid and axes, a heading, labels, lines, dots, curves and a legend. A calculator's own
//! `chart` module decides what is drawn and with which words; this crate only places it.
//!
//! Colours are CSS colour strings, so a figure shown only inside the page can take the page's
//! own variables (`css("blue")` is `var(--blue)`, from `theme/mocha.css`) and one saved to a
//! file can take hex values. Floats are fine here: nothing is compared, only drawn.
//!
//! There is no font to measure text with (a saved file is drawn with the reader's fonts), so
//! nothing is laid out by a text's width: the legend has no box, its numbers sit flush in a
//! column of fixed width, its other texts are anchored at the corner it sits in, and text over
//! lines gets an outline in the background colour. The one estimate (`text_width`) only
//! decides whether a long heading is set smaller.

use std::fmt::Write as _;

/// Fonts tried in order (Hangul needs a CJK font).
pub const FONTS: &str =
    "'Pretendard Variable', Pretendard, 'Noto Sans CJK KR', 'NanumGothic', 'Malgun Gothic', 'AppleGothic', sans-serif";
pub const FONT_SIZE: f64 = 13.0;

/// The page's colour variable `name`, as CSS writes it.
pub fn css(name: &str) -> String {
    format!("var(--{name})")
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The drawing's size and the plot area inside it, in SVG user units.
#[derive(Debug, Clone, Copy)]
pub struct Plot {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The data ranges the plot area spans.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub plot: Plot,
    pub x: (f64, f64),
    pub y: (f64, f64),
}

impl Frame {
    pub fn px(&self, x: f64) -> f64 {
        let p = self.plot;
        p.left + (x - self.x.0) / (self.x.1 - self.x.0) * (p.right - p.left)
    }

    pub fn py(&self, y: f64) -> f64 {
        let p = self.plot;
        p.bottom - (y - self.y.0) / (self.y.1 - self.y.0) * (p.bottom - p.top)
    }
}

/// Round ticks from `low` to `high`, about seven of them, never closer than `min_step`: the
/// step, and each tick's value.
pub fn round_ticks(low: f64, high: f64, min_step: f64) -> (f64, Vec<f64>) {
    let rough = ((high - low) / 7.0).max(min_step);
    let magnitude = 10f64.powi(rough.log10().floor() as i32);
    let step = [1.0, 2.0, 5.0, 10.0].map(|factor| factor * magnitude).into_iter().find(|step| *step >= rough);
    let step = step.unwrap_or(10.0 * magnitude);
    let (first, last) = ((low / step).ceil() as i64, (high / step).floor() as i64);
    (step, (first..=last).map(|k| k as f64 * step).collect())
}

/// The colours of what every figure has: the background, the grid, the axes, the tick labels
/// and the axis titles.
#[derive(Debug, Clone)]
pub struct Palette {
    pub background: String,
    pub grid: String,
    pub axis: String,
    pub ticks: String,
    pub titles: String,
}

impl Palette {
    /// The page's own Catppuccin Mocha variables.
    pub fn page() -> Palette {
        Palette {
            background: css("base"),
            grid: css("surface0"),
            axis: css("surface2"),
            ticks: css("subtext0"),
            titles: css("subtext1"),
        }
    }
}

/// Roughly how wide `text` is drawn: Hangul a full square, the rest about half of one.
fn text_width(text: &str, size: f64) -> f64 {
    text.chars().map(|ch| if ch.is_ascii() { if ch == ' ' { 0.3 } else { 0.56 } } else { 1.0 }).sum::<f64>() * size
}

/// What the axes say: their titles, and the ticks as (value, label); a tick with an empty
/// label gets its grid line only.
pub struct Axes<'a> {
    pub x_title: &'a str,
    pub y_title: &'a str,
    pub x_ticks: Vec<(f64, String)>,
    pub y_ticks: Vec<(f64, String)>,
}

/// One entry of a legend: a sample of its line's colour, an optional number, then its text.
pub struct Entry {
    pub colour: String,
    pub number: Option<String>,
    pub text: String,
}

/// The corner of the plot area a legend sits in: where the lines of its figure are not.
#[derive(Debug, Clone, Copy)]
pub enum Corner {
    TopLeft,
    BottomRight,
}

/// A figure being written.
pub struct Svg {
    text: String,
    frame: Frame,
    palette: Palette,
    /// The id of the plot area's clip path; a page with several figures gives each its own.
    clip: String,
}

impl Svg {
    /// The opening tag, the background, the grid with its tick labels, and the axes with
    /// their titles. `title` is what a screen reader names the figure; it is not drawn.
    pub fn new(frame: Frame, palette: Palette, id: &str, title: &str, axes: &Axes) -> Svg {
        let p = frame.plot;
        let mut text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" role="img" font-family="{FONTS}" font-size="{FONT_SIZE}">"#,
            p.width, p.height
        );
        text.push('\n');
        let _ = writeln!(text, "<title>{}</title>", escape(title));
        let _ = writeln!(
            text,
            r#"<clipPath id="{id}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#,
            p.left,
            p.top,
            p.right - p.left,
            p.bottom - p.top
        );
        let _ =
            writeln!(text, r#"<rect width="{}" height="{}" style="fill:{}"/>"#, p.width, p.height, palette.background);
        let mut svg = Svg { text, frame, palette, clip: id.to_string() };
        let (grid, ticks) = (svg.palette.grid.clone(), svg.palette.ticks.clone());
        for (at, label) in &axes.x_ticks {
            let x = frame.px(*at);
            svg.line((x, p.top), (x, p.bottom), &grid, "none", 1.0);
            if !label.is_empty() {
                svg.label(label, (x, p.bottom + 18.0), "middle", &ticks, false);
            }
        }
        for (at, label) in &axes.y_ticks {
            let y = frame.py(*at);
            svg.line((p.left, y), (p.right, y), &grid, "none", 1.0);
            if !label.is_empty() {
                svg.label(label, (p.left - 8.0, y + 4.5), "end", &ticks, false);
            }
        }
        let axis = svg.palette.axis.clone();
        svg.line((p.left, p.top), (p.left, p.bottom), &axis, "none", 1.0);
        svg.line((p.left, p.bottom), (p.right, p.bottom), &axis, "none", 1.0);
        let titles = svg.palette.titles.clone();
        svg.label(axes.x_title, ((p.left + p.right) / 2.0, p.height - 12.0), "middle", &titles, false);
        let _ = writeln!(
            svg.text,
            r#"<text transform="translate(20 {:.1}) rotate(-90)" text-anchor="middle" style="fill:{titles}">{}</text>"#,
            (p.top + p.bottom) / 2.0,
            escape(axes.y_title)
        );
        svg
    }

    /// A line of text centred above the plot area, 16 units over its top (leave room for it
    /// with `Plot::top`), set smaller when it is too long to fit the drawing's width.
    pub fn heading(&mut self, text: &str, fill: &str) {
        let Plot { width, top, .. } = self.frame.plot;
        let size = FONT_SIZE.min(FONT_SIZE * (width - 32.0) / text_width(text, FONT_SIZE));
        let _ = writeln!(
            self.text,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="{size:.1}" style="fill:{fill}">{}</text>"#,
            width / 2.0,
            top - 16.0,
            escape(text)
        );
    }

    /// `halo` outlines the text in the background colour, so it reads over lines under it.
    pub fn label(&mut self, text: &str, (x, y): (f64, f64), anchor: &str, fill: &str, halo: bool) {
        let halo = if halo {
            format!(";stroke:{};stroke-width:4px;stroke-linejoin:round;paint-order:stroke", self.palette.background)
        } else {
            String::new()
        };
        let _ = writeln!(
            self.text,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" style="fill:{fill}{halo}">{}</text>"#,
            escape(text)
        );
    }

    /// A straight line in drawing units; `dashes` is the SVG dash pattern ("none" for solid).
    pub fn line(&mut self, from: (f64, f64), to: (f64, f64), stroke: &str, dashes: &str, width: f64) {
        let _ = writeln!(
            self.text,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" style="stroke:{stroke};stroke-width:{width}px;stroke-dasharray:{dashes}"/>"#,
            from.0, from.1, to.0, to.1
        );
    }

    pub fn dot(&mut self, (x, y): (f64, f64), fill: &str) {
        let _ = writeln!(self.text, r#"<circle cx="{x:.1}" cy="{y:.1}" r="4" style="fill:{fill}"/>"#);
    }

    /// A line through data points; what leaves the plot area is cut off.
    pub fn curve(&mut self, points: impl IntoIterator<Item = (f64, f64)>, stroke: &str) {
        let mut data = String::new();
        for (x, y) in points {
            let command = if data.is_empty() { 'M' } else { 'L' };
            let _ = write!(data, "{command}{:.1} {:.1}", self.frame.px(x), self.frame.py(y));
        }
        let _ = writeln!(
            self.text,
            r#"<path d="{data}" clip-path="url(#{})" style="fill:none;stroke:{stroke};stroke-width:2px;stroke-linejoin:round"/>"#,
            self.clip
        );
    }

    /// A legend in `corner`: an optional title, then per entry a colour sample, its number and
    /// its text. The numbers share a column of fixed width and are set flush against its far
    /// side, so they line up; every other text is anchored at the corner's side.
    pub fn legend(&mut self, corner: Corner, title: Option<&str>, entries: &[Entry], fill: &str) {
        const ROW: f64 = 20.0;
        const SAMPLE: f64 = 26.0;
        const GAP: f64 = 8.0;
        /// Wide enough for a number of five digits ("10,000").
        const NUMBERS: f64 = 46.0;
        let p = self.frame.plot;
        let rows = entries.len() + usize::from(title.is_some());
        // `edge` is the side the legend lines up on, `toward` the direction it grows in from there
        let (edge, toward, outer, inner, first) = match corner {
            Corner::TopLeft => (p.left + 14.0, 1.0, "start", "end", p.top + 22.0),
            Corner::BottomRight => (p.right - 14.0, -1.0, "end", "start", p.bottom - 14.0 - (rows as f64 - 1.0) * ROW),
        };
        let numbers = if entries.iter().any(|entry| entry.number.is_some()) { NUMBERS + GAP } else { 0.0 };
        let mut baseline = first;
        if let Some(title) = title {
            self.label(title, (edge, baseline), outer, fill, true);
            baseline += ROW;
        }
        for entry in entries {
            let middle = baseline - 4.5;
            self.line((edge, middle), (edge + toward * SAMPLE, middle), &entry.colour, "none", 2.0);
            let after_sample = edge + toward * (SAMPLE + GAP);
            if let Some(number) = &entry.number {
                self.label(number, (after_sample + toward * NUMBERS, baseline), inner, fill, true);
            }
            self.label(&entry.text, (after_sample + toward * numbers, baseline), outer, fill, true);
            baseline += ROW;
        }
    }

    pub fn finish(mut self) -> String {
        self.text.push_str("</svg>\n");
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round() {
        assert_eq!(round_ticks(0.0, 1000.0, 1.0), (200.0, vec![0.0, 200.0, 400.0, 600.0, 800.0, 1000.0]));
        assert_eq!(round_ticks(0.0, 3.0, 1.0).0, 1.0);
        assert_eq!(round_ticks(0.0, 4_000_000.0, 1.0).0, 1_000_000.0);
    }

    #[test]
    fn frame_maps_corners() {
        let plot = Plot { width: 100.0, height: 100.0, left: 10.0, right: 90.0, top: 10.0, bottom: 90.0 };
        let frame = Frame { plot, x: (0.0, 4.0), y: (0.0, 1.0) };
        assert_eq!((frame.px(0.0), frame.px(4.0)), (10.0, 90.0));
        assert_eq!((frame.py(0.0), frame.py(1.0)), (90.0, 10.0));
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(escape("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }
}
