//! The cheapest way to complete a set of targets, ported from `ability/strategy.py`
//! (docs/strategy.md).
//!
//! A state is what is locked: a set of (line, target position) pairs. After every reset the
//! player sees the locked lines plus the targets the free lines now show, and picks the next
//! lock set from those. The best policy solves a Bellman equation over the few dozen states,
//! found by policy iteration: evaluate a policy with one linear solve, improve it greedily,
//! repeat.
//!
//! The identical-result reroll (A2) is modelled in the lock states that reroll one line, each
//! entered on an empty board (docs/strategy.md#the-identical-result-reroll-a2).

use std::collections::{BTreeMap, HashMap};

use crate::chart::Chart;
use crate::config::REROLL_FREE_LINES;

/// (line, target position).
pub type Hit = (usize, usize);

/// A lock set (or what a reset shows), kept sorted so equal sets compare equal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct State(Vec<Hit>);

impl State {
    pub fn new(hits: impl IntoIterator<Item = Hit>) -> Self {
        let mut hits: Vec<Hit> = hits.into_iter().collect();
        hits.sort_unstable();
        hits.dedup();
        Self(hits)
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn hits(&self) -> &[Hit] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn is_subset(&self, other: &State) -> bool {
        self.0.iter().all(|h| other.0.contains(h))
    }

    pub fn union(&self, other: &State) -> State {
        State::new(self.0.iter().chain(&other.0).copied())
    }

    /// The hits of `self` that are not in `other`.
    pub fn minus(&self, other: &State) -> State {
        State::new(self.0.iter().filter(|h| !other.0.contains(h)).copied())
    }

    /// The target locked on `line`, if any.
    pub fn on_line(&self, line: usize) -> Option<usize> {
        self.0.iter().find(|(l, _)| *l == line).map(|(_, t)| *t)
    }

    pub fn has_target(&self, t: usize) -> bool {
        self.0.iter().any(|(_, x)| *x == t)
    }
}

/// Line -> `[target position][grade]`: 1 where that grade counts for that target there.
pub type Accept = BTreeMap<usize, Vec<Vec<f64>>>;

/// Per target position: the lowest value that counts, `None` for any.
pub type Floors = Vec<Option<i64>>;

/// Per-target goals: target `t` counts at `grades[t]` or any higher grade (`chart.grades`
/// runs low to high), on every line.
pub fn grade_or_above(chart: &Chart, grades: &[&str]) -> Accept {
    let rows: Vec<Vec<f64>> = grades
        .iter()
        .map(|want| {
            let from = chart.grades.iter().position(|g| g == want).expect("a grade of the chart");
            (0..chart.grades.len()).map(|g| if g >= from { 1.0 } else { 0.0 }).collect()
        })
        .collect();
    chart.lines().into_iter().map(|line| (line, rows.clone())).collect()
}

/// `accept` thinned by each target's lowest wanted value: per line, per (target position,
/// grade), the share of the target's values that count there.
pub fn counting(chart: &Chart, accept: &Accept, targets: &[usize], floors: &[Option<i64>]) -> Accept {
    let share: Vec<Vec<f64>> = targets.iter().zip(floors).map(|(&o, &floor)| chart.share(o, floor)).collect();
    accept
        .iter()
        .map(|(&line, rows)| {
            let thinned =
                rows.iter().zip(&share).map(|(mask, s)| mask.iter().zip(s).map(|(m, s)| m * s).collect()).collect();
            (line, thinned)
        })
        .collect()
}

/// Whether `option` can show on `line` at a grade (and value) `mask` counts.
pub fn placeable(chart: &Chart, line: usize, option: usize, mask: &[f64]) -> bool {
    chart.line_grade[&line].iter().zip(mask).zip(&chart.option[option]).map(|((w, m), q)| w * m * q).sum::<f64>() > 0.0
}

/// P(the free lines show exactly these target hits) for one reset from `state`.
///
/// `counts[line][t][g]` is the share of target `t`'s values that count on `line` at grade
/// `g`. Free lines resolve in line order, each excluding the locked options and every option
/// an earlier free line drew, renormalised at the drawing line's grade (docs/domain.md §3).
pub fn roll_outcomes(chart: &Chart, counts: &Accept, targets: &[usize], state: &State) -> Vec<(State, f64)> {
    let mut excluded: Vec<usize> = state.hits().iter().map(|&(_, t)| targets[t]).collect();
    let free: Vec<usize> = chart.lines().into_iter().filter(|l| state.on_line(*l).is_none()).collect();
    let mut out: HashMap<State, f64> = HashMap::new();
    let mut hits = Vec::new();
    let mut walker = Walk { chart, counts, targets, out: &mut out };
    walker.walk(&free, &mut excluded, 1.0, &mut hits);
    let mut out: Vec<(State, f64)> = out.into_iter().collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Per hit set of a state with one free line: P(two resets show it on the same board). The
/// board is the free line's option and value, and a value names its grade, so a board shows
/// either one hit or none (`roll_repeats` in `ability/strategy.py`).
pub fn roll_repeats(
    chart: &Chart,
    accept: &Accept,
    targets: &[usize],
    floors: &[Option<i64>],
    state: &State,
) -> Vec<(State, f64)> {
    let excluded: Vec<usize> = state.hits().iter().map(|&(_, t)| targets[t]).collect();
    let free: Vec<usize> = chart.lines().into_iter().filter(|l| state.on_line(*l).is_none()).collect();
    let [line] = free[..] else { panic!("one free line, got {free:?}") };
    let n_grade = chart.grades.len();
    let grade = &chart.line_grade[&line];
    let den: Vec<f64> = (0..n_grade).map(|g| 1.0 - excluded.iter().map(|&e| chart.option[e][g]).sum::<f64>()).collect();
    // P(the line shows option `o` at grade `g`), squared
    let cell = |o: usize, g: usize| if den[g] > 0.0 { (grade[g] * chart.option[o][g] / den[g]).powi(2) } else { 0.0 };
    let mut none = 0.0;
    let mut out = Vec::new();
    for o in (0..chart.keys.len()).filter(|o| !excluded.contains(o)) {
        let again = chart.share_repeat(o, None);
        none += (0..n_grade).map(|g| cell(o, g) * again[g]).sum::<f64>();
        if let Some(t) = targets.iter().position(|&x| x == o) {
            let counted = chart.share_repeat(o, floors[t]);
            let hit: f64 = (0..n_grade).map(|g| cell(o, g) * accept[&line][t][g] * counted[g]).sum();
            if hit > 0.0 {
                none -= hit;
                out.push((State::new([(line, t)]), hit));
            }
        }
    }
    out.push((State::empty(), none));
    out
}

struct Walk<'a> {
    chart: &'a Chart,
    counts: &'a Accept,
    targets: &'a [usize],
    out: &'a mut HashMap<State, f64>,
}

impl Walk<'_> {
    fn walk(&mut self, free: &[usize], excluded: &mut Vec<usize>, prob: f64, hits: &mut Vec<Hit>) {
        let chart = self.chart;
        let Some((&line, rest)) = free.split_first() else {
            *self.out.entry(State::new(hits.iter().copied())).or_default() += prob;
            return;
        };
        let n_grade = chart.grades.len();
        let grade = &chart.line_grade[&line];
        // what is left to draw from at each grade once the excluded options are gone
        let den: Vec<f64> =
            (0..n_grade).map(|g| 1.0 - excluded.iter().map(|&e| chart.option[e][g]).sum::<f64>()).collect();
        for (o, weights) in chart.option.iter().enumerate() {
            if excluded.contains(&o) {
                continue;
            }
            let target = self.targets.iter().position(|&x| x == o);
            let (mut hit, mut miss) = (0.0, 0.0);
            for g in 0..n_grade {
                if den[g] <= 0.0 {
                    continue;
                }
                let p = grade[g] * weights[g] / den[g];
                match target {
                    Some(t) => {
                        let counts = self.counts[&line][t][g];
                        hit += p * counts;
                        miss += p * (1.0 - counts);
                    }
                    None => miss += p,
                }
            }
            excluded.push(o);
            if hit > 0.0 {
                hits.push((line, target.expect("only a target can hit")));
                self.walk(rest, excluded, prob * hit, hits);
                hits.pop();
            }
            if miss > 0.0 {
                self.walk(rest, excluded, prob * miss, hits);
            }
            excluded.pop();
        }
    }
}

/// Every subset of `items`, smallest first (as `itertools.combinations` by size).
fn subsets<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    let mut out = Vec::new();
    for size in 0..=items.len() {
        combinations(items, size, 0, &mut Vec::new(), &mut out);
    }
    out
}

fn combinations<T: Clone>(items: &[T], size: usize, from: usize, acc: &mut Vec<T>, out: &mut Vec<Vec<T>>) {
    if acc.len() == size {
        out.push(acc.clone());
        return;
    }
    for i in from..items.len() {
        acc.push(items[i].clone());
        combinations(items, size, i + 1, acc, out);
        acc.pop();
    }
}

/// Every ordered pick of `size` distinct items (as `itertools.permutations`).
fn permutations<T: Clone + PartialEq>(items: &[T], size: usize) -> Vec<Vec<T>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let rest: Vec<T> = items.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect();
        for mut tail in permutations(&rest, size - 1) {
            tail.insert(0, item.clone());
            out.push(tail);
        }
    }
    out
}

pub struct Problem {
    pub chart: Chart,
    pub accept: Accept,
    pub floors: Floors,
    /// `accept` thinned by `floors` (`counting`).
    pub counts: Accept,
    pub targets: Vec<usize>,
    pub lockable_lines: Vec<usize>,
    /// Every lock set the player could hold, terminal ones included.
    pub states: Vec<State>,
    /// Non-terminal state -> (locks ∪ hits, P).
    pub shown: HashMap<State, Vec<(State, f64)>>,
    /// A2: state rerolling `REROLL_FREE_LINES` lines -> per entry of its `shown` row, P(two
    /// resets show that outcome on the same board).
    pub repeat: HashMap<State, Vec<f64>>,
}

impl Problem {
    pub fn build(chart: Chart, accept: Accept, floors: Floors, targets: Vec<usize>) -> Self {
        assert!(targets.len() <= chart.line_grade.len(), "more targets than lines");
        assert_eq!(floors.len(), targets.len(), "one floor per target");
        let counts = counting(&chart, &accept, &targets, &floors);
        let lockable_lines = chart.lines();
        let positions: Vec<usize> = (0..targets.len()).collect();
        let mut states = Vec::new();
        for lines in subsets(&chart.lines()) {
            for ts in permutations(&positions, lines.len()) {
                let s = State::new(lines.iter().copied().zip(ts));
                let terminal = s.len() == targets.len();
                if !terminal && s.hits().iter().any(|(l, _)| !lockable_lines.contains(l)) {
                    continue;
                }
                if s.hits().iter().all(|&(l, t)| placeable(&chart, l, targets[t], &counts[&l][t])) {
                    states.push(s);
                }
            }
        }
        let mut shown = HashMap::new();
        let mut repeat = HashMap::new();
        for s in &states {
            if s.len() < targets.len() {
                let hits = roll_outcomes(&chart, &counts, &targets, s);
                if chart.line_grade.len() - s.len() == REROLL_FREE_LINES {
                    let again = roll_repeats(&chart, &accept, &targets, &floors, s);
                    let of = |h: &State| again.iter().find(|(x, _)| x == h).map_or(0.0, |(_, r)| *r);
                    repeat.insert(s.clone(), hits.iter().map(|(h, _)| of(h)).collect());
                }
                shown.insert(s.clone(), hits.into_iter().map(|(h, p)| (s.union(&h), p)).collect());
            }
        }
        Self { chart, accept, floors, counts, targets, lockable_lines, states, shown, repeat }
    }

    pub fn terminal(&self, s: &State) -> bool {
        s.len() == self.targets.len()
    }

    /// Whether target position `t` can show on `line` at a grade and value that count.
    pub fn fits(&self, line: usize, t: usize) -> bool {
        placeable(&self.chart, line, self.targets[t], &self.counts[&line][t])
    }

    /// Next lock sets after seeing `shown`: any subset on lockable lines; a complete board
    /// is over whether or not it is locked.
    pub fn options(&self, shown: &State) -> Vec<State> {
        if self.terminal(shown) {
            return vec![shown.clone()];
        }
        let keep: Vec<Hit> = shown.hits().iter().filter(|(l, _)| self.lockable_lines.contains(l)).copied().collect();
        subsets(&keep).into_iter().map(State::new).collect()
    }

    /// The remaining targets can still be matched to distinct free lines.
    pub fn completable(&self, s: &State) -> bool {
        let left: Vec<usize> = (0..self.targets.len()).filter(|t| !s.has_target(*t)).collect();
        let free: Vec<usize> = self.chart.lines().into_iter().filter(|l| s.on_line(*l).is_none()).collect();
        permutations(&free, left.len()).iter().any(|lines| lines.iter().zip(&left).all(|(&l, &t)| self.fits(l, t)))
    }

    /// P(the next reset from `s` completes the board).
    pub fn completion(&self, s: &State) -> f64 {
        self.shown[s].iter().filter(|(sh, _)| self.terminal(sh)).map(|(_, p)| p).sum()
    }
}

/// State -> what was shown -> the next lock set.
pub type Policy = HashMap<State, HashMap<State, State>>;

/// Relative margin a new choice must beat to replace the current one.
const TIE: f64 = 1e-12;

/// Policy iteration settles in a handful of rounds; more means it cycles.
const MAX_ROUNDS: usize = 100;

/// Solve `A X = B` by Gaussian elimination with partial pivoting; `B` has one row per unknown.
fn solve_dense(mut a: Vec<Vec<f64>>, mut b: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let n = a.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).expect("non-empty");
        assert!(a[pivot][col].abs() > 1e-300, "singular system: the policy can loop forever");
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            if factor == 0.0 {
                continue;
            }
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            for k in 0..b[row].len() {
                b[row][k] -= factor * b[col][k];
            }
        }
    }
    for col in (0..n).rev() {
        for k in 0..b[col].len() {
            let tail: f64 = (col + 1..n).map(|j| a[col][j] * b[j][k]).sum();
            b[col][k] = (b[col][k] - tail) / a[col][col];
        }
    }
    b
}

/// Resets spent in `s` before the lock set changes, and P(each next lock set): `1 / leave`
/// and `P(g) / leave`, and where A2 is modelled `(1 - R_stay) / leave` resets, with `s`
/// entered on an empty board (`_lock_chain` in `ability/strategy.py`).
fn lock_chain(problem: &Problem, policy: &Policy, s: &State) -> (f64, Vec<(State, f64)>) {
    let outcomes = &problem.shown[s];
    let next: Vec<&State> = outcomes.iter().map(|(shown, _)| &policy[s][shown]).collect();
    let rate: f64 = outcomes.iter().zip(&next).filter(|(_, n)| **n != s).map(|((_, p), _)| p).sum();
    assert!(rate > 0.0, "the policy never leaves {s:?}");
    let kept: f64 = problem
        .repeat
        .get(s)
        .map_or(0.0, |repeat| repeat.iter().zip(&next).filter(|(_, n)| **n == s).map(|(r, _)| r).sum());
    let moves =
        outcomes.iter().zip(&next).filter(|(_, n)| **n != s).map(|((_, p), n)| ((*n).clone(), p / rate)).collect();
    ((1.0 - kept) / rate, moves)
}

/// `V = n c + Q V` over every non-terminal state, with `n` and `Q` from `lock_chain`;
/// terminal states cost nothing.
fn solve_linear(problem: &Problem, policy: &Policy, costs: &HashMap<State, Vec<f64>>) -> HashMap<State, Vec<f64>> {
    let live: Vec<&State> = problem.states.iter().filter(|s| !problem.terminal(s)).collect();
    let index: HashMap<&State, usize> = live.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    let n = live.len();
    let mut step = vec![vec![0.0; n]; n];
    let mut rhs = Vec::with_capacity(n);
    for (i, s) in live.iter().enumerate() {
        step[i][i] = 1.0;
        let (rolls, moves) = lock_chain(problem, policy, s);
        for (next, p) in &moves {
            if let Some(&j) = index.get(next) {
                step[i][j] -= p;
            }
        }
        rhs.push(costs[*s].iter().map(|c| rolls * c).collect());
    }
    let solved = solve_dense(step, rhs);
    let width = solved.first().map_or(0, Vec::len);
    let mut out: HashMap<State, Vec<f64>> =
        problem.states.iter().filter(|s| problem.terminal(s)).map(|s| (s.clone(), vec![0.0; width])).collect();
    out.extend(live.into_iter().cloned().zip(solved));
    out
}

/// Meso-equivalent value of every state under `policy`.
fn evaluate(problem: &Problem, policy: &Policy, scalar: &[f64]) -> HashMap<State, f64> {
    let costs = problem.shown.keys().map(|s| (s.clone(), vec![scalar[s.len()]])).collect();
    solve_linear(problem, policy, &costs).into_iter().map(|(s, v)| (s, v[0])).collect()
}

/// Lock as much as can still be completed, preferring to keep what is locked: a proper
/// starting policy.
fn initial_policy(problem: &Problem) -> Policy {
    let ok: HashMap<&State, bool> = problem.states.iter().map(|s| (s, problem.completable(s))).collect();
    let mut policy = Policy::new();
    for (s, outcomes) in &problem.shown {
        let row = policy.entry(s.clone()).or_default();
        for (shown, _) in outcomes {
            let best = problem
                .options(shown)
                .into_iter()
                .max_by(|a, b| (ok[a], a.len(), s.is_subset(a), a).cmp(&(ok[b], b.len(), s.is_subset(b), b)))
                .expect("the empty set is always an option");
            row.insert(shown.clone(), best);
        }
    }
    policy
}

/// Expected remaining spend from every state, per column: each currency in `Chart::cost`
/// order, then the reset count, under A2 (docs/strategy.md#remaining-spend).
pub fn remaining(problem: &Problem, policy: &Policy, prices: &[Vec<f64>]) -> HashMap<State, Vec<f64>> {
    let step: HashMap<State, Vec<f64>> = problem
        .shown
        .keys()
        .map(|s| {
            let mut c = prices[s.len()].clone();
            c.push(1.0);
            (s.clone(), c)
        })
        .collect();
    solve_linear(problem, policy, &step)
}

pub struct Solution {
    pub policy: Policy,
    /// Meso-equivalent remaining cost of every state.
    pub value: HashMap<State, f64>,
    /// Expected remaining spend per column, as `remaining` returns it.
    pub remaining: HashMap<State, Vec<f64>>,
}

/// The cheapest policy by policy iteration; `None` if the targets cannot all be placed.
pub fn solve(problem: &Problem, prices: &[Vec<f64>], meso_values: &[f64]) -> Option<Solution> {
    if !problem.completable(&State::empty()) {
        return None;
    }
    let scalar: Vec<f64> = prices.iter().map(|row| row.iter().zip(meso_values).map(|(p, m)| p * m).sum()).collect();
    let mut policy = initial_policy(problem);
    for _ in 0..MAX_ROUNDS {
        let value = evaluate(problem, &policy, &scalar);
        let mut changed = false;
        for (s, outcomes) in &problem.shown {
            for (shown, _) in outcomes {
                let current = &policy[s][shown];
                let best = problem
                    .options(shown)
                    .into_iter()
                    .min_by(|a, b| value[a].total_cmp(&value[b]).then_with(|| a.cmp(b)))
                    .expect("the empty set is always an option");
                if value[&best] < value[current] - TIE * value[current].max(1.0) {
                    policy.get_mut(s).expect("state").insert(shown.clone(), best);
                    changed = true;
                }
            }
        }
        if !changed {
            let remaining = remaining(problem, &policy, prices);
            return Some(Solution { policy, value, remaining });
        }
    }
    panic!("policy iteration did not settle in {MAX_ROUNDS} rounds");
}
