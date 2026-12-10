//! The success chance against the budget, drawn as SVG text for the page.
//!
//! Colours are the page's own CSS variables (`theme/mocha.css`), set through `style`
//! attributes: the figure is only ever shown inside the page, so the palette stays written
//! once. Every word comes from `view`, every number's text from `format`. Floats are fine
//! here: nothing is compared, only drawn.

use std::fmt::Write as _;

use crate::format::{Toward, chance, meso_tick, percent};
use crate::report::{Chance, Range, Solved};
use crate::view;

const FONTS: &str =
    "'Pretendard Variable', Pretendard, 'Noto Sans CJK KR', 'NanumGothic', 'Malgun Gothic', 'AppleGothic', sans-serif";
const FONT_SIZE: f64 = 13.0;

// The drawing, in SVG user units; the plot area is the rectangle the axes span.
const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 440.0;
const LEFT: f64 = 72.0;
const RIGHT: f64 = WIDTH - 24.0;
const TOP: f64 = 28.0;
const BOTTOM: f64 = HEIGHT - 52.0;

/// Points the curve is drawn through.
const SAMPLES: usize = 400;
/// Room past the larger of the 99% budget and the entered one, as a share of the axis.
const MARGIN: f64 = 0.05;
/// Chances that get a guide line besides the round quarters.
const MARKS: [f64; 2] = [0.9, 0.99];

fn colour(name: &str) -> String {
    format!("var(--{name})")
}

struct Frame {
    right: f64,
}

impl Frame {
    fn px(&self, x: f64) -> f64 {
        LEFT + x / self.right * (RIGHT - LEFT)
    }

    fn py(&self, y: f64) -> f64 {
        BOTTOM - y * (BOTTOM - TOP)
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `halo` outlines the text in the background colour, so it reads over lines under it.
fn label(svg: &mut String, text: &str, (x, y): (f64, f64), anchor: &str, fill: &str, halo: bool) {
    let halo = if halo { ";stroke:var(--base);stroke-width:4px;stroke-linejoin:round;paint-order:stroke" } else { "" };
    let _ = writeln!(
        svg,
        r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" style="fill:{}{halo}">{}</text>"#,
        colour(fill),
        escape(text)
    );
}

fn line(svg: &mut String, from: (f64, f64), to: (f64, f64), stroke: &str, dashes: &str, width: f64) {
    let _ = writeln!(
        svg,
        r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" style="stroke:{};stroke-width:{width}px;stroke-dasharray:{dashes}"/>"#,
        from.0,
        from.1,
        to.0,
        to.1,
        colour(stroke)
    );
}

fn dot(svg: &mut String, (x, y): (f64, f64), fill: &str) {
    let _ = writeln!(svg, r#"<circle cx="{x:.1}" cy="{y:.1}" r="4" style="fill:{}"/>"#, colour(fill));
}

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

/// Round ticks from 0 to `high`, about seven of them.
fn ticks(high: f64) -> Vec<(f64, String)> {
    let rough = (high / 7.0).max(1.0);
    let magnitude = 10f64.powi(rough.log10().floor() as i32);
    let step = [1.0, 2.0, 5.0, 10.0].map(|factor| factor * magnitude).into_iter().find(|step| *step >= rough);
    let step = step.unwrap_or(10.0 * magnitude);
    (0..=(high / step).floor() as i64).map(|k| k as f64 * step).map(|at| (at, meso_tick(at, step))).collect()
}

/// The figure. `rows` is the quantile table: the axis ends at its last budget, unless
/// `budget` (the entered budget and its chance, if any) is farther. A budget past the curve
/// (`beyond`) is marked at the right edge instead, as "예산 99% 이상".
pub fn success_chart(solved: &Solved, rows: &[(f64, Range)], budget: Option<(i64, Chance)>) -> String {
    // the last row's estimate, or its lower end where no budget is guaranteed (infinite)
    let last = rows.last().map_or(0.0, |(_, r)| if r.estimate.is_finite() { r.estimate } else { r.lo });
    let shown = budget.filter(|(_, c)| !c.beyond).map_or(0.0, |(b, _)| b as f64);
    let farthest = shown.max(last).max(solved.summary.cost);
    let frame = Frame { right: farthest * (1.0 + MARGIN) };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" font-family="{FONTS}" font-size="{FONT_SIZE}">"#
    );
    svg.push('\n');
    let _ = writeln!(svg, "<title>{}</title>", escape(view::CHART_TITLE));
    let _ = writeln!(
        svg,
        r#"<clipPath id="starforce-plot"><rect x="{LEFT}" y="{TOP}" width="{}" height="{}"/></clipPath>"#,
        RIGHT - LEFT,
        BOTTOM - TOP
    );
    let _ = writeln!(svg, r#"<rect width="{WIDTH}" height="{HEIGHT}" style="fill:var(--base)"/>"#);

    for (at, text) in ticks(farthest) {
        let x = frame.px(at);
        line(&mut svg, (x, TOP), (x, BOTTOM), "surface0", "none", 1.0);
        label(&mut svg, &text, (x, BOTTOM + 18.0), "middle", "subtext0", false);
    }
    // no label at 100%: it would sit on the 99% guide's
    for at in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let y = frame.py(at);
        line(&mut svg, (LEFT, y), (RIGHT, y), "surface0", "none", 1.0);
        if at < 1.0 {
            label(&mut svg, &chance(at), (LEFT - 8.0, y + 4.5), "end", "subtext0", false);
        }
    }
    for at in MARKS {
        let y = frame.py(at);
        line(&mut svg, (LEFT, y), (RIGHT, y), "overlay0", "2 3", 1.0);
        label(&mut svg, &chance(at), (LEFT - 8.0, y + 4.5), "end", "subtext0", false);
    }
    line(&mut svg, (LEFT, TOP), (LEFT, BOTTOM), "surface2", "none", 1.0);
    line(&mut svg, (LEFT, BOTTOM), (RIGHT, BOTTOM), "surface2", "none", 1.0);
    label(&mut svg, view::CHART_X, ((LEFT + RIGHT) / 2.0, HEIGHT - 12.0), "middle", "subtext1", false);
    let _ = writeln!(
        svg,
        r#"<text transform="translate(20 {:.1}) rotate(-90)" text-anchor="middle" style="fill:var(--subtext1)">{}</text>"#,
        (TOP + BOTTOM) / 2.0,
        escape(view::CHART_Y)
    );

    let points = solved.curve_points(frame.right, SAMPLES);
    let mut curve = String::new();
    for &(x, y) in &points {
        let _ = write!(curve, "{}{:.1} {:.1}", if curve.is_empty() { 'M' } else { 'L' }, frame.px(x), frame.py(y));
    }
    let _ = writeln!(
        svg,
        r#"<path d="{curve}" clip-path="url(#starforce-plot)" style="fill:none;stroke:var(--blue);stroke-width:2px;stroke-linejoin:round"/>"#
    );

    // The mean, a dot on the curve with its label below and to the right, where a rising
    // curve is not; the budget's label goes above and to the left, so the two never meet.
    let cost = solved.summary.cost;
    let (x, y) = (frame.px(cost), frame.py(at(&points, cost)));
    dot(&mut svg, (x, y), "blue");
    let (shift, anchor) = if x > LEFT + 0.85 * (RIGHT - LEFT) { (-8.0, "end") } else { (8.0, "start") };
    label(&mut svg, &view::mean_mark(cost), (x + shift, y + 18.0), anchor, "blue", true);

    if let Some((b, c)) = budget {
        let x = if c.beyond { RIGHT } else { frame.px(b as f64) };
        let y = frame.py(c.range.estimate);
        line(&mut svg, (x, TOP), (x, BOTTOM), "peach", "5 4", 1.5);
        dot(&mut svg, (x, y), "peach");
        let (shift, anchor) = if x < LEFT + 0.15 * (RIGHT - LEFT) { (8.0, "start") } else { (-8.0, "end") };
        let chance = if c.beyond { view::beyond() } else { percent(c.range.estimate, Toward::Nearest) };
        let text = format!("{} {chance}", view::CHART_BUDGET);
        // at the right edge the curve has reached the top, so the label goes under it there
        let y = if c.beyond { y + 18.0 } else { (y - 10.0).max(TOP + 12.0) };
        label(&mut svg, &text, (x + shift, y), anchor, "peach", true);
    }
    svg.push_str("</svg>\n");
    svg
}
