"""Correctness and patch-readiness checks. Run with `just check`.

Two things are proven here:

1. **The vectorized stages equal the model.** Every stage is re-implemented as a
   literal transcription of the formulas in `docs/model.md` — nested Python loops, no
   cleverness — and compared term for term.
2. **The code survives the coming patch.** Lines 2 and 3 will start rolling legendary
   options. The checks below rerun everything against hypothetical patched charts,
   including one where lines 2 and 3 differ from each other, and assert that the results
   still match the brute force and that the line-role enumeration actually matters.

See `docs/patch-readiness.md` for what each check defends against.
"""

from __future__ import annotations

import csv
import re
import shutil
import tempfile
from dataclasses import replace
from fractions import Fraction
from itertools import combinations, pairwise, permutations, product
from pathlib import Path

import numpy as np
from ability import strategy as st
from ability.chart import Chart, load_chart, reset_types, table_chart
from ability.config import (
    ABILITY_GRADE,
    DATA,
    FIRST_LINE,
    GOALS,
    MESO_VALUE,
    REROLL_FREE_LINES,
    ROOT,
    TARGET_GRADES,
    TARGET_OPTIONS,
    per_target_reset_type,
)
from ability.pricing import price_table, to_meso
from ability.stages import (
    rolls_one,
    rolls_three,
    rolls_two,
    stage_one,
    stage_three,
    stage_three_range,
    stage_two,
    stage_two_range,
    target_candidates,
)

PROBES = (
    "str",
    "attack",
    "crit_rate",
    "normal_damage",
    "ap_str_to_dex",
    "passive_skill_level",
)
TOLERANCE = 1e-12
# Accepted grade sets for lines 2/3 exercised by the stage checks, wider than the shipped goals.
ACCEPTED = {
    "unique": ("unique",),
    "unique or better": ("unique", "legendary"),
    "legendary": ("legendary",),
}

passed = failed = 0


def check(label: str, ok: bool, detail: str = "") -> None:
    global passed, failed
    mark = "ok  " if ok else "FAIL"
    passed, failed = passed + ok, failed + (not ok)
    print(f"  [{mark}] {label}{'   ' + detail if detail else ''}")


# --- The model, transcribed literally from docs/model.md ---------------------------------


def brute_draw(q: np.ndarray, o: int, g: int, excluded: list[int]) -> float:
    """d(o | g, excluded): one exclusion-aware draw, cell by cell."""
    if o in excluded:
        return 0.0
    left = 1 - sum(q[e, g] for e in excluded)
    return q[o, g] / left if left > 0 else 0.0


def brute(chart: Chart, target: int, accepted: np.ndarray):
    q, grades = chart.option, range(len(chart.grades))
    options = range(len(chart.keys))
    w = chart.line_grade
    lines = chart.lines

    def d(o, g, excluded):
        return brute_draw(q, o, g, excluded)

    def p_a(locked):
        return sum(w[FIRST_LINE][g] * d(target, g, locked) for g in grades)

    def p_c(locked, free_line):
        total = 0.0
        for g1 in grades:
            for o1 in options:
                if o1 == target or w[FIRST_LINE][g1] == 0:
                    continue
                head = w[FIRST_LINE][g1] * d(o1, g1, locked)
                if head == 0:
                    continue
                total += head * sum(accepted[gf] * w[free_line][gf] * d(target, gf, locked + [o1]) for gf in grades)
        return total

    def p_b():
        first, second, third = lines
        total = 0.0
        for g1 in grades:
            if w[first][g1] == 0:
                continue
            for o1 in options:
                if o1 == target:
                    continue
                head = d(o1, g1, [])
                if head == 0:
                    continue
                b2 = sum(accepted[g] * w[second][g] * d(target, g, [o1]) for g in grades)
                b3 = 0.0
                for g2 in grades:
                    if w[second][g2] == 0:
                        continue
                    for o2 in options:
                        if o2 in (target, o1):
                            continue
                        mid = d(o2, g2, [o1])
                        if mid == 0:
                            continue
                        b3 += (
                            w[second][g2]
                            * mid
                            * sum(accepted[g] * w[third][g] * d(target, g, [o1, o2]) for g in grades)
                        )
                total += w[first][g1] * head * (b2 + b3)
        return total

    return p_a, p_b, p_c


# --- The identical-result reroll, from its definition (docs/model.md#expected-cost) -------


def brute_boards(chart: Chart, locked: list[int], line: int, target: int):
    """Walk the one free `line` cell by cell: per board (its option and value), P(board)
    and whether it shows `target`."""
    q, w = chart.option, chart.line_grade
    mass, success = {}, {}
    for g, grade in enumerate(chart.grades):
        for o, key in enumerate(chart.keys):
            for value, share in chart.value.get((key, grade), ()):
                p = w[line][g] * brute_draw(q, o, g, locked) * share
                if p > 0:
                    mass[o, value] = mass.get((o, value), 0.0) + p
                    success[o, value] = mass[o, value] if o == target else 0.0
    return mass, success


def chain_rolls(mass: dict, success: dict) -> float:
    """Expected rolls from an empty board, by solving the chain's own equations
    `n(x) = 1 + Σ_{y≠x} f(y) n(y) / (1 − P(x))` over every board as one linear system — no
    closed form — then `1 + Σ f(y) n(y)` for the first roll, which nothing blocks. `P` is
    `show_prob` below."""
    boards = list(mass)
    show_prob = np.array([mass[b] for b in boards])
    f = show_prob - np.array([success[b] for b in boards])
    step = f[None, :] / (1 - show_prob)[:, None]
    np.fill_diagonal(step, 0.0)
    n = np.linalg.solve(np.eye(len(boards)) - step, np.ones(len(boards)))
    return float(1.0 + (f * n).sum())


def rel(a: float, b: float) -> float:
    return 0.0 if a == b else abs(a - b) / abs(b)


# --- The strategy model, transcribed literally from docs/strategy.md ---------------------

COMBOS = (
    ("passive_skill_level", "boss_damage", "abnormal_status_damage"),
    ("boss_damage", "abnormal_status_damage", "attack"),
)
# A small hypothetical chart for the (lock set, board) chain: three targets each, junk
# with two identical weight rows (item_drop_rate / meso_rate, str / dex), every grade
# covered so no draw runs out of options.
TOY_KEYS = (
    "boss_damage",
    "abnormal_status_damage",
    "passive_skill_level",
    "cooldown_skip",
    "item_drop_rate",
    "meso_rate",
    "str",
    "dex",
)
TOY_COMBOS = (
    ("passive_skill_level", "boss_damage", "abnormal_status_damage"),
    ("boss_damage", "abnormal_status_damage", "cooldown_skip"),
)
TIE_CHECK = 1e-9  # relative slack when comparing two policies' values
# Per-target goals (a lowest grade per target position), beside the positional `GOALS`.
PER_TARGET = (
    ("legendary", "legendary", "unique"),
    ("unique", "legendary", "unique"),
)
FLOORED = "floored"  # a `PER_TARGET` goal with this appended also asks each target a value


def middle_value(chart: Chart, option: int, grade: str, step: int = 0) -> int | None:
    """A value from the middle of the option's range at `grade` (`step` moves up from
    it), `None` where it has none."""
    values = chart.value.get((chart.keys[option], grade), ())
    return values[max(0, min(len(values) // 2 + step, len(values) - 1))][0] if values else None


def goal_inputs(chart: Chart, goal, targets):
    """(positional masks or `None`, acceptance, floors or `None`) of a checked goal."""
    if goal in GOALS:
        masks = chart.goal_masks(goal)
        return masks, st.positional(masks, len(targets)), None
    if goal[-1] != FLOORED:
        return None, st.grade_or_above(chart, goal), None
    grades = goal[:-1]
    floors = tuple(middle_value(chart, o, g) for o, g in zip(targets, grades))
    return None, st.grade_or_above(chart, grades), floors


CHECKED_GOALS = (*GOALS, *PER_TARGET, *((*g, FLOORED) for g in PER_TARGET))


def floor_counts(chart: Chart, option: int, grade: int, floor) -> list[tuple[bool, float]]:
    """(the value counts?, its share) per value of `option` at `grade`."""
    return [(floor is None or v >= floor, p) for v, p in chart.value[chart.keys[option], chart.grades[grade]]]


def brute_cells(chart: Chart, accept, targets, state, floors=None, values: bool = False) -> dict:
    """P(board, hit set) for one reset, by walking every (grade, option) of every free line.

    With `values` the walk goes value by value and the board is the free lines'
    (option, value) tuple; without, the board is `None` and a target's values are only
    split into counting or not.
    """
    q, w = chart.option, chart.line_grade
    floors = floors or (None,) * len(targets)
    locked = {line: targets[t] for line, t in state}
    free = [line for line in chart.lines if line not in locked]
    out: dict = {}

    def walk(i, excluded, prob, board, hits):
        if i == len(free):
            key = (board if values else None, frozenset(hits))
            out[key] = out.get(key, 0.0) + prob
            return
        line = free[i]
        for g, grade in enumerate(chart.grades):
            if w[line][g] == 0:
                continue
            for o in range(len(chart.keys)):
                p = brute_draw(q, o, g, excluded)
                if p == 0:
                    continue
                t = targets.index(o) if o in targets else None
                counted = t is not None and bool(accept[line][t][g])
                if values:
                    cells = [
                        (v, counted and (floors[t] is None or v >= floors[t]), share)
                        for v, share in chart.value[chart.keys[o], grade]
                    ]
                elif counted:
                    split = floor_counts(chart, o, g, floors[t])
                    cells = [(None, ok, sum(share for k, share in split if k == ok)) for ok in (True, False)]
                else:
                    cells = [(None, False, 1.0)]
                for v, ok, share in cells:
                    if share > 0:
                        step = prob * w[line][g] * p * share
                        walk(i + 1, excluded + [o], step, board + ((o, v),), hits + ([(line, t)] if ok else []))

    walk(0, list(locked.values()), 1.0, (), [])
    return out


def brute_roll(chart: Chart, accept, targets, state, floors=None) -> dict:
    """P(hit set) for one reset: `brute_cells` with the board summed out."""
    out: dict = {}
    for (_, hits), p in brute_cells(chart, accept, targets, state, floors).items():
        out[hits] = out.get(hits, 0.0) + p
    return out


def rerolled(problem: st.Problem, s) -> bool:
    """Whether A2 is modelled in state `s` (docs/strategy.md#the-identical-result-reroll-a2)."""
    return len(problem.chart.lines) - len(s) == REROLL_FREE_LINES


def model_cells(problem: st.Problem, s) -> dict:
    """`brute_cells` of the problem's own goal, value by value where A2 is modelled."""
    return brute_cells(problem.chart, problem.accept, problem.targets, s, problem.floors, rerolled(problem, s))


def lock_residual(problem: st.Problem, policy, price: dict[int, float], value) -> float:
    """Max relative gap of docs/strategy.md's equations, as literal loops per state `L`.

    Without A2: `V(L) = c + Σ P(g) V(next)`, staying included. With it, from a walk over
    every board `x` (the free line's option and value), with `S = V(L) - c`:
    `W(L, x) = [c (1 - P(x)) + S - Σ_leave P(x, g) V(next)] / (1 - leave(x))`, and `S` must
    equal `Σ_stay P(y, g) W(L, y) + Σ_leave P(y, g) V(next)`. A complete board costs 0.
    `S` is `after_reset` and `W` is `board_value` below.
    """
    worst = 0.0
    for s in problem.states:
        if problem.terminal(s):
            continue
        c = price[len(s)]
        worth = lambda n: 0.0 if problem.terminal(n) else value[n]
        after_reset = value[s] - c
        if not rerolled(problem, s):
            total = sum(p * worth(policy[s][shown]) for shown, p in problem.shown[s])
            worst = max(worst, abs(after_reset - total) / value[s])
            continue
        cells = [(b, policy[s][s | hits], m) for (b, hits), m in model_cells(problem, s).items()]
        mass, leave, leave_value = {}, {}, {}
        for b, nxt, m in cells:
            mass[b] = mass.get(b, 0.0) + m
            if nxt != s:
                leave[b] = leave.get(b, 0.0) + m
                leave_value[b] = leave_value.get(b, 0.0) + m * worth(nxt)
        board_value = {
            b: (c * (1 - mass[b]) + after_reset - leave_value.get(b, 0.0)) / (1 - leave.get(b, 0.0)) for b in mass
        }
        total = sum(m * (board_value[b] if nxt == s else worth(nxt)) for b, nxt, m in cells)
        worst = max(worst, abs(after_reset - total) / value[s])
    return worst


def greedy_gap(problem: st.Problem, policy, value) -> float:
    """Max relative amount by which some outcome's best lock set beats the policy's pick,
    comparing the values of the lock sets as entered (docs/strategy.md#solving)."""
    worth = {s: 0.0 if problem.terminal(s) else value[s] for s in problem.states}
    worst = 0.0
    for s in problem.states:
        if problem.terminal(s):
            continue
        for shown, _ in problem.shown[s]:
            pick = worth[policy[s][shown]]
            if len(shown) == len(problem.targets):
                best = 0.0
            else:
                keep = [h for h in shown if h[0] in problem.lockable_lines]
                best = min(worth[frozenset(sub)] for r in range(len(keep) + 1) for sub in combinations(keep, r))
            worst = max(worst, (pick - best) / max(pick, 1.0))
    return worst


def toy_chart(base: Chart, keys: tuple[str, ...]) -> Chart:
    """A small hypothetical chart: only `keys`, each grade column rescaled to sum to 1, so
    the (lock set, board) chain is small enough to solve as one linear system."""
    rows = base.index_of(keys)
    option = base.option[rows]
    return replace(
        base,
        keys=keys,
        names=tuple(base.names[i] for i in rows),
        option=option / option.sum(axis=0, keepdims=True),
    )


def board_chain(problem: st.Problem, policy, price: dict[int, float], states) -> dict:
    """V(L) and the mean reset count of the fresh-entry model, solved over (lock set, board).

    Built from its rules alone, no closed form: lock set `L` entered on no board; where A2
    is modelled, from board `b` a reset shows `(y, hits)` with `P(y, hits) / (1 - P(b))`
    for `y ≠ b`, and elsewhere there is no board (`None`) and nothing is blocked; the
    policy's pick is a complete board (done), `L` again (now on board `y`) or a new lock
    set (entered on no board). Values by one linear solve; the reset count by the survival
    sum `Σ_n P(T > n)`, a second method. Only `states` are solved: the policy must not
    lead out of them.
    """
    cells = {s: model_cells(problem, s) for s in states if not problem.terminal(s)}
    nodes = []
    for s, dist in cells.items():
        nodes.append((s, None))
        nodes.extend((s, y) for y in dict.fromkeys(y for y, _ in dist) if y is not None)
    index = {n: i for i, n in enumerate(nodes)}
    move = np.zeros((len(nodes), len(nodes)))
    for (s, b), i in index.items():
        dist = cells[s]
        repeat = 0.0 if b is None else sum(p for (y, _), p in dist.items() if y == b)
        for (y, hits), p in dist.items():
            if b is not None and y == b:
                continue
            nxt = policy[s][s | hits]
            if problem.terminal(nxt):
                continue
            to = (s, y) if nxt == s else (nxt, None)
            move[i, index[to]] += p / (1 - repeat)
    cost = np.array([price[len(s)] for s, _ in nodes])
    value = np.linalg.solve(np.eye(len(nodes)) - move, cost)
    alive, resets = np.ones(len(nodes)), np.zeros(len(nodes))
    while alive.max() > 1e-15:
        resets += alive
        alive = move @ alive
    return {s: (value[index[(s, None)]], resets[index[(s, None)]]) for s in cells}


def stage_sum(chart: Chart, masks, targets, order, prices) -> float:
    """The stage tables chained: a, then b on the other non-first line, then c on line 1.

    Each stage's expected rolls from an empty board, times its price.
    """
    a, b, c = (targets[t] for t in order)
    accepted = masks[chart.other_lines[0]]
    free = chart.other_lines[1]
    scalar = st.scalar_prices(prices, MESO_VALUE)
    return (
        scalar[0] * rolls_one(chart, accepted)[a]
        + scalar[1] * rolls_two(chart, [a], free, accepted)[b]
        + scalar[2] * rolls_three(chart, np.array([[a, b]]))[0][c]
    )


# --- Chart variants ----------------------------------------------------------------------


def variant(base: Chart, **rows: list[float]) -> Chart:
    """A chart with some line-grade rows replaced, given as published percent."""
    line_grade = dict(base.line_grade)
    for name, percents in rows.items():
        line_grade[int(name.removeprefix("line"))] = np.array(percents, dtype=float) / 100
    return replace(base, line_grade=line_grade)


def loader_rejects(edit) -> bool:
    """True if `load_chart` raises on a copy of `data/` after `edit(dir)`."""
    with tempfile.TemporaryDirectory() as tmp:
        data = Path(tmp)
        for f in DATA.glob("*.csv"):
            shutil.copy(f, data)
        edit(data)
        try:
            for rt in reset_types(data):
                load_chart(ABILITY_GRADE, rt, data)
        except ValueError:
            return True
    return False


def append_row(name: str, row: str | None = None):
    """Append `row`, or re-append the file's last row to create a duplicate key."""

    def edit(data: Path) -> None:
        path = data / name
        line = row if row is not None else path.read_text().splitlines()[-1]
        with path.open("a") as f:
            f.write(line + "\n")

    return edit


def overlap_values(data: Path) -> None:
    """Copy one option's values at a grade over its values at the next grade it shows."""
    path = data / "option_value.csv"
    with path.open(newline="") as f:
        head, *rows = csv.reader(f)
    filled = lambda row: [i for i in range(3, len(head)) if row[i]]  # after key, tier, probability
    option, (low, high) = next((row[0], filled(row)[:2]) for row in rows if len(filled(row)) > 1)
    for row in rows:
        if row[0] == option:
            row[high] = row[low]
    with path.open("w", newline="") as f:
        csv.writer(f, lineterminator="\n").writerows([head, *rows])


def main() -> None:
    real = {rt: load_chart(ABILITY_GRADE, rt) for rt in reset_types()}
    base = next(iter(real.values()))
    probes = [base.keys.index(k) for k in PROBES]

    #                  rare  epic  uni   leg
    charts = {
        **{f"real, {rt}": chart for rt, chart in real.items()},
        "patched, lines 2 and 3 alike": variant(base, line2=[0, 70, 25, 5], line3=[0, 70, 25, 5]),
        "patched, lines 2 and 3 differ": variant(base, line2=[0, 80, 18, 2], line3=[0, 60, 30, 10]),
        "patched, line 1 no longer certain": variant(
            base, line1=[0, 0, 20, 80], line2=[0, 70, 25, 5], line3=[0, 70, 25, 5]
        ),
    }

    for (label, chart), (goal, grades) in product(charts.items(), ACCEPTED.items()):
        print(f"\n{label} — {goal}")
        accepted = chart.grade_mask(grades)
        every = np.arange(len(chart.keys))  # structural checks: every option a lock choice

        # 0. a goal no lock choice can serve is out of reach in stages 2 and 3
        pools = [chart.lockable(line, accepted) for line in chart.other_lines]
        if any(len(pool) == 0 for pool in pools):
            vb = stage_one(chart, accepted)
            gap = max(abs(brute(chart, t, accepted)[1]() - vb[t]) for t in probes)
            ranges = [
                *stage_two_range(chart, accepted, every),
                *stage_three_range(chart, accepted, every),
            ]
            check(
                "no lockable hit -> stages 2 and 3 unreachable, stage 1 matches the model",
                all(np.isinf(r).all() for r in ranges) and gap < TOLERANCE,
                f"max Δ = {gap:.2e}",
            )
            continue

        # 1. the vectorized stages agree with the transcribed model
        locked = [chart.lockable(line, accepted)[i].item() for i, line in enumerate(chart.other_lines)]
        va = stage_three(chart, locked)
        vb = stage_one(chart, accepted)
        worst = 0.0
        for t in probes:
            p_a, p_b, p_c = brute(chart, t, accepted)
            worst = max(worst, abs(p_a(locked) - va[t]), abs(p_b() - vb[t]))
            for free in chart.other_lines:
                vc = stage_two(chart, [locked[0]], free, accepted=accepted)
                worst = max(worst, abs(p_c([locked[0]], free) - vc[t]))
        check(
            "stages match the transcribed model",
            worst < TOLERANCE,
            f"max Δ = {worst:.2e}",
        )

        # 1b. expected rolls: stage three equals the reroll chain solved from its own
        #     equations, board by board; stages one and two leave A2 out
        free = chart.other_lines[1]
        three = rolls_three(chart, np.array([locked]))[0]
        gap = 0.0
        for t in probes:
            if t in locked:
                continue
            boards = brute_boards(chart, locked, FIRST_LINE, t)
            gap = max(gap, rel(chain_rolls(*boards), three[t]))
        check(
            "A2: stage 3 equals the reroll chain solved board by board (option and value)",
            gap < 1e-9,
            f"max rel Δ = {gap:.2e}",
        )
        one, two = rolls_one(chart, accepted), rolls_two(chart, [locked[0]], free, accepted)
        p_one, p_two = stage_one(chart, accepted), stage_two(chart, [locked[0]], free, accepted)
        check(
            "stages 1 and 2 cost 1/p rolls: A2 is modelled on one rerolled line only",
            REROLL_FREE_LINES == 1
            and all(rel(one[t] * p_one[t], 1.0) < 1e-12 for t in probes if p_one[t] > 0)
            and all(rel(two[t] * p_two[t], 1.0) < 1e-12 for t in probes if p_two[t] > 0),
        )

        # 2. the lockable set is derived, not listed
        counts = {line: len(chart.lockable(line, accepted)) for line in chart.other_lines}
        expect = {
            line: sum(
                any(
                    chart.option[o, g] > 0 and chart.line_grade[line][g] > 0 and accepted[g] > 0
                    for g in range(len(chart.grades))
                )
                for o in range(len(chart.keys))
            )
            for line in chart.other_lines
        }
        check(
            "lockable sets follow the line-grade chart and the accepted grades",
            counts == expect,
            f"{counts}",
        )

        # 3. ranges are well formed and their endpoints are real choices
        a_lo, a_hi = stage_three_range(chart, accepted, every)
        c_lo, c_hi = stage_two_range(chart, accepted, every)
        check(
            "range endpoints ordered and finite",
            bool(np.all(a_lo <= a_hi + TOLERANCE) and np.all(c_lo <= c_hi + TOLERANCE)),
        )
        no_lock = rolls_three(chart, np.zeros((1, 0), dtype=int))[0]
        check(
            "locking always helps stage three (no-lock value is an unreachable bound)",
            bool(np.all(no_lock >= a_hi * (1 - TOLERANCE))),
        )

        # 3b. the tables' lock choices are TARGET_OPTIONS only: inside the full range, and
        #     stage three's endpoints are the extremes over those pairs, taken one by one
        listed = target_candidates(chart)
        r_lo, r_hi = stage_three_range(chart, accepted, listed)
        s_lo, s_hi = stage_two_range(chart, accepted, listed)
        inside = all(
            np.all(np.isinf(hi) | ((lo >= f_lo * (1 - TOLERANCE)) & (hi <= f_hi * (1 + TOLERANCE))))
            for lo, hi, f_lo, f_hi in (
                (r_lo, r_hi, a_lo, a_hi),
                (s_lo, s_hi, c_lo, c_hi),
            )
        )
        pools = [[o for o in chart.lockable(line, accepted).tolist() if o in listed] for line in chart.other_lines]
        ends = 0.0
        for t in probes:
            vals = [
                rolls_three(chart, np.array([[k2, k3]]))[0][t]
                for k2, k3 in product(*pools)
                if k2 != k3 and t not in (k2, k3)
            ]
            if vals:
                ends = max(ends, rel(min(vals), r_lo[t]), rel(max(vals), r_hi[t]))
        check(
            "lock choices limited to TARGET_OPTIONS: within the full range, endpoints real",
            inside and ends < 1e-12,
            f"max rel Δ = {ends:.2e}",
        )

        # 4. both lock/roll assignments are enumerated — load-bearing when lines differ
        spans = {}
        for lk, free in permutations(chart.other_lines, 2):
            v = np.array([stage_two(chart, [int(k)], free, accepted=accepted) for k in chart.lockable(lk, accepted)])
            spans[(lk, free)] = np.nanmax(np.where(v > 0, v, np.nan)[:, probes[1]])
        # nan: unreachable goal
        alike = np.allclose(list(spans.values()), next(iter(spans.values())), equal_nan=True)
        symmetric = np.allclose(*[chart.line_grade[i] for i in chart.other_lines])
        check(
            "stage two covers both lock/roll directions",
            alike == symmetric,
            "identical rows -> identical" if symmetric else f"rows differ -> {len(set(spans.values()))} distinct spans",
        )

    # 5. the strategy: roll distribution, plan = stage sum, optimality
    for label, chart in charts.items():
        print(f"\nstrategy — {label}")
        prices = price_table(chart, event=False)
        rows_alike = np.allclose(*[chart.line_grade[i] for i in chart.other_lines])
        line_one_certain = chart.line_grade[FIRST_LINE].max() == 1.0
        sums, gaps, optimal_ok, bellman, mass = 0.0, 0.0, True, 0.0, 0.0
        roll_gap, recursion, greedy, beats_plain = 0.0, 0.0, 0.0, True
        for goal, keys in product(CHECKED_GOALS, COMBOS):
            targets = tuple(chart.index_of(keys))
            masks, accept, floors = goal_inputs(chart, goal, targets)
            problem = st.build(chart, accept, targets, floors=floors)
            mass = max([mass] + [abs(sum(p for _, p in o) - 1) for o in problem.shown.values()])
            for s in problem.shown:
                if len(s) == 1 or (len(s) == 0 and label.startswith("real")):
                    if len(s) == 0 and goal not in (next(iter(GOALS)), PER_TARGET[0], (*PER_TARGET[0], FLOORED)):
                        continue  # three start states per chart keep the brute force fast
                    want = brute_roll(chart, accept, targets, s, floors)
                    got = st.roll_outcomes(chart, problem.counts, targets, s)
                    roll_gap = max([roll_gap] + [abs(want.get(k, 0) - got.get(k, 0)) for k in set(want) | set(got)])
            sol = st.solve(problem, prices, MESO_VALUE)
            if sol is None:
                continue
            value = st.evaluate_everywhere(problem, sol.policy, prices, MESO_VALUE)
            scalar_price = st.scalar_prices(prices, MESO_VALUE)
            bellman = max(bellman, lock_residual(problem, sol.policy, scalar_price, value))
            greedy = max(greedy, greedy_gap(problem, sol.policy, value))
            left = st.remaining(problem, sol.policy, prices)
            for col in [*chart.cost, st.RESETS]:
                price = {k: row.get(col, 1.0) for k, row in prices.items()}
                column = {s: v[col] for s, v in left.items()}
                recursion = max(recursion, lock_residual(problem, sol.policy, price, column))
            plain = st.solve(replace(problem, repeat={}), prices, MESO_VALUE)
            again = st.evaluate(problem, plain.policy, prices, MESO_VALUE).start
            beats_plain &= sol.start <= again * (1 + TIE_CHECK)
            scalar = to_meso(sol.spend[st.EMPTY], MESO_VALUE)
            sums = max(sums, abs(scalar - sol.start) / sol.start)
            for order in permutations(range(len(targets))):
                policy = st.plan_policy(problem, order, FIRST_LINE)
                if policy is None:
                    continue
                plan = st.evaluate(problem, policy, prices, MESO_VALUE).start
                optimal_ok &= sol.start <= plan * (1 + TOLERANCE)
                if rows_alike and line_one_certain and masks is not None:
                    want = stage_sum(chart, masks, targets, order, prices)
                    gaps = max(gaps, abs(plan - want) / want)
        check(
            "roll distribution matches the brute-force walk",
            roll_gap < TOLERANCE,
            f"max Δ = {roll_gap:.2e}",
        )
        check("every state's outcomes sum to 1", mass < 1e-12, f"max Δ = {mass:.2e}")
        if rows_alike and line_one_certain:
            check(
                "a fixed-order plan costs exactly the stage tables' sum",
                gaps < 1e-9,
                f"max rel Δ = {gaps:.2e}",
            )
        check("the optimal policy is no dearer than any fixed order", optimal_ok)
        check(
            "with A2, the optimum is no dearer than the no-A2 optimum's policy",
            beats_plain,
        )
        check(
            "the optimal values satisfy the A2 equations (literal loops)",
            bellman < 1e-9,
            f"max rel Δ = {bellman:.2e}",
        )
        check(
            "no outcome has a lock set cheaper than the policy's pick",
            greedy < 1e-9,
            f"max rel Δ = {greedy:.2e}",
        )
        check(
            "per-currency spend adds up to the ranked scalar",
            sums < 1e-9,
            f"max rel Δ = {sums:.2e}",
        )
        check(
            "every remaining-spend column satisfies the A2 equations",
            recursion < 1e-9,
            f"max rel Δ = {recursion:.2e}",
        )

    # 5a. A2 on small charts: the closed form equals the (lock set, board) chain solved
    # node by node, for the optimal policy and every fixed-order plan
    for rt, chart in real.items():
        toy = toy_chart(chart, TOY_KEYS)
        print(f"\nA2 chain — {len(TOY_KEYS)}-option chart from {rt}")
        prices = price_table(toy, event=False)
        scalar_price = st.scalar_prices(prices, MESO_VALUE)
        value_gap, reset_gap, solved = 0.0, 0.0, 0
        for goal, keys in product(CHECKED_GOALS, TOY_COMBOS):
            targets = tuple(toy.index_of(keys))
            _, accept, floors = goal_inputs(toy, goal, targets)
            problem = st.build(toy, accept, targets, floors=floors)
            sol = st.solve(problem, prices, MESO_VALUE)
            if sol is None:
                continue
            value = st.evaluate_everywhere(problem, sol.policy, prices, MESO_VALUE)
            left = st.remaining(problem, sol.policy, prices)
            chain = board_chain(problem, sol.policy, scalar_price, problem.states)
            for s, (want, resets) in chain.items():
                value_gap = max(value_gap, rel(value[s], want))
                reset_gap = max(reset_gap, rel(left[s][st.RESETS], resets))
            solved += 1
            for order in permutations(range(len(targets))):
                plan = st.plan_policy(problem, order, FIRST_LINE)
                if plan is None:
                    continue
                got = st.evaluate(problem, plan, prices, MESO_VALUE)  # reachable only
                chain = board_chain(problem, plan, scalar_price, got.value)
                for s, (want, _) in chain.items():
                    value_gap = max(value_gap, rel(got.value[s], want))
                solved += 1
        check(
            "values equal the (lock set, board) chain solved node by node",
            solved > 0 and value_gap < 1e-9,
            f"{solved} policies, max rel Δ = {value_gap:.2e}",
        )
        check(
            "the mean reset count matches the chain's survival-curve sum",
            solved > 0 and reset_gap < 1e-9,
            f"max rel Δ = {reset_gap:.2e}",
        )

    # 5b. a per-target goal reduces to a table goal when every target asks the grade every
    # line accepts: all legendary is 레/레/레.
    print("\nper-target grades")
    reduce_gap = 0.0
    for goal in GOALS:
        sets = set(GOALS[goal])
        if len(sets) != 1 or len(next(iter(sets))) != 1:
            continue  # lines differ, or accept several grades: no per-target twin
        grade = next(iter(sets))[0]
        chart = table_chart(goal)
        prices = price_table(chart, event=True)
        for keys in COMBOS:
            targets = tuple(chart.index_of(keys))
            pos = st.solve(
                st.build(chart, st.positional(chart.goal_masks(goal), 3), targets),
                prices,
                MESO_VALUE,
            )
            per = st.solve(
                st.build(chart, st.grade_or_above(chart, (grade,) * 3), targets),
                prices,
                MESO_VALUE,
            )
            if (pos is None) != (per is None):
                reduce_gap = float("inf")
            elif pos is not None:
                reduce_gap = max(reduce_gap, abs(pos.start - per.start) / pos.start)
    check(
        "a uniform per-target goal equals its positional table goal",
        reduce_gap < 1e-12,
        f"max rel Δ = {reduce_gap:.2e}",
    )

    # 5c. a lowest wanted value: the lowest one a grade shows asks nothing, and a higher
    # one never makes the goal cheaper
    lowest_gap, dearer = 0.0, True
    for grades, keys in product(PER_TARGET, COMBOS):
        chart = load_chart(ABILITY_GRADE, per_target_reset_type(sum(g == TARGET_GRADES[0] for g in grades)))
        prices = price_table(chart, event=True)
        targets = tuple(chart.index_of(keys))
        accept = st.grade_or_above(chart, grades)
        costs = []
        for step in (None, -len(chart.keys), 0, 1):  # no floor, the lowest value, two higher
            floors = None if step is None else tuple(middle_value(chart, o, g, step) for o, g in zip(targets, grades))
            sol = st.solve(st.build(chart, accept, targets, floors=floors), prices, MESO_VALUE)
            if sol is not None:
                costs.append(sol.start)
        if costs:
            lowest_gap = max(lowest_gap, rel(costs[1], costs[0]))
            dearer &= all(a <= b * (1 + TIE_CHECK) for a, b in pairwise(costs))
    check(
        "asking the lowest value of the grade equals asking no value",
        lowest_gap < 1e-12,
        f"max rel Δ = {lowest_gap:.2e}",
    )
    check("a higher wanted value is never cheaper", dearer)

    # 5d. a grade or any higher one counts: the mask is the chart's grades from the asked
    # one up, so a target is held wherever its line rolls such a grade, and asking a lower
    # grade of a target is never dearer on the same chart
    masked, placed, cheaper = True, True, True
    for chart, keys in product(real.values(), COMBOS):
        prices = price_table(chart, event=True)
        targets = tuple(chart.index_of(keys))
        costs = {}
        for grades in product(TARGET_GRADES, repeat=len(targets)):
            accept = st.grade_or_above(chart, grades)
            for line, t in product(chart.lines, range(len(targets))):
                want = [float(g >= chart.grades.index(grades[t])) for g in range(len(chart.grades))]
                masked &= accept[line][t].tolist() == want
                rolls = sum(w * q * m for w, q, m in zip(chart.line_grade[line], chart.option[targets[t]], want))
                placed &= st.placeable(chart, line, targets[t], accept[line][t]) == (rolls > 0)
            sol = st.solve(st.build(chart, accept, targets), prices, MESO_VALUE)
            costs[grades] = float("inf") if sol is None else sol.start
        for grades, t in product(costs, range(len(targets))):
            top = (*grades[:t], TARGET_GRADES[0], *grades[t + 1 :])
            cheaper &= costs[grades] <= costs[top] * (1 + TIE_CHECK)
    check("a target counts at its grade and every higher one, nowhere else", masked)
    check("a target can be held wherever its line rolls a grade that counts", placed)
    check("asking a lower grade of a target is never dearer", cheaper)

    # 6. reset types: loader integrity and the cross-type identity
    print("\nreset types")
    first_rows = [c.line_grade[FIRST_LINE] for c in real.values()]
    if all(np.array_equal(r, first_rows[0]) for r in first_rows):
        common = sorted(
            set.intersection(*(set(c.lockable(FIRST_LINE + 1, np.ones(len(c.grades))).tolist()) for c in real.values()))
        )
        # the same lock choice everywhere; the lockable pools themselves differ
        locked = common[:2]
        threes = [stage_three(c, locked) for c in real.values()]
        check(
            "same line-1 row and lock choice -> identical stage three under every reset type",
            all(np.array_equal(t, threes[0]) for t in threes),
        )
    check(
        "a blank price means the currency is not charged, not free",
        all(all(v > 0 for prices in c.cost.values() for v in prices.values()) for c in real.values()),
        str({rt: sorted(c.cost) for rt, c in real.items()}),
    )
    check(
        "duplicate line-grade key rows are rejected",
        loader_rejects(append_row("line_grade_probability.csv")),
    )
    check(
        "duplicate cost key rows are rejected",
        loader_rejects(append_row("reset_cost.csv")),
    )
    check(
        "a reset type in only one CSV is rejected",
        loader_rejects(append_row("reset_cost.csv", "phantom,legendary,0,1,")),
    )
    check(
        "duplicate option-value key rows are rejected",
        loader_rejects(append_row("option_value.csv")),
    )
    check(
        "an option's values overlapping across grades are rejected",
        loader_rejects(overlap_values),
    )
    check(
        "every (option, grade) with a weight has values summing to 1",
        all(
            (c.option[o, g] > 0) == ((c.keys[o], c.grades[g]) in c.value)
            and abs(c.share(o, None)[g] - (c.option[o, g] > 0)) < 1e-12
            for c in real.values()
            for o in range(len(c.keys))
            for g in range(len(c.grades))
        ),
    )

    rust = (ROOT / "src" / "config.rs").read_text()
    block = rust[rust.index("TARGET_OPTIONS:") :]
    mirrored = tuple(re.findall(r'"([a-z_]+)"', block[: block.index("];")]))
    check(
        "src/config.rs TARGET_OPTIONS mirrors ability/config.py",
        mirrored == TARGET_OPTIONS,
        f"{len(mirrored)} keys",
    )

    # 7. exact weights make renormalization unnecessary — checked in exact arithmetic,
    #    not in floating point, since that is the whole point of storing weights
    print("\ndata")
    weights = list(csv.DictReader((DATA / "option_weight.csv").open()))
    exact = {}
    for grade in base.grades:
        ns = [int(r[grade]) for r in weights if r[grade] != ""]
        total = sum(ns)
        exact[grade] = sum((Fraction(n, total) for n in ns), Fraction(0))
    check(
        "every grade column sums to exactly 1 as a fraction",
        all(v == 1 for v in exact.values()),
        ", ".join(f"{g}={v}" for g, v in exact.items()),
    )
    check(
        "the float chart matches the exact fractions",
        bool(np.all(np.abs(base.option.sum(axis=0) - 1) < 1e-15)),
        f"max Δ = {np.abs(base.option.sum(axis=0) - 1).max():.1e}",
    )

    # 8. no game constant smuggled into the code
    banned = re.compile(
        r"0\.15|0\.85|0\.83|\b85\.|\b83\.|\b15\."
        r"|==\s*[\"'](unique|legendary|normal|advanced|fame|meso)[\"']"
    )
    sources = sorted(
        [
            *ROOT.glob("*.py"),
            *ROOT.glob("ability/*.py"),
            *ROOT.glob("tools/*.py"),
            *ROOT.glob("src/*.rs"),
        ]
    )
    offenders = [
        f"{p.relative_to(ROOT)}:{i}"
        for p in sources
        for i, line in enumerate(p.read_text().splitlines(), 1)
        if banned.search(line) and "line2=" not in line and "line3=" not in line
    ]
    check("no hardcoded grade distribution or grade test", not offenders, str(offenders))

    print(f"\n{passed} passed, {failed} failed")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
