//! A guaranteed range around the `Split` estimate, from a martingale bound on the rounding
//! error, and its refinement.
//!
//! Put the true total `X` and the split-rounded lattice total `S` on one probability space:
//! each time the chain rounds a cost, a coin sends it up or down with the chance that keeps
//! its mean. Then `D = S - X` is a sum of increments, each zero-mean given the path so far,
//! and for any `a >= 0`, always:
//!
//! ```text
//! P(X <= B) >= P(S <= B - a) - P(D < -a)
//! P(X <= B) <= P(S <= B + a) + P(D > a)
//! ```
//!
//! `P(S <= .)` is the split curve. The tails of `D` come from a Chernoff bound: one increment
//! with variance `v`, `|d| <= R` and range `r` has, for `λ > 0`,
//! `E[exp(λ d)] <= exp(min(v ψ_R(λ), λ² r² / 8))` (Bennett, Hoeffding), with
//! `ψ_R(λ) = (exp(λ R) - 1 - λ R) / R²`. By the tower property
//! `E[exp(λ D)] <= Φ(λ) = E[exp(sum over the edges taken of their exponents)]`, one linear
//! system over the chain (`x = M x + b`). Markov's inequality gives `P(D > a(δ)) <= δ` with
//! `a(δ) = min over λ of (ln(1/δ) + ln Φ(λ)) / λ`, and the same for `-D`; every λ and every
//! δ in `DELTAS` gives a valid range, so the best of them is valid too.
//!
//! Per edge: a cost of `q + f` units has `v = f (1 - f) unit²`, `R = max(f, 1 - f) unit`,
//! `r = unit`. An easy path rounds each star's spend to the fine lattice (`v <= fine² / 4`,
//! `R = r = fine`) and the path total to the unit; its attempts are listed until `TAIL`
//! chance is left, which adds `TAIL` per such star of every path taken to δ.
//!
//! Refinement: `a(δ)` is about proportional to the unit, and the range is wide only where the
//! true CDF jumps by much within `a` of the budget (an exact cost reached with real chance,
//! such as a first-try success). An answer whose range is too wide is read again from a split
//! curve at half the unit, computed only as far as it needs, until it is narrow enough or that
//! curve would have more cells than the first one. Each level gives a valid range, so they
//! are intersected.
//!
//! Mirrors `verify/freedman.py`; `tests/parity.rs` holds the two to the same numbers.

use std::cell::RefCell;
use std::rc::Rc;

use crate::budget::{
    Curve, Graph, PathPmfs, Rounding, Spend, TAIL, Until, cdf_with, chain_graph, expected_total, fine_step, identity,
    quantile, read,
};
use crate::expect::{Policy, gauss};
use crate::game::Model;

/// The δ tried for each range.
pub const DELTAS: [f64; 9] = [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 1e-10];
/// λ * unit is tried on `GRID` points from 10^-5 to 10^1.5 ...
const GRID: usize = 27;
/// ... then golden-section steps around the best of them.
const REFINE: usize = 25;
/// A success chance is refined until its range is at most this wide ...
pub const WIDTH: f64 = 0.01;
/// ... a quantile budget until its range is at most this share of its upper end.
pub const GAP: f64 = 0.01;

/// One increment: (variance bound, |d| bound R, range r).
type Increment = (f64, f64, f64);

fn cost_increment(meso: i64, unit: i64) -> Vec<Increment> {
    let u = unit as f64;
    let f = meso.rem_euclid(unit) as f64 / u;
    if f == 0.0 { Vec::new() } else { vec![(f * (1.0 - f) * (u * u), f.max(1.0 - f) * u, u)] }
}

/// Per graph edge (aligned with `graph.edges`): its increments and its `TAIL`-cut stars.
struct Increments<'a> {
    graph: Graph<'a>,
    unit: i64,
    edges: Vec<Vec<(Vec<Increment>, usize)>>,
}

fn increments(model: &Model, policy: Policy, unit: i64) -> Increments<'_> {
    let graph = chain_graph(model, policy, true);
    let (u, fine) = (unit as f64, fine_step(unit) as f64);
    let edges = graph
        .edges
        .iter()
        .map(|out| {
            out.iter()
                .map(|e| match &e.spend {
                    Spend::Cost(meso) => (cost_increment(*meso, unit), 0),
                    Spend::Path(path) => {
                        let mut incs = vec![(fine * fine / 4.0, fine, fine); path.len()];
                        incs.push((u * u / 4.0, u, u));
                        (incs, path.iter().filter(|a| !a.sure()).count())
                    }
                })
                .collect()
        })
        .collect();
    Increments { graph, unit, edges }
}

fn exponent(incs: &[Increment], lam: f64) -> f64 {
    incs.iter()
        .map(|&(v, big_r, r)| {
            let x = lam * big_r;
            let bennett = if x < 700.0 { v * (x.exp_m1() - x) / (big_r * big_r) } else { f64::INFINITY };
            bennett.min(lam * lam * r * r / 8.0)
        })
        .sum()
}

/// `ln Φ(λ)`, or inf when the system has no positive solution (the exponents grow faster than
/// the chance of going on shrinks). A positive `x = M x + b` with `M, b >= 0` exists only when
/// the spectral radius of `M` is below 1 (Collatz–Wielandt), so positivity is the whole check.
fn log_phi(inc: &Increments, lam: f64) -> f64 {
    let g = &inc.graph;
    let n = g.states.len();
    let index = |s: usize| g.states.iter().position(|&t| t == s).expect("node");
    let mut m = identity(n);
    let mut b = vec![0.0; n];
    for (i, out) in g.edges.iter().enumerate() {
        for (e, (incs, _)) in out.iter().zip(&inc.edges[i]) {
            let x = exponent(incs, lam);
            if x > 700.0 {
                return f64::INFINITY;
            }
            let w = e.prob * x.exp();
            if e.to == g.target {
                b[i] += w;
            } else {
                m[i][index(e.to)] -= w;
            }
        }
    }
    let to = g.start.1;
    if to == g.target {
        return 0.0;
    }
    let x = gauss(&m, &b);
    if x.iter().all(|v| v.is_finite() && *v > 0.0) { x[index(to)].ln() } else { f64::INFINITY }
}

/// `a(δ)` in meso.
fn radius(inc: &Increments, delta: f64) -> f64 {
    let a = |lam: f64| ((1.0 / delta).ln() + log_phi(inc, lam)) / lam;
    let lams: Vec<f64> =
        (0..GRID).map(|k| 10f64.powf(-5.0 + 6.5 * k as f64 / (GRID - 1) as f64) / inc.unit as f64).collect();
    let values: Vec<f64> = lams.iter().map(|&lam| a(lam)).collect();
    let best = (0..GRID).fold(0, |b, k| if values[k] < values[b] { k } else { b });
    if !values[best].is_finite() {
        return f64::INFINITY;
    }
    let (mut lo, mut hi) = (lams[best.saturating_sub(1)], lams[(best + 1).min(GRID - 1)]);
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    let (mut x1, mut x2) = (hi - ratio * (hi - lo), lo + ratio * (hi - lo));
    let (mut f1, mut f2) = (a(x1), a(x2));
    for _ in 0..REFINE {
        if f1 <= f2 {
            (hi, x2, f2) = (x2, x1, f1);
            x1 = hi - ratio * (hi - lo);
            f1 = a(x1);
        } else {
            (lo, x1, f1) = (x1, x2, f2);
            x2 = lo + ratio * (hi - lo);
            f2 = a(x2);
        }
    }
    values[best].min(f1).min(f2)
}

/// `TAIL` times the expected number of geometric stars listed along the paths taken.
fn tail_delta(inc: &Increments) -> f64 {
    let g = &inc.graph;
    TAIL * expected_total(g.target, &g.states, &g.links(), g.start.1, |i, k| inc.edges[i][k].1 as f64)
}

/// `a(δ)` for each δ in `DELTAS`, as (δ, a), and the extra δ of the `TAIL` cut.
#[derive(Debug, Clone)]
pub struct Radii {
    pub a: Vec<(f64, f64)>,
    pub tail: f64,
}

pub fn radii(model: &Model, policy: Policy, unit: i64) -> Radii {
    let inc = increments(model, policy, unit);
    Radii { a: DELTAS.iter().map(|&d| (d, radius(&inc, d))).collect(), tail: tail_delta(&inc) }
}

/// The best range over δ: `[F(B - a) - δ, F(B + a) + δ]` on the split curve. Past the
/// lattice, `F` is at least its last value and at most 1.
pub fn coupled_range(split: &Curve, rad: &Radii, budget: f64) -> (f64, f64) {
    let last = split.start[split.start.len() - 1];
    let lo = rad.a.iter().map(|&(d, a)| read(split, budget - a, last) - d - rad.tail).fold(f64::NEG_INFINITY, f64::max);
    let hi = rad.a.iter().map(|&(d, a)| read(split, budget + a, 1.0) + d + rad.tail).fold(f64::INFINITY, f64::min);
    (lo.max(0.0), hi.min(1.0))
}

/// The budgets between which the true `q` point lies: below the first, `coupled_range`'s
/// upper end is under `q`; from the second (inf if none) its lower end is at least `q`.
pub fn quantile_range(curve: &Curve, rad: &Radii, q: f64) -> (f64, f64) {
    // least budget with F >= p
    let least = |p: f64, past: f64| {
        if p <= 0.0 { f64::NEG_INFINITY } else { quantile(curve, p).map_or(past, |b| b as f64) }
    };
    let end = curve.end();
    let lo = rad.a.iter().map(|&(d, a)| least(q - d - rad.tail, end) - a).fold(f64::NEG_INFINITY, f64::max);
    let hi = rad.a.iter().map(|&(d, a)| least(q + d + rad.tail, f64::INFINITY) + a).fold(f64::INFINITY, f64::min);
    (lo.max(0.0), hi)
}

/// Why refinement stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The range is narrow enough.
    Narrow,
    /// The next curve would have more cells than the first.
    Cells,
    /// No finite budget to aim at.
    Beyond,
    /// The unit is 1 meso.
    Unit,
}

/// One answer after refinement: its range, the split curve it was last read from and the
/// halvings taken.
#[derive(Debug, Clone)]
pub struct Refined {
    pub lo: f64,
    pub hi: f64,
    pub curve: Rc<Curve>,
    pub halvings: u32,
    pub stop: Stop,
}

/// What refinement computes for one case, kept for the case's next answers: the easy paths'
/// fine spend, and per halving its radii and the longest curve drawn. Reuse changes no
/// number: `cdf` fills one cell at a time, so a curve cut to `n` cells is the curve drawn to
/// `n` cells.
#[derive(Debug, Default)]
pub struct Ladder {
    pub paths: PathPmfs,
    /// Index `h - 1` for `h` halvings.
    levels: RefCell<Vec<(Radii, Option<Rc<Curve>>)>>,
}

impl Ladder {
    /// The radii `h` halvings down, at `unit`; the levels are reached one at a time.
    fn radii(&self, model: &Model, policy: Policy, h: usize, unit: i64) -> Radii {
        let mut levels = self.levels.borrow_mut();
        if levels.len() < h {
            levels.push((radii(model, policy, unit), None));
        }
        levels[h - 1].0.clone()
    }

    /// The split curve `h` halvings down, `steps` cells long.
    fn curve(&self, model: &Model, policy: Policy, h: usize, unit: i64, steps: usize) -> Rc<Curve> {
        if let Some(kept) = &self.levels.borrow()[h - 1].1 {
            if kept.start.len() == steps {
                return Rc::clone(kept);
            }
            if kept.start.len() > steps {
                let start = kept.start[..steps].to_vec();
                return Rc::new(Curve { unit: kept.unit, rounding: kept.rounding, offset: kept.offset, start });
            }
        }
        let curve = Rc::new(cdf_with(model, policy, unit, Rounding::Split, Until::Steps(steps), true, &self.paths));
        self.levels.borrow_mut()[h - 1].1 = Some(Rc::clone(&curve));
        curve
    }
}

/// `bounds(curve, rad, x)` for each `x`, refined while not `narrow`. Each level computes one
/// split curve, as far as the farthest `reach` (meso) of the answers left plus the largest
/// radius, unless that is more cells than `first` has.
#[allow(clippy::too_many_arguments)]
fn refine(
    model: &Model,
    policy: Policy,
    first: &Rc<Curve>,
    rad: &Radii,
    ladder: &Ladder,
    xs: &[f64],
    bounds: impl Fn(&Curve, &Radii, f64) -> (f64, f64),
    reach: impl Fn(f64, &Refined) -> f64,
    narrow: impl Fn(&Refined) -> bool,
) -> Vec<Refined> {
    let mut out: Vec<Refined> = xs
        .iter()
        .map(|&x| {
            let (lo, hi) = bounds(first, rad, x);
            Refined { lo, hi, curve: Rc::clone(first), halvings: 0, stop: Stop::Narrow }
        })
        .collect();
    let mut todo: Vec<usize> = (0..xs.len()).filter(|&i| !narrow(&out[i])).collect();
    let (mut unit, mut halvings) = (first.unit, 0);
    while !todo.is_empty() {
        if unit == 1 {
            for &i in &todo {
                out[i].stop = Stop::Unit;
            }
            break;
        }
        (unit, halvings) = (unit / 2, halvings + 1);
        let rad = ladder.radii(model, policy, halvings as usize, unit);
        let spread = rad.a.iter().map(|&(_, a)| a).filter(|a| a.is_finite()).fold(0.0, f64::max);
        let cells: Vec<f64> =
            todo.iter().map(|&i| (reach(xs[i], &out[i]) + spread - first.offset as f64) / unit as f64 + 2.0).collect();
        let mut fit = Vec::new();
        for (&i, &c) in todo.iter().zip(&cells) {
            out[i].stop = if c.is_infinite() { Stop::Beyond } else { Stop::Cells };
            if c <= first.start.len() as f64 {
                fit.push((i, c));
            }
        }
        if fit.is_empty() {
            break;
        }
        let steps = fit.iter().map(|&(_, c)| c).fold(0.0, f64::max) as usize;
        let curve = ladder.curve(model, policy, halvings as usize, unit, steps);
        for &(i, _) in &fit {
            let (lo, hi) = bounds(&curve, &rad, xs[i]);
            let r = &mut out[i];
            *r = Refined { lo: r.lo.max(lo), hi: r.hi.min(hi), curve: Rc::clone(&curve), halvings, stop: Stop::Narrow };
        }
        todo = fit.into_iter().map(|(i, _)| i).filter(|&i| !narrow(&out[i])).collect();
    }
    out
}

/// The chance of success within each budget, refined to `WIDTH`.
pub fn success(
    model: &Model,
    policy: Policy,
    first: &Rc<Curve>,
    rad: &Radii,
    ladder: &Ladder,
    budgets: &[i64],
) -> Vec<Refined> {
    let xs: Vec<f64> = budgets.iter().map(|&b| b as f64).collect();
    refine(model, policy, first, rad, ladder, &xs, coupled_range, |b, _| b, |r| r.hi - r.lo <= WIDTH)
}

/// The budget of each quantile, refined to `GAP` of its upper end.
pub fn quantiles(
    model: &Model,
    policy: Policy,
    first: &Rc<Curve>,
    rad: &Radii,
    ladder: &Ladder,
    qs: &[f64],
) -> Vec<Refined> {
    let gap_ok = |r: &Refined| r.hi.is_finite() && r.hi - r.lo <= GAP * r.hi;
    refine(model, policy, first, rad, ladder, qs, quantile_range, |_, r| r.hi, gap_ok)
}
