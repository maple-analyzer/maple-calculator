//! Everything the screen and the export show, computed once. Display code only formats this.

use crate::config::{Goal, MAX_EXPECTED_USES};
use crate::data::{self, Source};
use crate::fixed::Milli;
use crate::model::{Curve, curve};

/// An exact probability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chance {
    pub numerator: u64,
    pub denominator: u64,
}

impl Chance {
    pub fn probability(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    /// Expected uses until the first success, 1 / p, rounded up to a whole use. None when
    /// the goal cannot happen.
    pub fn expected_uses(self) -> Option<u64> {
        (self.numerator > 0).then(|| self.denominator.div_ceil(self.numerator))
    }

    /// False when the goal is too unlikely to be worth showing (docs/model.md § Cutoff).
    pub fn shown(self) -> bool {
        self.numerator as u128 * MAX_EXPECTED_USES as u128 >= self.denominator as u128
    }
}

pub struct SourceReport {
    pub source: Source,
    pub curve: Curve,
}

impl SourceReport {
    pub fn chance(&self, target: Milli) -> Chance {
        Chance { numerator: self.curve.numerator(target), denominator: self.curve.denominator }
    }
}

pub struct Report {
    pub goal: Goal,
    pub sources: Vec<SourceReport>,
    /// Targets around the goal's, ascending, for the comparison table. Empty without weights.
    pub nearby: Vec<Milli>,
}

/// Largest of 1, 2, 5, 10, 20, 50, ... (in whole score units) not above a twentieth of
/// `target`, and at least 1: the spacing of the nearby targets.
fn nearby_step(target: Milli) -> i64 {
    let unit = Milli::parse("1").expect("one").0;
    let limit = target.0 / 20;
    let mut step = unit;
    let mut magnitude = unit;
    while magnitude <= limit {
        for factor in [1, 2, 5] {
            if factor * magnitude <= limit {
                step = factor * magnitude;
            }
        }
        magnitude *= 10;
    }
    step
}

const NEARBY_EACH_SIDE: i64 = 4;

pub fn build_report(goal: Goal) -> Report {
    let sources: Vec<SourceReport> =
        data::sources().into_iter().map(|source| SourceReport { curve: curve(&goal, &source), source }).collect();
    let nearby = if goal.has_weights() {
        let step = nearby_step(goal.target);
        (-NEARBY_EACH_SIDE..=NEARBY_EACH_SIDE)
            .map(|offset| Milli(goal.target.0 + offset * step))
            // The goal's own row always stays; the others only while positive and some source
            // can reach them.
            .filter(|target| {
                *target == goal.target || (target.0 > 0 && sources.iter().any(|source| source.chance(*target).shown()))
            })
            .collect()
    } else {
        Vec::new()
    };
    Report { goal, sources, nearby }
}
