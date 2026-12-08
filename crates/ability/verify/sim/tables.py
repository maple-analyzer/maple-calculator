"""A goal and the lock guide's policy as plain arrays for the JAX kernel.

Lock sets are coded per line: digit `t` for target position `t` locked (or shown) on
that line, digit `none = len(targets)` for nothing, code = sum_i digit_i * (none+1)^i over
the lines in order. The same code describes a shown set (locks plus this roll's hits).
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np
from ability import strategy as st

from verify.cases import Case


@dataclass(frozen=True)
class Tables:
    option: np.ndarray  # (options, grades): P(option | grade), columns sum to 1
    line_grade: np.ndarray  # (lines, grades): P(grade) per line, lines in order
    targets: np.ndarray  # (targets,): option index per target position
    accept: np.ndarray  # (lines, targets, grades): 1 where the target counts
    value_share: np.ndarray  # (options, grades, values): P(value | option, grade), 0-padded
    value: np.ndarray  # (options, grades, values): the value shown, -1 where padded
    floor: np.ndarray  # (targets,): the lowest value that counts (any value: below them all)
    next_lock: np.ndarray  # (codes, codes): lock set x shown set -> next lock set, -1 unused
    price: np.ndarray  # (lines + 1,): meso-equivalent price by locked line count
    empty: int  # code of the empty lock set


def encode(state: st.State, lines: tuple[int, ...], none: int) -> int:
    on = dict(state)
    return sum(on.get(line, none) * (none + 1) ** i for i, line in enumerate(lines))


def build_tables(case: Case) -> Tables:
    chart, problem, policy = case.chart, case.problem, case.solution.policy
    lines, none = chart.lines, len(problem.targets)
    codes = (none + 1) ** len(lines)
    next_lock = np.full((codes, codes), -1, dtype=np.int32)
    for s, choices in policy.items():
        for shown, nxt in choices.items():
            next_lock[encode(s, lines, none), encode(shown, lines, none)] = encode(nxt, lines, none)
    widest = max(len(row) for row in chart.value.values())
    value_share = np.zeros((len(chart.keys), len(chart.grades), widest), dtype=np.float32)
    value = np.full(value_share.shape, -1, dtype=np.int32)
    for o, key in enumerate(chart.keys):
        for g, grade in enumerate(chart.grades):
            for j, (shown, share) in enumerate(chart.value.get((key, grade), ())):
                value_share[o, g, j], value[o, g, j] = share, shown
    return Tables(
        value_share=value_share,
        value=value,
        floor=np.array([-1 if f is None else f for f in problem.floors], dtype=np.int32),
        option=chart.option.astype(np.float32),
        line_grade=np.stack([chart.line_grade[ln] for ln in lines]).astype(np.float32),
        targets=np.array(problem.targets, dtype=np.int32),
        accept=np.stack([np.asarray(problem.accept[ln], dtype=np.float32) for ln in lines]),
        next_lock=next_lock,
        # a full lock set is never rolled; its slot only keeps the arrays one size
        price=np.array([case.price.get(k, 0.0) for k in range(len(lines) + 1)]),
        empty=encode(st.EMPTY, lines, none),
    )
