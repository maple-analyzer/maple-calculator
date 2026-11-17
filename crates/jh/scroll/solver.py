"""Optimal scroll-trace strategy as a Markov decision process.

State inside one *level*: (successes, failures); remaining slots = n_slots - s - f.
A level is the pair (free whites left, free innocents left). Using a free item moves to a
lower level, so levels form a DAG and are solved bottom-up.

Actions
    attempt   remaining > 0. Cost: one regular scroll. s+1 w.p. p, else f+1.
    white     only offered at remaining == 0 with f > 0: f-1 (one slot back).
              Delaying a white until no slot is left never hurts, because using it early
              only loses the option of resetting without having spent it.
    innocent  back to (0, 0).

Cost bookkeeping uses a component vector (see COMPONENTS) so the same pass yields both the
total and how many of each scroll are expected; the total is `vec @ params.prices`.

The paid innocent loops back to (0, 0) of the same level. For a fixed policy the value is
linear in x = V(0, 0), so V(0, 0) = a / (1 - b) is exact. The optimal policy is found by
policy iteration: greedy step against the current x, exact evaluation, repeat.
"""

from dataclasses import dataclass, field
from typing import Literal

import numpy as np

COMPONENTS = (
    "scroll_traces",
    "white_free",
    "white_paid",
    "innocent_free",
    "innocent_paid",
)
SCROLL, WHITE_FREE, WHITE_PAID, INNOCENT_FREE, INNOCENT_PAID = range(len(COMPONENTS))

Action = Literal["attempt", "white", "innocent", "done"]
State = tuple[int, int]
LevelKey = tuple[int, int]  # (free whites left, free innocents left)
Actions = dict[State, Action]


@dataclass(frozen=True)
class Params:
    n_slots: int
    success_rate: float
    scroll_cost: float
    white_cost: float
    innocent_cost: float
    free_whites: int = 0
    free_innocents: int = 0

    @property
    def prices(self) -> np.ndarray:
        return np.array([1.0, 0.0, self.white_cost, 0.0, self.innocent_cost])


@dataclass
class Level:
    values: dict[State, np.ndarray]
    actions: Actions


@dataclass
class Solution:
    params: Params
    levels: dict[LevelKey, Level] = field(default_factory=dict)

    @property
    def top(self) -> Level:
        return self.levels[(self.params.free_whites, self.params.free_innocents)]

    def components(self, state: State) -> np.ndarray:
        return self.top.values[state]

    def total(self, state: State) -> float:
        return float(self.components(state) @ self.params.prices)


def _unit(index: int, amount: float = 1.0) -> np.ndarray:
    vec = np.zeros(len(COMPONENTS))
    vec[index] = amount
    return vec


def _reset_value(
    key: LevelKey, levels: dict[LevelKey, Level], own_start: np.ndarray
) -> np.ndarray:
    """Components of 'innocent' on level `key`.

    A free innocent drops to the level with one fewer; a paid one restarts this level at
    `own_start` = V(0, 0) of this level.
    """
    free_whites, free_innocents = key
    if free_innocents > 0:
        lower = levels[(free_whites, free_innocents - 1)]
        return _unit(INNOCENT_FREE) + lower.values[(0, 0)]
    return _unit(INNOCENT_PAID) + own_start


def _options(
    params: Params,
    key: LevelKey,
    levels: dict[LevelKey, Level],
    values: dict[State, np.ndarray],
    state: State,
    reset_value: np.ndarray,
    fixed: Actions | None,
) -> dict[Action, np.ndarray]:
    """Components of every legal action at `state`. The single home of the transition rules.

    values: this level's values; (s+1, *) and (s, f+1) must already be filled.
    fixed: the policy that follows; only the paid-white loop below depends on it.
    """
    n_slots, rate = params.n_slots, params.success_rate
    free_whites, free_innocents = key
    succ, fail = state
    options: dict[Action, np.ndarray] = {}
    if n_slots - succ - fail > 0:
        options["attempt"] = (
            _unit(SCROLL, params.scroll_cost)
            + rate * values[(succ + 1, fail)]
            + (1 - rate) * values[(succ, fail + 1)]
        )
    elif free_whites > 0:
        lower = levels[(free_whites - 1, free_innocents)]
        options["white"] = _unit(WHITE_FREE) + lower.values[(succ, fail - 1)]
    elif fixed is None or fixed[(succ, fail - 1)] == "attempt":
        # Paid white then attempt from (s, f-1): failing returns here, so solve
        # V = W + c + p V(s+1, f-1) + (1-p) V for V.
        options["white"] = (
            _unit(WHITE_PAID)
            + _unit(SCROLL, params.scroll_cost)
            + rate * values[(succ + 1, fail - 1)]
        ) / rate
    else:
        options["white"] = _unit(WHITE_PAID) + reset_value
    # Added last so it loses ties; resetting an empty item is never useful.
    if state != (0, 0):
        options["innocent"] = reset_value
    return options


def _sweep(
    params: Params,
    key: LevelKey,
    levels: dict[LevelKey, Level],
    reset_value: np.ndarray,
    fixed: Actions | None,
) -> Level:
    """One backward pass over the (s, f) grid of a single level.

    reset_value: components of choosing 'innocent' here, the innocent's own cost included.
    fixed: follow these actions; None picks the cheapest action by total.
    """
    n_slots, prices = params.n_slots, params.prices
    values: dict[State, np.ndarray] = {(n_slots, 0): np.zeros(len(COMPONENTS))}
    actions: Actions = {(n_slots, 0): "done"}

    # s descending; within s, f descending, so (s+1, *) and (s, f+1) are always ready.
    for succ in range(n_slots - 1, -1, -1):
        for fail in range(n_slots - succ, -1, -1):
            state = (succ, fail)
            options = _options(params, key, levels, values, state, reset_value, fixed)
            if fixed is None:
                choice = min(options, key=lambda act: float(options[act] @ prices))
            else:
                choice = fixed[state]
            values[state] = options[choice]
            actions[state] = choice
    return Level(values=values, actions=actions)


def _evaluate_paid_level(
    params: Params, key: LevelKey, levels: dict[LevelKey, Level], fixed: Actions
) -> Level:
    """Exact value of a fixed policy on a level whose innocents are paid."""
    base = _unit(INNOCENT_PAID)
    at_zero = _sweep(params, key, levels, base, fixed).values[(0, 0)]
    at_one = _sweep(params, key, levels, base + _unit(SCROLL), fixed).values[(0, 0)]
    loop_prob = at_one[SCROLL] - at_zero[SCROLL]
    restart = at_zero / (1 - loop_prob)
    return _sweep(params, key, levels, base + restart, fixed)


def _solve_level(
    params: Params, key: LevelKey, levels: dict[LevelKey, Level], fixed: Actions | None
) -> Level:
    if key[1] > 0:  # free innocents left: no loop back into this level
        reset_value = _reset_value(key, levels, own_start=np.zeros(len(COMPONENTS)))
        return _sweep(params, key, levels, reset_value, fixed)
    if fixed is not None:
        return _evaluate_paid_level(params, key, levels, fixed)

    # Policy iteration, starting from "never reset".
    prices = params.prices
    never_reset = threshold_actions(params.n_slots, params.n_slots)
    level = _evaluate_paid_level(params, key, levels, never_reset)
    while True:
        reset_value = _reset_value(key, levels, level.values[(0, 0)])
        greedy = _sweep(params, key, levels, reset_value, None).actions
        improved = _evaluate_paid_level(params, key, levels, greedy)
        old, new = level.values[(0, 0)] @ prices, improved.values[(0, 0)] @ prices
        if new >= old - 1e-9 * max(1.0, abs(old)):
            return level
        level = improved


def _solve(params: Params, fixed: Actions | None) -> Solution:
    solution = Solution(params=params)
    for free_innocents in range(params.free_innocents + 1):
        for free_whites in range(params.free_whites + 1):
            key = (free_whites, free_innocents)
            solution.levels[key] = _solve_level(params, key, solution.levels, fixed)
    return solution


def solve_optimal(params: Params) -> Solution:
    return _solve(params, None)


def option_totals(solution: Solution, state: State) -> dict[Action, float]:
    """Expected total traces of each legal action at `state`, optimal play afterwards."""
    params = solution.params
    if state[0] == params.n_slots:
        return {}
    key = (params.free_whites, params.free_innocents)
    top = solution.top
    reset_value = _reset_value(key, solution.levels, top.values[(0, 0)])
    options = _options(
        params, key, solution.levels, top.values, state, reset_value, top.actions
    )
    return {action: float(vec @ params.prices) for action, vec in options.items()}


def threshold_actions(n_slots: int, max_failures: int) -> Actions:
    """The rule of thumb: reset as soon as failures exceed max_failures, else keep going."""
    actions: Actions = {(n_slots, 0): "done"}
    for succ in range(n_slots):
        for fail in range(n_slots - succ + 1):
            remaining = n_slots - succ - fail
            if fail > max_failures:
                actions[(succ, fail)] = "innocent"
            else:
                actions[(succ, fail)] = "attempt" if remaining > 0 else "white"
    return actions


def evaluate_threshold(params: Params, max_failures: int) -> Solution:
    return _solve(params, threshold_actions(params.n_slots, max_failures))
