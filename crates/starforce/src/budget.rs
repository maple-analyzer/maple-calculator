//! The cost distribution of a fixed policy, on a lattice of `unit` meso.
//!
//! `F(s, b)` = P(reach the target from star `s` spending at most `b` lattice units). Each cost
//! is put on the lattice by one of three roundings:
//!
//! - `Up`: rounded up. Paths only get dearer, so `F` is a lower bound of the true CDF.
//! - `Down`: rounded down; an upper bound. Together they bracket the truth.
//! - `Split`: a cost of `q + f` units goes to `q` with chance `1 - f` and `q + 1` with chance
//!   `f`. Every cost keeps its exact mean, so the total keeps its exact mean; the point
//!   estimate.
//!
//! The bracket is about (number of rounded costs) * unit wide, so costs are rounded as rarely
//! as possible. A star is *easy* when the policy's attempt there cannot destroy: the item
//! stays until it succeeds, so its spend there is `cost * N`, `N` geometric, and it then moves
//! to a fixed star. A run of easy stars is therefore a fixed path. An easy star the item can
//! enter becomes a node with one edge, the whole path to the first hard star (or the target):
//! the path's `cost_s * N_s` terms, each put on a fine lattice (`unit / FINE`) once,
//! convolved, and rounded to `unit` once. The other easy stars drop out.
//!
//! The lattice DP then runs over the nodes, budget by budget. An edge part of `k >= 1` units
//! reads earlier budgets only; the parts that round to 0 units link nodes at the same budget,
//! solved through the fixed inverse of `I - A`.
//!
//! Mirrors `verify/budget.py`; `tests/parity.rs` holds the two to the same numbers.

use crate::expect::{Policy, Summary, action_for, edges, exit_for, gauss};
use crate::game::{Action, Model};

/// One lattice step is at least this many meso (user decision).
pub const MIN_UNIT: i64 = 10_000_000;
/// Aimed bracket width (meso) as a share of the mean.
pub const PRECISION: f64 = 0.005;
/// Hard states * steps, the time budget.
pub const MAX_CELLS: f64 = 2_000_000.0;
/// The curve is drawn up to its 99% point.
pub const STOP: f64 = 0.99;
/// Fine lattice steps per unit, for the easy paths.
pub const FINE: i64 = 100;
/// Attempts at an easy star are listed until this much chance is left.
pub const TAIL: f64 = 1e-16;
/// Zeros a kernel segment may hold inside before it is split in two.
const GAP: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Up,
    Down,
    Split,
}

pub const ROUNDINGS: [Rounding; 3] = [Rounding::Up, Rounding::Down, Rounding::Split];

/// (weight, lattice units) pairs for one cost.
fn quantize(meso: i64, unit: i64, rounding: Rounding) -> Vec<(f64, usize)> {
    let (q, r) = (meso.div_euclid(unit) as usize, meso.rem_euclid(unit));
    match rounding {
        Rounding::Up => vec![(1.0, q + usize::from(r > 0))],
        Rounding::Down => vec![(1.0, q)],
        Rounding::Split if r == 0 => vec![(1.0, q)],
        Rounding::Split => {
            let f = r as f64 / unit as f64;
            vec![(1.0 - f, q), (f, q + 1)]
        }
    }
}

fn add_at(pmf: &mut Vec<f64>, k: usize, w: f64) {
    if pmf.len() <= k {
        pmf.resize(k + 1, 0.0);
    }
    pmf[k] += w;
}

/// Dense pmf over lattice steps of `step` meso, from weighted meso amounts.
fn lattice(meso: &[i64], weight: &[f64], step: i64, rounding: Rounding) -> Vec<f64> {
    let mut pmf = vec![0.0];
    for (&m, &w) in meso.iter().zip(weight) {
        for (f, k) in quantize(m, step, rounding) {
            add_at(&mut pmf, k, w * f);
        }
    }
    pmf
}

fn add(x: &[f64], y: &[f64]) -> Vec<f64> {
    let (long, short) = if x.len() >= y.len() { (x, y) } else { (y, x) };
    let mut out = long.to_vec();
    for (o, s) in out.iter_mut().zip(short) {
        *o += s;
    }
    out
}

/// pmf of a sum, directly: one shifted copy of `x` per nonzero entry of `sparse`.
fn convolve(x: &[f64], sparse: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; x.len() + sparse.len() - 1];
    for (k, &w) in sparse.iter().enumerate() {
        if w != 0.0 {
            for (o, v) in out[k..k + x.len()].iter_mut().zip(x) {
                *o += w * v;
            }
        }
    }
    out
}

fn single(meso: i64, unit: i64, rounding: Rounding) -> Vec<f64> {
    let mut pmf = vec![0.0];
    for (w, k) in quantize(meso, unit, rounding) {
        add_at(&mut pmf, k, w);
    }
    pmf
}

pub fn easy(model: &Model, policy: Policy, s: usize) -> bool {
    s != model.case.target && action_for(model, s, policy).destroy.is_zero()
}

/// Attempts made once each from `s` while the stars are easy, and the star reached.
pub fn easy_path(model: &Model, policy: Policy, mut s: usize) -> (Vec<&Action>, usize) {
    let mut path = Vec::new();
    while easy(model, policy, s) {
        let a = action_for(model, s, policy);
        path.push(a);
        s = a.up;
    }
    (path, s)
}

/// pmf of the spend along an easy path, over `fine` steps.
///
/// `Up` drops the chance left after the listed attempts (it can only lower `F`); `Down` and
/// `Split` put it at the next attempt count, which costs no more than the truth.
fn path_pmf(path: &[&Action], fine: i64, rounding: Rounding) -> Vec<f64> {
    let mut total = vec![1.0];
    for a in path {
        let p = a.success.to_f64();
        let mut pmf = if p >= 1.0 {
            lattice(&[a.cost], &[1.0], fine, rounding)
        } else {
            let last = (TAIL.ln() / (1.0 - p).ln()).ceil() as i64;
            let n: Vec<i64> = (1..=last).collect();
            let meso: Vec<i64> = n.iter().map(|k| k * a.cost).collect();
            let prob: Vec<f64> = n.iter().map(|&k| p * (1.0 - p).powf((k - 1) as f64)).collect();
            let mut pmf = lattice(&meso, &prob, fine, rounding);
            let rest = (1.0 - p).powf(last as f64);
            if rest != 0.0 && rounding != Rounding::Up {
                add_at(&mut pmf, ((last + 1) * a.cost / fine) as usize, rest);
            }
            pmf
        };
        if pmf.is_empty() {
            pmf.push(0.0);
        }
        total = convolve(&total, &pmf);
    }
    total
}
/// One lattice edge: (prob, to, pmf over units).
pub type ChainEdge = (f64, usize, Vec<f64>);

/// The lattice model: each node's edges are (prob, to, pmf over units).
///
/// Nodes are the hard stars, plus each easy star the item can enter (the start, or where an
/// edge from a hard star lands). An easy node has one edge, its whole easy path.
#[derive(Debug, Clone)]
pub struct Chain {
    pub unit: i64,
    pub rounding: Rounding,
    pub target: usize,
    pub states: Vec<usize>,
    pub edges: Vec<Vec<ChainEdge>>,
    /// pmf of the cost before the first node, and that node.
    pub start: (Vec<f64>, usize),
}

/// The lattice chain; `compress = false` rounds every attempt (for cross-checks).
pub fn compile_chain(model: &Model, policy: Policy, unit: i64, rounding: Rounding, compress: bool) -> Chain {
    let target = model.case.target;
    let fine = unit / FINE;
    let easy_star = |s: usize| compress && easy(model, policy, s);
    let case = &model.case;
    let start = if case.destroyed {
        let x = exit_for(model, case.start, policy);
        (single(model.total(x.meso, x.spare_items), unit, rounding), x.to)
    } else {
        (vec![1.0], case.start)
    };

    let mut found: Vec<(usize, Vec<ChainEdge>)> = Vec::new();
    for &s in model.states.iter().filter(|&&s| !easy_star(s)) {
        let out = edges(model, s, policy)
            .iter()
            .map(|e| (e.prob, e.to, single(model.total(e.meso, e.spare_items), unit, rounding)))
            .collect();
        found.push((s, out));
    }
    let mut entries: Vec<usize> = found.iter().flat_map(|(_, out)| out.iter().map(|e| e.1)).collect();
    entries.push(start.1);
    entries.sort_unstable();
    entries.dedup();
    for s in entries {
        if s != target && easy_star(s) {
            let (path, land) = easy_path(model, policy, s);
            let spend = path_pmf(&path, fine, rounding);
            let cells: Vec<i64> = (0..spend.len() as i64).map(|k| k * fine).collect();
            found.push((s, vec![(1.0, land, lattice(&cells, &spend, unit, rounding))]));
        }
    }
    found.sort_by_key(|(s, _)| *s);
    let (states, edges) = found.into_iter().unzip();
    Chain { unit, rounding, target, states, edges, start }
}

/// Expected total of `reward(pmf)` over the chain's edges, from every node (`None` off it).
fn chain_solve(chain: &Chain, reward: impl Fn(&[f64]) -> f64) -> impl Fn(usize) -> f64 {
    let n = chain.states.len();
    let index = |s: usize| chain.states.iter().position(|&t| t == s);
    let mut m = vec![vec![0.0; n]; n];
    let mut r = vec![0.0; n];
    for (i, out) in chain.edges.iter().enumerate() {
        m[i][i] += 1.0;
        for (p, to, pmf) in out {
            r[i] += p * reward(pmf);
            if *to != chain.target {
                m[i][index(*to).expect("node")] -= p;
            }
        }
    }
    let v = if n > 0 { gauss(&m, &r) } else { r };
    let states = chain.states.clone();
    move |s| states.iter().position(|&t| t == s).map_or(0.0, |i| v[i])
}

fn mean_units(pmf: &[f64]) -> f64 {
    pmf.iter().enumerate().map(|(k, p)| k as f64 * p).sum()
}

/// Mean (meso) of the lattice model's total, from a linear solve.
pub fn lattice_mean(chain: &Chain) -> f64 {
    let v = chain_solve(chain, mean_units);
    let (first, to) = &chain.start;
    (mean_units(first) + v(*to)) * chain.unit as f64
}

/// Expected number of rounded costs: one per chain edge taken, plus a destroyed start's exit.
pub fn roundings(model: &Model, policy: Policy) -> f64 {
    let chain = compile_chain(model, policy, MIN_UNIT, Rounding::Split, true);
    chain_solve(&chain, |_| 1.0)(chain.start.1) + f64::from(u8::from(model.case.destroyed))
}

/// Lattice step: aims at `PRECISION`, never below `MIN_UNIT`, coarse enough for `MAX_CELLS`.
///
/// The 99% point is at most `mean + sqrt(99) * sd` (Cantelli's inequality), so that span, or
/// the budget if larger, sizes the lattice before anything is computed.
pub fn choose_unit(summary: &Summary, rounded: f64, n_states: usize, budget: i64) -> i64 {
    let mean = summary.cost;
    let span = (mean + (STOP / (1.0 - STOP)).sqrt() * summary.sd()).max(budget as f64);
    let fine = PRECISION * mean / rounded.max(1.0);
    let fits = span * n_states as f64 / MAX_CELLS;
    let unit = (MIN_UNIT as f64).max(fine).max(fits);
    (unit / MIN_UNIT as f64).ceil() as i64 * MIN_UNIT
}

#[derive(Debug, Clone)]
pub struct Curve {
    /// Meso per lattice step.
    pub unit: i64,
    pub rounding: Rounding,
    /// `F` from the case's start, for budgets 0, 1, ... units.
    pub start: Vec<f64>,
}

/// When `cdf` stops.
#[derive(Debug, Clone, Copy)]
pub enum Until {
    /// Exactly this many budgets.
    Steps(usize),
    /// Until the start's `F` reaches `stop` and the lattice covers `budget` meso, at most
    /// `max_steps` budgets.
    Reach { stop: f64, budget: i64, max_steps: usize },
}

/// One run of nonzero kernel entries: lags `lag ..= lag + len - 1`, coefficients reversed so
/// a read of the history is one contiguous dot product.
struct Segment {
    from: usize,
    lag: usize,
    reversed: Vec<f64>,
}

fn segments(from: usize, h: &[f64], first: usize) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut k = first;
    while k < h.len() {
        if h[k] == 0.0 {
            k += 1;
            continue;
        }
        let begin = k;
        let mut end = k + 1; // one past the last nonzero
        let mut zeros = 0;
        k += 1;
        while k < h.len() && zeros <= GAP {
            if h[k] == 0.0 {
                zeros += 1;
            } else {
                zeros = 0;
                end = k + 1;
            }
            k += 1;
        }
        k = end;
        out.push(Segment { from, lag: begin, reversed: h[begin..end].iter().rev().copied().collect() });
    }
    out
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut acc = [0.0; 4];
    let (a4, ar) = a.split_at(a.len() / 4 * 4);
    let (b4, br) = b.split_at(a4.len());
    for (x, y) in a4.as_chunks::<4>().0.iter().zip(b4.as_chunks::<4>().0) {
        for i in 0..4 {
            acc[i] += x[i] * y[i];
        }
    }
    let tail: f64 = ar.iter().zip(br).map(|(x, y)| x * y).sum();
    acc[0] + acc[1] + acc[2] + acc[3] + tail
}

/// The history of `F(node, .)`: a ring of `size` budgets, written twice so that any window
/// of at most `size` consecutive budgets is one slice.
struct History {
    size: usize,
    data: Vec<Vec<f64>>,
}

impl History {
    fn new(nodes: usize, size: usize) -> History {
        History { size, data: vec![vec![0.0; 2 * size]; nodes] }
    }

    fn write(&mut self, node: usize, b: usize, value: f64) {
        let pos = b % self.size;
        self.data[node][pos] = value;
        self.data[node][pos + self.size] = value;
    }

    /// `sum_k reversed[len - 1 - k] * F(node, b - lag - k)`, reading 0 before budget 0.
    fn read(&self, node: usize, b: usize, lag: usize, reversed: &[f64]) -> f64 {
        let len = reversed.len();
        // budgets b - lag - len + 1 ..= b - lag; unwritten slots (negative budgets) hold 0
        let pos = (b + self.size - lag - len + 1) % self.size;
        dot(reversed, &self.data[node][pos..pos + len])
    }
}

fn invert(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = m.len();
    let mut columns = Vec::with_capacity(n);
    for j in 0..n {
        let e: Vec<f64> = (0..n).map(|i| f64::from(u8::from(i == j))).collect();
        columns.push(gauss(m, &e));
    }
    (0..n).map(|i| (0..n).map(|j| columns[j][i]).collect()).collect()
}

/// `F` on the lattice from the case's start.
///
/// Budgets are filled one at a time. Each node's kernel parts of one or more units are
/// segments read from the history ring; the zero-unit parts go through `(I - A)^-1`.
pub fn cdf(model: &Model, policy: Policy, unit: i64, rounding: Rounding, until: Until, compress: bool) -> Curve {
    let chain = compile_chain(model, policy, unit, rounding, compress);
    let n = chain.states.len();
    let index = |s: usize| chain.states.iter().position(|&t| t == s).expect("node");

    // per node: summed kernels to each other node, and the cumulative chance of the target
    let mut kernel: Vec<Vec<Option<Vec<f64>>>> = vec![vec![None; n]; n];
    let mut to_target: Vec<Vec<f64>> = vec![Vec::new(); n];
    for (i, out) in chain.edges.iter().enumerate() {
        for (p, to, pmf) in out {
            let scaled: Vec<f64> = pmf.iter().map(|x| p * x).collect();
            if *to == chain.target {
                let mut acc = 0.0;
                let cum: Vec<f64> = scaled
                    .iter()
                    .map(|x| {
                        acc += x;
                        acc
                    })
                    .collect();
                let last = |v: &[f64]| *v.last().unwrap_or(&0.0);
                let len = to_target[i].len().max(cum.len());
                let old = std::mem::take(&mut to_target[i]);
                to_target[i] = (0..len)
                    .map(|b| old.get(b).copied().unwrap_or(last(&old)) + cum.get(b).copied().unwrap_or(last(&cum)))
                    .collect();
            } else {
                let j = index(*to);
                kernel[i][j] = Some(match &kernel[i][j] {
                    Some(h) => add(h, &scaled),
                    None => scaled,
                });
            }
        }
    }
    let mut a = vec![vec![0.0; n]; n];
    let mut segs: Vec<Vec<Segment>> = (0..n).map(|_| Vec::new()).collect();
    for i in 0..n {
        for j in 0..n {
            if let Some(h) = &kernel[i][j] {
                a[i][j] = h[0];
                segs[i].extend(segments(j, h, 1));
            }
        }
    }
    let lag0 = a.iter().flatten().any(|&x| x != 0.0);
    let inv = lag0.then(|| {
        let m: Vec<Vec<f64>> =
            (0..n).map(|i| (0..n).map(|j| f64::from(u8::from(i == j)) - a[i][j]).collect()).collect();
        invert(&m)
    });
    let (first, start_to) = &chain.start;
    let first_reversed: Vec<f64> = first.iter().rev().copied().collect();
    let first_cum: Vec<f64> = first
        .iter()
        .scan(0.0, |acc, x| {
            *acc += x;
            Some(*acc)
        })
        .collect();
    let longest = segs.iter().flatten().map(|s| s.lag + s.reversed.len()).max().unwrap_or(0).max(first.len());
    let mut history = History::new(n, longest.next_power_of_two().max(1));

    let mut start = Vec::new();
    let mut x = vec![0.0; n];
    let mut y = vec![0.0; n];
    for b in 0.. {
        for i in 0..n {
            let cum = &to_target[i];
            let mut v = cum.get(b).or(cum.last()).copied().unwrap_or(0.0);
            for s in &segs[i] {
                if s.lag <= b {
                    v += history.read(s.from, b, s.lag, &s.reversed);
                }
            }
            x[i] = v;
        }
        match &inv {
            Some(inv) => {
                for (yi, row) in y.iter_mut().zip(inv) {
                    *yi = dot(row, &x);
                }
            }
            None => y.copy_from_slice(&x),
        }
        for (i, &v) in y.iter().enumerate() {
            history.write(i, b, v);
        }
        let f = if *start_to == chain.target {
            *first_cum.get(b).or(first_cum.last()).expect("pmf")
        } else {
            history.read(index(*start_to), b, 0, &first_reversed)
        };
        start.push(f);
        let done = match until {
            Until::Steps(steps) => start.len() >= steps,
            Until::Reach { stop, budget, max_steps } => {
                start.len() >= max_steps || (f >= stop && (b as i64 + 1) * unit > budget)
            }
        };
        if done {
            break;
        }
    }
    Curve { unit, rounding, start }
}

/// `F` at a meso budget: P(lattice total <= budget). For `Up` a lower bound of the true
/// chance, for `Down` an upper bound.
pub fn at_budget(curve: &Curve, budget: i64) -> f64 {
    let b = (budget / curve.unit) as usize;
    curve.start[b.min(curve.start.len() - 1)]
}

/// Point estimate from a `Split` curve: lattice point `b` spread evenly over
/// `[b - 1/2, b + 1/2]` units, then read at the budget.
pub fn estimate(curve: &Curve, budget: i64) -> f64 {
    let x = budget as f64 / curve.unit as f64 - 0.5;
    let b = x.floor();
    let f = &curve.start;
    let at = |k: f64| {
        if k < 0.0 { 0.0 } else { f.get(k as usize).copied().unwrap_or(f[f.len() - 1]) }
    };
    let (lo, hi) = (at(b), at(b + 1.0));
    lo + (x - b) * (hi - lo)
}

/// `E[C] = unit * sum_b P(C > b unit)` on the lattice, truncated at the last step.
pub fn mean_from(curve: &Curve) -> f64 {
    curve.unit as f64 * curve.start.iter().map(|f| 1.0 - f).sum::<f64>()
}

/// Least lattice budget (meso) with F >= q, or None past the lattice.
pub fn quantile(curve: &Curve, q: f64) -> Option<i64> {
    curve.start.iter().position(|&f| f >= q).map(|b| b as i64 * curve.unit)
}
