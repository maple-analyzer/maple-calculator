"""Self-checks for the solver. Run with `just check`."""

import numpy as np

from scroll.simulate import run_many
from scroll.solver import Params, evaluate_threshold, option_totals, solve_optimal


def check_no_reset_closed_form() -> None:
    # Innocent priced out: every failure costs one white, N/p attempts in expectation.
    n_slots, rate, cost, white = 8, 0.3, 345.0, 20000.0
    params = Params(n_slots, rate, cost, white, innocent_cost=1e15)
    expected = n_slots * cost / rate + (n_slots / rate - n_slots) * white
    got = solve_optimal(params).total((0, 0))
    assert np.isclose(got, expected), (got, expected)


def check_sure_success() -> None:
    params = Params(12, 1.0, 290.0, 20000.0, 12000.0, free_whites=2, free_innocents=1)
    got = solve_optimal(params).total((0, 0))
    assert np.isclose(got, 12 * 290.0), got


def check_optimal_beats_thresholds() -> None:
    for rate in (0.15, 0.3, 0.45):
        for free_whites, free_innocents in ((0, 0), (3, 2)):
            params = Params(
                8, rate, 345.0, 20000.0, 12000.0, free_whites, free_innocents
            )
            best = solve_optimal(params)
            for state in best.top.values:
                for max_failures in range(params.n_slots + 1):
                    rule = evaluate_threshold(params, max_failures)
                    assert best.total(state) <= rule.total(state) + 1e-6, (
                        rate,
                        free_whites,
                        free_innocents,
                        state,
                        max_failures,
                    )


def check_free_items_help() -> None:
    plain = Params(8, 0.3, 345.0, 20000.0, 12000.0)
    with_free = Params(8, 0.3, 345.0, 20000.0, 12000.0, free_whites=2, free_innocents=2)
    assert solve_optimal(with_free).total((0, 0)) <= solve_optimal(plain).total((0, 0))


def check_option_totals() -> None:
    # The best option's value must be the state's value, and it must be the chosen action.
    for free_whites, free_innocents in ((0, 0), (2, 1)):
        params = Params(8, 0.3, 345.0, 20000.0, 12000.0, free_whites, free_innocents)
        best = solve_optimal(params)
        for state, action in best.top.actions.items():
            options = option_totals(best, state)
            if action == "done":
                assert not options
                continue
            assert np.isclose(min(options.values()), best.total(state)), state
            assert np.isclose(options[action], best.total(state)), state


def check_monte_carlo() -> None:
    params = Params(8, 0.3, 345.0, 20000.0, 12000.0, free_whites=3, free_innocents=2)
    for solution in (solve_optimal(params), evaluate_threshold(params, 4)):
        for start in ((0, 0), (0, 2)):
            exact = solution.components(start)
            mean, stderr = run_many(solution, start, n_runs=40_000, seed=7)
            gap = np.abs(mean - exact)
            assert np.all(gap <= 5 * stderr + 1e-9), (start, exact, mean, stderr)


def main() -> None:
    checks = (
        check_no_reset_closed_form,
        check_sure_success,
        check_optimal_beats_thresholds,
        check_free_items_help,
        check_option_totals,
        check_monte_carlo,
    )
    for check in checks:
        check()
        print(f"ok  {check.__name__}")


if __name__ == "__main__":
    main()
