//! The three strategies and what each costs.
//!
//! Every strategy presses until the goal is met and stops there, and resets at the end of a
//! round that missed it. They differ only in when else they reset (always at `reset_after`
//! attempts or more):
//! - `Naive`: never.
//! - `Doomed`: as soon as the attempts left can no longer meet the goal.
//! - `Optimal`: whenever a reset costs less in expectation than pressing on.
//!
//! A strategy is a reset set over the states, so rounds are independent and alike: with `q`
//! the chance that a round meets the goal, the total is the round's expectation over `q`
//! (renewal), and the resets are `1/q - 1`.
//!
//! The optimal strategy minimises the expected meso (fragments at the fragment price plus
//! resets). Given the expected total `R` from a fresh round, backward induction picks, at
//! each state where a reset is allowed, the cheaper of `reset + R` and pressing on. `R`
//! itself is found by Dinkelbach's iteration: start from the naive strategy's total, solve,
//! take the new strategy's total, and repeat until the strategy stops changing. Each step
//! lowers `R`; ties keep pressing, so the iteration cannot cycle.

use crate::game::{Model, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Naive,
    Doomed,
    Optimal,
}

/// Every kind, in declaration order, so `kind as usize` indexes per-kind arrays.
pub const KINDS: [Kind; 3] = [Kind::Naive, Kind::Doomed, Kind::Optimal];

/// Where a strategy resets: `reset[model.index(s)]`, the round's end that missed the goal
/// included (every strategy resets there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    reset: Vec<bool>,
}

impl Policy {
    pub fn resets_at(&self, model: &Model, s: State) -> bool {
        self.reset[model.index(s)]
    }

    /// What the strategy does with `n` attempts used and the main at `main`. Those two fix the
    /// sum of the subs, so the states left differ only in the larger sub.
    pub fn step(&self, model: &Model, n: usize, main: usize) -> Step {
        // the states of this layer and main level, the larger sub ascending
        let states: Vec<State> = model.layers[n].iter().copied().filter(|s| s.main == main).collect();
        if states.is_empty() {
            return Step::None;
        }
        let goal = model.case.goal;
        if states.iter().all(|&s| goal.met(s)) {
            return Step::Done;
        }
        let kept: Vec<usize> = states.iter().filter(|&&s| !self.resets_at(model, s)).map(|s| s.big).collect();
        match kept.first() {
            None => Step::Reset,
            Some(_) if kept.len() == states.len() => Step::Press,
            Some(&from) => {
                // the larger sub kept from a level up: `tests::optimal_steps_are_thresholds`
                debug_assert_eq!(kept.len(), states.last().map_or(0, |s| s.big) - from + 1, "not a threshold");
                Step::PressFrom(from)
            }
        }
    }
}

/// What a strategy does at a number of attempts and a main level (`Policy::step`); the goal
/// met counts as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// No state has these attempts and this main level.
    None,
    /// Every state here meets the goal.
    Done,
    Press,
    Reset,
    /// Press on when the larger sub is at this level or above, reset below it.
    PressFrom(usize),
}

/// What a strategy costs until the goal is met, and what pressing the rest of that round
/// would add.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// Expected meso until the goal: fragments at their price, plus resets.
    pub meso: f64,
    pub fragments: f64,
    pub resets: f64,
    pub attempts: f64,
    /// Given the goal met, expected fragments to press the rest of that round.
    pub finish_fragments: f64,
    /// Given the goal met and the round pressed to its end, expected (main, big sub, small sub).
    pub final_levels: [f64; 3],
}

/// A strategy and its expectations.
pub fn solve(model: &Model, kind: Kind) -> (Policy, Outcome) {
    let pol = match kind {
        Kind::Naive => fixed(model, |_| false),
        Kind::Doomed => {
            let goal = model.case.goal;
            fixed(model, |s| !goal.reachable(s, model.attempts - s.attempts()))
        }
        Kind::Optimal => return optimal(model),
    };
    let out = evaluate(model, &pol);
    (pol, out)
}

/// The strategy that resets where `reset` says, where a reset is allowed.
fn fixed(model: &Model, reset: impl Fn(State) -> bool) -> Policy {
    let mut out = vec![false; model.size()];
    for s in model.layers.iter().flatten() {
        let at_end = s.attempts() == model.attempts;
        out[model.index(*s)] = !model.case.goal.met(*s) && (at_end || (model.can_reset(*s) && reset(*s)));
    }
    Policy { reset: out }
}

/// The best response to a fresh round costing `fresh` meso: backward induction.
fn respond(model: &Model, fresh: f64) -> Policy {
    let goal = model.case.goal;
    let reset_total = model.case.reset_meso + fresh;
    let mut value = vec![0.0; model.size()];
    let mut reset = vec![false; model.size()];
    for (n, layer) in model.layers.iter().enumerate().rev() {
        for &s in layer {
            let i = model.index(s);
            value[i] = if goal.met(s) {
                0.0
            } else if n == model.attempts {
                reset[i] = true;
                reset_total
            } else {
                let press = model.attempt_meso(s) + model.next(s).map(|(p, t)| p * value[model.index(t)]).sum::<f64>();
                reset[i] = model.can_reset(s) && reset_total < press;
                if reset[i] { reset_total } else { press }
            };
        }
    }
    Policy { reset }
}

fn optimal(model: &Model) -> (Policy, Outcome) {
    let (mut current, mut out) = solve(model, Kind::Naive);
    // Dinkelbach converges in a handful of steps; the bound only guards against a bug
    for _ in 0..100 {
        let next = respond(model, out.meso);
        if next == current {
            break;
        }
        let next_out = evaluate(model, &next);
        if next_out.meso >= out.meso {
            break;
        }
        (current, out) = (next, next_out);
    }
    (current, out)
}

/// The strategy's expectations, from one forward pass over a round. Mass before the goal
/// (`open`) pays and moves until it meets the goal or is reset (`fail`, the round's end
/// included); mass past the goal (`done`) is pressed on to the end, for what finishing the
/// round would add. Resets per success are `fail / success`, exactly 0 when no round fails.
pub fn evaluate(model: &Model, policy: &Policy) -> Outcome {
    let goal = model.case.goal;
    let mut open = vec![0.0; model.size()];
    let mut done = vec![0.0; model.size()];
    open[model.index(State::default())] = 1.0;
    let (mut success, mut fail, mut fragments, mut attempts) = (0.0, 0.0, 0.0, 0.0);
    let (mut finish, mut levels) = (0.0, [0.0; 3]);
    for (n, layer) in model.layers.iter().enumerate() {
        for &s in layer {
            let i = model.index(s);
            if open[i] > 0.0 && goal.met(s) {
                success += open[i];
                done[i] += open[i];
                open[i] = 0.0;
            }
            if open[i] > 0.0 && policy.reset[i] {
                fail += open[i];
            } else if open[i] > 0.0 {
                fragments += open[i] * model.fragments(s);
                attempts += open[i];
                for (p, t) in model.next(s) {
                    open[model.index(t)] += open[i] * p;
                }
            }
            if done[i] > 0.0 {
                if n == model.attempts {
                    for (sum, level) in levels.iter_mut().zip([s.main, s.big, s.small]) {
                        *sum += done[i] * level as f64;
                    }
                } else {
                    finish += done[i] * model.fragments(s);
                    for (p, t) in model.next(s) {
                        done[model.index(t)] += done[i] * p;
                    }
                }
            }
        }
    }
    let case = model.case;
    let resets = fail / success;
    Outcome {
        meso: fragments / success * case.fragment_meso + resets * case.reset_meso,
        fragments: fragments / success,
        resets,
        attempts: attempts / success,
        finish_fragments: finish / success,
        final_levels: levels.map(|sum| sum / success),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Tables;
    use crate::game::{Case, Goal};

    fn model(main: usize, sub: usize, fragment_meso: f64, event: bool) -> Model {
        let case = Case { goal: Goal { main, sub }, fragment_meso, reset_meso: 10_000_000.0, event };
        Model::new(&Tables::load(), case).unwrap()
    }

    fn costs(m: &Model) -> [f64; 3] {
        KINDS.map(|kind| solve(m, kind).1.meso)
    }

    /// The main level's distribution after a whole naive round: the published chances.
    #[test]
    fn main_levels_after_a_round() {
        let m = model(0, 0, 1.0, false);
        let mut mass = vec![0.0; m.size()];
        mass[m.index(State::default())] = 1.0;
        for layer in &m.layers[..m.attempts] {
            for &s in layer {
                for (p, t) in m.next(s) {
                    mass[m.index(t)] += mass[m.index(s)] * p;
                }
            }
        }
        let mut by_main = vec![0.0; m.max_level + 1];
        for &s in &m.layers[m.attempts] {
            by_main[s.main] += mass[m.index(s)];
        }
        let percent = |level: usize| (by_main[level] * 1e6).round() / 1e4;
        assert_eq!([percent(10), percent(9), percent(8), percent(7)], [0.1163, 1.3055, 5.8161, 13.8499]);
    }

    /// The design discussion's numbers (a Python sketch, reset = 2 fragments), in fragments.
    #[test]
    fn matches_the_sketch() {
        let cases = [
            ((10, 7, false), [813_117.0, 490_531.0, 408_093.0]),
            ((10, 7, true), [386_389.0, 234_072.0, 196_274.0]),
            ((7, 0, false), [1438.0, 1316.0, 1147.0]),
            ((7, 0, true), [1163.0, 1066.0, 939.0]),
            ((7, 8, false), [3033.0, 2649.0, 2393.0]),
            ((7, 8, true), [2582.0, 2258.0, 2069.0]),
            ((8, 0, false), [4394.0, 3773.0, 3049.0]),
            ((8, 0, true), [3063.0, 2643.0, 2178.0]),
        ];
        for ((main, sub, event), want) in cases {
            let got = costs(&model(main, sub, 5_000_000.0, event)).map(|meso| (meso / 5_000_000.0).round());
            assert_eq!(got, want, "goal {main}/{sub}, event {event}");
        }
    }

    #[test]
    fn optimal_is_cheapest() {
        for event in [false, true] {
            for main in 0..=10 {
                for sub in 0..=10 {
                    let m = model(main, sub, 7_000_000.0, event);
                    let [naive, doomed, best] = costs(&m);
                    let slack = 1e-9 * naive;
                    assert!(best <= doomed + slack && doomed <= naive + slack, "{main}/{sub}: {naive} {doomed} {best}");
                    // no strategy beats the optimal one's own best response
                    let again = evaluate(&m, &respond(&m, best)).meso;
                    assert!(again >= best - slack, "{main}/{sub}: {again} < {best}");
                }
            }
        }
    }

    #[test]
    fn goal_met_from_the_start_costs_nothing() {
        let m = model(0, 0, 7_000_000.0, false);
        let out = solve(&m, Kind::Optimal).1;
        assert_eq!((out.meso, out.resets), (0.0, 0.0));
        // finishing is the whole naive round
        assert!((out.final_levels.iter().sum::<f64>() - m.attempts as f64).abs() < 1e-9);
        assert!(out.finish_fragments > 0.0);
    }

    #[test]
    fn finished_rounds_have_every_level() {
        let m = model(7, 8, 7_000_000.0, false);
        for kind in KINDS {
            let out = solve(&m, kind).1;
            let [main, big, small] = out.final_levels;
            assert!((main + big + small - m.attempts as f64).abs() < 1e-9);
            assert!(main >= 7.0 && big >= 8.0 && small <= big);
        }
    }

    /// The optimal strategy resets below a level of the larger sub and presses on from it, for
    /// every goal, with the event and without, and reset costs from free to dear.
    #[test]
    fn optimal_steps_are_thresholds() {
        let tables = Tables::load();
        for reset_meso in [0.0, 10_000_000.0, 1e9, 1e11] {
            for event in [false, true] {
                for main in 0..=tables.max_level {
                    for sub in 0..=tables.max_level {
                        let case = Case { goal: Goal { main, sub }, fragment_meso: 7_000_000.0, reset_meso, event };
                        let Ok(m) = Model::new(&tables, case) else { continue };
                        let (pol, _) = solve(&m, Kind::Optimal);
                        for n in m.reset_after..m.attempts {
                            for level in 0..=m.max_level {
                                // along the larger sub, once kept always kept
                                let resets: Vec<bool> = m.layers[n]
                                    .iter()
                                    .filter(|s| s.main == level && !m.case.goal.met(**s))
                                    .map(|&s| pol.resets_at(&m, s))
                                    .collect();
                                let ok = resets.windows(2).all(|w| w[0] || !w[1]);
                                assert!(ok, "{main}/{sub} {reset_meso} {event}: {n} {level}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn steps_of_a_known_goal() {
        let m = model(10, 7, 7_000_000.0, false);
        let (pol, _) = solve(&m, Kind::Optimal);
        assert_eq!(pol.step(&m, 10, 3), Step::Reset);
        assert_eq!(pol.step(&m, 10, 4), Step::PressFrom(4));
        assert_eq!(pol.step(&m, 10, 5), Step::Press);
        assert_eq!(pol.step(&m, 14, 5), Step::PressFrom(7));
        assert_eq!(pol.step(&m, 19, 10), Step::PressFrom(6));
        assert_eq!(pol.step(&m, 12, 13), Step::None);
        // with the main at 0 after 10 attempts the larger sub is 5 or more: a sub goal of 3 is met
        let easy = model(0, 3, 7_000_000.0, false);
        assert_eq!(solve(&easy, Kind::Optimal).0.step(&easy, 10, 0), Step::Done);
    }

    /// A seeded simulation of the optimal strategy agrees with its expectation.
    #[test]
    fn simulation_agrees() {
        let m = model(7, 0, 7_000_000.0, false);
        let (pol, want) = solve(&m, Kind::Optimal);
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut uniform = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let runs = 200_000;
        let mut total = 0.0;
        for _ in 0..runs {
            let mut s = State::default();
            loop {
                if m.case.goal.met(s) {
                    break;
                }
                if pol.resets_at(&m, s) {
                    total += m.case.reset_meso;
                    s = State::default();
                    continue;
                }
                total += m.attempt_meso(s);
                let mut u = uniform();
                for (p, t) in m.next(s) {
                    s = t;
                    if u < p {
                        break;
                    }
                    u -= p;
                }
            }
        }
        let mean = total / runs as f64;
        assert!((mean / want.meso - 1.0).abs() < 0.01, "simulated {mean}, expected {}", want.meso);
    }
}
