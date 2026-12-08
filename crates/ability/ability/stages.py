"""The three stages of docs/model.md: success probability per option, vectorized.

Stages, in the order a player rolls them:

  1   nothing locked              -> an accepted option on any non-first line
  2   one line locked             -> an accepted option on the remaining non-first line
  3   every non-first line locked -> legendary on the first line

The stage number is the number of locked lines plus one, which is exactly how
`reset_cost.csv` is indexed. `stage_*` give one roll's success probability `p`; `rolls_*`
give the expected number of rolls with the identical-result reroll (docs/model.md
#expected-cost), which is what the tables price.
"""

from __future__ import annotations

from dataclasses import dataclass
from itertools import permutations, product

import numpy as np

from ability.chart import Chart, safe_div
from ability.config import FIRST_LINE, TARGET_OPTIONS

# --- The exclusion-aware draw ------------------------------------------------------------


def draw_matrix(chart: Chart, locked: list[int]) -> np.ndarray:
    """`d(o | g, K)` as an (|O|, |G|) matrix, rows in `K` zeroed."""
    d = safe_div(chart.option, chart.remaining(locked)[None, :])
    d[locked, :] = 0.0
    return d


def _reduce_rolls(n: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Min and max expected rolls over the choice axis; an all-invalid target is unreachable."""
    empty = np.isnan(n).all(axis=0)
    n = np.where(np.isnan(n), np.where(empty, np.inf, np.nan), n)
    return np.nanmin(n, axis=0), np.nanmax(n, axis=0)


def expected_rolls(
    repeat: np.ndarray,
    success: np.ndarray,
    board: np.ndarray,
    axes: tuple[int, ...],
) -> np.ndarray:
    """docs/model.md#expected-cost: expected rolls from an empty board, with A2.

    `repeat` is `R = Σ_x P(x)²` over every board; `success` holds `s(x)` and `board` the
    matching `P(x)` on the boards where the target can succeed, summed over `axes`. Both
    broadcast to the result's shape once `axes` are summed out. Unreachable is `inf`.
    """
    left = 1.0 - board
    blocked = 1.0 - success
    cut = safe_div(success * left**2, blocked).sum(axis=axes)
    rate = safe_div(success * left, blocked).sum(axis=axes)  # 1 − B, without cancelling
    p = success.sum(axis=axes)
    rolls = 1.0 + safe_div(1.0 - repeat - cut, rate)  # the first roll, then S
    rolls = np.where(p >= 1.0, 1.0, rolls)  # every board succeeds: one roll
    return np.where(p > 0, rolls, np.inf)


def lock_pool(
    chart: Chart, line: int, accepted: np.ndarray, candidates: np.ndarray
) -> np.ndarray:
    """Lock choices on `line`: `candidates` the line shows at an accepted grade."""
    return np.intersect1d(chart.lockable(line, accepted), candidates)


def target_candidates(chart: Chart) -> np.ndarray:
    """`TARGET_OPTIONS` as option indices: what a player would ever lock."""
    return np.array(chart.index_of(list(TARGET_OPTIONS)), dtype=int)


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
    chart: Chart, accepted: np.ndarray, candidates: np.ndarray
) -> tuple[np.ndarray, np.ndarray]:
    """Stage two's expected rolls (min, max) over every choice of which line to lock, what
    to lock there (among `candidates`), in both directions.

    The player decides which of the non-first lines to keep, so both role assignments are
    available and both belong in the range. They coincide while lines 2 and 3 share a grade
    distribution and diverge sharply the moment they do not.
    """
    rows = []
    for locked_line, free_line in permutations(chart.other_lines, 2):
        for k in lock_pool(chart, locked_line, accepted, candidates).tolist():
            n = rolls_two(chart, [k], free_line, accepted)
            n[k] = np.nan  # the target being the locked option is not this stage
            rows.append(n)
    if not rows:  # no line can hold a hit to lock: the goal is out of reach
        unreachable = np.full(len(chart.keys), np.inf)
        return unreachable, unreachable
    return _reduce_rolls(np.array(rows))


def stage_three(chart: Chart, locked: list[int]) -> np.ndarray:
    """p₃ per option: the first line, rerolled alone, draws the target given `K` locked."""
    return draw_matrix(chart, locked) @ chart.line_grade[FIRST_LINE]


def stage_three_range(
    chart: Chart, accepted: np.ndarray, candidates: np.ndarray
) -> tuple[np.ndarray, np.ndarray]:
    """Stage three's expected rolls (min, max) over every admissible set of locked options
    from `candidates`, one per non-first line.

    The player picks what sits on the locked lines, and that choice moves p₃, so the
    honest answer is the range it can take. Lock sets are enumerated per line, so lines
    with different grade distributions get different candidate pools.
    """
    pools = [
        lock_pool(chart, line, accepted, candidates).tolist()
        for line in chart.other_lines
    ]
    locks = np.array([c for c in product(*pools) if len(set(c)) == len(c)], dtype=int)
    if locks.size == 0:  # some locked line can never hold a hit: out of reach
        unreachable = np.full(len(chart.keys), np.inf)
        return unreachable, unreachable

    n = rolls_three(chart, locks)  # (combos, |O|)
    # target already locked: not a case
    locked_target = np.zeros(n.shape, dtype=bool)
    np.put_along_axis(locked_target, locks, True, axis=1)
    return _reduce_rolls(np.where(locked_target, np.nan, n))


# --- Expected rolls with the identical-result reroll (A2) ------------------------------


def rolls_one(chart: Chart, accepted: np.ndarray) -> np.ndarray:
    """Expected rolls per target for stage one; boards are (o1, o2, o3)."""
    q = chart.option
    n_opt = len(q)
    w1, w2, w3 = (chart.line_grade[i] for i in chart.lines)
    after_one = 1.0 - q
    after_two = after_one[:, None, :] - q[None, :, :]
    same = np.eye(n_opt, dtype=bool)

    first = q @ w1  # P1[o1]
    second = safe_div(w2[None, :], after_one) @ q.T  # P2[o1, o2], every grade
    second_hit = safe_div((w2 * accepted)[None, :], after_one) @ q.T  # accepted only
    second[same] = 0.0
    second_hit[same] = 0.0
    third = safe_div(w3[None, None, :], after_two) @ q.T  # P3[o1, o2, o3]
    third_hit = safe_div((w3 * accepted)[None, None, :], after_two) @ q.T
    clash = same[:, :, None] | same[:, None, :] | same[None, :, :]  # repeated option
    third[clash] = 0.0
    third_hit[clash] = 0.0

    board = first[:, None, None] * second[:, :, None] * third  # P(o1, o2, o3)
    repeat = (board**2).sum()
    # target T on line 2: axes (o1, T, o3)
    on_two = first[:, None, None] * second_hit[:, :, None] * third
    # target T on line 3: axes (o1, o2, T)
    on_three = first[:, None, None] * second[:, :, None] * third_hit
    # line them up as (target, o_a, o_b)
    success = np.concatenate(
        [on_two.transpose(1, 0, 2), on_three.transpose(2, 0, 1)], axis=1
    )
    boards = np.concatenate(
        [board.transpose(1, 0, 2), board.transpose(2, 0, 1)], axis=1
    )
    return expected_rolls(repeat, success, boards, axes=(1, 2))


def rolls_two(
    chart: Chart, locked: list[int], free_line: int, accepted: np.ndarray
) -> np.ndarray:
    """Expected rolls per target for stage two; boards are (o1, o_free)."""
    q = chart.option
    first = stage_three(chart, locked)  # P1[o1]
    remaining = chart.remaining(locked)[None, :] - q  # indexed by o1
    w = chart.line_grade[free_line]
    then = safe_div(w[None, :], remaining) @ q.T  # P(o_free | o1), every grade
    hit = safe_div((w * accepted)[None, :], remaining) @ q.T
    for m in (then, hit):
        m[locked, :] = 0.0
        m[:, locked] = 0.0
        np.fill_diagonal(m, 0.0)
    board = first[:, None] * then  # (o1, o_free)
    repeat = (board**2).sum()
    success = first[:, None] * hit  # target = o_free
    return expected_rolls(repeat, success, board, axes=(0,))


def rolls_three(chart: Chart, locked: np.ndarray) -> np.ndarray:
    """Expected rolls per target for stage three, per lock set: `locked` is (combos, k).

    The board is line 1 alone and every grade it rolls counts, so `s = P` on the target.
    """
    q = chart.option
    denom = 1.0 - q[locked, :].sum(axis=1)  # (combos, |G|)
    board = safe_div(chart.line_grade[FIRST_LINE][None, :], denom) @ q.T
    np.put_along_axis(board, locked, 0.0, axis=1)
    repeat = (board**2).sum(axis=1, keepdims=True)
    return expected_rolls(repeat, board[..., None], board[..., None], axes=(2,))


# --- All three, as the tables show them --------------------------------------------------


@dataclass(frozen=True)
class Stage:
    """One stage's expected rolls (A2 included) at the cheapest and dearest lock choice."""

    locks: int  # lines locked while rolling it, which picks the price row
    best: np.ndarray  # fewest expected rolls (cheapest); inf: unreachable
    worst: np.ndarray
    ranged: bool  # whether the lock choice moves the value at all


def evaluate_stages(chart: Chart, accepted_grades: tuple[str, ...]) -> list[Stage]:
    accepted = chart.grade_mask(accepted_grades)
    candidates = target_candidates(chart)
    one = rolls_one(chart, accepted)
    two_min, two_max = stage_two_range(chart, accepted, candidates)
    three_min, three_max = stage_three_range(chart, accepted, candidates)
    return [
        Stage(0, one, one, ranged=False),
        Stage(1, two_min, two_max, ranged=True),
        Stage(len(chart.other_lines), three_min, three_max, ranged=True),
    ]
