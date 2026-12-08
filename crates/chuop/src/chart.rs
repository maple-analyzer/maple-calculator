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
const FONTS: &str =
    "'Pretendard Variable', Pretendard, 'Noto Sans CJK KR', 'NanumGothic', 'Malgun Gothic', 'AppleGothic', sans-serif";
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
/// Curve figure: at least this many attainable targets above the entered one are drawn, even
/// when they take more uses than the figure is otherwise cut at.
const MIN_TARGETS_PAST: usize = 3;
/// Uses figure: the curve is drawn through this many evenly spaced points.
const SAMPLES: u32 = 200;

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

/// One line of a legend: its colour sample, an optional number, its name.
struct Entry {
    colour: &'static str,
    number: Option<String>,
    name: String,
}

/// The legend: an optional title, then per line a colour sample, its number and its name.
/// It has no box, the numbers share a column of fixed width that they are set flush in, and
/// every other text is anchored at the corner's side, so no text is measured.
fn legend(svg: &mut String, corner: Corner, title: Option<&str>, entries: &[Entry]) {
    const ROW: f64 = 20.0;
    const SAMPLE: f64 = 26.0;
    const GAP: f64 = 8.0;
    /// Wide enough for the largest expected uses shown ("10,000").
    const NUMBERS: f64 = 46.0;
    let rows = entries.len() + usize::from(title.is_some());
    // `edge` is the side the legend lines up on, `toward` the direction it grows in from there.
    let (edge, toward, outer, inner, first) = match corner {
        Corner::TopLeft => (LEFT + 14.0, 1.0, "start", "end", TOP + 22.0),
        Corner::BottomRight => (RIGHT - 14.0, -1.0, "end", "start", BOTTOM - 14.0 - (rows as f64 - 1.0) * ROW),
    };
    let numbers = if entries.iter().any(|entry| entry.number.is_some()) { NUMBERS + GAP } else { 0.0 };
    let mut baseline = first;
    if let Some(title) = title {
        label(svg, Label::new(title, edge, baseline, outer, mocha::TEXT), true);
        baseline += ROW;
    }
    for entry in entries {
        let middle = baseline - 4.5;
        line(svg, (edge, middle), (edge + toward * SAMPLE, middle), entry.colour, "none", 2.0);
        let after_sample = edge + toward * (SAMPLE + GAP);
        if let Some(number) = &entry.number {
            // Flush against the far side of the column, so the numbers line up.
            label(svg, Label::new(number, after_sample + toward * NUMBERS, baseline, inner, mocha::TEXT), true);
        }
        label(svg, Label::new(&entry.name, after_sample + toward * numbers, baseline, outer, mocha::TEXT), true);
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

/// Expected uses against the target: one line per source through its attainable targets, the
/// entered target marked. None without weights (every target is then the same goal) or with
/// nothing to draw.
fn curve(report: &Report) -> Option<String> {
    let goal = &report.goal;
    if !goal.has_weights() {
        return None;
    }
    let lines = report.lines();
    // Per line the (score, exact expected uses) points, ascending in both.
    let points = |line: &Line| -> Vec<(f64, f64)> {
        line.points().map(|(score, chance)| (score.as_f64(), 1.0 / chance.probability())).collect()
    };
    let drawn: Vec<Vec<(f64, f64)>> = lines.iter().map(points).collect();
    let all = || drawn.iter().flatten().copied();
    let target = goal.target.as_f64();
    // A target no line reaches is off the axis: stretching the axis to it would flatten the lines.
    let marked = target <= all().map(|(score, _)| score).reduce(f64::max)?;
    // With the target marked the figure ends where the reference line needs more uses than it
    // takes to be all but sure of the target (far higher targets would dwarf the part around
    // it), but not before a few targets past the entered one.
    let targeted = at_target(report, &lines);
    let cut = reference(&targeted).filter(|_| marked).map(|line| {
        let reference = points(line.line);
        let past = reference.iter().filter(|(score, _)| *score > target).take(MIN_TARGETS_PAST).last();
        let most = (last_uses(line) as f64).max(past.map_or(0.0, |(_, uses)| *uses));
        let highest =
            reference.iter().filter(|(_, uses)| *uses <= most).map(|(score, _)| *score).fold(target, f64::max);
        (highest, most)
    });
    let (highest, cap) = match cut {
        Some(cut) => cut,
        None => (all().map(|(score, _)| score).reduce(f64::max)?, f64::INFINITY),
    };

    let busy = all().filter(|(_, uses)| *uses >= MIN_USES_DRAWN).map(|(score, _)| score);
    let lowest = match busy.chain(marked.then_some(target)).reduce(f64::min) {
        Some(lowest) => (lowest - 1.0).max(0.0),
        None => all().map(|(score, _)| score).fold(highest, f64::min),
    };
    // The y axis fits what is drawn between the two ends, up to the cut.
    let most_uses = all()
        .filter(|(score, _)| (lowest..=highest).contains(score))
        .map(|(_, uses)| uses.min(cap))
        .fold(1.0, f64::max);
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
        // Straight from one attainable target to the next (user decision 2026-12-08; a target
        // between two of them really takes the higher one's uses). The last point before the
        // left edge and the first past the right one are kept, so the line runs edge to edge.
        let from = points.iter().rposition(|(score, _)| *score < lowest).unwrap_or(0);
        let until = points.iter().position(|(score, _)| *score > right).map_or(points.len(), |past| past + 1);
        let mut data = String::new();
        for &(score, uses) in &points[from..until.max(from)] {
            let command = if data.is_empty() { 'M' } else { 'L' };
            let _ = write!(data, "{command}{:.1} {:.1}", frame.px(score), frame.py(uses));
        }
        if !data.is_empty() {
            path(&mut svg, &data, colour);
        }
        let chance = line.entry.chance(goal.target);
        let at_target = chance.expected_uses().filter(|_| marked && chance.shown());
        // The dot sits on the line as drawn: between two attainable targets that is on the
        // straight piece joining them, below the uses the legend gives.
        let next = points.iter().position(|(score, _)| *score >= target).filter(|_| at_target.is_some());
        if let Some(next) = next {
            let (score, uses) = points[next];
            let drawn = match next.checked_sub(1).map(|before| points[before]) {
                Some((before, fewer)) => fewer + (uses - fewer) * (target - before) / (score - before),
                None => uses, // at or below the first attainable target, where the line starts
            };
            if drawn <= frame.y.1 {
                dot(&mut svg, frame.px(target), frame.py(drawn), colour);
            }
        }
        let number = at_target.map(|uses| format::num(uses as u128));
        entries.push(Entry { colour, number, name: view::line_name(line) });
    }
    let legend_title = marked.then(|| view::curve_legend_title(goal.target));
    legend(&mut svg, Corner::TopLeft, legend_title.as_deref(), &entries);
    Some(end(svg))
}

/// The chance of being done within n uses, for the entered target: one curve per line that is
/// within the cutoff there and not certain of it (one use is then all there is to show), with
/// its expected uses and the uses for each of `MARKS` written on it. None when no line is left.
fn uses(report: &Report) -> Option<String> {
    let goal = &report.goal;
    let lines = report.lines();
    let mut drawn = at_target(report, &lines);
    drawn.retain(|at| !at.chance.certain());
    let last = last_uses(reference(&drawn)?);

    // A little room on the right and at the top for the dots on the last use and at 99%.
    let frame = Frame { x: (0.0, last as f64 * 1.02), y: (0.0, 1.02) };
    let y_ticks = [0.0, 0.25, 0.5]
        .into_iter()
        .chain(MARKS)
        .map(|at| Tick { at, label: format::chance(at), colour: mocha::SUBTEXT0 })
        .collect();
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
    let mut entries = Vec::new();
    for at in &drawn {
        let (chance, colour) = (at.chance, at.colour);
        // Uses are whole, but a smooth curve through them reads better than their steps
        // (user decision 2026-12-08).
        let miss = 1.0 - chance.probability();
        let mut data = String::new();
        for sample in 0..=SAMPLES {
            let uses = last as f64 * f64::from(sample) / f64::from(SAMPLES);
            let command = if sample == 0 { 'M' } else { 'L' };
            let _ = write!(data, "{command}{:.1} {:.1}", frame.px(uses), frame.py(1.0 - miss.powf(uses)));
        }
        path(&mut svg, &data, colour);
        // A dot with its number: at the expected uses, then where the curve reaches each mark.
        let mean = (at.expected, chance.done_within(at.expected), view::mean_mark(at.expected));
        let marks = MARKS.map(|mark| {
            let needed = chance.uses_to_be(mark);
            (needed, mark, format::num(needed as u128))
        });
        for (uses, reached, text) in [mean].into_iter().chain(marks).filter(|(uses, ..)| *uses <= last) {
            let (x, y) = (frame.px(uses as f64), frame.py(reached));
            dot(&mut svg, x, y, colour);
            // Beside the dot; on its left when the right edge is too near for the text.
            let (shift, anchor) = if uses as f64 > 0.93 * last as f64 { (-8.0, "end") } else { (8.0, "start") };
            label(&mut svg, Label::new(&text, x + shift, y + 17.0, anchor, colour), true);
        }
        entries.push(Entry { colour, number: None, name: view::line_name(at.line) });
    }
    legend(&mut svg, Corner::BottomRight, None, &entries);
    Some(end(svg))
}
