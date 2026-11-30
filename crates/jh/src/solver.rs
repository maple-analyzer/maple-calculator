//! Optimal scroll-trace strategy as a Markov decision process.
//!
//! State inside one *level*: (successes, failures); remaining slots = n_slots - s - f.
//! A level is the pair (free whites left, free innocents left). Using a free item moves to a
//! lower level, so levels form a DAG and are solved bottom-up.
//!
//! Actions
//!     attempt   remaining > 0. Cost: one regular scroll. s+1 w.p. p, else f+1.
//!     white     only offered at remaining == 0 with f > 0: f-1 (one slot back).
//!               Delaying a white until no slot is left never hurts, because using it early
//!               only loses the option of resetting without having spent it.
//!     innocent  back to (0, 0).
//!
//! Cost bookkeeping uses a component vector (see `Components`) so the same pass yields both
//! the total and how many of each scroll are expected; the total is `vec.dot(prices)`.
//!
//! The paid innocent loops back to (0, 0) of the same level. For a fixed policy the value is
//! linear in x = V(0, 0), so V(0, 0) = a / (1 - b) is exact. The optimal policy is found by
//! policy iteration: greedy step against the current x, exact evaluation, repeat.

use std::collections::HashMap;
use std::ops::{Add, Div, Index, Mul, Sub};

pub const SCROLL: usize = 0; // regular scroll traces
pub const WHITE_FREE: usize = 1;
pub const WHITE_PAID: usize = 2;
pub const INNOCENT_FREE: usize = 3;
pub const INNOCENT_PAID: usize = 4;
const N_COMPONENTS: usize = 5;

/// Expected usage per component, indexed by the constants above.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Components(pub [f64; N_COMPONENTS]);

impl Components {
    pub fn unit(index: usize, amount: f64) -> Self {
        let mut vec = Self::default();
        vec.0[index] = amount;
        vec
    }

    pub fn dot(&self, other: &Self) -> f64 {
        self.0.iter().zip(other.0.iter()).map(|(a, b)| a * b).sum()
    }
}

impl Index<usize> for Components {
    type Output = f64;
    fn index(&self, index: usize) -> &f64 {
        &self.0[index]
    }
}

impl Add for Components {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + other.0[i]))
    }
}

impl Sub for Components {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] - other.0[i]))
    }
}

impl Mul<Components> for f64 {
    type Output = Components;
    fn mul(self, vec: Components) -> Components {
        Components(vec.0.map(|x| self * x))
    }
}

impl Div<f64> for Components {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self(self.0.map(|x| x / divisor))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Attempt,
    White,
    Innocent,
    Done,
}

pub type State = (usize, usize);
pub type LevelKey = (usize, usize); // (free whites left, free innocents left)
pub type Actions = HashMap<State, Action>;

#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    pub n_slots: usize,
    pub success_rate: f64,
    pub scroll_cost: f64,
    pub white_cost: f64,
    pub innocent_cost: f64,
    pub free_whites: usize,
    pub free_innocents: usize,
}

impl Params {
    pub fn prices(&self) -> Components {
        Components([1.0, 0.0, self.white_cost, 0.0, self.innocent_cost])
    }
}

#[derive(Debug, Clone)]
pub struct Level {
    pub values: HashMap<State, Components>,
    pub actions: Actions,
}

#[derive(Debug, Clone)]
pub struct Solution {
    pub params: Params,
    pub levels: HashMap<LevelKey, Level>,
}

impl Solution {
    pub fn top(&self) -> &Level {
        &self.levels[&(self.params.free_whites, self.params.free_innocents)]
    }

    pub fn components(&self, state: State) -> Components {
        self.top().values[&state]
    }

    pub fn total(&self, state: State) -> f64 {
        self.components(state).dot(&self.params.prices())
    }
}

/// Components of 'innocent' on level `key`.
///
/// A free innocent drops to the level with one fewer; a paid one restarts this level at
/// `own_start` = V(0, 0) of this level.
fn reset_value(key: LevelKey, levels: &HashMap<LevelKey, Level>, own_start: Components) -> Components {
    let (free_whites, free_innocents) = key;
    if free_innocents > 0 {
        let lower = &levels[&(free_whites, free_innocents - 1)];
        Components::unit(INNOCENT_FREE, 1.0) + lower.values[&(0, 0)]
    } else {
        Components::unit(INNOCENT_PAID, 1.0) + own_start
    }
}

/// Components of every legal action at `state`, in the order attempt, white, innocent.
/// The single home of the transition rules.
///
/// values: this level's values; (s+1, *) and (s, f+1) must already be filled.
/// fixed: the policy that follows; only the paid-white loop below depends on it.
fn options(
    params: &Params,
    key: LevelKey,
    levels: &HashMap<LevelKey, Level>,
    values: &HashMap<State, Components>,
    state: State,
    reset: Components,
    fixed: Option<&Actions>,
) -> Vec<(Action, Components)> {
    let (n_slots, rate) = (params.n_slots, params.success_rate);
    let (free_whites, free_innocents) = key;
    let (succ, fail) = state;
    let mut found = Vec::new();
    if n_slots - succ - fail > 0 {
        let attempt = Components::unit(SCROLL, params.scroll_cost)
            + rate * values[&(succ + 1, fail)]
            + (1.0 - rate) * values[&(succ, fail + 1)];
        found.push((Action::Attempt, attempt));
    } else if free_whites > 0 {
        let lower = &levels[&(free_whites - 1, free_innocents)];
        let white = Components::unit(WHITE_FREE, 1.0) + lower.values[&(succ, fail - 1)];
        found.push((Action::White, white));
    } else if fixed.is_none_or(|policy| policy[&(succ, fail - 1)] == Action::Attempt) {
        // Paid white then attempt from (s, f-1): failing returns here, so solve
        // V = W + c + p V(s+1, f-1) + (1-p) V for V.
        let white = (Components::unit(WHITE_PAID, 1.0)
            + Components::unit(SCROLL, params.scroll_cost)
            + rate * values[&(succ + 1, fail - 1)])
            / rate;
        found.push((Action::White, white));
    } else {
        found.push((Action::White, Components::unit(WHITE_PAID, 1.0) + reset));
    }
    // Added last so it loses ties; resetting an empty item is never useful.
    if state != (0, 0) {
        found.push((Action::Innocent, reset));
    }
    found
}

/// One backward pass over the (s, f) grid of a single level.
///
/// reset: components of choosing 'innocent' here, the innocent's own cost included.
/// fixed: follow these actions; None picks the cheapest action by total.
fn sweep(
    params: &Params,
    key: LevelKey,
    levels: &HashMap<LevelKey, Level>,
    reset: Components,
    fixed: Option<&Actions>,
) -> Level {
    let n_slots = params.n_slots;
    let prices = params.prices();
    let mut values = HashMap::from([((n_slots, 0), Components::default())]);
    let mut actions = Actions::from([((n_slots, 0), Action::Done)]);

    // s descending; within s, f descending, so (s+1, *) and (s, f+1) are always ready.
    for succ in (0..n_slots).rev() {
        for fail in (0..=n_slots - succ).rev() {
            let state = (succ, fail);
            let found = options(params, key, levels, &values, state, reset, fixed);
            let (choice, value) = match fixed {
                // Strict `<` keeps the first of equal options, so innocent loses ties.
                None => found
                    .into_iter()
                    .reduce(|best, next| if next.1.dot(&prices) < best.1.dot(&prices) { next } else { best })
                    .expect("every non-final state has an option"),
                Some(policy) => {
                    let wanted = policy[&state];
                    found.into_iter().find(|(action, _)| *action == wanted).expect("fixed policy picks a legal action")
                }
            };
            values.insert(state, value);
            actions.insert(state, choice);
        }
    }
    Level { values, actions }
}

/// Exact value of a fixed policy on a level whose innocents are paid.
fn evaluate_paid_level(params: &Params, key: LevelKey, levels: &HashMap<LevelKey, Level>, fixed: &Actions) -> Level {
    let base = Components::unit(INNOCENT_PAID, 1.0);
    // Probe with a unit marker in SCROLL to read how often the policy loops back to (0, 0).
    let at_zero = sweep(params, key, levels, base, Some(fixed)).values[&(0, 0)];
    let marked = base + Components::unit(SCROLL, 1.0);
    let at_one = sweep(params, key, levels, marked, Some(fixed)).values[&(0, 0)];
    let loop_prob = at_one[SCROLL] - at_zero[SCROLL];
    let restart = at_zero / (1.0 - loop_prob);
    sweep(params, key, levels, base + restart, Some(fixed))
}

fn solve_level(params: &Params, key: LevelKey, levels: &HashMap<LevelKey, Level>, fixed: Option<&Actions>) -> Level {
    if key.1 > 0 {
        // Free innocents left: no loop back into this level.
        let reset = reset_value(key, levels, Components::default());
        return sweep(params, key, levels, reset, fixed);
    }
    if let Some(policy) = fixed {
        return evaluate_paid_level(params, key, levels, policy);
    }

    // Policy iteration, starting from "never reset".
    let prices = params.prices();
    let never_reset = threshold_actions(params.n_slots, params.n_slots);
    let mut level = evaluate_paid_level(params, key, levels, &never_reset);
    loop {
        let reset = reset_value(key, levels, level.values[&(0, 0)]);
        let greedy = sweep(params, key, levels, reset, None).actions;
        let improved = evaluate_paid_level(params, key, levels, &greedy);
        let old = level.values[&(0, 0)].dot(&prices);
        let new = improved.values[&(0, 0)].dot(&prices);
        if new >= old - 1e-9 * old.abs().max(1.0) {
            return level;
        }
        level = improved;
    }
}

fn solve(params: &Params, fixed: Option<&Actions>) -> Solution {
    let mut levels = HashMap::new();
    for free_innocents in 0..=params.free_innocents {
        for free_whites in 0..=params.free_whites {
            let key = (free_whites, free_innocents);
            let level = solve_level(params, key, &levels, fixed);
            levels.insert(key, level);
        }
    }
    Solution { params: params.clone(), levels }
}

pub fn solve_optimal(params: &Params) -> Solution {
    solve(params, None)
}

/// Expected total traces of each legal action at `state`, optimal play afterwards.
pub fn option_totals(solution: &Solution, state: State) -> Vec<(Action, f64)> {
    let params = &solution.params;
    if state.0 == params.n_slots {
        return Vec::new();
    }
    let key = (params.free_whites, params.free_innocents);
    let top = solution.top();
    let reset = reset_value(key, &solution.levels, top.values[&(0, 0)]);
    let prices = params.prices();
    options(params, key, &solution.levels, &top.values, state, reset, Some(&top.actions))
        .into_iter()
        .map(|(action, vec)| (action, vec.dot(&prices)))
        .collect()
}

/// The rule of thumb: reset as soon as failures exceed max_failures, else keep going.
pub fn threshold_actions(n_slots: usize, max_failures: usize) -> Actions {
    let mut actions = Actions::from([((n_slots, 0), Action::Done)]);
    for succ in 0..n_slots {
        for fail in 0..=n_slots - succ {
            let remaining = n_slots - succ - fail;
            let action = if fail > max_failures {
                Action::Innocent
            } else if remaining > 0 {
                Action::Attempt
            } else {
                Action::White
            };
            actions.insert((succ, fail), action);
        }
    }
    actions
}

pub fn evaluate_threshold(params: &Params, max_failures: usize) -> Solution {
    solve(params, Some(&threshold_actions(params.n_slots, max_failures)))
}
