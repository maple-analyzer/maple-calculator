//! Self-checks for the solver (formerly `main.py check`).

use scroll::solver::{
    Action, Components, INNOCENT_FREE, INNOCENT_PAID, Params, SCROLL, Solution, State, WHITE_FREE, WHITE_PAID,
    evaluate_threshold, option_totals, solve_optimal,
};

fn params(n_slots: usize, rate: f64, free_whites: usize, free_innocents: usize) -> Params {
    Params {
        n_slots,
        success_rate: rate,
        scroll_cost: 345.0,
        white_cost: 20000.0,
        innocent_cost: 12000.0,
        free_whites,
        free_innocents,
    }
}

fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-8 * want.abs().max(1.0)
}

#[test]
fn no_reset_closed_form() {
    // Innocent priced out: every failure costs one white, N/p attempts in expectation.
    let (n_slots, rate, cost, white) = (8.0, 0.3, 345.0, 20000.0);
    let priced_out = Params { innocent_cost: 1e15, ..params(8, rate, 0, 0) };
    let expected = n_slots * cost / rate + (n_slots / rate - n_slots) * white;
    let got = solve_optimal(&priced_out).total((0, 0));
    assert!(close(got, expected), "{got} vs {expected}");
}

#[test]
fn sure_success() {
    let sure = Params { scroll_cost: 290.0, ..params(12, 1.0, 2, 1) };
    let got = solve_optimal(&sure).total((0, 0));
    assert!(close(got, 12.0 * 290.0), "{got}");
}

#[test]
fn optimal_beats_thresholds() {
    for rate in [0.15, 0.3, 0.45] {
        for (free_whites, free_innocents) in [(0, 0), (3, 2)] {
            let item = params(8, rate, free_whites, free_innocents);
            let best = solve_optimal(&item);
            for max_failures in 0..=item.n_slots {
                let rule = evaluate_threshold(&item, max_failures);
                for &state in best.top().values.keys() {
                    assert!(
                        best.total(state) <= rule.total(state) + 1e-6,
                        "rate {rate}, free {free_whites}/{free_innocents}, \
                         state {state:?}, max_failures {max_failures}"
                    );
                }
            }
        }
    }
}

#[test]
fn free_items_help() {
    let plain = solve_optimal(&params(8, 0.3, 0, 0)).total((0, 0));
    let with_free = solve_optimal(&params(8, 0.3, 2, 2)).total((0, 0));
    assert!(with_free <= plain);
}

#[test]
fn option_totals_agree_with_policy() {
    // The best option's value must be the state's value, and it must be the chosen action.
    for (free_whites, free_innocents) in [(0, 0), (2, 1)] {
        let best = solve_optimal(&params(8, 0.3, free_whites, free_innocents));
        for (&state, &action) in &best.top().actions {
            let options = option_totals(&best, state);
            if action == Action::Done {
                assert!(options.is_empty());
                continue;
            }
            let lowest = options.iter().map(|(_, total)| *total).fold(f64::INFINITY, f64::min);
            let chosen = options.iter().find(|(a, _)| *a == action).expect("chosen").1;
            assert!(close(lowest, best.total(state)), "{state:?}");
            assert!(close(chosen, best.total(state)), "{state:?}");
        }
    }
}

/// splitmix64: a few lines of deterministic randomness, enough for a Monte Carlo check.
struct SplitMix(u64);

impl SplitMix {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Replay the solved policy once from `start`; returns what it used, per component.
fn run_once(solution: &Solution, start: State, rng: &mut SplitMix) -> Components {
    let item = &solution.params;
    let mut used = [0.0; 5];
    let (mut succ, mut fail) = start;
    let (mut free_whites, mut free_innocents) = (item.free_whites, item.free_innocents);
    loop {
        let level = &solution.levels[&(free_whites, free_innocents)];
        match level.actions[&(succ, fail)] {
            Action::Done => return Components(used),
            Action::Attempt => {
                used[SCROLL] += item.scroll_cost;
                if rng.next_f64() < item.success_rate {
                    succ += 1;
                } else {
                    fail += 1;
                }
            }
            Action::White => {
                if free_whites > 0 {
                    free_whites -= 1;
                    used[WHITE_FREE] += 1.0;
                } else {
                    used[WHITE_PAID] += 1.0;
                }
                fail -= 1;
            }
            Action::Innocent => {
                if free_innocents > 0 {
                    free_innocents -= 1;
                    used[INNOCENT_FREE] += 1.0;
                } else {
                    used[INNOCENT_PAID] += 1.0;
                }
                (succ, fail) = (0, 0);
            }
        }
    }
}

#[test]
fn monte_carlo_matches_exact() {
    let item = params(8, 0.3, 3, 2);
    let n_runs = 40_000;
    let mut rng = SplitMix(7);
    for solution in [solve_optimal(&item), evaluate_threshold(&item, 4)] {
        for start in [(0, 0), (0, 2)] {
            let exact = solution.components(start);
            let samples: Vec<Components> = (0..n_runs).map(|_| run_once(&solution, start, &mut rng)).collect();
            for i in 0..5 {
                let mean = samples.iter().map(|s| s[i]).sum::<f64>() / n_runs as f64;
                let var = samples.iter().map(|s| (s[i] - mean).powi(2)).sum::<f64>() / (n_runs - 1) as f64;
                let stderr = (var / n_runs as f64).sqrt();
                assert!(
                    (mean - exact[i]).abs() <= 5.0 * stderr + 1e-9,
                    "start {start:?}, component {i}: exact {}, mean {mean}, stderr {stderr}",
                    exact[i]
                );
            }
        }
    }
}
