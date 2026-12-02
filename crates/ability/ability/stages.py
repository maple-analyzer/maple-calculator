"""The three stages of docs/model.md: success probability per option, vectorized.

Stages, in the order a player rolls them:

  1   nothing locked              -> an accepted option on any non-first line
  2   one line locked             -> an accepted option on the remaining non-first line
  3   every non-first line locked -> legendary on the first line

The stage number is the number of locked lines plus one, which is exactly how
`reset_cost.csv` is indexed. The reference sheet calls these A/B/C; the mapping is in
docs/reference.md.
"""

from __future__ import annotations

from dataclasses import dataclass
from itertools import permutations, product

import numpy as np

from ability.chart import Chart, safe_div
from ability.config import FIRST_LINE

# --- The exclusion-aware draw ------------------------------------------------------------


def draw_matrix(chart: Chart, locked: list[int]) -> np.ndarray:
    """`d(o | g, K)` as an (|O|, |G|) matrix, rows in `K` zeroed."""
    d = safe_div(chart.option, chart.remaining(locked)[None, :])
    d[locked, :] = 0.0
    return d


def _reduce(p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Min and max over the choice axis, treating an all-invalid target as unreachable."""
    empty = np.isnan(p).all(axis=0)
    p = np.where(np.isnan(p), np.where(empty, 0.0, np.nan), p)
    return np.nanmin(p, axis=0), np.nanmax(p, axis=0)


# --- Stages ------------------------------------------------------------------------------


def stage_one(chart: Chart, accepted: np.ndarray) -> np.ndarray:
    """p₁ per option: nothing locked, the target lands on any line but the first."""
    lines = chart.lines
    if len(lines) != 3:
        raise ValueError(f"stage one is written for a 3-line ability, got {lines}")
    q = chart.option
    w1, w2, w3 = (chart.line_grade[i] for i in lines)

    first = q @ w1  # (o1,)
    after_one = 1.0 - q  # (o1, g): mass left once o1 is excluded

    # B2 — line 2 hits the target directly.
    b2 = safe_div((w2 * accepted)[None, :], after_one) @ q.T  # (o1, target)

    # B3 — line 2 takes some o2 instead, then line 3 hits the target.
    second = safe_div(w2[None, :], after_one) @ q.T  # (o1, o2)
    np.fill_diagonal(second, 0.0)  # o2 cannot repeat o1

    after_two = after_one[:, None, :] - q[None, :, :]  # (o1, o2, g)
    # (o1, o2, target)
    third = safe_div((w3 * accepted)[None, None, :], after_two) @ q.T

    b3 = np.einsum("is,ist->it", second, third)
    b3 -= second * np.diagonal(third, axis1=1, axis2=2)  # drop o2 == target

    total = b2 + b3
    np.fill_diagonal(total, 0.0)  # o1 == target means no other line can hold it
    return total.T @ first


def stage_two(
    chart: Chart, locked: list[int], free_line: int, accepted: np.ndarray
) -> np.ndarray:
    """p₂ per option: the first line draws anything but the target, then `free_line` hits."""
    q = chart.option
    first = stage_three(chart, locked)  # (|O|,) over o1: what the first line draws

    # After o1 is drawn, the free line excludes K ∪ {o1}.
    remaining = chart.remaining(locked)[None, :] - q  # (|O|, |G|) indexed by o1
    weight = chart.line_grade[free_line] * accepted
    hit = safe_div(weight[None, :], remaining) @ q.T  # (o1, target)

    hit[locked, :] = 0.0  # o1 cannot be an already-locked type
    hit[:, locked] = 0.0  # nor can the target be one
    np.fill_diagonal(hit, 0.0)  # o1 == target means the first line stole it
    return hit.T @ first


def stage_two_range(
    chart: Chart, accepted: np.ndarray
) -> tuple[np.ndarray, np.ndarray]:
    """p₂ over every choice of which line to lock, what to lock there, in both directions.

    The player decides which of the non-first lines to keep, so both role assignments are
    available and both belong in the range. They coincide while lines 2 and 3 share a grade
    distribution and diverge sharply the moment they do not.
    """
    rows = []
    for locked_line, free_line in permutations(chart.other_lines, 2):
        for k in chart.lockable(locked_line, accepted).tolist():
            p = stage_two(chart, [k], free_line, accepted)
            p[k] = np.nan  # the target being the locked option is not this stage
            rows.append(p)
    if not rows:  # no line can hold a hit to lock: the goal is out of reach
        unreachable = np.zeros(len(chart.keys))
        return unreachable, unreachable
    return _reduce(np.array(rows))


def stage_three(chart: Chart, locked: list[int]) -> np.ndarray:
    """p₃ per option: the first line, rerolled alone, draws the target given `K` locked."""
    return draw_matrix(chart, locked) @ chart.line_grade[FIRST_LINE]


def stage_three_range(
    chart: Chart, accepted: np.ndarray
) -> tuple[np.ndarray, np.ndarray]:
    """p₃ over every admissible set of locked options, one per non-first line.

    The player picks what sits on the locked lines, and that choice moves p₃, so the
    honest answer is the range it can take. Lock sets are enumerated per line, so lines
    with different grade distributions get different candidate pools.
    """
    q = chart.option
    pools = [chart.lockable(line, accepted).tolist() for line in chart.other_lines]
    locks = np.array([c for c in product(*pools) if len(set(c)) == len(c)], dtype=int)
    if locks.size == 0:  # some locked line can never hold a hit: out of reach
        unreachable = np.zeros(len(chart.keys))
        return unreachable, unreachable

    denom = 1.0 - q[locks, :].sum(axis=1)  # (combos, |G|)
    p = safe_div(chart.line_grade[FIRST_LINE][None, :], denom) @ q.T  # (combos, |O|)

    # target already locked: not a case
    locked_target = np.zeros(p.shape, dtype=bool)
    np.put_along_axis(locked_target, locks, True, axis=1)
    return _reduce(np.where(locked_target, np.nan, p))


# --- All three, as the tables show them --------------------------------------------------


@dataclass(frozen=True)
class Stage:
    """One stage's success probability at the cheapest and dearest lock choice."""

    locks: int  # lines locked while rolling it, which picks the price row
    best: np.ndarray  # largest p, i.e. lowest expected cost
    worst: np.ndarray
    ranged: bool  # whether the lock choice moves p at all


def evaluate_stages(chart: Chart, accepted_grades: tuple[str, ...]) -> list[Stage]:
    accepted = chart.grade_mask(accepted_grades)
    one = stage_one(chart, accepted)
    two_min, two_max = stage_two_range(chart, accepted)
    three_min, three_max = stage_three_range(chart, accepted)
    return [
        Stage(0, one, one, ranged=False),
        Stage(1, two_max, two_min, ranged=True),
        Stage(len(chart.other_lines), three_max, three_min, ranged=True),
    ]
