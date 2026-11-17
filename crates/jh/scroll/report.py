"""Everything the screen shows, computed once. Display code only formats this."""

import functools
from dataclasses import dataclass

import numpy as np

from scroll.config import ItemConfig, build_params
from scroll.solver import (
    Action,
    Actions,
    Params,
    Solution,
    State,
    evaluate_threshold,
    option_totals,
    solve_optimal,
)

DEFAULT_RULE_FAILURES = 4  # the old rule of thumb, shown for comparison


@dataclass
class Report:
    config: ItemConfig
    params: Params
    state: State
    start_total: float  # optimal expectation from 0/0/N
    current_components: np.ndarray  # optimal expectation from `state`, see COMPONENTS
    options: dict[Action, float]  # expected total after each legal action now
    policy: Actions  # best action per (s, f) at the current free-item level
    rule_failures: int
    rule_total: float
    best_rule_failures: int
    best_rule_total: float

    @property
    def current_total(self) -> float:
        return float(self.current_components @ self.params.prices)

    @property
    def best_action(self) -> Action:
        return self.policy[self.state]


def parse_state(text: str, n_slots: int) -> State:
    """'성공/실패' or '성공/실패/남은' (e.g. '0/3/5') -> (successes, failures).

    Only the format and the optional 남은 sum are checked here; build_report validates.
    """
    try:
        numbers = [int(part) for part in text.strip().split("/")]
    except ValueError as err:
        raise ValueError(f"expected 성공/실패[/남은], got {text!r}") from err
    if len(numbers) not in (2, 3):
        raise ValueError(f"expected 성공/실패[/남은], got {text!r}")
    if len(numbers) == 3 and sum(numbers) != n_slots:
        raise ValueError(f"{text!r} does not add up to {n_slots} slots")
    return numbers[0], numbers[1]


def _validate_state(n_slots: int, state: State) -> None:
    succ, fail = state
    if succ < 0 or fail < 0 or succ + fail > n_slots:
        raise ValueError(f"state {succ}/{fail} does not fit {n_slots} slots")
    if succ == n_slots and fail != 0:
        raise ValueError(f"state {succ}/{fail} is impossible")


@functools.cache
def _solve_item(config: ItemConfig) -> tuple[Params, Solution, dict[int, Solution]]:
    """The state-independent work, cached so the TUI can change only the state for free."""
    params = build_params(config)
    rules = {k: evaluate_threshold(params, k) for k in range(params.n_slots + 1)}
    return params, solve_optimal(params), rules


def build_report(
    config: ItemConfig, state: State, rule_failures: int = DEFAULT_RULE_FAILURES
) -> Report:
    params, optimal, rules = _solve_item(config)
    _validate_state(params.n_slots, state)
    best_k = min(rules, key=lambda k: rules[k].total(state))
    return Report(
        config=config,
        params=params,
        state=state,
        start_total=optimal.total((0, 0)),
        current_components=optimal.components(state),
        options=option_totals(optimal, state),
        policy=optimal.top.actions,
        rule_failures=rule_failures,
        rule_total=rules[min(rule_failures, params.n_slots)].total(state),
        best_rule_failures=best_k,
        best_rule_total=rules[best_k].total(state),
    )
