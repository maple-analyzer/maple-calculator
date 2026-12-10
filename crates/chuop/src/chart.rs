//! The figures of a report, drawn as SVG text (docs/tui.md § Figures). The website shows the
//! text as it is and the TUI saves it to a file, so both show the same figure.
//!
//! Every word comes from `view` and every number's text from `format`; this module decides
//! what is drawn and in which colour, and `maple_chart` places it. Floats are fine here:
//! nothing is compared, only drawn.

use maple_chart::{Axes, Corner, Entry, Frame, Plot, Svg, round_ticks};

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
    pub const OVERLAY0: &str = maple_theme::OVERLAY0.hex;

    /// A saved file has no page variables, so the figure's frame takes hex values too.
    pub fn palette() -> maple_chart::Palette {
        maple_chart::Palette {
            background: maple_theme::BASE.hex.to_string(),
            grid: maple_theme::SURFACE0.hex.to_string(),
            axis: maple_theme::SURFACE2.hex.to_string(),
            ticks: maple_theme::SUBTEXT0.hex.to_string(),
            titles: maple_theme::SUBTEXT1.hex.to_string(),
        }
    }
}

/// Line colour per source key (user decision 2026-12-08), so a source keeps its colour when
/// another one is not drawn.
const SOURCE_COLOURS: [(&str, &str); 3] = [("burning", mocha::RED), ("black", mocha::BLUE), ("abyss", mocha::GREEN)];
/// For a source without an entry above, by its position among the lines.
const OTHER_COLOURS: [&str; 5] = [mocha::PEACH, mocha::MAUVE, mocha::TEAL, mocha::YELLOW, mocha::PINK];

/// Curve figure: targets every source reaches in fewer uses than this are left off the x
/// axis. The curve is flat there on a linear scale and nobody plans around so few uses.
const MIN_USES_DRAWN: f64 = 100.0;
/// The drawing; room above the plot area for the goal written over it.
const PLOT: Plot = Plot { width: 800.0, height: 480.0, left: 72.0, right: 776.0, top: 40.0, bottom: 428.0 };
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

/// Round ticks from `low` to `high`, labelled by `format::tick`.
fn ticks(low: f64, high: f64, min_step: f64) -> Vec<(f64, String)> {
    let (step, at) = round_ticks(low, high, min_step);
    at.into_iter().map(|at| (at, format::tick(at, step))).collect()
}

/// The frame with the goal written above it. `id` names the clip path, unique on the page.
fn begin(frame: Frame, id: &str, title: &str, axes: &Axes) -> Svg {
    let mut svg = Svg::new(frame, mocha::palette(), id, title, axes);
    svg.heading(title, mocha::TEXT);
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
            let expected = chance.shown_uses()?;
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
    let top = all().map(|(score, _)| score).reduce(f64::max)?;
    // A target no line reaches is off the axis: stretching the axis to it would flatten the lines.
    let marked = target <= top;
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
        None => (top, f64::INFINITY),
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
    let frame = Frame { plot: PLOT, x: (lowest, right), y: (0.0, most_uses * (1.0 + MARGIN)) };
    let axes = Axes {
        x_title: view::CURVE_X,
        y_title: view::CURVE_Y,
        x_ticks: ticks(frame.x.0, frame.x.1, 0.001),
        y_ticks: ticks(0.0, frame.y.1, 1.0),
    };
    let mut svg = begin(frame, "chuop-curve", &view::goal_line(goal), &axes);
    if marked {
        let x = frame.px(target);
        svg.line((x, PLOT.top), (x, PLOT.bottom), mocha::OVERLAY0, "5 4", 1.0);
    }
    let mut entries = Vec::new();
    for (index, (line, points)) in lines.iter().zip(&drawn).enumerate() {
        let colour = colour(line, index);
        // Straight from one attainable target to the next (user decision 2026-12-08; a target
        // between two of them really takes the higher one's uses). The last point before the
        // left edge and the first past the right one are kept, so the line runs edge to edge.
        let from = points.iter().rposition(|(score, _)| *score < lowest).unwrap_or(0);
        let until = points.iter().position(|(score, _)| *score > right).map_or(points.len(), |past| past + 1);
        let shown = &points[from..until.max(from)];
        if !shown.is_empty() {
            svg.curve(shown.iter().copied(), colour);
        }
        let chance = line.entry.chance(goal.target);
        let at_target = chance.shown_uses().filter(|_| marked);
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
                svg.dot((frame.px(target), frame.py(drawn)), colour);
            }
        }
        let number = at_target.map(|uses| format::num(uses as u128));
        entries.push(Entry { colour: colour.to_string(), number, text: view::line_name(line) });
    }
    let legend_title = marked.then(|| view::curve_legend_title(goal.target));
    svg.legend(Corner::TopLeft, legend_title.as_deref(), &entries, mocha::TEXT);
    Some(svg.finish())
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
    let frame = Frame { plot: PLOT, x: (0.0, last as f64 * 1.02), y: (0.0, 1.02) };
    let y_ticks = [0.0, 0.25, 0.5].into_iter().chain(MARKS).map(|at| (at, format::chance(at))).collect();
    let axes = Axes { x_title: view::USES_X, y_title: view::USES_Y, x_ticks: ticks(0.0, last as f64, 1.0), y_ticks };
    let mut svg = begin(frame, "chuop-uses", &view::goal_line_with_target(goal), &axes);
    for mark in MARKS {
        let y = frame.py(mark);
        svg.line((PLOT.left, y), (PLOT.right, y), mocha::OVERLAY0, "2 3", 1.0);
    }
    let mut entries = Vec::new();
    for at in &drawn {
        let (chance, colour) = (at.chance, at.colour);
        // Uses are whole, but a smooth curve through them reads better than their steps
        // (user decision 2026-12-08).
        let samples = (0..=SAMPLES).map(|sample| last as f64 * f64::from(sample) / f64::from(SAMPLES));
        svg.curve(samples.map(|uses| (uses, chance.done_within(uses))), colour);
        // A dot with its number: at the expected uses, then where the curve reaches each mark.
        let mean = (at.expected, chance.done_within(at.expected as f64), view::mean_mark(at.expected));
        let marks = MARKS.map(|mark| {
            let needed = chance.uses_to_be(mark);
            (needed, mark, format::num(needed as u128))
        });
        for (uses, reached, text) in [mean].into_iter().chain(marks).filter(|(uses, ..)| *uses <= last) {
            let (x, y) = (frame.px(uses as f64), frame.py(reached));
            svg.dot((x, y), colour);
            // Beside the dot; on its left when the right edge is too near for the text.
            let (shift, anchor) = if uses as f64 > 0.93 * last as f64 { (-8.0, "end") } else { (8.0, "start") };
            svg.label(&text, (x + shift, y + 17.0), anchor, colour, true);
        }
        entries.push(Entry { colour: colour.to_string(), number: None, text: view::line_name(at.line) });
    }
    svg.legend(Corner::BottomRight, None, &entries, mocha::TEXT);
    Some(svg.finish())
}
