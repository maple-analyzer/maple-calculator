"""Cheapest way to complete a set of target options on one ability.

Specified in docs/strategy.md. A state is what is locked: a set of (line, target position)
pairs. After every reset the player sees the locked lines plus whatever targets the free
lines now show, and picks the next lock set from those. The expected cost of the best such
policy solves a Bellman equation over the (few dozen) states, found here by policy
iteration: evaluate a policy exactly with one linear solve, improve it greedily, repeat.

The identical-result reroll (A2) is modelled with every lock state entered on an empty
board (docs/strategy.md#the-identical-result-reroll-a2): the free lines' options are
unknown on entry, and blocked exactly while the lock set stays the same.

This module only computes. It takes a `Chart` and plain dicts; game numbers still come from
`data/*.csv` through `ability.chart.load_chart`.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from itertools import chain, combinations, permutations

import numpy as np

from ability.chart import Chart, safe_div
from ability.pricing import Prices, to_meso

State = frozenset[tuple[int, int]]  # (line, index into `targets`)
# line -> (target position, grade) acceptance; docs/strategy.md#inputs
Accept = dict[int, np.ndarray]

EMPTY: State = frozenset()
TIE = 1e-12  # relative margin a new choice must beat to replace the current one
MAX_ROUNDS = 100  # policy iteration settles in a handful; more means it cycles


# --- Which grades count ------------------------------------------------------------------


def positional(masks: dict[int, np.ndarray], n_targets: int) -> Accept:
    """A goal in `GOALS` (accepted grades per line) as per-target acceptance: every target
    is held to its line's grades."""
    return {line: np.tile(m, (n_targets, 1)) for line, m in masks.items()}


def exact_grades(chart: Chart, grades: tuple[str, ...]) -> Accept:
    """Per-target goals: target `t` counts only at `grades[t]`, on any line."""
    rows = np.array([[g == want for g in chart.grades] for want in grades], float)
    return {line: rows.copy() for line in chart.lines}


# --- One reset ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Boards:
    """One reset from a state, cell by cell: per (board, hit set) the probability.

    A board is the free lines' option types as a tuple, every grade summed (A2 compares
    nothing else). Entry `k` is board `board[k]` (numbered from 0) showing hit set
    `hits[k]` with probability `mass[k]`.
    """

    board: np.ndarray  # (entries,) int
    hits: list[State]
    mass: np.ndarray  # (entries,)


def roll_boards(
    chart: Chart, accept: Accept, targets: tuple[int, ...], state: State
) -> Boards:
    """The joint of one reset from `state` over (board, hit set).

    A hit is (line, target position): a free line showing a not-yet-locked target at a grade
    `accept` counts for that target on that line. Free lines resolve in line order, each
    excluding the locked options and every option an earlier free line drew (docs/domain.md
    §3), so the joint is built one free line at a time as an (o, accepted?) pair per line.
    """
    q = chart.option
    n_opt, n_grade = q.shape
    locked = {line: targets[t] for line, t in state}
    free = [line for line in chart.lines if line not in locked]
    excluded = list(locked.values())
    base = chart.remaining(excluded)

    joint = np.ones(())  # axes: (o, accepted) per free line drawn so far
    removed = np.zeros(n_grade)  # axes: o per earlier free line, then grade
    for i, line in enumerate(free):
        den = base - removed
        # per option, the grades that count: its target's row; a non-target never counts
        m = np.zeros_like(q)
        for t, o in enumerate(targets):
            m[o] = accept[line][t]
        draw = safe_div(chart.line_grade[line], den)
        # axes: earlier o's, new o, accepted
        cond = np.stack([draw @ (q * m).T, draw @ (q * (1 - m)).T], axis=-1)
        cond[..., excluded, :] = 0.0
        for j in range(i):  # the new line cannot repeat an earlier free line's option
            shape = [1] * (i + 1)
            shape[j] = shape[i] = n_opt
            cond = np.where(
                np.eye(n_opt, dtype=bool).reshape(shape)[..., None], 0.0, cond
            )
        # line cond's earlier-o axes up with joint's (o, accepted) pairs
        for j in range(i):
            cond = np.expand_dims(cond, 2 * j + 1)
        joint = joint[..., None, None] * cond
        removed = removed[..., None, :] + q.reshape((1,) * i + (n_opt, n_grade))

    none = len(targets)
    label = np.full((n_opt, 2), none)
    for t, o in enumerate(targets):
        if o not in excluded:
            label[o, 0] = t  # accepted grade only; axis 1 index 0 is "accepted"
    code = np.zeros(joint.shape, dtype=np.int64)
    tuple_id = np.zeros(joint.shape, dtype=np.int64)
    for i in range(len(free)):
        shape = [1] * joint.ndim
        shape[2 * i], shape[2 * i + 1] = n_opt, 2
        code = code + label.reshape(shape) * (none + 1) ** i
        ids = np.repeat(np.arange(n_opt)[:, None], 2, axis=1) * n_opt**i
        tuple_id = tuple_id + ids.reshape(shape)

    live = joint.ravel() > 0
    n_codes = (none + 1) ** len(free)
    key = tuple_id.ravel()[live] * n_codes + code.ravel()[live]
    keys, inverse = np.unique(key, return_inverse=True)
    mass = np.bincount(inverse, weights=joint.ravel()[live], minlength=len(keys))
    _, board = np.unique(keys // n_codes, return_inverse=True)
    hits = []
    for c in keys % n_codes:
        digits = [(c // (none + 1) ** i) % (none + 1) for i in range(len(free))]
        hits.append(
            frozenset((line, int(t)) for line, t in zip(free, digits) if t != none)
        )
    return Boards(board.astype(int), hits, mass)


def roll_outcomes(
    chart: Chart, accept: Accept, targets: tuple[int, ...], state: State
) -> dict[State, float]:
    """P(the free lines show exactly these target hits) for one reset from `state`."""
    boards = roll_boards(chart, accept, targets, state)
    out: dict[State, float] = {}
    for hits, p in zip(boards.hits, boards.mass):
        out[hits] = out.get(hits, 0.0) + float(p)
    return out


# --- The decision problem ----------------------------------------------------------------


def placeable(chart: Chart, line: int, option: int, mask: np.ndarray) -> bool:
    """Whether `option` can show on `line` at a grade in `mask`."""
    return bool((chart.line_grade[line] * mask * chart.option[option]).sum() > 0)


@dataclass(frozen=True)
class Problem:
    chart: Chart
    accept: Accept
    targets: tuple[int, ...]
    lockable_lines: tuple[int, ...]
    # every lock set the player could hold, terminal ones included
    states: tuple[State, ...]
    # non-terminal state -> (locks ∪ hits, P)
    shown: dict[State, list[tuple[State, float]]]
    # non-terminal state -> per (board, outcome) entry: board number, index into
    # `shown[s]`, probability; `None` when A2 is left out (`reroll=False`)
    boards: dict[State, tuple[np.ndarray, np.ndarray, np.ndarray]] | None

    def terminal(self, s: State) -> bool:
        return len(s) == len(self.targets)

    def fits(self, line: int, t: int) -> bool:
        """Whether target position `t` can show on `line` at a grade that counts."""
        return placeable(self.chart, line, self.targets[t], self.accept[line][t])

    def options(self, shown: State) -> list[State]:
        """Next lock sets after seeing `shown`: any subset, keeping only lockable lines.

        Every target on display at once completes the ability whether or not it is
        locked, so the full set is always on offer when shown.
        """
        if self.terminal(shown):
            return [shown]
        keep = [h for h in shown if h[0] in self.lockable_lines]
        return [frozenset(c) for c in _subsets(keep)]

    def completable(self, s: State) -> bool:
        """The remaining targets can still be matched to distinct free lines."""
        left = [t for t in range(len(self.targets)) if t not in {t for _, t in s}]
        free = [line for line in self.chart.lines if line not in {ln for ln, _ in s}]
        return any(
            all(self.fits(ln, t) for ln, t in zip(lines, left))
            for lines in permutations(free, len(left))
        )


def _subsets(items):
    return chain.from_iterable(combinations(items, r) for r in range(len(items) + 1))


def build(
    chart: Chart,
    accept: Accept,
    targets: tuple[int, ...],
    lockable_lines: tuple[int, ...] | None = None,
    reroll: bool = True,
) -> Problem:
    """Every state and its one-reset outcomes; `reroll=False` leaves A2 out."""
    if len(set(targets)) != len(targets):
        raise ValueError(f"duplicate targets: {targets}")
    if len(targets) > len(chart.lines):
        raise ValueError(f"{len(targets)} targets for {len(chart.lines)} lines")
    lockable_lines = chart.lines if lockable_lines is None else lockable_lines

    states = []
    for lines in _subsets(chart.lines):
        for ts in permutations(range(len(targets)), len(lines)):
            s = frozenset(zip(lines, ts))
            terminal = len(s) == len(targets)
            if not terminal and any(ln not in lockable_lines for ln in lines):
                continue
            if all(placeable(chart, ln, targets[t], accept[ln][t]) for ln, t in s):
                states.append(s)
    shown, boards = {}, {}
    for s in states:
        if len(s) < len(targets):
            cells = roll_boards(chart, accept, targets, s)
            index = {h: i for i, h in enumerate(dict.fromkeys(cells.hits))}
            outcome = np.array([index[h] for h in cells.hits], dtype=int)
            marginal = np.bincount(outcome, weights=cells.mass, minlength=len(index))
            shown[s] = [(s | h, float(marginal[i])) for h, i in index.items()]
            boards[s] = (cells.board, outcome, cells.mass)
    return Problem(
        chart,
        accept,
        targets,
        tuple(lockable_lines),
        tuple(states),
        shown,
        boards if reroll else None,
    )


# --- Solving -----------------------------------------------------------------------------

Policy = dict[State, dict[State, State]]  # state -> shown -> next lock set


@dataclass(frozen=True)
class Solution:
    """Remaining expected cost per state under one policy, scalar and per currency."""

    problem: Problem
    policy: Policy
    value: dict[State, float]  # meso-equivalent
    spend: dict[State, dict[str, float]]

    @property
    def start(self) -> float:
        return self.value[EMPTY]


def scalar_prices(prices: Prices, meso_value: dict[str, float]) -> dict[int, float]:
    return {k: to_meso(row, meso_value) for k, row in prices.items()}


def _reachable(problem: Problem, policy: Policy) -> set[State]:
    reach, frontier = {EMPTY}, [EMPTY]
    while frontier:
        s = frontier.pop()
        if problem.terminal(s):
            continue
        for shown, _ in problem.shown[s]:
            nxt = policy[s][shown]
            if nxt not in reach:
                reach.add(nxt)
                frontier.append(nxt)
    return reach


def _solve_linear(
    problem: Problem,
    policy: Policy,
    states: set[State],
    costs: Mapping[State, Sequence[float] | np.ndarray],
) -> dict[State, np.ndarray]:
    """`V = n c + Q V` on the non-terminal `states`; terminal states cost nothing.

    Per state, `n` is the expected number of resets before the lock set changes and `Q`
    where it changes to (`_lock_chain`). A policy that can loop forever makes the system
    singular.
    """
    live = [s for s in problem.states if s in states and not problem.terminal(s)]
    index = {s: i for i, s in enumerate(live)}
    step = np.eye(len(live))
    rhs = []
    for s in live:
        rolls, moves = _lock_chain(problem, policy, s)
        for nxt, p in moves.items():
            if nxt in index:
                step[index[s], index[nxt]] -= p
        rhs.append(rolls * np.asarray(costs[s], dtype=float))
    solved = np.linalg.solve(step, np.array(rhs))
    width = solved.shape[1]
    out = {
        s: np.zeros(width)
        for s in problem.states
        if s in states and problem.terminal(s)
    }
    out.update(zip(live, solved))
    return out


def _lock_chain(
    problem: Problem, policy: Policy, s: State
) -> tuple[float, dict[State, float]]:
    """Resets spent in `s` before the lock set changes, and P(each next lock set).

    docs/strategy.md#the-identical-result-reroll-a2: `s` is entered on an empty board. With
    `P(y)` a board's mass, `stay(y)` / `leave(y)` its part whose outcome keeps / changes
    the lock set, `a(y) = stay(y) / (1 - leave(y))`, the expected resets are
    `1 + Σ a(y)(1 - P(y)) / (1 - A)` and an outcome leaving from board `y` carries weight
    `P(y, g)(1 - P(y)) / (1 - leave(y)) / (1 - A)`, where
    `1 - A = Σ leave(y)(1 - P(y)) / (1 - leave(y))` (written so that nothing cancels).
    Without A2 these are `1 / (1 - stay)` and `P(g) / (1 - stay)`.
    """
    outcomes = problem.shown[s]
    nxt = [policy[s][shown] for shown, _ in outcomes]
    stays = np.array([n == s for n in nxt])
    if problem.boards is None:
        p = np.array([q for _, q in outcomes])
        rate = p[~stays].sum()
        weight = p / rate
    else:
        board, outcome, mass = problem.boards[s]
        n_board = board.max() + 1
        staying = stays[outcome]
        total = np.bincount(board, weights=mass, minlength=n_board)
        stay = np.bincount(board, weights=mass * staying, minlength=n_board)
        leave = total - stay
        kept = 1.0 - leave
        rate = safe_div(leave * (1.0 - total), kept).sum()
        held = safe_div(stay * (1.0 - total), kept).sum()
        share = safe_div(1.0 - total, kept)[board] * mass * ~staying
        weight = np.bincount(outcome, weights=share, minlength=len(outcomes)) / rate
        weight = weight * (rate > 0)
    if rate <= 0:
        raise ValueError(f"the policy never leaves {sorted(s)}")
    rolls = 1.0 / rate if problem.boards is None else 1.0 + held / rate
    moves: dict[State, float] = {}
    for n, w, stay_here in zip(nxt, weight, stays):
        if not stay_here:
            moves[n] = moves.get(n, 0.0) + float(w)
    return float(rolls), moves


def _costs(
    problem: Problem, prices: Prices, meso_value: dict[str, float]
) -> dict[State, list[float]]:
    """Per state: meso-equivalent price of one reset, then the price in each currency."""
    scalar = scalar_prices(prices, meso_value)
    return {
        s: [scalar[len(s)], *prices[len(s)].values()]
        for s in problem.states
        if not problem.terminal(s)
    }


def evaluate(
    problem: Problem, policy: Policy, prices: Prices, meso_value: dict[str, float]
) -> Solution:
    """Exact expected cost of a policy over the states it reaches from `EMPTY`."""
    solved = _solve_linear(
        problem,
        policy,
        _reachable(problem, policy),
        _costs(problem, prices, meso_value),
    )
    currencies = list(next(iter(prices.values())))
    return Solution(
        problem,
        policy,
        {s: float(v[0]) for s, v in solved.items()},
        {s: dict(zip(currencies, map(float, v[1:]))) for s, v in solved.items()},
    )


def _initial_policy(problem: Problem) -> Policy:
    """Lock as much as can still be completed, preferring to keep what is locked.

    From a completable state this grows the lock set with positive probability and never
    shrinks it, so every state reaches a terminal one: a proper starting policy.
    """
    ok = {s: problem.completable(s) for s in problem.states}
    policy: Policy = {}
    for s, outcomes in problem.shown.items():
        policy[s] = {}
        for shown, _ in outcomes:
            policy[s][shown] = max(
                problem.options(shown),
                key=lambda o: (ok[o], len(o), s <= o, sorted(o)),
            )
    return policy


def evaluate_everywhere(
    problem: Problem, policy: Policy, prices: Prices, meso_value: dict[str, float]
) -> dict[State, float]:
    """Scalar value of every state under a policy proper everywhere, not only from `EMPTY`."""
    solved = _solve_linear(
        problem, policy, set(problem.states), _costs(problem, prices, meso_value)
    )
    return {s: float(v[0]) for s, v in solved.items()}


RESETS = "resets"  # the reset-count column of `remaining`, beside the currencies


def remaining(
    problem: Problem, policy: Policy, prices: Prices
) -> dict[State, dict[str, float]]:
    """Expected remaining spend from every state, per currency, plus `RESETS` resets.

    With `c` one reset's price in a state (1 for the reset count), each column solves the
    same lock chain as the value (docs/strategy.md#remaining-spend). The policy must be
    proper everywhere, as `solve`'s is.
    """
    columns = [*next(iter(prices.values())), RESETS]
    step = {
        s: np.array([*prices[len(s)].values(), 1.0])
        for s in problem.states
        if not problem.terminal(s)
    }
    mean = _solve_linear(problem, policy, set(problem.states), step)
    return {s: dict(zip(columns, map(float, v))) for s, v in mean.items()}


def solve(
    problem: Problem, prices: Prices, meso_value: dict[str, float]
) -> Solution | None:
    """The cheapest policy by policy iteration; `None` if the targets cannot all be placed."""
    if not problem.completable(EMPTY):
        return None
    policy = _initial_policy(problem)
    for _ in range(MAX_ROUNDS):
        value = evaluate_everywhere(problem, policy, prices, meso_value)
        changed = False
        for s, outcomes in problem.shown.items():
            for shown, _ in outcomes:
                current = policy[s][shown]
                best = min(problem.options(shown), key=lambda o: (value[o], sorted(o)))
                if value[best] < value[current] - TIE * max(1.0, value[current]):
                    policy[s][shown] = best
                    changed = True
        if not changed:
            return evaluate(problem, policy, prices, meso_value)
    raise RuntimeError(f"policy iteration did not settle in {MAX_ROUNDS} rounds")


# --- Fixed-order plans (the stage tables, chained) ---------------------------------------


def plan_policy(
    problem: Problem, order: tuple[int, ...], first_line: int
) -> Policy | None:
    """The stage tables' way of playing, as a policy.

    `order` lists target positions: all but the last go on non-first lines, in that order,
    each locked the moment it shows on a free non-first line; the last goes on
    `first_line`. Every other hit is ignored, including a full board shown early, so the
    expected cost equals the sum of the matching stage costs. `None` if the plan cannot
    be played under this goal.
    """
    *others, last = order
    if not problem.fits(first_line, last):
        return None
    if any(
        not any(problem.fits(ln, t) for ln in problem.chart.lines if ln != first_line)
        for t in others
    ):
        return None
    policy: Policy = {}
    for s, outcomes in problem.shown.items():
        policy[s] = {}
        k = len(s)
        for shown, _ in outcomes:
            new = shown - s
            if k < len(others):
                pick = [h for h in new if h[1] == others[k] and h[0] != first_line]
            else:
                pick = [h for h in new if h[1] == last and h[0] == first_line]
            policy[s][shown] = s | frozenset(pick[:1])
    return policy


def best_plan(
    problem: Problem, prices: Prices, meso_value: dict[str, float], first_line: int
) -> tuple[tuple[int, ...], Solution] | None:
    """The cheapest fixed order; `None` if no order is playable."""
    found = []
    for order in permutations(range(len(problem.targets))):
        policy = plan_policy(problem, order, first_line)
        if policy is not None:
            found.append((order, evaluate(problem, policy, prices, meso_value)))
    return min(found, key=lambda x: x[1].start) if found else None
