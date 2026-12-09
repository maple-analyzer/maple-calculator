//! Expectations under a stationary policy, and the policy minimising expected cost.
//!
//! For a fixed policy every expectation is a linear system over the transient stars:
//!
//! ```text
//! V(s) = sum over edges e of P(e) * (r(e) + V(next(e))),    V(target) = 0
//! ```
//!
//! solved in `f64` with one step of iterative refinement. The variance follows the same
//! system with a nonnegative reward (law of total variance), so it never cancels:
//!
//! ```text
//! Var(s) = sum over e of P(e) * ((r(e) + V(next(e)) - V(s))^2 + Var(next(e)))
//! ```

use crate::game::{Action, Exit, Model};

/// Choices where the model offers two options, as star bit masks; a fixed (single-option)
/// star ignores its bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Policy {
    /// Stars attempted with destroy protection.
    pub protect: u64,
    /// Destroyed-at stars that recover instead of restarting.
    pub recover: u64,
}

fn has(mask: u64, s: usize) -> bool {
    mask >> s & 1 == 1
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub prob: f64,
    pub to: usize,
    pub meso: i64,
    pub spare_items: u32,
    /// 1 on a destroy edge.
    pub destroyed: u32,
}

pub fn action_for(model: &Model, s: usize, policy: Policy) -> &Action {
    let options = &model.actions[s];
    if has(policy.protect, s) && options.len() > 1 { &options[1] } else { &options[0] }
}

pub fn exit_for(model: &Model, s: usize, policy: Policy) -> &Exit {
    let options = &model.exits[s];
    if has(policy.recover, s) && options.len() > 1 { &options[1] } else { &options[0] }
}

/// Outcomes of one attempt at `s`; a destroy edge already includes the chosen exit.
pub fn edges(model: &Model, s: usize, policy: Policy) -> Vec<Edge> {
    let a = action_for(model, s, policy);
    let mut out = vec![Edge { prob: a.success.to_f64(), to: a.up, meso: a.cost, spare_items: 0, destroyed: 0 }];
    if !a.fail.is_zero() {
        out.push(Edge { prob: a.fail.to_f64(), to: s, meso: a.cost, spare_items: 0, destroyed: 0 });
    }
    if !a.destroy.is_zero() {
        let x = exit_for(model, s, policy);
        out.push(Edge {
            prob: a.destroy.to_f64(),
            to: x.to,
            meso: a.cost + x.meso,
            spare_items: x.spare_items,
            destroyed: 1,
        });
    }
    out
}

/// Solves `m x = r` by Gaussian elimination with partial pivoting.
pub(crate) fn gauss(m: &[Vec<f64>], r: &[f64]) -> Vec<f64> {
    let n = r.len();
    let mut a: Vec<Vec<f64>> = m.iter().zip(r).map(|(row, &x)| row.iter().copied().chain([x]).collect()).collect();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).expect("rows");
        a.swap(col, pivot);
        let inv = 1.0 / a[col][col];
        for x in &mut a[col] {
            *x *= inv;
        }
        let pivot_row = a[col].clone();
        for (r, row) in a.iter_mut().enumerate() {
            let f = row[col];
            if r != col && f != 0.0 {
                for (x, y) in row.iter_mut().zip(&pivot_row) {
                    *x -= f * y;
                }
            }
        }
    }
    a.iter().map(|row| row[n]).collect()
}

/// `gauss` plus one refinement step on the residual, for the badly conditioned 25성+ chains.
pub(crate) fn solve_refined(m: &[Vec<f64>], r: &[f64]) -> Vec<f64> {
    let mut x = gauss(m, r);
    let residual: Vec<f64> =
        m.iter().zip(r).map(|(row, &ri)| ri - row.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>()).collect();
    for (xi, d) in x.iter_mut().zip(gauss(m, &residual)) {
        *xi += d;
    }
    x
}

/// Solution of `V = r + P V` over the transient stars, indexed by star (the target and the
/// stars below the model read 0).
pub fn solve(model: &Model, policy: Policy, reward: impl Fn(usize, &Edge) -> f64) -> Vec<f64> {
    let low = model.states[0];
    let n = model.states.len();
    let target = model.case.target;
    let mut m = vec![vec![0.0; n]; n];
    let mut r = vec![0.0; n];
    for (i, &s) in model.states.iter().enumerate() {
        m[i][i] += 1.0;
        for e in edges(model, s, policy) {
            r[i] += e.prob * reward(s, &e);
            if e.to != target {
                m[i][e.to - low] -= e.prob;
            }
        }
    }
    let x = solve_refined(&m, &r);
    let mut values = vec![0.0; target + 1];
    values[low..target].copy_from_slice(&x);
    values
}

/// Expectations from the case's start (a destroyed start includes its exit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Meso + spare items * spare value.
    pub cost: f64,
    pub meso: f64,
    pub spare_items: f64,
    pub destroyed: f64,
    pub attempts: f64,
    pub variance: f64,
}

impl Summary {
    pub fn sd(&self) -> f64 {
        self.variance.max(0.0).sqrt()
    }
}

/// (meso, spare items) spent before the first attempt, the same on every path, and the star
/// of that attempt: a destroyed start's exit, else nothing.
pub fn entry(model: &Model, policy: Policy) -> (i64, u32, usize) {
    let case = &model.case;
    if !case.destroyed {
        return (0, 0, case.start);
    }
    let x = exit_for(model, case.start, policy);
    (x.meso, x.spare_items, x.to)
}

/// Expectations under `policy`, and the expected cost from every star.
pub fn evaluate(model: &Model, policy: Policy) -> (Summary, Vec<f64>) {
    let total = |e: &Edge| model.total(e.meso, e.spare_items) as f64;
    let v = solve(model, policy, |_, e| total(e));
    let meso = solve(model, policy, |_, e| e.meso as f64);
    let items = solve(model, policy, |_, e| f64::from(e.spare_items));
    let destroyed = solve(model, policy, |_, e| f64::from(e.destroyed));
    let attempts = solve(model, policy, |_, _| 1.0);
    let var = solve(model, policy, |s, e| (total(e) + v[e.to] - v[s]).powi(2));

    let (first_meso, first_items, to) = entry(model, policy);
    let summary = Summary {
        cost: model.total(first_meso, first_items) as f64 + v[to],
        meso: first_meso as f64 + meso[to],
        spare_items: f64::from(first_items) + items[to],
        destroyed: destroyed[to],
        attempts: attempts[to],
        variance: var[to],
    };
    (summary, v)
}

/// A switch must beat the current choice by this share, so float noise never flips a tie.
const IMPROVE: f64 = 1e-12;

fn better(new: f64, old: f64) -> bool {
    new < old - IMPROVE * old.abs()
}

/// Policy iteration for the least expected cost, over the choices the model leaves open.
/// Ties keep the cheaper default (no protection, restart).
pub fn optimal(model: &Model) -> Policy {
    let mut policy = Policy::default();
    loop {
        let v = solve(model, policy, |_, e| model.total(e.meso, e.spare_items) as f64);
        let q = |s: usize, p: Policy| -> f64 {
            edges(model, s, p).iter().map(|e| e.prob * (model.total(e.meso, e.spare_items) as f64 + v[e.to])).sum()
        };
        let mut new = policy;
        for &s in &model.states {
            if model.actions[s].len() < 2 {
                continue;
            }
            let bit = 1u64 << s;
            let on = q(s, Policy { protect: policy.protect | bit, ..policy });
            let off = q(s, Policy { protect: policy.protect & !bit, ..policy });
            if has(policy.protect, s) && better(off, on) {
                new.protect &= !bit;
            } else if !has(policy.protect, s) && better(on, off) {
                new.protect |= bit;
            }
        }
        for (s, options) in model.exits.iter().enumerate() {
            if options.len() < 2 {
                continue;
            }
            let [restart, recover] =
                [&options[0], &options[1]].map(|x| model.total(x.meso, x.spare_items) as f64 + v[x.to]);
            let bit = 1u64 << s;
            if has(policy.recover, s) && better(restart, recover) {
                new.recover &= !bit;
            } else if !has(policy.recover, s) && better(recover, restart) {
                new.recover |= bit;
            }
        }
        if new == policy {
            return policy;
        }
        policy = new;
    }
}
