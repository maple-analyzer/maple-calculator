//! What the page shows for one case, computed once: the expected-cost policy, its
//! expectations, the quantile table, and the success chance within a budget, each answer a
//! guaranteed range with a point estimate inside it.
//!
//! `Solved` keeps the curve and the radii, so a new budget costs only its own refinement.

use std::cell::RefCell;
use std::rc::Rc;

use crate::budget::{
    Curve, Rounding, Until, cdf_with, choose_unit, estimate, first_curve, fixed_cost, quantile, roundings,
};
use crate::data::Tables;
use crate::expect::{Policy, Summary, action_for, evaluate, exit_for, optimal};
use crate::freedman::{Ladder, Radii, WIDTH, coupled_range, quantiles, radii, success};
use crate::game::{BuildError, Case, Model, build};

/// The chances the quantile table gives a budget for.
pub const QUANTILES: [f64; 6] = [0.1, 0.25, 0.5, 0.75, 0.9, 0.99];
/// A budget past the first curve reads a longer one, drawn until this little chance is left:
/// then its lower end alone keeps the range within `WIDTH`.
const LONG_STOP: f64 = 1.0 - WIDTH / 4.0;

/// A guaranteed range and the point estimate inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub estimate: f64,
    pub lo: f64,
    pub hi: f64,
}

impl Range {
    fn exact(x: f64) -> Range {
        Range { estimate: x, lo: x, hi: x }
    }

    /// `estimate` kept inside `[lo, hi]`: the estimate is read from a curve, the range from
    /// several, so it may fall a hair outside. Bounds from different curves may also cross by
    /// a rounding error, which `f64::clamp` would panic on.
    fn new(estimate: f64, lo: f64, hi: f64) -> Range {
        Range { estimate: estimate.min(hi).max(lo), lo, hi: hi.max(lo) }
    }
}

/// How the total cost is distributed.
#[derive(Debug)]
pub enum Shape {
    /// One sure path: the cost is exactly this.
    Fixed(i64),
    Spread {
        first: Rc<Curve>,
        rad: Radii,
        /// Drawn on the first budget past `first`.
        longer: RefCell<Option<Rc<Curve>>>,
        /// What refinement computed, for the next answers.
        ladder: Ladder,
    },
}

/// One case, solved.
#[derive(Debug)]
pub struct Solved {
    pub model: Model,
    pub policy: Policy,
    pub summary: Summary,
    pub shape: Shape,
}

/// The choices the policy makes at one star; None where it has no choice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub star: usize,
    /// The row stands for this star and every one above it.
    pub and_above: bool,
    pub protect: Option<bool>,
    pub recover: Option<bool>,
}

impl Solved {
    pub fn new(tables: &Tables, case: &Case) -> Result<Solved, BuildError> {
        let model = build(tables, case)?;
        let policy = optimal(&model);
        let (summary, _) = evaluate(&model, policy);
        let shape = match fixed_cost(&model, policy) {
            Some(cost) => Shape::Fixed(cost),
            None => {
                let unit = choose_unit(&summary, roundings(&model, policy));
                let ladder = Ladder::default();
                let first = Rc::new(first_curve(&model, policy, unit, &ladder.paths));
                Shape::Spread { first, rad: radii(&model, policy, unit), longer: RefCell::new(None), ladder }
            }
        };
        Ok(Solved { model, policy, summary, shape })
    }

    /// The budget of each of `QUANTILES`, as (chance, budget). Where the curve it is read
    /// from stops short of the chance, the estimate is the range's upper end; that is
    /// infinite when no budget is guaranteed.
    pub fn quantiles(&self) -> Vec<(f64, Range)> {
        match &self.shape {
            Shape::Fixed(cost) => QUANTILES.iter().map(|&q| (q, Range::exact(*cost as f64))).collect(),
            Shape::Spread { first, rad, ladder, .. } => {
                let rows = quantiles(&self.model, self.policy, first, rad, ladder, &QUANTILES);
                let point = |q: f64, curve: &Curve, hi: f64| quantile(curve, q).map_or(hi, |b| b as f64);
                QUANTILES
                    .iter()
                    .zip(rows)
                    .map(|(&q, r)| (q, Range::new(point(q, &r.curve, r.hi), r.lo, r.hi)))
                    .collect()
            }
        }
    }

    /// A budget too far for the first curve (with its radii): it is read from a longer one.
    fn past_first(first: &Curve, rad: &Radii, budget: f64) -> bool {
        let reach = rad.a.iter().map(|&(_, a)| a).filter(|a| a.is_finite()).fold(0.0, f64::max);
        budget + reach >= first.end()
    }

    /// `success(budget)` would first draw the longer curve: as long as solving the case
    /// again, so the page says it is busy.
    pub fn draws_longer(&self, budget: i64) -> bool {
        let Shape::Spread { first, rad, longer, .. } = &self.shape else { return false };
        longer.borrow().is_none() && Self::past_first(first, rad, budget as f64)
    }

    /// The chance of reaching the target within `budget` meso.
    pub fn success(&self, budget: i64) -> Range {
        let (first, rad, longer, ladder) = match &self.shape {
            Shape::Fixed(cost) => return Range::exact(f64::from(u8::from(budget >= *cost))),
            Shape::Spread { first, rad, longer, ladder } => (first, rad, longer, ladder),
        };
        let curve = if Self::past_first(first, rad, budget as f64) {
            let mut longer = longer.borrow_mut();
            let curve = longer.get_or_insert_with(|| {
                let until = Until::Reach { stop: LONG_STOP, budget: 0 };
                Rc::new(cdf_with(&self.model, self.policy, first.unit, Rounding::Split, until, true, &ladder.paths))
            });
            Rc::clone(curve)
        } else {
            Rc::clone(first)
        };
        let r = success(&self.model, self.policy, &curve, rad, ladder, &[budget]).remove(0);
        Range::new(estimate(&r.curve, budget), r.lo, r.hi)
    }

    /// Points to draw the success curve through, up to `right` meso: (budget, estimate), read
    /// from the longest curve drawn so far, without refinement, and kept inside its range, as
    /// `success` keeps it. The figure never draws a longer curve of its own, so the points stop
    /// where that curve ends: past it the curve would only repeat its last value.
    pub fn curve_points(&self, right: f64, samples: usize) -> Vec<(f64, f64)> {
        let xs = (0..=samples).map(|k| right * k as f64 / samples as f64);
        match &self.shape {
            Shape::Fixed(cost) => {
                // the step, drawn as two points at the cost
                let c = *cost as f64;
                let mut points: Vec<_> = xs.filter(|&x| x < c).map(|x| (x, 0.0)).collect();
                points.extend([(c, 0.0), (c, 1.0), (right.max(c), 1.0)]);
                points
            }
            Shape::Spread { first, rad, longer, .. } => {
                let curve = longer.borrow().clone().unwrap_or_else(|| Rc::clone(first));
                let end = curve.end();
                xs.take_while(|&x| x <= end)
                    .map(|x| {
                        let (lo, hi) = coupled_range(&curve, rad, x);
                        (x, estimate(&curve, x.round() as i64).clamp(lo, hi))
                    })
                    .collect()
            }
        }
    }

    /// The policy's choices the page lists: one row per star from the first protected one to
    /// `recovery_max_star`, then one row for every star above it. Above it the choice is the
    /// same at each star (a recovery returns to `recovery_max_star` for the same cost, a
    /// restart to the same star), so the first one stands for them all.
    ///
    /// At each: whether the policy protects an attempt there (at the stars protection is
    /// offered at, while the attempt could destroy), and whether it recovers an item destroyed
    /// there. A choice the player fixed counts too.
    pub fn choices(&self, tables: &Tables) -> Vec<Choice> {
        let m = &self.model;
        let offered = tables.protect_stars();
        let last = tables.rule_star("recovery_max_star") + 1;
        (*offered.start()..=last)
            .map(|star| {
                let attempted = m.actions.get(star).is_some_and(|options| !options.is_empty());
                let chosen = attempted.then(|| action_for(m, star, self.policy));
                let protect = chosen
                    .filter(|a| offered.contains(&star) && (a.protect || !a.destroy.is_zero()))
                    .map(|a| a.protect);
                let destroyed = m.exits.get(star).is_some_and(|exits| !exits.is_empty());
                let recover = destroyed.then(|| exit_for(m, star, self.policy).recover);
                Choice { star, and_above: star == last, protect, recover }
            })
            .collect()
    }
}
