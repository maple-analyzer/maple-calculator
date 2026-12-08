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

    /// What `uses` uses cost in meso; `None` for a source that is not bought.
    pub fn cost(&self, uses: u64) -> Option<u128> {
        self.source.meso_per_use.map(|price| uses as u128 * price as u128)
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
    let unit = Milli::whole(1).0;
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
    let mut sources: Vec<SourceReport> = Vec::new();
    for source in data::sources() {
        // Equal tier rows (검환불, 재설정) mean the same distribution: only name and price differ.
        let curve = match sources.iter().find(|seen| seen.source.tiers == source.tiers) {
            Some(seen) => seen.curve.clone(),
            None => curve(&goal, &source),
        };
        sources.push(SourceReport { source, curve });
    }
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
