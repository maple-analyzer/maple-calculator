//! The success chance against the budget, drawn as SVG text for the page with `maple_chart`.
//!
//! Colours are the page's own CSS variables (`theme/mocha.css`): the figure is only ever
//! shown inside the page, so the palette stays written once. Every word comes from `view`,
//! every number's text from `format`. Floats are fine here: nothing is compared, only drawn.

use maple_chart::{Axes, Frame, Palette, Plot, Svg, css, round_ticks};

use crate::format::{Toward, chance, meso_tick, percent};
use crate::report::{Chance, Range, Solved};
use crate::view;

const PLOT: Plot = Plot { width: 800.0, height: 440.0, left: 72.0, right: 776.0, top: 28.0, bottom: 388.0 };
/// The clip path's id, unique on the page.
const CLIP: &str = "starforce-plot";
/// Points the curve is drawn through.
const SAMPLES: usize = 400;
/// Room past the larger of the 99% budget and the entered one, as a share of the axis.
const MARGIN: f64 = 0.05;
/// Chances that get a guide line besides the round quarters.
const MARKS: [f64; 2] = [0.9, 0.99];

/// The curve's height at `x`, between the points either side of it; at a step (a fixed
/// cost), its top, as a budget of exactly the cost succeeds.
fn at(points: &[(f64, f64)], x: f64) -> f64 {
    let after = points.partition_point(|&(px, _)| px <= x);
    match (after.checked_sub(1).map(|i| points[i]), points.get(after)) {
        (Some((x0, y0)), Some(&(x1, y1))) if x1 > x0 => y0 + (y1 - y0) * (x - x0) / (x1 - x0),
        (_, Some(&(_, y))) | (Some((_, y)), None) => y,
        (None, None) => 0.0,
    }
}

/// The figure. `rows` is the quantile table: the axis ends at its last budget, unless
/// `budget` (the entered budget and its chance, if any) is farther. A budget past the curve
/// (`beyond`) is marked at the right edge instead, as "예산 99% 이상".
pub fn success_chart(solved: &Solved, rows: &[(f64, Range)], budget: Option<(i64, Chance)>) -> String {
    // the last row's estimate, or its lower end where no budget is guaranteed (infinite)
    let last = rows.last().map_or(0.0, |(_, r)| if r.estimate.is_finite() { r.estimate } else { r.lo });
    let shown = budget.filter(|(_, c)| !c.beyond).map_or(0.0, |(b, _)| b as f64);
    let farthest = shown.max(last).max(solved.summary.cost);
    let frame = Frame { plot: PLOT, x: (0.0, farthest * (1.0 + MARGIN)), y: (0.0, 1.0) };
    let (step, xs) = round_ticks(0.0, farthest, 1.0);
    let x_ticks = xs.into_iter().map(|at| (at, meso_tick(at, step))).collect();
    // no label at 100%: it would sit on the 99% guide's
    let quarters = [0.0, 0.25, 0.5, 0.75, 1.0].map(|at| (at, if at < 1.0 { chance(at) } else { String::new() }));
    let axes = Axes { x_title: view::CHART_X, y_title: view::CHART_Y, x_ticks, y_ticks: quarters.to_vec() };
    let palette = Palette::page();
    let ticks = palette.ticks.clone();
    let mut svg = Svg::new(frame, palette, CLIP, view::CHART_TITLE, &axes);
    // the guides are not grid lines: their dashes show the background between them
    for at in MARKS {
        let y = frame.py(at);
        svg.line((PLOT.left, y), (PLOT.right, y), &css("overlay0"), "2 3", 1.0);
        svg.label(&chance(at), (PLOT.left - 8.0, y + 4.5), "end", &ticks, false);
    }

    let points = solved.curve_points(frame.x.1, SAMPLES);
    let blue = css("blue");
    svg.curve(points.iter().copied(), &blue);

    // The mean, a dot on the curve with its label below and to the right, where a rising
    // curve is not; the budget's label goes above and to the left, so the two never meet.
    let cost = solved.summary.cost;
    let (x, y) = (frame.px(cost), frame.py(at(&points, cost)));
    svg.dot((x, y), &blue);
    let (shift, anchor) = if x > PLOT.left + 0.85 * (PLOT.right - PLOT.left) { (-8.0, "end") } else { (8.0, "start") };
    svg.label(&view::mean_mark(cost), (x + shift, y + 18.0), anchor, &blue, true);

    if let Some((b, c)) = budget {
        let peach = css("peach");
        let x = if c.beyond { PLOT.right } else { frame.px(b as f64) };
        let y = frame.py(c.range.estimate);
        svg.line((x, PLOT.top), (x, PLOT.bottom), &peach, "5 4", 1.5);
        svg.dot((x, y), &peach);
        let (shift, anchor) =
            if x < PLOT.left + 0.15 * (PLOT.right - PLOT.left) { (8.0, "start") } else { (-8.0, "end") };
        let chance = if c.beyond { view::beyond() } else { percent(c.range.estimate, Toward::Nearest) };
        let text = format!("{} {chance}", view::CHART_BUDGET);
        // at the right edge the curve has reached the top, so the label goes under it there
        let y = if c.beyond { y + 18.0 } else { (y - 10.0).max(PLOT.top + 12.0) };
        svg.label(&text, (x + shift, y), anchor, &peach, true);
    }
    svg.finish()
}
