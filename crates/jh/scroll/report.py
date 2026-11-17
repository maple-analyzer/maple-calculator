"""Everything the screen shows, computed once. Display code only formats this."""

from dataclasses import dataclass

import numpy as np

from scroll.config import ItemConfig, build_params
from scroll.data import Part
from scroll.solver import (
    Action,
    Actions,
    Params,
    State,
    evaluate_threshold,
    option_totals,
    solve_optimal,
)


@dataclass
class Report:
    config: ItemConfig
    part: Part
    params: Params
    state: State
    start_total: float  # optimal expectation from 0/0/N
    current_total: float  # optimal expectation from `state`
    current_components: np.ndarray  # see solver.COMPONENTS
    options: dict[Action, float]  # expected total after each legal action now
    best_action: Action
    policy: Actions  # best action per (s, f) at the current free-item level
    rule_failures: int
    rule_total: float
    best_rule_failures: int
    best_rule_total: float


def parse_state(text: str, n_slots: int) -> State:
    """'성공/실패' or '성공/실패/남은' (e.g. '0/3/5') -> (successes, failures)."""
    try:
        numbers = [int(part) for part in text.strip().split("/")]
    except ValueError as err:
        raise ValueError(f"expected 성공/실패[/남은], got {text!r}") from err
    if len(numbers) not in (2, 3):
        raise ValueError(f"expected 성공/실패[/남은], got {text!r}")
    state = (numbers[0], numbers[1])
    validate_state(n_slots, state)
    if len(numbers) == 3 and sum(numbers) != n_slots:
        raise ValueError(f"{text!r} does not add up to {n_slots} slots")
    return state


def validate_state(n_slots: int, state: State) -> None:
    succ, fail = state
    if succ < 0 or fail < 0 or succ + fail > n_slots:
        raise ValueError(f"state {succ}/{fail} does not fit {n_slots} slots")
    if succ == n_slots and fail != 0:
        raise ValueError(f"state {succ}/{fail} is impossible")


def build_report(config: ItemConfig, state: State, rule_failures: int) -> Report:
    part, params = build_params(config)
    validate_state(part.n_slots, state)
    optimal = solve_optimal(params)
    rules = {k: evaluate_threshold(params, k) for k in range(part.n_slots + 1)}
    best_k = min(rules, key=lambda k: rules[k].total(state))
    return Report(
        config=config,
        part=part,
        params=params,
        state=state,
        start_total=optimal.total((0, 0)),
        current_total=optimal.total(state),
        current_components=optimal.components(state),
        options=option_totals(optimal, state),
        best_action=optimal.top.actions[state],
        policy=optimal.top.actions,
        rule_failures=rule_failures,
        rule_total=rules[min(rule_failures, part.n_slots)].total(state),
        best_rule_failures=best_k,
        best_rule_total=rules[best_k].total(state),
    )
