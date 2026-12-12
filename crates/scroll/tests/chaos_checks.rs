//! Checks of the 놀긍작 solver (docs/chaos.md#checks).

use scroll::chaos::{ChaosParams, ChaosSolution, solve_chaos};
use scroll::config::{CHAOS_STATS, ChaosConfig, ChaosError, build_chaos};
use scroll::solver::{Action, Params, solve_optimal};

fn close(got: f64, want: f64, tolerance: f64) -> bool {
    (got - want).abs() <= tolerance * want.abs().max(1.0)
}

/// One stat's draw, from the data, as the solver gets it for weight 1.
fn one_stat() -> Vec<f64> {
    let config = config("방어구", [1000, 0, 0, 0, 0, 0], 1000, 0, 0);
    build_chaos(&config).expect("a reachable goal").params.gain
}

fn config(
    part: &'static str,
    weights: [i64; 6],
    target: i64,
    free_whites: usize,
    free_innocents: usize,
) -> ChaosConfig {
    ChaosConfig { part, half: false, ark: false, trace_price: 300, free_whites, free_innocents, weights, target }
}

fn params(n_slots: usize, gain: Vec<f64>, target: usize, free_whites: usize, free_innocents: usize) -> ChaosParams {
    ChaosParams {
        n_slots,
        success_rate: 0.6,
        gain,
        target,
        scroll_cost: 500_000.0,
        white_cost: 6_000_000.0,
        innocent_cost: 3_600_000.0,
        free_whites,
        free_innocents,
    }
}

/// Value iteration over every (free whites, free innocents, s, f, x), allowing a white at any
/// time and an innocent anywhere: no pass order, loop formula or white rule of the solver.
fn brute_force(p: &ChaosParams) -> f64 {
    let (n, t) = (p.n_slots, p.target);
    let (fw, fi) = (p.free_whites, p.free_innocents);
    let index =
        |w: usize, i: usize, s: usize, f: usize, x: usize| (((w * (fi + 1) + i) * (n + 1) + s) * (n + 1) + f) * t + x;
    let mut values = vec![0.0; (fw + 1) * (fi + 1) * (n + 1) * (n + 1) * t];
    let get = |values: &[f64], w, i, s, f, x: usize| if x >= t { 0.0 } else { values[index(w, i, s, f, x)] };
    for _ in 0..200_000 {
        let mut change: f64 = 0.0;
        for w in 0..=fw {
            for i in 0..=fi {
                for s in 0..=n {
                    for f in 0..=n - s {
                        for x in 0..t {
                            let mut best = f64::INFINITY;
                            if s + f < n {
                                let success: f64 = p
                                    .gain
                                    .iter()
                                    .enumerate()
                                    .map(|(k, q)| q * get(&values, w, i, s + 1, f, x + k))
                                    .sum();
                                let attempt = p.scroll_cost
                                    + p.success_rate * success
                                    + (1.0 - p.success_rate) * get(&values, w, i, s, f + 1, x);
                                best = best.min(attempt);
                            }
                            if f > 0 {
                                let white = if w > 0 {
                                    get(&values, w - 1, i, s, f - 1, x)
                                } else {
                                    p.white_cost + get(&values, w, i, s, f - 1, x)
                                };
                                best = best.min(white);
                            }
                            if (s, f, x) != (0, 0, 0) {
                                let innocent = if i > 0 {
                                    get(&values, w, i - 1, 0, 0, 0)
                                } else {
                                    p.innocent_cost + get(&values, w, i, 0, 0, 0)
                                };
                                best = best.min(innocent);
                            }
                            let at = index(w, i, s, f, x);
                            change = change.max((best - values[at]).abs());
                            values[at] = best;
                        }
                    }
                }
            }
        }
        if change < 1e-12 * values.iter().fold(1.0_f64, |top, v| top.max(*v)) {
            return values[index(fw, fi, 0, 0, 0)];
        }
    }
    panic!("value iteration did not settle");
}

#[test]
fn matches_brute_force() {
    let one = one_stat();
    // Two stats, weights 1 and 2: gains 0..18 in units.
    let mut two = vec![0.0; one.len() + 2 * (one.len() - 1)];
    for (a, pa) in one.iter().enumerate() {
        for (b, pb) in one.iter().enumerate() {
            two[a + 2 * b] += pa * pb;
        }
    }
    for (n, gain, target, free) in [
        (2, one.clone(), 5, (0, 0)),
        (3, one.clone(), 9, (0, 0)),
        (3, one.clone(), 9, (1, 1)),
        (3, two.clone(), 20, (0, 2)),
        (4, one.clone(), 12, (2, 0)),
        (3, one.clone(), 17, (1, 1)),
    ] {
        let p = params(n, gain, target, free.0, free.1);
        let got = solve_chaos(&p).total((0, 0, 0));
        let want = brute_force(&p);
        assert!(close(got, want, 1e-7), "n {n} target {target} free {free:?}: {got} vs {want}");
    }
}

#[test]
fn sure_gain_matches_the_trace_solver() {
    // Every success gaining exactly one unit toward n units is 주흔작 at the same prices.
    for (n, free) in [(8, (0, 0)), (8, (2, 1)), (12, (1, 3))] {
        let chaos = params(n, vec![0.0, 1.0], n, free.0, free.1);
        let trace = Params {
            n_slots: n,
            success_rate: chaos.success_rate,
            scroll_cost: chaos.scroll_cost,
            white_cost: chaos.white_cost,
            innocent_cost: chaos.innocent_cost,
            free_whites: free.0,
            free_innocents: free.1,
        };
        let got = solve_chaos(&chaos).total((0, 0, 0));
        let want = solve_optimal(&trace).total((0, 0));
        assert!(close(got, want, 1e-9), "n {n} free {free:?}: {got} vs {want}");
    }
}

/// Every reachable state below the target of `solution`.
fn states(solution: &ChaosSolution) -> Vec<(usize, usize, usize)> {
    let n = solution.params.n_slots;
    let mut found = Vec::new();
    for s in 0..=n {
        for f in 0..=n - s {
            for x in 0..=solution.reach(s) {
                found.push((s, f, x));
            }
        }
    }
    found
}

fn solved_goals() -> Vec<(String, ChaosSolution)> {
    let mut solved = Vec::new();
    for part in ["방어구", "모자"] {
        for (weights, target) in [
            ([1000, 0, 0, 0, 3000, 0], 60_000),
            ([1000, 0, 0, 0, 3000, 0], 100_000),
            ([1000, 100, 0, 0, 4000, 0], 90_000),
            ([0, 0, 1000, 0, 0, 3500], 75_000),
        ] {
            for free in [(0, 0), (1, 2)] {
                let goal = build_chaos(&config(part, weights, target, free.0, free.1)).expect("a goal");
                solved.push((format!("{part} {weights:?} {target} {free:?}"), solve_chaos(&goal.params)));
            }
        }
    }
    solved
}

#[test]
fn policy_is_a_score_threshold() {
    for (name, solution) in solved_goals() {
        let n = solution.params.n_slots;
        for s in 0..=n {
            for f in 0..=n - s {
                let from = solution.continue_from(s, f);
                for x in 0..=solution.reach(s) {
                    let resets = solution.action((s, f, x)) == Action::Innocent;
                    assert_eq!(resets, x < from, "{name}: ({s}, {f}, {x}) against the threshold {from}");
                }
            }
        }
    }
}

#[test]
fn options_agree_with_policy() {
    for (name, solution) in solved_goals() {
        for state in states(&solution) {
            let options = solution.option_totals(state);
            let total = solution.total(state);
            let lowest = options.iter().map(|(_, total)| *total).fold(f64::INFINITY, f64::min);
            let chosen = options.iter().find(|(action, _)| *action == solution.action(state)).expect("chosen").1;
            assert!(close(lowest, total, 1e-9), "{name} {state:?}: lowest {lowest} vs value {total}");
            assert!(close(chosen, total, 1e-9), "{name} {state:?}: chosen {chosen} vs value {total}");
        }
    }
}

#[test]
fn free_items_help() {
    let weights = [1000, 0, 0, 0, 3000, 0];
    let plain = build_chaos(&config("방어구", weights, 80_000, 0, 0)).unwrap();
    let free = build_chaos(&config("방어구", weights, 80_000, 2, 2)).unwrap();
    assert!(solve_chaos(&free.params).total((0, 0, 0)) < solve_chaos(&plain.params).total((0, 0, 0)));
}

/// A small deterministic generator, so the check is the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn monte_carlo_reproduces_the_expectation() {
    let goal = build_chaos(&config("방어구", [1000, 0, 0, 0, 3000, 0], 70_000, 0, 0)).unwrap();
    let solution = solve_chaos(&goal.params);
    let p = &goal.params;
    let mut sum = 0.0;
    let cumulative: Vec<f64> = p
        .gain
        .iter()
        .map(|q| {
            sum += q;
            sum
        })
        .collect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let runs = 40_000;
    let (mut sum, mut squares) = (0.0, 0.0);
    for _ in 0..runs {
        let (mut s, mut f, mut x, mut paid) = (0, 0, 0, 0.0);
        while x < p.target {
            match solution.action((s, f, x)) {
                Action::Attempt => {
                    paid += p.scroll_cost;
                    if rng.next() < p.success_rate {
                        let draw = rng.next();
                        x += cumulative.iter().position(|c| draw < *c).unwrap_or(cumulative.len() - 1);
                        s += 1;
                    } else {
                        f += 1;
                    }
                }
                Action::White => {
                    paid += p.white_cost;
                    f -= 1;
                }
                Action::Innocent => {
                    paid += p.innocent_cost;
                    (s, f, x) = (0, 0, 0);
                }
                Action::Done => unreachable!("below the target"),
            }
        }
        sum += paid;
        squares += paid * paid;
    }
    let mean = sum / runs as f64;
    let error = ((squares / runs as f64 - mean * mean) / runs as f64).sqrt();
    let want = solution.total((0, 0, 0));
    assert!((mean - want).abs() < 4.0 * error, "simulated {mean} ± {error} vs {want}");
}

#[test]
fn refused_goals() {
    let weights = [1000, 0, 0, 0, 3000, 0];
    assert_eq!(build_chaos(&config("방어구", [0; 6], 50_000, 0, 0)), Err(ChaosError::NoWeight));
    assert_eq!(build_chaos(&config("방어구", weights, 0, 0, 0)), Err(ChaosError::NoTarget));
    // 8 slots, at most 6 + 18 a success.
    assert_eq!(build_chaos(&config("방어구", weights, 193_000, 0, 0)), Err(ChaosError::Unreachable { best: 192_000 }));
    assert_eq!(build_chaos(&config("방어구", weights, 180_000, 0, 0)), Err(ChaosError::TooUnlikely));
    // Units of 0.001: 40 is 40,000 of them.
    assert_eq!(build_chaos(&config("방어구", [1000, 1, 0, 0, 0, 0], 40_000, 0, 0)), Err(ChaosError::TooFine));
    assert_eq!(CHAOS_STATS.len(), weights.len());
}
