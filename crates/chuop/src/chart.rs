//! The figures of a report, drawn as SVG text (docs/tui.md § Figures). The website shows the
//! text as it is and the TUI saves it to a file, so both show the same figure.
//!
//! Every word comes from `view` and every number's text from `format`; this module only
//! places and colours them. Floats are fine here: nothing is compared, only drawn.

use std::fmt::Write as _;

use crate::format;
use crate::report::{Line, Report};
use crate::view;

/// Catppuccin Mocha. Every colour in a figure comes from here.
mod mocha {
    pub const RED: &str = "#f38ba8";
    pub const PEACH: &str = "#fab387";
    pub const YELLOW: &str = "#f9e2af";
    pub const GREEN: &str = "#a6e3a1";
    pub const TEAL: &str = "#94e2d5";
    pub const BLUE: &str = "#89b4fa";
    pub const MAUVE: &str = "#cba6f7";
    pub const PINK: &str = "#f5c2e7";
    pub const TEXT: &str = "#cdd6f4";
    pub const SUBTEXT1: &str = "#bac2de";
    pub const SUBTEXT0: &str = "#a6adc8";
    pub const OVERLAY0: &str = "#6c7086";
    pub const SURFACE2: &str = "#585b70";
    pub const SURFACE0: &str = "#313244";
    pub const BASE: &str = "#1e1e2e";
}

/// Line colour per source key (user decision 2026-12-08), so a source keeps its colour when
/// another one is not drawn.
const SOURCE_COLOURS: [(&str, &str); 3] = [("burning", mocha::RED), ("black", mocha::BLUE), ("abyss", mocha::GREEN)];
/// For a source without an entry above, by its position among the lines.
const OTHER_COLOURS: [&str; 5] = [mocha::PEACH, mocha::MAUVE, mocha::TEAL, mocha::YELLOW, mocha::PINK];

/// Fonts tried in order (Hangul needs a CJK font); a saved file is drawn by whatever opens it.
const FONTS: &str = "'Noto Sans CJK KR', 'NanumGothic', 'Malgun Gothic', 'AppleGothic', sans-serif";
const FONT_SIZE: f64 = 13.0;

// The drawing, in SVG user units.
const WIDTH: f64 = 800.0;
/// Room under the plot area for the tick labels and the axis label.
const BELOW: f64 = 52.0;
const TOP: f64 = 40.0;

/// Curve figure: targets every source reaches in fewer uses than this are left off the x
/// axis. The curve is flat there on a linear scale and nobody plans around so few uses.
const MIN_USES_DRAWN: f64 = 100.0;
/// Room past the last data point, as a share of the axis.
const MARGIN: f64 = 0.05;
const CURVE_HEIGHT: f64 = 480.0;
const CURVE_LEFT: f64 = 72.0;

/// Uses figure: the chances of being done whose uses are drawn, and how solid each one's part
/// of the bar is.
const MARKS: [(f64, f64); 3] = [(0.5, 1.0), (0.9, 0.6), (0.99, 0.3)];
/// Uses figure: the height one line takes (its text, then its bar) and the bar's own.
const ROW: f64 = 58.0;
const BAR: f64 = 16.0;

/// One figure. `name` is what a saved file is called, without its extension.
pub struct Chart {
    pub name: &'static str,
    pub title: String,
    pub svg: String,
}

/// The figures this report has: none when no weight is set and nothing is within the cutoff.
pub fn charts(report: &Report) -> Vec<Chart> {
    let curve = curve(report).map(|svg| Chart { name: "curve", title: view::CURVE_TITLE.to_string(), svg });
    let uses = uses(report).map(|svg| Chart { name: "uses", title: view::USES_TITLE.to_string(), svg });
    curve.into_iter().chain(uses).collect()
}

fn colour(line: &Line, index: usize) -> &'static str {
    let key = line.entry.source.key;
    SOURCE_COLOURS
        .iter()
        .find(|(source, _)| *source == key)
        .map_or(OTHER_COLOURS[index % OTHER_COLOURS.len()], |(_, colour)| colour)
}

struct Tick {
    at: f64,
    label: String,
    colour: &'static str,
}

/// Round ticks from `low` to `high`, about seven of them, never closer than `min_step`.
fn ticks(low: f64, high: f64, min_step: f64) -> Vec<Tick> {
    let rough = ((high - low) / 7.0).max(min_step);
    let magnitude = 10f64.powi(rough.log10().floor() as i32);
    let step = [1.0, 2.0, 5.0, 10.0].map(|factor| factor * magnitude).into_iter().find(|step| *step >= rough);
    let step = step.unwrap_or(10.0 * magnitude);
    let first = (low / step).ceil() as i64;
    let last = (high / step).floor() as i64;
    (first..=last)
        .map(|index| index as f64 * step)
        .map(|at| Tick { at, label: format::tick(at, step), colour: mocha::SUBTEXT0 })
        .collect()
}

/// The plot area (in user units, `top` is always `TOP`) and the data ranges it spans.
struct Frame {
    left: f64,
    bottom: f64,
    x: (f64, f64),
    y: (f64, f64),
}

impl Frame {
    const RIGHT: f64 = WIDTH - 24.0;

    fn px(&self, x: f64) -> f64 {
        self.left + (x - self.x.0) / (self.x.1 - self.x.0) * (Self::RIGHT - self.left)
    }

    fn py(&self, y: f64) -> f64 {
        self.bottom - (y - self.y.0) / (self.y.1 - self.y.0) * (self.bottom - TOP)
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Roughly how wide `text` is drawn. There is no font to measure with (a saved file is drawn
/// with the reader's fonts), so nothing is laid out by this; it only decides whether a long
/// title is set smaller. Hangul is a full square, the rest about half of one.
fn text_width(text: &str, size: f64) -> f64 {
    text.chars().map(|ch| if ch.is_ascii() { if ch == ' ' { 0.3 } else { 0.56 } } else { 1.0 }).sum::<f64>() * size
}

struct Label<'a> {
    text: &'a str,
    x: f64,
    y: f64,
    anchor: &'a str,
    colour: &'a str,
    size: f64,
}

impl<'a> Label<'a> {
    fn new(text: &'a str, x: f64, y: f64, anchor: &'a str, colour: &'a str) -> Self {
        Self { text, x, y, anchor, colour, size: FONT_SIZE }
    }
}

/// `halo` outlines the text in the background colour, so it reads over lines drawn under it.
fn label(svg: &mut String, label: Label, halo: bool) {
    let Label { text, x, y, anchor, colour, size } = label;
    let halo = if halo {
        format!(r#" stroke="{}" stroke-width="4" stroke-linejoin="round" paint-order="stroke""#, mocha::BASE)
    } else {
        String::new()
    };
    let _ = writeln!(
        svg,
        r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" fill="{colour}" font-size="{size:.1}"{halo}>{}</text>"#,
        escape(text)
    );
}

fn dot(svg: &mut String, x: f64, y: f64, colour: &str) {
    let _ = writeln!(svg, r#"<circle cx="{x:.1}" cy="{y:.1}" r="3.5" fill="{colour}"/>"#);
}

fn path(svg: &mut String, data: &str, colour: &str) {
    let _ =
        writeln!(svg, r#"<path d="{data}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round"/>"#);
}

/// A straight line; `dashes` is the SVG dash pattern and `width` the stroke's.
fn line(svg: &mut String, from: (f64, f64), to: (f64, f64), colour: &str, dashes: &str, width: f64) {
    let _ = writeln!(
        svg,
        r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{colour}" stroke-width="{width}" stroke-dasharray="{dashes}"/>"#,
        from.0, from.1, to.0, to.1
    );
}

struct Axes<'a> {
    title: &'a str,
    x_label: &'a str,
    /// Empty for a figure without a y axis.
    y_label: &'a str,
    x_ticks: Vec<Tick>,
    y_ticks: Vec<Tick>,
}

/// The opening tag, the background, the title, the grid with its tick labels and the axes.
fn begin(frame: &Frame, axes: &Axes) -> String {
    let (left, right, bottom) = (frame.left, Frame::RIGHT, frame.bottom);
    let height = bottom + BELOW;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {height}" role="img" font-family="{FONTS}" font-size="{FONT_SIZE}">"#
    );
    svg.push('\n');
    let _ = writeln!(svg, "<title>{}</title>", escape(axes.title));
    let _ = writeln!(svg, r#"<rect width="{WIDTH}" height="{height}" fill="{}"/>"#, mocha::BASE);
    // A long goal is set smaller so that it still fits.
    let size = FONT_SIZE.min(FONT_SIZE * (WIDTH - 32.0) / text_width(axes.title, FONT_SIZE));
    let title = Label { size, ..Label::new(axes.title, WIDTH / 2.0, 24.0, "middle", mocha::TEXT) };
    label(&mut svg, title, false);
    for tick in &axes.x_ticks {
        let x = frame.px(tick.at);
        line(&mut svg, (x, TOP), (x, bottom), mocha::SURFACE0, "none", 1.0);
        label(&mut svg, Label::new(&tick.label, x, bottom + 18.0, "middle", tick.colour), false);
    }
    for tick in &axes.y_ticks {
        let y = frame.py(tick.at);
        line(&mut svg, (left, y), (right, y), mocha::SURFACE0, "none", 1.0);
        label(&mut svg, Label::new(&tick.label, left - 8.0, y + 4.5, "end", tick.colour), false);
    }
    line(&mut svg, (left, TOP), (left, bottom), mocha::SURFACE2, "none", 1.0);
    line(&mut svg, (left, bottom), (right, bottom), mocha::SURFACE2, "none", 1.0);
    let x_label = Label::new(axes.x_label, (left + right) / 2.0, height - 12.0, "middle", mocha::SUBTEXT1);
    label(&mut svg, x_label, false);
    if !axes.y_label.is_empty() {
        let _ = writeln!(
            svg,
            r#"<text transform="translate(18 {:.1}) rotate(-90)" text-anchor="middle" fill="{}">{}</text>"#,
            (TOP + bottom) / 2.0,
            mocha::SUBTEXT1,
            escape(axes.y_label)
        );
    }
    svg
}

/// The legend, at the top left of the plot area where the curves are lowest: an optional
/// title, then a colour sample and a label per line. It has no box, so no text is measured.
fn legend(svg: &mut String, frame: &Frame, title: Option<&str>, entries: &[(&str, String)]) {
    const ROW: f64 = 20.0;
    const SAMPLE: f64 = 26.0;
    let x = frame.left + 14.0;
    let mut baseline = TOP + 22.0;
    if let Some(title) = title {
        label(svg, Label::new(title, x, baseline, "start", mocha::TEXT), true);
        baseline += ROW;
    }
    for (colour, text) in entries {
        let middle = baseline - 4.5;
        line(svg, (x, middle), (x + SAMPLE, middle), colour, "none", 2.0);
        label(svg, Label::new(text, x + SAMPLE + 8.0, baseline, "start", mocha::TEXT), true);
        baseline += ROW;
    }
}

fn end(mut svg: String) -> String {
    svg.push_str("</svg>\n");
    svg
}

/// Expected uses against the target: one staircase per line, the entered target marked.
/// None without weights (every target is then the same goal) or with nothing to draw.
fn curve(report: &Report) -> Option<String> {
    let goal = &report.goal;
    if !goal.has_weights() {
        return None;
    }
    let lines = report.lines();
    // Per line the (score, exact expected uses) points, ascending in both.
    let drawn: Vec<Vec<(f64, f64)>> = lines
        .iter()
        .map(|line| line.points().map(|(score, chance)| (score.as_f64(), 1.0 / chance.probability())).collect())
        .collect();
    let all = || drawn.iter().flatten().copied();
    let highest = all().map(|(score, _)| score).reduce(f64::max)?;
    let most_uses = all().map(|(_, uses)| uses).fold(1.0, f64::max);
    let target = goal.target.as_f64();
    // A target no line reaches is off the axis: stretching the axis to it would flatten the lines.
    let marked = target > 0.0 && target <= highest;

    let busy = all().filter(|(_, uses)| *uses >= MIN_USES_DRAWN).map(|(score, _)| score);
    let lowest = match busy.chain(marked.then_some(target)).reduce(f64::min) {
        Some(lowest) => lowest - 1.0,
        None => all().map(|(score, _)| score).fold(highest, f64::min),
    };
    let right = highest + ((highest - lowest) * MARGIN).max(0.5);
    let bottom = CURVE_HEIGHT - BELOW;
    let frame = Frame { left: CURVE_LEFT, bottom, x: (lowest, right), y: (0.0, most_uses * (1.0 + MARGIN)) };
    let title = view::goal_line(goal);
    let axes = Axes {
        title: &title,
        x_label: view::CURVE_X,
        y_label: view::CURVE_Y,
        x_ticks: ticks(frame.x.0, frame.x.1, 0.001),
        y_ticks: ticks(0.0, frame.y.1, 1.0),
    };
    let mut svg = begin(&frame, &axes);
    if marked {
        let x = frame.px(target);
        line(&mut svg, (x, TOP), (x, bottom), mocha::OVERLAY0, "5 4", 1.0);
    }
    let mut entries = Vec::new();
    for (index, (line, points)) in lines.iter().zip(&drawn).enumerate() {
        let colour = colour(line, index);
        // A target between two attainable scores takes the higher one's uses: the level of a
        // point reaches back to the point before it.
        let mut data = String::new();
        for &(score, uses) in points.iter().filter(|(score, _)| *score >= lowest) {
            let (x, y) = (frame.px(score), frame.py(uses));
            let _ = if data.is_empty() {
                write!(data, "M{CURVE_LEFT:.1} {y:.1}H{x:.1}")
            } else {
                write!(data, "V{y:.1}H{x:.1}")
            };
        }
        if !data.is_empty() {
            path(&mut svg, &data, colour);
        }
        let chance = line.entry.chance(goal.target);
        let at_target = chance.expected_uses().filter(|_| marked && chance.shown());
        if at_target.is_some() {
            dot(&mut svg, frame.px(target), frame.py(1.0 / chance.probability()), colour);
        }
        entries.push((colour, view::legend_label(line, at_target)));
    }
    let legend_title = marked.then(|| view::curve_legend_title(goal.target));
    legend(&mut svg, &frame, legend_title.as_deref(), &entries);
    Some(end(svg))
}

/// One line of the uses figure.
struct Bar<'a> {
    line: &'a Line<'a>,
    colour: &'static str,
    expected: u64,
    /// (chance of being done, the uses that takes), as `MARKS`.
    marks: [(f64, u64); 3],
}

/// How many uses the entered target takes: per line a bar that reaches, in ever lighter
/// parts, the uses that reach it with each chance of `MARKS`, and a tick at the expected
/// uses. The numbers are written above the bar. None when no line is within the cutoff.
fn uses(report: &Report) -> Option<String> {
    let goal = &report.goal;
    let lines = report.lines();
    let drawn: Vec<Bar> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let chance = line.entry.chance(goal.target);
            let expected = chance.expected_uses().filter(|_| chance.shown())?;
            let marks = MARKS.map(|(sure, _)| (sure, chance.uses_to_be(sure)));
            Some(Bar { line, colour: colour(line, index), expected, marks })
        })
        .collect();
    let most = drawn.iter().flat_map(|bar| bar.marks).map(|(_, uses)| uses).max()?;

    let bottom = TOP + drawn.len() as f64 * ROW + 8.0;
    let frame = Frame { left: 24.0, bottom, x: (0.0, most as f64 * (1.0 + MARGIN)), y: (0.0, 1.0) };
    let title = view::goal_line_with_target(goal);
    let axes = Axes {
        title: &title,
        x_label: view::USES_X,
        y_label: "",
        x_ticks: ticks(0.0, frame.x.1, 1.0),
        y_ticks: Vec::new(),
    };
    let mut svg = begin(&frame, &axes);
    for (row, bar) in drawn.iter().enumerate() {
        let top = TOP + row as f64 * ROW + 8.0;
        let text = view::uses_row(bar.line, bar.expected, &bar.marks);
        label(&mut svg, Label::new(&text, frame.left + 6.0, top + 14.0, "start", mocha::TEXT), true);
        let (y, colour) = (top + 24.0, bar.colour);
        let mut from = frame.px(0.0);
        for ((_, uses), (_, opacity)) in bar.marks.into_iter().zip(MARKS) {
            let to = frame.px(uses as f64);
            let _ = writeln!(
                svg,
                r#"<rect x="{from:.1}" y="{y:.1}" width="{:.1}" height="{BAR}" fill="{colour}" fill-opacity="{opacity}"/>"#,
                to - from
            );
            from = to;
        }
        let x = frame.px(bar.expected as f64);
        line(&mut svg, (x, y - 3.0), (x, y + BAR + 3.0), mocha::TEXT, "none", 2.0);
    }
    Some(end(svg))
}
