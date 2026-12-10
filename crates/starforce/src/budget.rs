//! The cost distribution of a fixed policy, on a lattice of `unit` meso.
//!
//! `F(s, b)` = P(reach the target from star `s` spending at most `b` lattice units). Each cost
//! is put on the lattice by one of three roundings:
//!
//! - `Up`: rounded up. Paths only get dearer, so `F` is a lower bound of the true CDF.
//! - `Down`: rounded down; an upper bound. Together they bracket the truth.
//! - `Split`: a cost of `q + f` units goes to `q` with chance `1 - f` and `q + 1` with chance
//!   `f`. Every cost keeps its exact mean, so the total keeps its exact mean; the point
//!   estimate, and the curve `freedman` builds its guaranteed range on.
//!
//! Costs are rounded as rarely as possible. A star is *easy* when the policy's attempt there
//! cannot destroy: the item stays until it succeeds, so its spend there is `cost * N`, `N`
//! geometric, and it then moves to a fixed star. A run of easy stars is therefore a fixed
//! path. An easy star the item can enter becomes a node with one edge, the whole path to the
//! first hard star (or the target): the path's `cost_s * N_s` terms, each put on a fine
//! lattice (`fine_step`) once, convolved, and rounded to `unit` once. The other easy stars,
//! and every star the start cannot reach, drop out. A destroyed start's exit cost is the same
//! on every path, so it shifts the curve (`Curve::offset`) and is never rounded.
//!
//! The lattice DP then runs over the nodes, budget by budget. An edge part of `k >= 1` units
//! reads earlier budgets only; the parts that round to 0 units link nodes at the same budget,
//! solved through the fixed inverse of `I - A`.
//!
//! Mirrors `verify/budget.py`; `tests/parity.rs` holds the two to the same numbers.

use std::cell::RefCell;
use std::rc::Rc;

use crate::expect::{Policy, Summary, action_for, edges, entry, gauss};
use crate::game::{Action, Model};

/// Lattice unit = sd * `SHARE` / sqrt(expected roundings), floored to its leading digit.
pub const SHARE: f64 = 0.002;
/// The curve is drawn up to its 99% point.
pub const STOP: f64 = 0.99;
/// Fine lattice step of the easy paths (user decision), never above the unit.
pub const FINE_MESO: i64 = 100_000;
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

/// The order of `curves`' result.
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
/// What one graph edge spends: one rounded cost, or an easy node's whole easy path.
#[derive(Debug, Clone)]
pub enum Spend<'a> {
    Cost(i64),
    Path(Vec<&'a Action>),
}

#[derive(Debug, Clone)]
pub struct GraphEdge<'a> {
    pub prob: f64,
    pub to: usize,
    pub spend: Spend<'a>,
}

/// The chain's nodes and edges before any lattice. `start` is the fixed meso spent before
/// the first node (a destroyed start's exit, else 0) and that node.
#[derive(Debug, Clone)]
pub struct Graph<'a> {
    pub target: usize,
    pub states: Vec<usize>,
    pub edges: Vec<Vec<GraphEdge<'a>>>,
    pub start: (i64, usize),
}

impl Graph<'_> {
    /// (prob, to) of every edge, for `expected_total`.
    pub fn links(&self) -> Vec<Vec<(f64, usize)>> {
        self.edges.iter().map(|out| out.iter().map(|e| (e.prob, e.to)).collect()).collect()
    }
}

/// Nodes and edges of the lattice chain, from the first node on (no unreachable node: its
/// terms would only loosen the `freedman` bound); `compress = false` rounds every attempt.
pub fn chain_graph(model: &Model, policy: Policy, compress: bool) -> Graph<'_> {
    let target = model.case.target;
    let (meso, items, first) = entry(model, policy);
    let mut found: Vec<(usize, Vec<GraphEdge>)> = Vec::new();
    let mut todo = vec![first];
    while let Some(s) = todo.pop() {
        if s == target || found.iter().any(|(t, _)| *t == s) {
            continue;
        }
        let out: Vec<GraphEdge> = if compress && easy(model, policy, s) {
            let (path, land) = easy_path(model, policy, s);
            vec![GraphEdge { prob: 1.0, to: land, spend: Spend::Path(path) }]
        } else {
            edges(model, s, policy)
                .iter()
                .map(|e| GraphEdge { prob: e.prob, to: e.to, spend: Spend::Cost(model.total(e.meso, e.spare_items)) })
                .collect()
        };
        todo.extend(out.iter().map(|e| e.to));
        found.push((s, out));
    }
    found.sort_by_key(|(s, _)| *s);
    let (states, edges) = found.into_iter().unzip();
    Graph { target, states, edges, start: (model.total(meso, items), first) }
}

/// One lattice edge: (prob, to, pmf over units).
pub type ChainEdge = (f64, usize, Vec<f64>);

/// The lattice model: the graph's edges with each spend put on the lattice.
#[derive(Debug, Clone)]
pub struct Chain {
    pub unit: i64,
    pub target: usize,
    pub states: Vec<usize>,
    pub edges: Vec<Vec<ChainEdge>>,
    /// Exact meso spent before the first node, and that node.
    pub start: (i64, usize),
}

/// The easy paths' spend on their fine lattice, by (node, fine step, rounding). It does not
/// depend on the unit (the fine step stops changing once the unit is past `FINE_MESO`), so
/// the curves of one case, at every halving, can share one.
#[derive(Debug, Default)]
pub struct PathPmfs(RefCell<Vec<(PathKey, Rc<Vec<f64>>)>>);

/// (node, fine step, rounding).
type PathKey = (usize, i64, Rounding);

impl PathPmfs {
    fn get(&self, key: PathKey, make: impl FnOnce() -> Vec<f64>) -> Rc<Vec<f64>> {
        if let Some((_, pmf)) = self.0.borrow().iter().find(|(k, _)| *k == key) {
            return Rc::clone(pmf);
        }
        let pmf = Rc::new(make());
        self.0.borrow_mut().push((key, Rc::clone(&pmf)));
        pmf
    }
}

/// The lattice chain; `compress = false` rounds every attempt (for cross-checks).
pub fn compile_chain(model: &Model, policy: Policy, unit: i64, rounding: Rounding, compress: bool) -> Chain {
    compile_chain_with(model, policy, unit, rounding, compress, &PathPmfs::default())
}

fn compile_chain_with(
    model: &Model,
    policy: Policy,
    unit: i64,
    rounding: Rounding,
    compress: bool,
    paths: &PathPmfs,
) -> Chain {
    let graph = chain_graph(model, policy, compress);
    let fine = fine_step(unit);
    let edges = graph
        .edges
        .iter()
        .zip(&graph.states)
        .map(|(out, &s)| {
            out.iter()
                .map(|e| {
                    let pmf = match &e.spend {
                        Spend::Cost(meso) => lattice(&[*meso], &[1.0], unit, rounding),
                        Spend::Path(path) => {
                            let spend = paths.get((s, fine, rounding), || path_pmf(path, fine, rounding));
                            let cells: Vec<i64> = (0..spend.len() as i64).map(|k| k * fine).collect();
                            lattice(&cells, &spend, unit, rounding)
                        }
                    };
                    (e.prob, e.to, pmf)
                })
                .collect()
        })
        .collect();
    Chain { unit, target: graph.target, states: graph.states, edges, start: graph.start }
}

/// Expected sum of `reward(i, k)` (node `i`'s edge `k`, `links[i][k] = (prob, to)`) over the
/// edges taken from node `start` to the target: one linear solve over the nodes.
pub(crate) fn expected_total(
    target: usize,
    states: &[usize],
    links: &[Vec<(f64, usize)>],
    start: usize,
    reward: impl Fn(usize, usize) -> f64,
) -> f64 {
    if start == target {
        return 0.0;
    }
    let index = |s: usize| states.iter().position(|&t| t == s).expect("node");
    let mut m = identity(states.len());
    let mut r = vec![0.0; states.len()];
    for (i, out) in links.iter().enumerate() {
        for (k, &(p, to)) in out.iter().enumerate() {
            r[i] += p * reward(i, k);
            if to != target {
                m[i][index(to)] -= p;
            }
        }
    }
    gauss(&m, &r)[index(start)]
}

impl Chain {
    /// (prob, to) of every edge, for `expected_total`.
    pub fn links(&self) -> Vec<Vec<(f64, usize)>> {
        self.edges.iter().map(|out| out.iter().map(|(p, to, _)| (*p, *to)).collect()).collect()
    }
}

/// Mean (meso) of the lattice model's total, from a linear solve.
pub fn lattice_mean(chain: &Chain) -> f64 {
    let links = chain.links();
    let units = |i: usize, k: usize| chain.edges[i][k].2.iter().enumerate().map(|(b, p)| b as f64 * p).sum::<f64>();
    let (offset, to) = chain.start;
    offset as f64 + chain.unit as f64 * expected_total(chain.target, &chain.states, &links, to, units)
}

/// Expected number of rounded costs: one per chain edge taken.
pub fn roundings(model: &Model, policy: Policy) -> f64 {
    let g = chain_graph(model, policy, true);
    expected_total(g.target, &g.states, &g.links(), g.start.1, |_, _| 1.0)
}

/// Fine lattice step of the easy paths: `FINE_MESO`, never above `unit`.
pub fn fine_step(unit: i64) -> i64 {
    FINE_MESO.min(unit).max(1)
}

/// `x` floored to its leading digit (711만 -> 700만), at least 1, so round budgets often land
/// on lattice points.
fn round_down(x: f64) -> i64 {
    if x < 1.0 {
        return 1;
    }
    let mut power = 10f64.powi(x.log10().floor() as i32);
    if power > x {
        // log10 rounds up just below a power of ten
        power /= 10.0;
    }
    ((x / power).floor() as i64 * power as i64).max(1)
}

/// The cost when every path costs the same (every attempt from the first one succeeds for
/// sure, as when 100%-success and 1+1 events leave one path): the CDF is a single step, so no
/// lattice is needed. Check this before `choose_unit`, which has no sd to scale by then.
pub fn fixed_cost(model: &Model, policy: Policy) -> Option<i64> {
    let (meso, items, first) = entry(model, policy);
    let (path, end) = easy_path(model, policy, first);
    let sure = end == model.case.target && path.iter().all(|a| a.sure());
    sure.then(|| model.total(meso, items) + path.iter().map(|a| a.cost).sum::<i64>())
}

/// Lattice step: `sd * SHARE / sqrt(rounded)`, floored to its leading digit.
///
/// `rounded` is the expected number of rounded costs (`roundings`). The rounding errors
/// partly cancel, so the error bound (`freedman`) grows like `sqrt(rounded) * unit`; this unit
/// keeps it near `SHARE * sd` whatever the target.
pub fn choose_unit(summary: &Summary, rounded: f64) -> i64 {
    assert!(summary.sd() > 0.0, "the cost is fixed; answer from fixed_cost instead of a lattice");
    round_down(summary.sd() * SHARE / rounded.max(1.0).sqrt())
}

#[derive(Debug, Clone)]
pub struct Curve {
    /// Meso per lattice step.
    pub unit: i64,
    pub rounding: Rounding,
    /// Fixed meso spent before the first node.
    pub offset: i64,
    /// `F` from the case's start, at budgets `offset + b * unit`.
    pub start: Vec<f64>,
}

impl Curve {
    /// The budget just past the curve's last cell.
    pub fn end(&self) -> f64 {
        (self.offset + self.start.len() as i64 * self.unit) as f64
    }
}

/// When `cdf` stops.
#[derive(Debug, Clone, Copy)]
pub enum Until {
    /// Exactly this many budgets (at least one).
    Steps(usize),
    /// Until the start's `F` reaches `stop` and the lattice reaches past `budget` meso, so
    /// `estimate` can read the step after it.
    Reach { stop: f64, budget: i64 },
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

/// The history of `F(node, .)`: a ring of `size` budgets (a power of two, so a position is a
/// mask), written twice so that any window of at most `size` consecutive budgets is one slice.
struct History {
    size: usize,
    data: Vec<Vec<f64>>,
}

impl History {
    fn new(nodes: usize, size: usize) -> History {
        assert!(size.is_power_of_two());
        History { size, data: vec![vec![0.0; 2 * size]; nodes] }
    }

    fn write(&mut self, node: usize, b: usize, value: f64) {
        let pos = b & (self.size - 1);
        self.data[node][pos] = value;
        self.data[node][pos + self.size] = value;
    }

    /// `sum_k reversed[len - 1 - k] * F(node, b - lag - k)`, reading 0 before budget 0.
    fn read(&self, node: usize, b: usize, lag: usize, reversed: &[f64]) -> f64 {
        let len = reversed.len();
        // budgets b - lag - len + 1 ..= b - lag; unwritten slots (negative budgets) hold 0
        let pos = (b + self.size - lag - len + 1) & (self.size - 1);
        dot(reversed, &self.data[node][pos..pos + len])
    }
}

pub(crate) fn identity(n: usize) -> Vec<Vec<f64>> {
    (0..n).map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect()).collect()
}

fn invert(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = m.len();
    let columns: Vec<Vec<f64>> = identity(n).iter().map(|e| gauss(m, e)).collect();
    (0..n).map(|i| (0..n).map(|j| columns[j][i]).collect()).collect()
}

fn cumsum(x: &[f64]) -> Vec<f64> {
    x.iter()
        .scan(0.0, |acc, v| {
            *acc += v;
            Some(*acc)
        })
        .collect()
}

/// `F` on the lattice from the case's start.
///
/// Budgets are filled one at a time. Each node's kernel parts of one or more units are
/// segments read from the history ring; the zero-unit parts go through `(I - A)^-1`.
pub fn cdf(model: &Model, policy: Policy, unit: i64, rounding: Rounding, until: Until, compress: bool) -> Curve {
    cdf_with(model, policy, unit, rounding, until, compress, &PathPmfs::default())
}

/// `cdf`, sharing the easy paths' fine spend with the other curves of the case.
pub fn cdf_with(
    model: &Model,
    policy: Policy,
    unit: i64,
    rounding: Rounding,
    until: Until,
    compress: bool,
    paths: &PathPmfs,
) -> Curve {
    let chain = compile_chain_with(model, policy, unit, rounding, compress, paths);
    let n = chain.states.len();
    let index = |s: usize| chain.states.iter().position(|&t| t == s).expect("node");

    // per node: summed kernels to each other node, and the summed pmf to the target
    let mut kernel: Vec<Vec<Option<Vec<f64>>>> = vec![vec![None; n]; n];
    let mut to_target: Vec<Vec<f64>> = vec![vec![0.0]; n];
    for (i, out) in chain.edges.iter().enumerate() {
        for (p, to, pmf) in out {
            let scaled: Vec<f64> = pmf.iter().map(|x| p * x).collect();
            if *to == chain.target {
                to_target[i] = add(&to_target[i], &scaled);
            } else {
                let j = index(*to);
                kernel[i][j] = Some(match &kernel[i][j] {
                    Some(h) => add(h, &scaled),
                    None => scaled,
                });
            }
        }
    }
    let to_target: Vec<Vec<f64>> = to_target.iter().map(|pmf| cumsum(pmf)).collect();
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
        let mut m = identity(n);
        for (row, a_row) in m.iter_mut().zip(&a) {
            for (x, y) in row.iter_mut().zip(a_row) {
                *x -= y;
            }
        }
        invert(&m)
    });
    let (offset, start_to) = chain.start;
    let first = (start_to != chain.target).then(|| index(start_to));
    let longest = segs.iter().flatten().map(|s| s.lag + s.reversed.len()).max().unwrap_or(0).max(1);
    let mut history = History::new(n, longest.next_power_of_two());

    let mut start = Vec::new();
    let mut x = vec![0.0; n];
    let mut y = vec![0.0; n];
    for b in 0.. {
        for i in 0..n {
            let cum = &to_target[i];
            let mut v = cum[b.min(cum.len() - 1)];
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
        let f = first.map_or(1.0, |i| y[i]);
        start.push(f);
        let done = match until {
            Until::Steps(steps) => start.len() >= steps,
            Until::Reach { stop, budget } => f >= stop && offset + b as i64 * unit > budget,
        };
        if done {
            break;
        }
    }
    Curve { unit, rounding, offset, start }
}

/// The three roundings over one range, whose length the `lead` rounding sets (`Split`, the
/// estimate, for the page; `Up`, the slowest to rise, where every curve must get near
/// `stop`), in the order of `ROUNDINGS`.
pub fn curves(model: &Model, policy: Policy, unit: i64, stop: f64, lead: Rounding, compress: bool) -> [Curve; 3] {
    let first = cdf(model, policy, unit, lead, Until::Reach { stop, budget: 0 }, compress);
    let steps = first.start.len();
    ROUNDINGS.map(
        |r| {
            if r == lead { first.clone() } else { cdf(model, policy, unit, r, Until::Steps(steps), compress) }
        },
    )
}

/// The split curve to its `STOP` point: what the page reads, and what `freedman` refines.
pub fn first_curve(model: &Model, policy: Policy, unit: i64, paths: &PathPmfs) -> Curve {
    cdf_with(model, policy, unit, Rounding::Split, Until::Reach { stop: STOP, budget: 0 }, true, paths)
}

/// `F` at a meso budget: 0 before the lattice, `beyond` past it.
pub fn read(curve: &Curve, budget: f64, beyond: f64) -> f64 {
    if budget < curve.offset as f64 {
        return 0.0;
    }
    let b = (budget - curve.offset as f64) / curve.unit as f64;
    if b < curve.start.len() as f64 { curve.start[b.floor() as usize] } else { beyond }
}

/// Point estimate from a `Split` curve: lattice point `b` spread evenly over
/// `[b - 1/2, b + 1/2]` units, then read at the budget. No path costs less than the offset.
pub fn estimate(curve: &Curve, budget: i64) -> f64 {
    if budget < curve.offset {
        return 0.0;
    }
    let x = (budget - curve.offset) as f64 / curve.unit as f64 - 0.5;
    let b = x.floor();
    let last = curve.start[curve.start.len() - 1];
    let at = |k: f64| if k < 0.0 { 0.0 } else { curve.start.get(k as usize).copied().unwrap_or(last) };
    let (lo, hi) = (at(b), at(b + 1.0));
    lo + (x - b) * (hi - lo)
}

/// `E[C] = offset + unit * sum_b P(C > offset + b unit)` on the lattice, truncated at the
/// last step.
pub fn mean_from(curve: &Curve) -> f64 {
    curve.offset as f64 + curve.unit as f64 * curve.start.iter().map(|f| 1.0 - f).sum::<f64>()
}

/// Least lattice budget (meso) with F >= q, or None past the lattice.
pub fn quantile(curve: &Curve, q: f64) -> Option<i64> {
    let b = curve.start.partition_point(|&f| f < q);
    (b < curve.start.len()).then(|| curve.offset + b as i64 * curve.unit)
}
