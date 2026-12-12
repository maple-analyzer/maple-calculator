//! Optimal 놀라운 긍정의 혼돈 주문서 (놀긍) strategy toward a score goal, as a Markov decision
//! process. docs/chaos.md is the spec; this follows `solver` (the 주문의 흔적 one) wherever it can.
//!
//! State inside one *level*: (successes s, failures f, score x), x in score units below the
//! target; reaching the target ends the run (scrolls only add, so there is nothing left to do).
//! A level is the pair (free whites left, free innocents left), solved bottom-up as in `solver`.
//!
//! Actions
//!     attempt   remaining > 0. Cost: one 놀긍. w.p. p: s+1 and x+k with chance gain[k];
//!               else f+1.
//!     white     only at remaining == 0 with f > 0: f-1. `solver` proves waiting for that
//!               never hurts; the score changes nothing in the argument.
//!     innocent  back to (0, 0, 0).
//!
//! Successes only grow, so a pass with s descending, then f descending, finds every value an
//! action needs already filled, except the paid white's own loop (closed form, as in `solver`)
//! and the paid innocent's loop back to (0, 0, 0) (exact evaluation of a fixed policy, then
//! policy iteration, as in `solver`).
//!
//! The score lowers nothing and the innocent's value does not depend on it, so at each (s, f)
//! the best action is "innocent below some score, go on from there": `continue_from` reads that
//! score off, and the tests check that the policy has this shape.

use crate::solver::{Action, Components, INNOCENT_FREE, INNOCENT_PAID, SCROLL, WHITE_FREE, WHITE_PAID};

/// (successes, failures, score units).
pub type ChaosState = (usize, usize, usize);

#[derive(Debug, Clone, PartialEq)]
pub struct ChaosParams {
    pub n_slots: usize,
    pub success_rate: f64,
    /// gain[k]: the chance that one success adds k score units.
    pub gain: Vec<f64>,
    /// Score units to reach, at least 1.
    pub target: usize,
    /// Meso per 놀긍, per white and per innocent.
    pub scroll_cost: f64,
    pub white_cost: f64,
    pub innocent_cost: f64,
    pub free_whites: usize,
    pub free_innocents: usize,
}

impl ChaosParams {
    /// Price per unit of each component. Unlike `solver`, `SCROLL` counts scrolls, not traces.
    pub fn prices(&self) -> Components {
        Components([self.scroll_cost, 0.0, self.white_cost, 0.0, self.innocent_cost])
    }
}

/// Where each state sits in a level's arrays.
#[derive(Debug, Clone)]
struct Grid {
    n_slots: usize,
    target: usize,
    /// offsets[s]: the index of (s, 0) among the (s, f) pairs, those with s + f <= n_slots.
    offsets: Vec<usize>,
    /// (k, gain[k]) for the gains that can happen.
    gains: Vec<(usize, f64)>,
    /// The largest gain one success can bring.
    top_gain: usize,
}

impl Grid {
    fn new(params: &ChaosParams) -> Self {
        let n_slots = params.n_slots;
        let mut offsets = Vec::with_capacity(n_slots + 2);
        let mut next = 0;
        for succ in 0..=n_slots + 1 {
            offsets.push(next);
            next += (n_slots + 1).saturating_sub(succ);
        }
        let gains: Vec<(usize, f64)> =
            params.gain.iter().copied().enumerate().filter(|(_, chance)| *chance > 0.0).collect();
        let top_gain = gains.iter().map(|(gain, _)| *gain).max().unwrap_or(0);
        Self { n_slots, target: params.target, offsets, gains, top_gain }
    }

    /// The highest score below the target that `succ` successes can have reached. States
    /// above it never happen, so a sweep leaves them out: most of its saving when the target
    /// is far.
    fn reach(&self, succ: usize) -> usize {
        (succ * self.top_gain).min(self.target - 1)
    }

    fn len(&self) -> usize {
        self.offsets[self.n_slots + 1] * self.target
    }

    fn index(&self, (succ, fail, score): ChaosState) -> usize {
        (self.offsets[succ] + fail) * self.target + score
    }
}

#[derive(Debug, Clone)]
pub struct ChaosLevel {
    values: Vec<Components>,
    actions: Vec<Action>,
}

/// The optimum for one item: the level with every free item still there, and what its
/// choices lead to.
#[derive(Debug, Clone)]
pub struct ChaosSolution {
    pub params: ChaosParams,
    grid: Grid,
    top: ChaosLevel,
    /// The level a free white leads to; None without free whites.
    below_white: Option<ChaosLevel>,
    /// Components of choosing innocent on the top level, the innocent itself included.
    reset: Components,
}

/// Components of a state's value; nothing is left to pay once the target is reached.
fn value(grid: &Grid, values: &[Components], state: ChaosState) -> Components {
    if state.2 >= grid.target { Components::default() } else { values[grid.index(state)] }
}

/// The expectation over one success's gain, landing on (succ, fail) from `score`.
fn after_success(grid: &Grid, values: &[Components], succ: usize, fail: usize, score: usize) -> Components {
    let mut sum = Components::default();
    for &(gain, chance) in &grid.gains {
        sum = sum + chance * value(grid, values, (succ, fail, score + gain));
    }
    sum
}

/// `after_success` for every score at once: a sum of shifted rows, which the compiler
/// vectorises, where the one-state form gathers. This is where a sweep spends its time.
/// Only the scores the successes before it can have reached are worked out.
fn after_success_row(grid: &Grid, values: &[Components], succ: usize, fail: usize) -> Vec<Components> {
    let target = grid.target;
    let base = grid.index((succ, fail, 0));
    let row = &values[base..base + target];
    let len = grid.reach(succ - 1) + 1;
    let mut sum = vec![Components::default(); len];
    for &(gain, chance) in grid.gains.iter().filter(|(gain, _)| *gain < target) {
        let upto = len.min(target - gain);
        for (out, landed) in sum[..upto].iter_mut().zip(&row[gain..]) {
            for (o, l) in out.0.iter_mut().zip(landed.0) {
                *o += chance * l;
            }
        }
    }
    sum
}

/// Components of every legal action at `state`, in the order attempt, white, innocent (None
/// where not legal). The single home of the transition rules.
///
/// values: this level's; (s, f+1, *) must already be filled. success(s', f', x): the
/// expectation of this level's values over one success's gain from x, landing on (s', f').
/// fixed: the policy that follows; only the paid-white loop depends on it.
#[allow(clippy::too_many_arguments)]
fn options(
    params: &ChaosParams,
    grid: &Grid,
    below_white: Option<&ChaosLevel>,
    values: &[Components],
    success: impl Fn(usize, usize, usize) -> Components,
    state: ChaosState,
    reset: Components,
    fixed: Option<&[Action]>,
) -> [Option<(Action, Components)>; 3] {
    let rate = params.success_rate;
    let (succ, fail, score) = state;
    let mut found = [None; 3];
    if grid.n_slots - succ - fail > 0 {
        let attempt = Components::unit(SCROLL, 1.0)
            + rate * success(succ + 1, fail, score)
            + (1.0 - rate) * value(grid, values, (succ, fail + 1, score));
        found[0] = Some((Action::Attempt, attempt));
    } else if fail > 0 {
        let back = (succ, fail - 1, score);
        let white = if let Some(lower) = below_white {
            Components::unit(WHITE_FREE, 1.0) + value(grid, &lower.values, back)
        } else if fixed.is_none_or(|policy| policy[grid.index(back)] == Action::Attempt) {
            // Paid white then attempt from (s, f-1): failing returns here, so solve
            // V = W + c + p E[V(s+1, f-1, x+k)] + (1-p) V for V.
            (Components::unit(WHITE_PAID, 1.0)
                + Components::unit(SCROLL, 1.0)
                + rate * success(succ + 1, fail - 1, score))
                / rate
        } else {
            Components::unit(WHITE_PAID, 1.0) + reset
        };
        found[1] = Some((Action::White, white));
    }
    // Resetting an empty item is never useful.
    if state != (0, 0, 0) {
        found[2] = Some((Action::Innocent, reset));
    }
    found
}

/// Whether `total` is cheaper than `best` by more than rounding: options equal in exact
/// arithmetic tie, whatever order the sums were added in.
fn cheaper(total: f64, best: f64) -> bool {
    total < best - 1e-9 * best.abs().max(1.0)
}

/// One backward pass over a level.
///
/// reset: components of choosing innocent here, the innocent's own cost included.
/// fixed: follow these actions; None picks the cheapest action by total.
fn sweep(
    params: &ChaosParams,
    grid: &Grid,
    below_white: Option<&ChaosLevel>,
    reset: Components,
    fixed: Option<&[Action]>,
) -> ChaosLevel {
    let prices = params.prices();
    let mut values = vec![Components::default(); grid.len()];
    let mut actions = vec![Action::Done; grid.len()];
    for succ in (0..=grid.n_slots).rev() {
        for fail in (0..=grid.n_slots - succ).rev() {
            // The rows one success lands on: (s+1, f) for an attempt, (s+1, f-1) for the paid
            // white's loop. Only the rows this pair can use are worked out.
            let remaining = grid.n_slots - succ - fail;
            let attempt_row = (remaining > 0).then(|| after_success_row(grid, &values, succ + 1, fail));
            let white_row = (remaining == 0 && fail > 0 && below_white.is_none())
                .then(|| after_success_row(grid, &values, succ + 1, fail - 1));
            let success = |to_succ: usize, to_fail: usize, score: usize| {
                debug_assert_eq!(to_succ, succ + 1);
                let row = if to_fail == fail { &attempt_row } else { &white_row };
                row.as_ref().expect("a row this pair uses")[score]
            };
            for score in 0..=grid.reach(succ) {
                let state = (succ, fail, score);
                let mut found =
                    options(params, grid, below_white, &values, success, state, reset, fixed).into_iter().flatten();
                let (choice, chosen) = match fixed {
                    // Innocent, the last option, wins ties: going on at a tie is going on for
                    // nothing (a free 놀긍 on an item that cannot reach the target any more), and
                    // the table then reads as it does for the smallest 놀긍 price. Attempt and
                    // white are never both legal, so no other tie is decided.
                    None => found
                        .reduce(|best, next| {
                            let (old, new) = (best.1.dot(&prices), next.1.dot(&prices));
                            let take = if next.0 == Action::Innocent { !cheaper(old, new) } else { cheaper(new, old) };
                            if take { next } else { best }
                        })
                        .expect("every state below the target has an option"),
                    Some(policy) => {
                        let wanted = policy[grid.index(state)];
                        found.find(|(action, _)| *action == wanted).expect("fixed policy picks a legal action")
                    }
                };
                let at = grid.index(state);
                values[at] = chosen;
                actions[at] = choice;
            }
        }
    }
    ChaosLevel { values, actions }
}

/// Exact value of a fixed policy on a level whose innocents are paid, in one sweep.
///
/// Under a fixed policy every option is linear in the reset R (the paid white's closed form
/// too), so each state's value is V_i = A_i + c_i R, with c_i the chance of resetting before
/// the target. Sweeping with R = base + one unit in INNOCENT_FREE reads both at once: that
/// lane is empty on a level whose innocents are paid (and on the levels below it in the same
/// row), so it holds c_i. Then the start's own value fixes the real R = base + restart, with
/// restart = A_0 + c_0 base looped 1 / (1 - c_0) times, and V_i follows without another sweep.
fn evaluate_paid(params: &ChaosParams, grid: &Grid, below_white: Option<&ChaosLevel>, fixed: &[Action]) -> ChaosLevel {
    let start = grid.index((0, 0, 0));
    let base = Components::unit(INNOCENT_PAID, 1.0);
    let marker = Components::unit(INNOCENT_FREE, 1.0);
    let mut level = sweep(params, grid, below_white, base + marker, Some(fixed));
    // A_i + c_i base: the value with the marker taken out.
    let unmarked = |value: Components| value + (-value[INNOCENT_FREE]) * marker;
    let loop_prob = level.values[start][INNOCENT_FREE];
    assert!(loop_prob < 1.0, "the policy never reaches the target");
    let restart = unmarked(level.values[start]) / (1.0 - loop_prob);
    for succ in 0..=grid.n_slots {
        for fail in 0..=grid.n_slots - succ {
            for score in 0..=grid.reach(succ) {
                let value = &mut level.values[grid.index((succ, fail, score))];
                *value = unmarked(*value) + value[INNOCENT_FREE] * restart;
            }
        }
    }
    level
}

/// Never reset: go on while a slot is open, white while one was lost, innocent only when the
/// item is full of successes short of the target.
fn never_reset(grid: &Grid) -> Vec<Action> {
    let mut actions = vec![Action::Done; grid.len()];
    for succ in 0..=grid.n_slots {
        for fail in 0..=grid.n_slots - succ {
            let action = if succ + fail < grid.n_slots {
                Action::Attempt
            } else if fail > 0 {
                Action::White
            } else {
                Action::Innocent
            };
            for score in 0..grid.target {
                actions[grid.index((succ, fail, score))] = action;
            }
        }
    }
    actions
}

/// The optimal level, and the components of choosing innocent on it. `lower_start`: the start
/// of the level a free innocent leads to; None when innocents are paid.
fn solve_level(
    params: &ChaosParams,
    grid: &Grid,
    below_white: Option<&ChaosLevel>,
    lower_start: Option<Components>,
) -> (ChaosLevel, Components) {
    if let Some(start) = lower_start {
        // Free innocents left: no loop back into this level.
        let reset = Components::unit(INNOCENT_FREE, 1.0) + start;
        return (sweep(params, grid, below_white, reset, None), reset);
    }
    let prices = params.prices();
    let start = grid.index((0, 0, 0));
    let paid = |level: &ChaosLevel| Components::unit(INNOCENT_PAID, 1.0) + level.values[start];
    let mut level = evaluate_paid(params, grid, below_white, &never_reset(grid));
    loop {
        let reset = paid(&level);
        let greedy = sweep(params, grid, below_white, reset, None);
        if greedy.actions == level.actions {
            // A policy that improves on nothing is optimal; evaluating it again gives `level`.
            return (level, reset);
        }
        let improved = evaluate_paid(params, grid, below_white, &greedy.actions);
        let old = level.values[start].dot(&prices);
        let new = improved.values[start].dot(&prices);
        if new >= old - 1e-9 * old.abs().max(1.0) {
            // The reset no longer improves, but `level` may still hold stale actions where the
            // start's value does not look (states it cannot reach, such as every failure of a
            // 100% scroll). The greedy sweep under this reset is optimal at every state.
            return (greedy, reset);
        }
        level = improved;
    }
}

pub fn solve_chaos(params: &ChaosParams) -> ChaosSolution {
    assert!(params.target >= 1, "a target of 0 is reached before any scroll");
    let grid = Grid::new(params);
    let start = grid.index((0, 0, 0));
    // Levels are solved row by row (free innocents), each row by free whites: a level needs
    // the one with a white fewer whole, and only the start of the one with an innocent fewer.
    let mut starts_below: Vec<Components> = Vec::new();
    let mut solved = None;
    for free_innocents in 0..=params.free_innocents {
        let mut starts = Vec::with_capacity(params.free_whites + 1);
        let mut before: Option<ChaosLevel> = None;
        for free_whites in 0..=params.free_whites {
            // No row below the first: its innocents are paid.
            let lower_start = starts_below.get(free_whites).copied();
            let (level, reset) = solve_level(params, &grid, before.as_ref(), lower_start);
            starts.push(level.values[start]);
            if free_innocents == params.free_innocents && free_whites == params.free_whites {
                solved = Some((level, before.take(), reset));
                break;
            }
            before = Some(level);
        }
        starts_below = starts;
    }
    let (top, below_white, reset) = solved.expect("the loops reach the top level");
    ChaosSolution { params: params.clone(), grid, top, below_white, reset }
}

impl ChaosSolution {
    pub fn components(&self, state: ChaosState) -> Components {
        value(&self.grid, &self.top.values, state)
    }

    pub fn total(&self, state: ChaosState) -> f64 {
        self.components(state).dot(&self.params.prices())
    }

    /// The best action at `state`; `Done` once the target is reached.
    pub fn action(&self, state: ChaosState) -> Action {
        if state.2 >= self.grid.target { Action::Done } else { self.top.actions[self.grid.index(state)] }
    }

    /// Expected total meso of each legal action at `state`, optimal play afterwards; empty once
    /// the target is reached.
    pub fn option_totals(&self, state: ChaosState) -> Vec<(Action, f64)> {
        if state.2 >= self.grid.target {
            return Vec::new();
        }
        let prices = self.params.prices();
        let values = &self.top.values;
        let success = |succ: usize, fail: usize, score: usize| after_success(&self.grid, values, succ, fail, score);
        options(
            &self.params,
            &self.grid,
            self.below_white.as_ref(),
            values,
            success,
            state,
            self.reset,
            Some(&self.top.actions),
        )
        .into_iter()
        .flatten()
        .map(|(action, vec)| (action, vec.dot(&prices)))
        .collect()
    }

    /// The highest score below the target that `succ` successes can have reached.
    pub fn reach(&self, succ: usize) -> usize {
        self.grid.reach(succ)
    }

    /// Whether a scroll can fail: at 100% no state with a failure ever happens.
    pub fn can_fail(&self) -> bool {
        self.params.success_rate < 1.0
    }

    /// Whether `succ` successes can have reached the target.
    pub fn reaches_target(&self, succ: usize) -> bool {
        succ * self.grid.top_gain >= self.grid.target
    }

    /// The lowest score at (succ, fail) from which the policy goes on rather than resets; the
    /// target when it resets at every score it can have below that.
    pub fn continue_from(&self, succ: usize, fail: usize) -> usize {
        (0..=self.grid.reach(succ))
            .find(|&score| self.action((succ, fail, score)) != Action::Innocent)
            .unwrap_or(self.grid.target)
    }
}

/// The chance that one run without a reset, every lost slot whited back, reaches `target`:
/// that `n_slots` successes add up to it.
pub fn round_chance(gain: &[f64], n_slots: usize, target: usize) -> f64 {
    // reach[x]: chance of score x so far (capped at the target, the last cell)
    let mut reach = vec![0.0; target + 1];
    reach[0] = 1.0;
    for _ in 0..n_slots {
        let mut next = vec![0.0; target + 1];
        for (score, &chance) in reach.iter().enumerate() {
            if chance == 0.0 {
                continue;
            }
            if score == target {
                next[target] += chance;
                continue;
            }
            for (step, &step_chance) in gain.iter().enumerate() {
                next[(score + step).min(target)] += chance * step_chance;
            }
        }
        reach = next;
    }
    reach[target]
}
