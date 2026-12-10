//! The chance of meeting the goal against the fragments held, one curve per strategy, drawn
//! as SVG text for the page with `maple_chart`. Colours are the page's own variables; every
//! word comes from `view`, every number's text from `format`.

use maple_chart::{Axes, Corner, Entry, Frame, Palette, Plot, Svg, css, round_ticks};

use crate::chance::Within;
use crate::format::{fragment_tick, whole_percent};
use crate::report::Solved;
use crate::strategy::{KINDS, Kind};
use crate::view::{self, CHANCE_MARKS};

const PLOT: Plot = Plot { width: 800.0, height: 440.0, left: 72.0, right: 776.0, top: 28.0, bottom: 388.0 };
/// The clip path's id, unique on the page.
const CLIP: &str = "hexa-plot";
/// Points each curve is drawn through.
const SAMPLES: usize = 400;
/// Room past the last of `CHANCE_MARKS` on the slowest curve, as a share of the axis.
const MARGIN: f64 = 0.05;

fn colour(kind: Kind) -> String {
    css(match kind {
        Kind::Naive => "red",
        Kind::Doomed => "yellow",
        Kind::Optimal => "green",
    })
}

/// The figure, or None when there is nothing to draw (a goal met from the start). `held` is
/// the fragments entered, marked where they are, or at the right edge when past the axis.
pub fn chance_chart(solved: &Solved, within: &[Within; 3], held: Option<i64>) -> Option<String> {
    let last = CHANCE_MARKS[CHANCE_MARKS.len() - 1];
    let slowest = within.iter().map(|w| w.fragments_for(last)).fold(0.0, f64::max);
    if slowest <= 0.0 {
        return None;
    }
    let right = slowest * (1.0 + MARGIN);
    let frame = Frame { plot: PLOT, x: (0.0, right), y: (0.0, 1.02) };
    let (step, xs) = round_ticks(0.0, slowest, 1.0);
    let x_ticks = xs.into_iter().map(|at| (at, fragment_tick(at, step, slowest))).collect();
    let y_ticks = [0.0, 0.25, 0.5, 0.75].into_iter().chain(CHANCE_MARKS).map(|at| (at, whole_percent(at))).collect();
    let axes = Axes { x_title: view::CHANCE_X, y_title: view::CHANCE_Y, x_ticks, y_ticks };
    let mut svg = Svg::new(frame, Palette::page(), CLIP, view::CHANCE_TITLE, &axes);
    for mark in CHANCE_MARKS {
        let y = frame.py(mark);
        svg.line((PLOT.left, y), (PLOT.right, y), &css("overlay0"), "2 3", 1.0);
    }

    let mut entries = Vec::new();
    for kind in KINDS {
        let (w, colour) = (&within[kind as usize], colour(kind));
        let points = (0..=SAMPLES).map(|i| right * i as f64 / SAMPLES as f64).map(|x| (x, w.chance(x)));
        svg.curve(points, &colour);
        // the mean as a dot on the curve; its number is in the legend, as the dots sit close together
        let mean = solved.outcome(kind).fragments;
        svg.dot((frame.px(mean), frame.py(w.chance(mean))), &colour);
        entries.push(Entry {
            colour,
            number: None,
            text: format!("{} · {}", view::kind_name(kind), view::mean_mark(mean)),
        });
    }
    svg.legend(Corner::BottomRight, None, &entries, &css("text"));

    // the fragments held; past the axis, at its right edge with the chances they give there
    if let Some(held) = held.map(|h| h as f64) {
        let beyond = held > right;
        let x = if beyond { PLOT.right } else { frame.px(held) };
        let peach = css("peach");
        svg.line((x, PLOT.top), (x, PLOT.bottom), &peach, "5 4", 1.5);
        for w in within {
            svg.dot((x, frame.py(w.chance(held))), &peach);
        }
        let (shift, anchor) =
            if x < PLOT.left + 0.15 * (PLOT.right - PLOT.left) { (8.0, "start") } else { (-8.0, "end") };
        let text = if beyond { view::HELD_BEYOND } else { view::HELD_MARK };
        svg.label(text, (x + shift, PLOT.top + 14.0), anchor, &peach, true);
    }
    Some(svg.finish())
}
