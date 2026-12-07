//! The exact distribution of the score for one goal and one source (docs/model.md).
//!
//! Integers only. An outcome (4 options, a tier each) weighs the product of its tier
//! percents, over the denominator C(n_options, 4) * 100^4. Paper-to-name mapping:
//! Q = `required`, S = the chosen `scored` options, J = `n_junk`.

use std::collections::BTreeMap;

use crate::config::Goal;
use crate::data::{self, Behaviour, PERCENT, Source};
use crate::fixed::Milli;

/// n choose k, 0 when k > n.
pub fn binomial(n: usize, k: usize) -> u64 {
    if k > n {
        return 0;
    }
    (0..k).fold(1, |acc, i| acc * (n - i) as u64 / (i as u64 + 1))
}

/// P[required options hold and score >= x] for every attainable x, as exact fractions.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub denominator: u64,
    /// (score, numerator), ascending by score. The numerator is the weight of all outcomes
    /// that satisfy the required options and score at least this much, so it only falls.
    pub points: Vec<(Milli, u64)>,
}

impl Curve {
    /// Numerator of P[goal] when the target score is `target`.
    pub fn numerator(&self, target: Milli) -> u64 {
        let first = self.points.partition_point(|(score, _)| *score < target);
        self.points.get(first).map_or(0, |(_, numerator)| *numerator)
    }
}

struct Walk<'a> {
    /// Score per tier unit of each scored option, in thousandths.
    scored: &'a [i64],
    tiers: &'a [(i64, u64)],
    n_junk: usize,
    mass: BTreeMap<i64, u64>,
}

impl Walk<'_> {
    /// Every way to fill `slots` more slots with scored options from `start` on, then junk.
    fn visit(&mut self, start: usize, slots: usize, score: i64, weight: u64) {
        // Stop choosing here: the remaining slots hold junk, whose tiers do not matter.
        let junk_ways = binomial(self.n_junk, slots) * PERCENT.pow(slots as u32);
        if junk_ways > 0 {
            *self.mass.entry(score).or_insert(0) += weight * junk_ways;
        }
        if slots == 0 {
            return;
        }
        for index in start..self.scored.len() {
            for &(tier, percent) in self.tiers {
                self.visit(index + 1, slots - 1, score + self.scored[index] * tier, weight * percent);
            }
        }
    }
}

pub fn curve(goal: &Goal, source: &Source) -> Curve {
    let options = data::options(goal.kind.key(), goal.level);
    let n_slots = data::options_per_use();
    let denominator = binomial(options.len(), n_slots) * PERCENT.pow(n_slots as u32);

    let required = goal.required();
    for (key, _) in &required {
        assert!(options.iter().any(|option| option.key == *key), "{key} is not an option of this item");
    }
    // Weight of the required options all appearing at an accepted tier.
    let required_weight: u64 = required
        .iter()
        .map(|(_, min_tier)| source.tiers.iter().filter(|(tier, _)| tier >= min_tier).map(|(_, pct)| pct).sum::<u64>())
        .product();

    let scored: Vec<i64> = options
        .iter()
        .filter(|option| !required.iter().any(|(key, _)| *key == option.key))
        .filter_map(|option| match option.behaviour {
            Behaviour::Scored { per_tier } => {
                let per_unit: i64 = option.components.iter().map(|component| goal.weight(component).0).sum();
                Some(per_unit * per_tier)
            }
            Behaviour::TierOnly | Behaviour::Junk => None,
        })
        .filter(|score| *score != 0)
        .collect();

    let mut walk = Walk {
        scored: &scored,
        tiers: &source.tiers,
        n_junk: options.len() - required.len() - scored.len(),
        mass: BTreeMap::new(),
    };
    if required.len() <= n_slots && required_weight > 0 {
        walk.visit(0, n_slots - required.len(), 0, required_weight);
    }

    // Suffix sums turn the mass per score into P[score >= x].
    let mut points: Vec<(Milli, u64)> = Vec::with_capacity(walk.mass.len());
    let mut at_least = 0;
    for (score, weight) in walk.mass.into_iter().rev() {
        at_least += weight;
        points.push((Milli(score), at_least));
    }
    points.reverse();
    Curve { denominator, points }
}
