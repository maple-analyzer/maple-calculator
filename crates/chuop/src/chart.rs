//! The figures of a report, drawn as SVG text (docs/tui.md § Figures). The website shows the
//! text as it is and the TUI saves it to a file, so both show the same figure.
//!
//! Every word comes from `view` and every number's text from `format`; this module only
//! places and colours them. Floats are fine here: nothing is compared, only drawn.

use std::fmt::Write as _;

use crate::format;
use crate::report::{Chance, Line, Report};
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
    pub const SURFACE1: &str = "#45475a";
    pub const SURFACE0: &str = "#313244";
    pub const BASE: &str = "#1e1e2e";
    pub const MANTLE: &str = "#181825";
}

/// Line colour per source key (user decision 2026-12-08), so a source keeps its colour when
/// another one is not drawn.
const SOURCE_COLOURS: [(&str, &str); 3] = [("burning", mocha::RED), ("black", mocha::BLUE), ("abyss", mocha::GREEN)];
/// For a source without an entry above, by its position among the lines.
const OTHER_COLOURS: [&str; 5] = [mocha::PEACH, mocha::MAUVE, mocha::TEAL, mocha::YELLOW, mocha::PINK];

/// Fonts tried in order (Hangul needs a CJK font); a saved file is drawn by whatever opens it.
const FONTS: &str = "'Noto Sans CJK KR', 'NanumGothic', 'Malgun Gothic', 'AppleGothic', sans-serif";
const FONT_SIZE: f64 = 13.0;

// The drawing, in SVG user units; the plot area is the rectangle the axes span.
const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 480.0;
const LEFT: f64 = 72.0;
const RIGHT: f64 = WIDTH - 24.0;
const TOP: f64 = 40.0;
const BOTTOM: f64 = HEIGHT - 52.0;

/// Curve figure: targets every source reaches in fewer uses than this are left off the x
/// axis. The curve is flat there on a linear scale and nobody plans around so few uses.
const MIN_USES_DRAWN: f64 = 100.0;
/// Room past the last data point, as a share of the axis.
const MARGIN: f64 = 0.05;

/// Uses figure: chances of being done that get a guide line, and the uses they take written
/// on each line.
const MARKS: [f64; 2] = [0.9, 0.99];
/// Uses figure: the x axis ends where this source reaches the last mark. 검은 환생의 불꽃 is the
/// flame players plan around (user decision 2026-12-08).
const REFERENCE_SOURCE: &str = "black";
/// Uses figure: a tick closer than this to another one (in chance) would overlap it.
const MIN_TICK_GAP: f64 = 0.035;
/// Uses figure: with more uses than this on the axis a step is narrower than a pixel, so the
/// line is drawn through evenly spaced uses instead of every one.
const MAX_STEPS: u64 = 700;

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

/// The data ranges the plot area spans.
struct Frame {
    x: (f64, f64),
    y: (f64, f64),
}

impl Frame {
    fn px(&self, x: f64) -> f64 {
        LEFT + (x - self.x.0) / (self.x.1 - self.x.0) * (RIGHT - LEFT)
    }

    fn py(&self, y: f64) -> f64 {
        BOTTOM - (y - self.y.0) / (self.y.1 - self.y.0) * (BOTTOM - TOP)
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Roughly how wide `text` is drawn: there is no font to measure with, and a legend box only
/// has to be about right. Hangul is a full square, the rest about half of one.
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

fn label(svg: &mut String, label: Label) {
    let Label { text, x, y, anchor, colour, size } = label;
    let _ = writeln!(
        svg,
        r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" fill="{colour}" font-size="{size:.1}">{}</text>"#,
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

/// A straight guide across the plot area; `dashes` is the SVG dash pattern.
fn guide(svg: &mut String, from: (f64, f64), to: (f64, f64), colour: &str, dashes: &str) {
    let _ = writeln!(
        svg,
        r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{colour}" stroke-dasharray="{dashes}"/>"#,
        from.0, from.1, to.0, to.1
    );
}

struct Axes<'a> {
    title: &'a str,
    x_label: &'a str,
    y_label: &'a str,
    x_ticks: Vec<Tick>,
    y_ticks: Vec<Tick>,
}

/// The opening tag, the background, the title, the grid with its tick labels and the axes.
fn begin(frame: &Frame, axes: &Axes) -> String {
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" font-family="{FONTS}" font-size="{FONT_SIZE}">"#
    );
    svg.push('\n');
    let _ = writeln!(svg, "<title>{}</title>", escape(axes.title));
    let _ = writeln!(svg, r#"<rect width="{WIDTH}" height="{HEIGHT}" fill="{}"/>"#, mocha::BASE);
    // A long goal is set smaller so that it still fits.
    let size = FONT_SIZE.min(FONT_SIZE * (WIDTH - 32.0) / text_width(axes.title, FONT_SIZE));
    label(&mut svg, Label { text: axes.title, x: WIDTH / 2.0, y: 24.0, anchor: "middle", colour: mocha::TEXT, size });
    for tick in &axes.x_ticks {
        let x = frame.px(tick.at);
        guide(&mut svg, (x, TOP), (x, BOTTOM), mocha::SURFACE0, "none");
        let at =
            Label { text: &tick.label, x, y: BOTTOM + 18.0, anchor: "middle", colour: tick.colour, size: FONT_SIZE };
        label(&mut svg, at);
    }
    for tick in &axes.y_ticks {
        let y = frame.py(tick.at);
        guide(&mut svg, (LEFT, y), (RIGHT, y), mocha::SURFACE0, "none");
        let at =
            Label { text: &tick.label, x: LEFT - 8.0, y: y + 4.5, anchor: "end", colour: tick.colour, size: FONT_SIZE };
        label(&mut svg, at);
    }
    guide(&mut svg, (LEFT, TOP), (LEFT, BOTTOM), mocha::SURFACE2, "none");
    guide(&mut svg, (LEFT, BOTTOM), (RIGHT, BOTTOM), mocha::SURFACE2, "none");
    let middle = (LEFT + RIGHT) / 2.0;
    let x_label = Label {
        text: axes.x_label,
        x: middle,
        y: HEIGHT - 12.0,
        anchor: "middle",
        colour: mocha::SUBTEXT1,
        size: FONT_SIZE,
    };
    label(&mut svg, x_label);
    let _ = writeln!(
        svg,
        r#"<text transform="translate(18 {:.1}) rotate(-90)" text-anchor="middle" fill="{}">{}</text>"#,
        (TOP + BOTTOM) / 2.0,
        mocha::SUBTEXT1,
        escape(axes.y_label)
    );
    svg
}

enum Corner {
    TopLeft,
    BottomRight,
}

/// A boxed legend in a corner of the plot area: an optional title, then a colour sample and a
/// label per line.
fn legend(svg: &mut String, corner: Corner, title: Option<&str>, entries: &[(&str, String)]) {
    const PAD: f64 = 10.0;
    const ROW: f64 = 20.0;
    const SAMPLE: f64 = 26.0;
    let widest_entry = entries.iter().map(|(_, text)| SAMPLE + 8.0 + text_width(text, FONT_SIZE)).fold(0.0, f64::max);
    let width = widest_entry.max(title.map_or(0.0, |title| text_width(title, FONT_SIZE))) + 2.0 * PAD;
    let rows = entries.len() + usize::from(title.is_some());
    let height = rows as f64 * ROW + PAD;
    let (x, y) = match corner {
        Corner::TopLeft => (LEFT + 10.0, TOP + 8.0),
        Corner::BottomRight => (RIGHT - 10.0 - width, BOTTOM - 10.0 - height),
    };
    let _ = writeln!(
        svg,
        r#"<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" rx="4" fill="{}" fill-opacity="0.85" stroke="{}"/>"#,
        mocha::MANTLE,
        mocha::SURFACE1
    );
    let mut baseline = y + PAD / 2.0 + 14.0;
    if let Some(title) = title {
        let at = Label {
            text: title,
            x: x + width / 2.0,
            y: baseline,
            anchor: "middle",
            colour: mocha::TEXT,
            size: FONT_SIZE,
        };
        label(svg, at);
        baseline += ROW;
    }
    for (colour, text) in entries {
        let middle = baseline - 4.5;
        let _ = writeln!(
            svg,
            r#"<line x1="{:.1}" y1="{middle:.1}" x2="{:.1}" y2="{middle:.1}" stroke="{colour}" stroke-width="2"/>"#,
            x + PAD,
            x + PAD + SAMPLE
        );
        let at = Label {
            text,
            x: x + PAD + SAMPLE + 8.0,
            y: baseline,
            anchor: "start",
            colour: mocha::TEXT,
            size: FONT_SIZE,
        };
        label(svg, at);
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
    let frame = Frame { x: (lowest, right), y: (0.0, most_uses * (1.0 + MARGIN)) };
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
        guide(&mut svg, (x, TOP), (x, BOTTOM), mocha::OVERLAY0, "5 4");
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
                write!(data, "M{:.1} {y:.1}H{x:.1}", LEFT)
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
    legend(&mut svg, Corner::TopLeft, legend_title.as_deref(), &entries);
    Some(end(svg))
}

/// The chance of being done within n uses, for the entered target: one staircase per line
/// that is within the cutoff there. None when no line is.
fn uses(report: &Report) -> Option<String> {
    let goal = &report.goal;
    let lines = report.lines();
    let drawn: Vec<(&Line, Chance, u64, &str)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let chance = line.entry.chance(goal.target);
            let expected = chance.expected_uses().filter(|_| chance.shown())?;
            Some((line, chance, expected, colour(line, index)))
        })
        .collect();
    let slowest = drawn
        .iter()
        .map(|(_, chance, ..)| *chance)
        .reduce(|a, b| if b.probability() < a.probability() { b } else { a })?;
    let reference =
        drawn.iter().find(|(line, ..)| line.entry.source.key == REFERENCE_SOURCE).map(|(_, chance, ..)| *chance);
    let last_mark = MARKS[MARKS.len() - 1];
    let last = reference.unwrap_or(slowest).uses_to_be(last_mark);

    // A little room on the right and at the top for the dots on the last use and at 99%.
    let frame = Frame { x: (0.0, last as f64 * 1.02), y: (0.0, 1.02) };
    let mut y_ticks: Vec<Tick> = [0.0, 0.25, 0.5]
        .into_iter()
        .chain(MARKS)
        .map(|at| Tick { at, label: format::chance(at), colour: mocha::SUBTEXT0 })
        .collect();
    // What goes on top of the grid, kept until the axes (which need every tick) are drawn.
    let mut marks = String::new();
    let mut entries = Vec::new();
    for &(line, chance, expected, colour) in &drawn {
        // Uses are whole, so the chance only changes at whole numbers.
        let stride = last.div_ceil(MAX_STEPS);
        let mut data = format!("M{:.1} {:.1}", frame.px(0.0), frame.py(0.0));
        for uses in (stride..last).step_by(stride as usize).chain([last]) {
            let (x, y) = (frame.px(uses as f64), frame.py(chance.done_within(uses)));
            let _ = if stride == 1 { write!(data, "H{x:.1}V{y:.1}") } else { write!(data, "L{x:.1} {y:.1}") };
        }
        path(&mut marks, &data, colour);
        for mark in MARKS {
            let needed = chance.uses_to_be(mark);
            if needed <= last {
                let (x, y) = (frame.px(needed as f64), frame.py(mark));
                dot(&mut marks, x, y, colour);
                // Beside the dot; on its left when the right edge is too near for the text.
                let (shift, anchor) = if needed as f64 > 0.93 * last as f64 { (-8.0, "end") } else { (8.0, "start") };
                let text = format::num(needed as u128);
                label(&mut marks, Label { text: &text, x: x + shift, y: y + 17.0, anchor, colour, size: FONT_SIZE });
            }
        }
        if chance.uses_to_be(last_mark) > last {
            // It never gets to the last mark on this axis: mark how far it does get.
            let reached = chance.done_within(last);
            let y = frame.py(reached);
            dot(&mut marks, frame.px(last as f64), y, colour);
            let _ = writeln!(
                marks,
                r#"<line x1="{LEFT:.1}" y1="{y:.1}" x2="{RIGHT:.1}" y2="{y:.1}" stroke="{colour}" stroke-opacity="0.6" stroke-dasharray="2 3"/>"#
            );
            if y_ticks.iter().all(|tick| (tick.at - reached).abs() >= MIN_TICK_GAP) {
                y_ticks.push(Tick { at: reached, label: format::chance(reached), colour });
            }
        }
        entries.push((colour, view::legend_label(line, Some(expected))));
    }

    let title = view::goal_line_with_target(goal);
    let axes = Axes {
        title: &title,
        x_label: view::USES_X,
        y_label: view::USES_Y,
        x_ticks: ticks(0.0, last as f64, 1.0),
        y_ticks,
    };
    let mut svg = begin(&frame, &axes);
    for mark in MARKS {
        let y = frame.py(mark);
        guide(&mut svg, (LEFT, y), (RIGHT, y), mocha::OVERLAY0, "2 3");
    }
    svg.push_str(&marks);
    legend(&mut svg, Corner::BottomRight, Some(view::USES_LEGEND), &entries);
    Some(end(svg))
}
