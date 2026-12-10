//! The chance of meeting the goal within a number of fragments, under a strategy. Resets are
//! not counted: they cost meso, not fragments.
//!
//! Every attempt costs a whole number of fragment units (`Model::fragment_unit`), so the
//! fragments a strategy spends have an exact distribution over units, no grid needed. Rounds
//! are independent and alike, so it follows from two distributions over one round: the units
//! of a round that meets the goal, spent until it does (`hit`, mass = the round's success
//! chance), and of a round that is reset (`miss`). With `g(n)` the chance of meeting the goal
//! after exactly `n` units in all,
//!
//! ```text
//! g(n) = hit(n) + sum_k miss(k) g(n - k)
//! ```
//!
//! (a missed round costs at least `reset_after` attempts, so `miss(0) = 0`). A rare goal takes
//! hundreds of millions of units, too many to sum one by one, but the chance of not being done
//! yet soon falls by the same ratio per unit (the renewal equation's dominant root). The sum
//! runs until that ratio has settled and the rest is that geometric tail.

use crate::game::{Model, State};
use crate::strategy::Policy;

/// The highest chance a goal that can be missed reads as: below 1, so it is written "99.9% 이상".
const ALMOST: f64 = 1.0 - 1e-15;
/// The chance left of not being done below which the rest counts as nothing.
const DONE: f64 = 1e-12;
/// The ratio per unit counts as settled once one window's estimate moves by less than this
/// share of the chance it leaves per unit (`1 - rate`).
const SETTLED: f64 = 1e-7;
/// Windows (each one round's largest cost) summed before the ratio is first trusted.
const FIRST_WINDOWS: usize = 8;
/// Units summed at most, whether or not the ratio has settled.
const MOST_UNITS: usize = 1 << 22;

#[derive(Debug, Clone)]
pub struct Within {
    /// Fragments per unit.
    unit: f64,
    /// `left[n]`: the chance of not being done after `n` units.
    left: Vec<f64>,
    /// Past the end of `left`, the chance not done falls by this per unit.
    rate: f64,
    /// No round is ever reset: once the goal's round is paid for, it is met for sure.
    certain: bool,
}

/// One round's units: (`hit`, `miss`), indexed by units spent.
fn round(model: &Model, policy: &Policy, unit: u32) -> (Vec<f64>, Vec<f64>) {
    let cost = |s: State| (model.fragments(s) as u32 / unit) as usize;
    let most = model.layers.iter().flatten().map(|&s| cost(s)).max().unwrap_or(0) * model.attempts;
    let goal = model.case.goal;
    let (mut hit, mut miss) = (vec![0.0; most + 1], vec![0.0; most + 1]);
    let mut mass = vec![Vec::new(); model.size()];
    mass[model.index(State::default())] = {
        let mut start = vec![0.0; most + 1];
        start[0] = 1.0;
        start
    };
    for &s in model.layers.iter().flatten() {
        let here = std::mem::take(&mut mass[model.index(s)]);
        if here.is_empty() {
            continue;
        }
        let end = if goal.met(s) {
            &mut hit
        } else if policy.resets_at(model, s) {
            &mut miss
        } else {
            let step = cost(s);
            for (p, t) in model.next(s) {
                let there = &mut mass[model.index(t)];
                if there.is_empty() {
                    *there = vec![0.0; most + 1];
                }
                for (k, &m) in here.iter().enumerate().filter(|(_, m)| **m > 0.0) {
                    there[k + step] += p * m;
                }
            }
            continue;
        };
        for (sum, m) in end.iter_mut().zip(&here) {
            *sum += m;
        }
    }
    (hit, miss)
}

impl Within {
    pub fn new(model: &Model, policy: &Policy) -> Within {
        let unit = model.fragment_unit();
        let (hit, miss) = round(model, policy, unit);
        let window = miss.len().max(1);
        let mut g: Vec<f64> = Vec::new();
        let mut left = Vec::new();
        let mut not_done = 1.0;
        let mut rate = 0.0;
        let mut last_rate = f64::NAN;
        for n in 0..MOST_UNITS {
            // sum over k of miss(k) g(n - k), for k from 1 to as far as both reach
            let k = n.min(miss.len() - 1);
            let renewed: f64 = miss[1..=k].iter().zip(g[n - k..n].iter().rev()).map(|(m, x)| m * x).sum();
            let now = hit.get(n).copied().unwrap_or(0.0) + renewed;
            g.push(now);
            not_done -= now;
            left.push(not_done.max(0.0));
            if not_done <= DONE {
                rate = 0.0;
                break;
            }
            if n >= FIRST_WINDOWS * window && n % window == 0 {
                rate = (not_done / left[n - window]).powf(1.0 / window as f64);
                if (rate - last_rate).abs() < SETTLED * (1.0 - rate) {
                    break;
                }
                last_rate = rate;
            }
        }
        let certain = miss.iter().all(|&m| m == 0.0);
        Within { unit: f64::from(unit), left, rate, certain }
    }

    /// The chance of not being done after `n` units.
    fn left_after(&self, n: usize) -> f64 {
        match self.left.get(n) {
            Some(&left) => left,
            None => {
                let last = self.left.len() - 1;
                self.left[last] * self.rate.powf((n - last) as f64)
            }
        }
    }

    /// The chance of meeting the goal with `fragments` fragments or fewer.
    /// A goal that can still be missed never reads as certain, however far past `DONE`.
    pub fn chance(&self, fragments: f64) -> f64 {
        if fragments < 0.0 {
            return 0.0;
        }
        let units = (fragments / self.unit).floor();
        let chance = if units >= usize::MAX as f64 { 1.0 } else { 1.0 - self.left_after(units as usize) };
        if self.certain { chance } else { chance.min(ALMOST) }
    }

    /// The fewest fragments that meet the goal with at least `chance`.
    pub fn fragments_for(&self, chance: f64) -> f64 {
        let left = 1.0 - chance;
        let units = match Some(self.left.partition_point(|&l| l > left)).filter(|&n| n < self.left.len()) {
            Some(n) => n as f64,
            None if self.rate == 0.0 => self.left.len() as f64,
            None => {
                let last = self.left.len() - 1;
                last as f64 + ((left / self.left[last]).ln() / self.rate.ln()).ceil().max(1.0)
            }
        };
        units * self.unit
    }

    /// The expected fragments: the chances of not being done, summed. A check against the
    /// strategy's expectation, which the page shows instead.
    #[cfg(test)]
    fn mean(&self) -> f64 {
        let summed: f64 = self.left.iter().sum();
        let last = self.left[self.left.len() - 1];
        let tail = if self.rate > 0.0 { last * self.rate / (1.0 - self.rate) } else { 0.0 };
        (summed + tail) * self.unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Tables;
    use crate::game::{Case, Goal};
    use crate::strategy::{KINDS, solve};

    fn model(main: usize, sub: usize) -> Model {
        let case =
            Case { goal: Goal { main, sub }, fragment_meso: 7_000_000.0, reset_meso: 10_000_000.0, event: false };
        Model::new(&Tables::load(), case).unwrap()
    }

    /// The distribution's mean is the strategy's expected fragments, for easy and rare goals.
    #[test]
    fn mean_is_the_expectation() {
        for (main, sub) in [(0, 0), (0, 7), (6, 6), (7, 8), (10, 7), (8, 10), (10, 10)] {
            let m = model(main, sub);
            for kind in KINDS {
                let (policy, out) = solve(&m, kind);
                let within = Within::new(&m, &policy);
                let mean = within.mean();
                let close = (mean - out.fragments).abs() <= 1e-6 * out.fragments.max(1.0);
                assert!(close, "{main}/{sub} {kind:?}: {mean} against {}", out.fragments);
            }
        }
    }

    /// The tail agrees with summing every unit, past where it takes over.
    #[test]
    fn tail_agrees_with_the_whole_sum() {
        let m = model(10, 7);
        let (policy, _) = solve(&m, crate::strategy::Kind::Optimal);
        let within = Within::new(&m, &policy);
        let unit = m.fragment_unit();
        let (hit, miss) = round(&m, &policy, unit);
        let far = within.left.len() * 40;
        let mut g = vec![0.0; far];
        let mut left = 1.0;
        for n in 0..far {
            let renewed: f64 = (1..=n.min(miss.len() - 1)).map(|k| miss[k] * g[n - k]).sum();
            g[n] = hit.get(n).copied().unwrap_or(0.0) + renewed;
            left -= g[n];
        }
        let tail = within.left_after(far - 1);
        assert!((tail - left).abs() < 1e-9, "tail {tail}, summed {left}");
    }

    #[test]
    fn chances_read_both_ways() {
        let m = model(10, 7);
        let (policy, _) = solve(&m, crate::strategy::Kind::Optimal);
        let within = Within::new(&m, &policy);
        for chance in [0.1, 0.5, 0.9, 0.99] {
            let fragments = within.fragments_for(chance);
            assert!(within.chance(fragments) >= chance);
            assert!(within.chance(fragments - f64::from(m.fragment_unit())) < chance);
        }
        assert_eq!(within.chance(-1.0), 0.0);
        // a goal met in almost every round still reads below certain far out
        let easy = model(0, 7);
        let within = Within::new(&easy, &solve(&easy, crate::strategy::Kind::Optimal).0);
        assert!(within.chance(1e7) < 1.0);
        // a goal met from the start needs nothing
        let none = model(0, 0);
        let within = Within::new(&none, &solve(&none, crate::strategy::Kind::Optimal).0);
        assert_eq!(within.chance(0.0), 1.0);
    }
}
