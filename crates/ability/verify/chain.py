"""A second exact solver for small charts: the board-remembering game as one explicit
Markov chain, solved by policy iteration with dense linear solves.

It shares nothing with `verify.game` but the problem's lock sets: the roll is walked
option by option, and values come from `np.linalg.solve` rather than the per-lock-set
closed form. On a toy chart (a few options) the two must agree to rounding.
"""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from ability import strategy as st
from ability.chart import Chart

ROUNDS = 200
IMPROVE = 1e-12  # switch only when another option is better by more than this


def toy_chart(base: Chart, keys: tuple[str, ...]) -> Chart:
    """Only `keys`, each grade column rescaled to sum to 1: a small hypothetical chart."""
    rows = base.index_of(keys)
    option = base.option[rows]
    return replace(
        base,
        keys=keys,
        names=tuple(base.names[i] for i in rows),
        option=option / option.sum(axis=0, keepdims=True),
    )


def walk_cells(chart: Chart, accept: st.Accept, targets, state: st.State) -> dict:
    """P(free-line tuple, hit set) for one reset, walking every grade and option."""
    q, w = chart.option, chart.line_grade
    locked = {line: targets[t] for line, t in state}
    free = [line for line in chart.lines if line not in locked]
    out: dict = {}

    def walk(
        i: int, excluded: list[int], prob: float, board: tuple, hits: list
    ) -> None:
        if i == len(free):
            key = (board, frozenset(hits))
            out[key] = out.get(key, 0.0) + prob
            return
        line = free[i]
        for g in range(len(chart.grades)):
            left = 1.0 - sum(q[e, g] for e in excluded)
            if w[line][g] == 0 or left <= 0:
                continue
            for o in range(len(chart.keys)):
                if o in excluded or q[o, g] == 0:
                    continue
                hit = []
                if o in targets and accept[line][targets.index(o)][g]:
                    hit = [(line, targets.index(o))]
                step = prob * w[line][g] * q[o, g] / left
                walk(i + 1, [*excluded, o], step, (*board, o), hits + hit)

    walk(0, list(locked.values()), 1.0, (), [])
    return out


def chain_value(
    problem: st.Problem, price: dict[int, float], fixed: st.Policy | None = None
) -> float:
    """Expected total cost from a fresh ability: the optimum, or `fixed`'s value."""
    chart, targets = problem.chart, problem.targets
    live = [s for s in problem.states if not problem.terminal(s)]
    cells = {
        s: list(walk_cells(chart, problem.accept, targets, s).items()) for s in live
    }
    free = {
        s: [line for line in chart.lines if line not in {ln for ln, _ in s}]
        for s in problem.states
    }
    index: dict = {}
    order: list = []

    def node(n) -> int:
        if n not in index:
            index[n] = len(order)
            order.append(n)
        return index[n]

    def carry(s, y, nxt):
        """The node `nxt` starts on: its free lines keep what the roll showed."""
        board = {ln: targets[t] for ln, t in s}
        board.update(zip(free[s], y))
        return (nxt, tuple(board[ln] for ln in free[nxt]))

    node((st.EMPTY, None))  # a fresh ability: nothing on display to repeat
    rows = []
    i = 0
    while i < len(order):
        s, x = order[i]
        repeat = sum(p for (y, _), p in cells[s] if y == x)
        row = []
        for (y, h), p in cells[s]:
            if y == x:
                continue  # A2: the same tuple cannot show again
            options = problem.options(s | h) if fixed is None else [fixed[s][s | h]]
            targets_of = [
                (o, -1 if problem.terminal(o) else node(carry(s, y, o)))
                for o in options
            ]
            row.append((p / (1 - repeat), targets_of))
        rows.append(row)
        i += 1

    # a proper start: the biggest still-completable set, keeping what is locked
    ok = {s: problem.completable(s) for s in problem.states}
    policy = [
        [
            max(
                range(len(opts)),
                key=lambda j: (
                    ok[opts[j][0]],
                    len(opts[j][0]),
                    order[k][0] <= opts[j][0],
                ),
            )
            for _, opts in row
        ]
        for k, row in enumerate(rows)
    ]
    cost = np.array([price[len(s)] for s, _ in order])
    for _ in range(ROUNDS):
        step = np.eye(len(order))
        for k, row in enumerate(rows):
            for (p, opts), j in zip(row, policy[k]):
                if opts[j][1] >= 0:
                    step[k, opts[j][1]] -= p
        value = np.linalg.solve(step, cost)
        changed = 0
        for k, row in enumerate(rows):
            for a, (_, opts) in enumerate(row):
                vals = [0.0 if t < 0 else value[t] for _, t in opts]
                b = int(np.argmin(vals))
                if vals[b] < vals[policy[k][a]] * (1 - IMPROVE):
                    policy[k][a] = b
                    changed += 1
        if not changed:
            return float(value[0])
    raise RuntimeError(f"policy iteration did not settle in {ROUNDS} rounds")
