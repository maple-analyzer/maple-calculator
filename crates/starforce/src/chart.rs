//! The success chance against the budget, drawn as SVG text for the page.
//!
//! Colours are the page's own CSS variables (`theme/mocha.css`), set through `style`
//! attributes: the figure is only ever shown inside the page, so the palette stays written
//! once. Every word comes from `view`, every number's text from `format`. Floats are fine
//! here: nothing is compared, only drawn.

use std::fmt::Write as _;

use crate::format::{Toward, chance, meso_tick, percent};
use crate::report::{Range, Solved};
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
/// The share of the band's colour that shows.
const BAND_OPACITY: f64 = 0.3;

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

/// Round ticks from 0 to `high`, about seven of them.
fn ticks(high: f64) -> Vec<(f64, String)> {
    let rough = (high / 7.0).max(1.0);
    let magnitude = 10f64.powi(rough.log10().floor() as i32);
    let step = [1.0, 2.0, 5.0, 10.0].map(|factor| factor * magnitude).into_iter().find(|step| *step >= rough);
    let step = step.unwrap_or(10.0 * magnitude);
    (0..=(high / step).floor() as i64).map(|k| k as f64 * step).map(|at| (at, meso_tick(at, step))).collect()
}

/// The figure. `budget` is the entered budget and its chance, if any; `ninety_nine` the
/// budget the quantile table gives for the last chance, where the axis ends unless the
/// entered budget is farther.
pub fn success_chart(solved: &Solved, ninety_nine: f64, budget: Option<(i64, Range)>) -> String {
    let farthest = budget.map_or(0.0, |(b, _)| b as f64).max(ninety_nine).max(solved.summary.cost);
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

    // the mean, under the curve
    let mean = frame.px(solved.summary.cost);
    line(&mut svg, (mean, TOP), (mean, BOTTOM), "overlay1", "5 4", 1.0);

    let points = solved.curve_points(frame.right, SAMPLES);
    let mut band = String::new();
    for &(x, _, _, hi) in &points {
        let _ = write!(band, "{}{:.1} {:.1}", if band.is_empty() { 'M' } else { 'L' }, frame.px(x), frame.py(hi));
    }
    for &(x, _, lo, _) in points.iter().rev() {
        let _ = write!(band, "L{:.1} {:.1}", frame.px(x), frame.py(lo));
    }
    let _ = writeln!(
        svg,
        r#"<path d="{band}Z" clip-path="url(#starforce-plot)" style="fill:var(--blue);fill-opacity:{BAND_OPACITY};stroke:none"/>"#
    );
    let mut curve = String::new();
    for &(x, y, _, _) in &points {
        let _ = write!(curve, "{}{:.1} {:.1}", if curve.is_empty() { 'M' } else { 'L' }, frame.px(x), frame.py(y));
    }
    let _ = writeln!(
        svg,
        r#"<path d="{curve}" clip-path="url(#starforce-plot)" style="fill:none;stroke:var(--blue);stroke-width:2px;stroke-linejoin:round"/>"#
    );

    if let Some((b, range)) = budget {
        let (x, y) = (frame.px(b as f64), frame.py(range.estimate));
        line(&mut svg, (x, TOP), (x, BOTTOM), "peach", "5 4", 1.5);
        let _ = writeln!(svg, r#"<circle cx="{x:.1}" cy="{y:.1}" r="4" style="fill:var(--peach)"/>"#);
        let (shift, anchor) = if x > (LEFT + RIGHT) / 2.0 { (-8.0, "end") } else { (8.0, "start") };
        let text = format!("{} {}", view::CHART_BUDGET, percent(range.estimate, Toward::Nearest));
        label(&mut svg, &text, (x + shift, y + 18.0), anchor, "peach", true);
    }

    // the legend, bottom right, where a rising curve is not
    let rows: [(&str, &str, &str); 3] = [
        ("blue", "none", view::CHART_ESTIMATE),
        ("overlay1", "5 4", view::CHART_MEAN),
        ("peach", "5 4", view::CHART_BUDGET),
    ];
    let edge = RIGHT - 14.0;
    let mut baseline = BOTTOM - 14.0 - 3.0 * 20.0;
    let _ = writeln!(
        svg,
        r#"<rect x="{:.1}" y="{:.1}" width="26" height="10" style="fill:var(--blue);fill-opacity:{BAND_OPACITY}"/>"#,
        edge - 26.0,
        baseline - 9.5
    );
    label(&mut svg, view::CHART_RANGE, (edge - 34.0, baseline), "end", "text", true);
    for (stroke, dashes, name) in rows {
        baseline += 20.0;
        line(&mut svg, (edge, baseline - 4.5), (edge - 26.0, baseline - 4.5), stroke, dashes, 2.0);
        label(&mut svg, name, (edge - 34.0, baseline), "end", "text", true);
    }
    svg.push_str("</svg>\n");
    svg
}
