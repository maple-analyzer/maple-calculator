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

    /// True when every use succeeds.
    pub fn certain(self) -> bool {
        self.numerator == self.denominator
    }

    /// False when the goal is too unlikely to be worth showing (docs/model.md § Cutoff).
    pub fn shown(self) -> bool {
        self.numerator as u128 * MAX_EXPECTED_USES as u128 >= self.denominator as u128
    }

    /// Expected uses, when the goal is within the cutoff.
    pub fn shown_uses(self) -> Option<u64> {
        self.expected_uses().filter(|_| self.shown())
    }

    /// The chance of having succeeded within `uses` uses: the count of uses until the first
    /// success is geometric. `uses` may be a fraction, for a curve drawn between whole uses.
    pub fn done_within(self, uses: f64) -> f64 {
        1.0 - (1.0 - self.probability()).powf(uses)
    }

    /// Fewest uses that succeed with a chance of at least `sure`: smallest n with
    /// 1 - (1 - p)^n >= sure.
    pub fn uses_to_be(self, sure: f64) -> u64 {
        let p = self.probability();
        if p >= 1.0 {
            return 1;
        }
        (((1.0 - sure).ln() / (1.0 - p).ln()).ceil() as u64).max(1)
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

impl Report {
    /// The distinct curves: sources with equal tier rows share one, so they are exported and
    /// drawn once, under the first one's key and with all their names.
    pub fn lines(&self) -> Vec<Line<'_>> {
        let mut lines: Vec<Line> = Vec::new();
        for entry in &self.sources {
            match lines.iter_mut().find(|line| line.entry.source.tiers == entry.source.tiers) {
                Some(line) => line.names.push(entry.source.name),
                None => lines.push(Line { entry, names: vec![entry.source.name] }),
            }
        }
        lines
    }
}

/// One distinct curve and the sources that share it.
pub struct Line<'a> {
    /// The first source with this curve.
    pub entry: &'a SourceReport,
    pub names: Vec<&'static str>,
}

impl Line<'_> {
    /// The attainable scores within the cutoff, ascending, each with its chance.
    pub fn points(&self) -> impl Iterator<Item = (Milli, Chance)> + '_ {
        let denominator = self.entry.curve.denominator;
        self.entry
            .curve
            .points
            .iter()
            .map(move |&(score, numerator)| (score, Chance { numerator, denominator }))
            .filter(|(_, chance)| chance.shown())
    }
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
