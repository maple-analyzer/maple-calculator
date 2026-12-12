//! Checks of the 놀긍작 solver (docs/chaos.md#checks).

mod common;
use common::SplitMix;
use scroll::chaos::{ChaosParams, ChaosSolution, solve_chaos};
use scroll::config::FULL_RATE;
use scroll::config::{CHAOS_STATS, ChaosConfig, ChaosError, build_chaos, default_chaos_scroll};
use scroll::solver::{Action, Params, WHITE_FREE, WHITE_PAID, solve_optimal};

fn close(got: f64, want: f64, tolerance: f64) -> bool {
    (got - want).abs() <= tolerance * want.abs().max(1.0)
}

/// One stat's draw, from the data, as the solver gets it for weight 1 (a target past the top
/// draw, so no gain is folded into the target's cell).
fn one_stat() -> Vec<f64> {
    let config = config("방어구", [1000, 0, 0, 0, 0, 0], 7000, 0, 0);
    build_chaos(&config).expect("a reachable goal").params.gain
}

fn config(
    part: &'static str,
    weights: [i64; 6],
    target: i64,
    free_whites: usize,
    free_innocents: usize,
) -> ChaosConfig {
    let (rate, price) = default_chaos_scroll();
    ChaosConfig {
        part,
        half: false,
        ark: false,
        rate,
        price,
        trace_price: 300,
        free_whites,
        free_innocents,
        weights,
        target,
    }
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
    // A 100% 놀긍 never fails: the states with a failure cannot happen, yet the table still
    // shows them, so their actions must be optimal too.
    for price in [0, 500_000] {
        let config = ChaosConfig { rate: FULL_RATE, price, ..config("모자", [1000, 0, 0, 0, 3000, 0], 80_000, 0, 0) };
        let goal = build_chaos(&config).expect("a goal");
        solved.push((format!("100% at {price}"), solve_chaos(&goal.params)));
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

#[test]
fn sure_scroll_never_whites() {
    // A 100% 놀긍 (typed as 100%, any price, 0 for a free one) never fails, so no white is
    // ever used, and free whites change nothing.
    let weights = [1000, 0, 0, 0, 3000, 0];
    for price in [0, 300_000_000] {
        let solve = |free_whites: usize| {
            let config =
                ChaosConfig { rate: FULL_RATE, price, ..config("방어구", weights, 100_000, free_whites, 0) };
            solve_chaos(&build_chaos(&config).expect("a goal").params)
        };
        let (plain, with_whites) = (solve(0), solve(2));
        for solution in [&plain, &with_whites] {
            // Only states without a failure can happen.
            for state in states(solution).into_iter().filter(|(_, fail, _)| *fail == 0) {
                let components = solution.components(state);
                assert_eq!(components[WHITE_FREE] + components[WHITE_PAID], 0.0, "price {price} {state:?}");
            }
        }
        let (got, want) = (with_whites.total((0, 0, 0)), plain.total((0, 0, 0)));
        assert!(close(got, want, 1e-9), "price {price}: {got} vs {want}");
        // It matches brute force too, on an item small enough for it.
        let small = ChaosParams { success_rate: 1.0, scroll_cost: price as f64, ..params(3, one_stat(), 12, 0, 1) };
        let (got, want) = (solve_chaos(&small).total((0, 0, 0)), brute_force(&small));
        assert!(close(got, want, 1e-7), "price {price} small: {got} vs {want}");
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
    let mut rng = SplitMix(7);
    let runs = 40_000;
    let (mut sum, mut squares) = (0.0, 0.0);
    for _ in 0..runs {
        let (mut s, mut f, mut x, mut paid) = (0, 0, 0, 0.0);
        while x < p.target {
            match solution.action((s, f, x)) {
                Action::Attempt => {
                    paid += p.scroll_cost;
                    if rng.next_f64() < p.success_rate {
                        let draw = rng.next_f64();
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
    for rate in [0, FULL_RATE + 1] {
        let config = ChaosConfig { rate, ..config("방어구", weights, 50_000, 0, 0) };
        assert_eq!(build_chaos(&config), Err(ChaosError::BadRate), "rate {rate}");
    }
    assert_eq!(CHAOS_STATS.len(), weights.len());
}

/// A weight far above another once built a gain vector as long as the top gain (billions of
/// cells for 0.001 against 1,000,000); folded into the target's cell it stays target + 1 long.
#[test]
fn far_apart_weights_stay_small() {
    let goal = build_chaos(&config("방어구", [1, 0, 0, 0, 1_000_000_000, 0], 1000, 0, 0)).expect("a reachable goal");
    assert_eq!(goal.params.target, 1000);
    assert_eq!(goal.params.gain.len(), goal.params.target + 1);
    assert!(close(goal.params.gain.iter().sum(), 1.0, 1e-12));
}

/// A typed score past what the successes can have is refused, the target's too: 0 successes
/// have scored nothing.
#[test]
fn score_past_the_successes_is_refused() {
    use scroll::report::{ChaosStateError, SolvedChaos, build_chaos_report};
    let target = 60_000;
    let item = SolvedChaos::new(config("방어구", [1000, 0, 0, 0, 3000, 0], target, 0, 0)).expect("a reachable goal");
    let too_high = |succ: usize, score: i64| {
        matches!(build_chaos_report(&item, succ, 0, score), Err(ChaosStateError::ScoreTooHigh { .. }))
    };
    assert!(too_high(0, 1000));
    assert!(too_high(0, target));
    assert!(too_high(0, 2 * target));
    let first = (0..=8).find(|&succ| item.solution.reaches_target(succ)).expect("the goal is reachable");
    assert!(too_high(first - 1, target));
    assert!(!too_high(first, target));
    assert!(build_chaos_report(&item, first, 0, target).expect("a state it can be at").reached());
}

#[test]
fn free_sure_scroll_resets_a_doomed_item() {
    // A free 100% 놀긍 ties going on with resetting wherever the target is out of reach; the
    // tie goes to innocent, so the table reads as it does for a 놀긍 of 1 meso.
    let weights = [1000, 0, 0, 0, 3000, 0];
    let solve = |price: u64| {
        let config = ChaosConfig { rate: FULL_RATE, price, ..config("방어구", weights, 80_000, 0, 0) };
        solve_chaos(&build_chaos(&config).expect("a goal").params)
    };
    let (free, cheap) = (solve(0), solve(1));
    let n = free.params.n_slots;
    for s in 0..=n {
        for f in 0..=n - s {
            assert_eq!(free.continue_from(s, f), cheap.continue_from(s, f), "({s}, {f})");
        }
    }
    // Going on from 0 failures still pays wherever the target can be reached.
    assert!(free.continue_from(n - 1, 0) > 0);
}
