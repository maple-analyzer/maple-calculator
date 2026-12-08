//! The figures of a report, drawn as SVG text (docs/tui.md § Figures). The website shows the
//! text as it is and the TUI saves it to a file, so both show the same figure.
//!
//! Every word comes from `view` and every number's text from `format`; this module only
//! places and colours them. Floats are fine here: nothing is compared, only drawn.

use std::fmt::Write as _;

use crate::format;
use crate::report::{Chance, Line, Report};
use crate::view;

/// Catppuccin Mocha as SVG writes it. Every colour in a figure comes from here, and so from
/// `theme/mocha.css`.
mod mocha {
    pub const RED: &str = maple_theme::RED.hex;
    pub const PEACH: &str = maple_theme::PEACH.hex;
    pub const YELLOW: &str = maple_theme::YELLOW.hex;
    pub const GREEN: &str = maple_theme::GREEN.hex;
    pub const TEAL: &str = maple_theme::TEAL.hex;
    pub const BLUE: &str = maple_theme::BLUE.hex;
    pub const MAUVE: &str = maple_theme::MAUVE.hex;
    pub const PINK: &str = maple_theme::PINK.hex;
    pub const TEXT: &str = maple_theme::TEXT.hex;
    pub const SUBTEXT1: &str = maple_theme::SUBTEXT1.hex;
    pub const SUBTEXT0: &str = maple_theme::SUBTEXT0.hex;
    pub const OVERLAY0: &str = maple_theme::OVERLAY0.hex;
    pub const SURFACE2: &str = maple_theme::SURFACE2.hex;
    pub const SURFACE0: &str = maple_theme::SURFACE0.hex;
    pub const BASE: &str = maple_theme::BASE.hex;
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
/// Both figures end at the uses this source needs to reach the entered target with the last
/// of `MARKS`. 검은 환생의 불꽃 is the flame players plan around (user decision 2026-12-08).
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

/// A data line; what leaves the plot area is cut off.
fn path(svg: &mut String, data: &str, colour: &str) {
    let _ = writeln!(
        svg,
        r#"<path d="{data}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round" clip-path="url(#{CLIP})"/>"#
    );
}

/// A straight line; `dashes` is the SVG dash pattern and `width` the stroke's.
fn line(svg: &mut String, from: (f64, f64), to: (f64, f64), colour: &str, dashes: &str, width: f64) {
    let _ = writeln!(
        svg,
        r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{colour}" stroke-width="{width}" stroke-dasharray="{dashes}"/>"#,
        from.0, from.1, to.0, to.1
    );
}

/// The id of the plot area's clip path. Every figure's is the same rectangle, so figures on
/// one page may share the id.
const CLIP: &str = "plot";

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
    let _ = writeln!(
        svg,
        r#"<clipPath id="{CLIP}"><rect x="{LEFT}" y="{TOP}" width="{}" height="{}"/></clipPath>"#,
        RIGHT - LEFT,
        BOTTOM - TOP
    );
    let _ = writeln!(svg, r#"<rect width="{WIDTH}" height="{HEIGHT}" fill="{}"/>"#, mocha::BASE);
    // A long goal is set smaller so that it still fits.
    let size = FONT_SIZE.min(FONT_SIZE * (WIDTH - 32.0) / text_width(axes.title, FONT_SIZE));
    let title = Label { size, ..Label::new(axes.title, WIDTH / 2.0, 24.0, "middle", mocha::TEXT) };
    label(&mut svg, title, false);
    for tick in &axes.x_ticks {
        let x = frame.px(tick.at);
        line(&mut svg, (x, TOP), (x, BOTTOM), mocha::SURFACE0, "none", 1.0);
        label(&mut svg, Label::new(&tick.label, x, BOTTOM + 18.0, "middle", tick.colour), false);
    }
    for tick in &axes.y_ticks {
        let y = frame.py(tick.at);
        line(&mut svg, (LEFT, y), (RIGHT, y), mocha::SURFACE0, "none", 1.0);
        label(&mut svg, Label::new(&tick.label, LEFT - 8.0, y + 4.5, "end", tick.colour), false);
    }
    line(&mut svg, (LEFT, TOP), (LEFT, BOTTOM), mocha::SURFACE2, "none", 1.0);
    line(&mut svg, (LEFT, BOTTOM), (RIGHT, BOTTOM), mocha::SURFACE2, "none", 1.0);
    let x_label = Label::new(axes.x_label, (LEFT + RIGHT) / 2.0, HEIGHT - 12.0, "middle", mocha::SUBTEXT1);
    label(&mut svg, x_label, false);
    let _ = writeln!(
        svg,
        r#"<text transform="translate(18 {:.1}) rotate(-90)" text-anchor="middle" fill="{}">{}</text>"#,
        (TOP + BOTTOM) / 2.0,
        mocha::SUBTEXT1,
        escape(axes.y_label)
    );
    svg
}

/// The corner of the plot area a legend sits in: where the lines of its figure are not.
#[derive(Clone, Copy, PartialEq)]
enum Corner {
    TopLeft,
    BottomRight,
}

/// The legend: an optional title, then a colour sample and a label per line. It has no box
/// and every text is anchored at the corner's side, so no text is measured.
fn legend(svg: &mut String, corner: Corner, title: Option<&str>, entries: &[(&str, String)]) {
    const ROW: f64 = 20.0;
    const SAMPLE: f64 = 26.0;
    let rows = entries.len() + usize::from(title.is_some());
    // `edge` is the side the texts line up on; the sample sits between it and its label.
    let (edge, toward, anchor, first) = match corner {
        Corner::TopLeft => (LEFT + 14.0, 1.0, "start", TOP + 22.0),
        Corner::BottomRight => (RIGHT - 14.0, -1.0, "end", BOTTOM - 14.0 - (rows as f64 - 1.0) * ROW),
    };
    let mut baseline = first;
    if let Some(title) = title {
        label(svg, Label::new(title, edge, baseline, anchor, mocha::TEXT), true);
        baseline += ROW;
    }
    for (colour, text) in entries {
        let middle = baseline - 4.5;
        line(svg, (edge, middle), (edge + toward * SAMPLE, middle), colour, "none", 2.0);
        label(svg, Label::new(text, edge + toward * (SAMPLE + 8.0), baseline, anchor, mocha::TEXT), true);
        baseline += ROW;
    }
}

fn end(mut svg: String) -> String {
    svg.push_str("</svg>\n");
    svg
}

/// A line that is within the cutoff at the entered target.
struct AtTarget<'a> {
    line: &'a Line<'a>,
    chance: Chance,
    expected: u64,
    colour: &'static str,
}

fn at_target<'a>(report: &Report, lines: &'a [Line<'a>]) -> Vec<AtTarget<'a>> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let chance = line.entry.chance(report.goal.target);
            let expected = chance.expected_uses().filter(|_| chance.shown())?;
            Some(AtTarget { line, chance, expected, colour: colour(line, index) })
        })
        .collect()
}

/// The line both figures are cut by: `REFERENCE_SOURCE`'s, or the slowest one when that is
/// past the cutoff. None when no line is within it.
fn reference<'a, 'b>(drawn: &'b [AtTarget<'a>]) -> Option<&'b AtTarget<'a>> {
    let slowest = drawn.iter().reduce(|a, b| if b.chance.probability() < a.chance.probability() { b } else { a });
    drawn.iter().find(|at| at.line.entry.source.key == REFERENCE_SOURCE).or(slowest)
}

/// The uses a figure ends at: what `line` needs to reach the entered target with the last mark.
fn last_uses(line: &AtTarget) -> u64 {
    line.chance.uses_to_be(MARKS[MARKS.len() - 1])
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
    let target = goal.target.as_f64();
    // A target no line reaches is off the axis: stretching the axis to it would flatten the lines.
    let marked = target > 0.0 && target <= all().map(|(score, _)| score).reduce(f64::max)?;
    // With a target marked the figure ends where the reference line needs more uses than it
    // takes to be all but sure of the target: far higher targets would dwarf the part around it.
    let targeted = at_target(report, &lines);
    let cut = reference(&targeted).filter(|_| marked).map(|line| {
        let most = last_uses(line) as f64;
        let scores = line.line.points().filter(|(_, chance)| 1.0 / chance.probability() <= most);
        (scores.map(|(score, _)| score.as_f64()).fold(target, f64::max), most)
    });
    let (highest, most_uses) = match cut {
        Some(cut) => cut,
        None => (all().map(|(score, _)| score).reduce(f64::max)?, all().map(|(_, uses)| uses).fold(1.0, f64::max)),
    };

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
        line(&mut svg, (x, TOP), (x, BOTTOM), mocha::OVERLAY0, "5 4", 1.0);
    }
    let mut entries = Vec::new();
    for (index, (line, points)) in lines.iter().zip(&drawn).enumerate() {
        let colour = colour(line, index);
        // A target between two attainable scores takes the higher one's uses: the level of a
        // point reaches back to the point before it. The first point past the right edge is
        // still drawn to, so the line leaves the plot area instead of stopping short.
        let mut data = String::new();
        let mut past = false;
        for &(score, uses) in points.iter().filter(|(score, _)| *score >= lowest) {
            if past {
                break;
            }
            past = score > right;
            let (x, y) = (frame.px(score), frame.py(uses));
            let _ =
                if data.is_empty() { write!(data, "M{LEFT:.1} {y:.1}H{x:.1}") } else { write!(data, "V{y:.1}H{x:.1}") };
        }
        if !data.is_empty() {
            path(&mut svg, &data, colour);
        }
        let chance = line.entry.chance(goal.target);
        let at_target = chance.expected_uses().filter(|_| marked && chance.shown());
        let uses = 1.0 / chance.probability();
        if at_target.is_some() && uses <= frame.y.1 {
            dot(&mut svg, frame.px(target), frame.py(uses), colour);
        }
        entries.push((colour, view::legend_label(line, at_target)));
    }
    let legend_title = marked.then(|| view::curve_legend_title(goal.target));
    // Cut, the lines leave through the top and the right; uncut, they hug the bottom until the far right.
    let corner = if cut.is_some() { Corner::BottomRight } else { Corner::TopLeft };
    legend(&mut svg, corner, legend_title.as_deref(), &entries);
    Some(end(svg))
}

/// The chance of being done within n uses, for the entered target: one staircase per line
/// that is within the cutoff there. None when no line is.
fn uses(report: &Report) -> Option<String> {
    let goal = &report.goal;
    let lines = report.lines();
    let drawn = at_target(report, &lines);
    let last = last_uses(reference(&drawn)?);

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
    for at in &drawn {
        let (chance, colour) = (at.chance, at.colour);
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
                label(&mut marks, Label::new(&text, x + shift, y + 17.0, anchor, colour), true);
            }
        }
        if chance.uses_to_be(MARKS[MARKS.len() - 1]) > last {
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
        entries.push((colour, view::legend_label(at.line, Some(at.expected))));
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
        line(&mut svg, (LEFT, y), (RIGHT, y), mocha::OVERLAY0, "2 3", 1.0);
    }
    svg.push_str(&marks);
    legend(&mut svg, Corner::BottomRight, Some(view::USES_LEGEND), &entries);
    Some(end(svg))
}
