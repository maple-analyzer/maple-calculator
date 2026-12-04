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
from itertools import combinations, permutations, product
from pathlib import Path

import numpy as np

from ability import strategy as st
from ability.chart import Chart, load_chart, reset_types
from ability.config import (
    ABILITY_GRADE,
    DATA,
    FIRST_LINE,
    GOALS,
    MESO_VALUE,
    ROOT,
    TABLES,
    TARGET_OPTIONS,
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
                total += head * sum(
                    accepted[gf] * w[free_line][gf] * d(target, gf, locked + [o1])
                    for gf in grades
                )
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
                b2 = sum(
                    accepted[g] * w[second][g] * d(target, g, [o1]) for g in grades
                )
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
                            * sum(
                                accepted[g] * w[third][g] * d(target, g, [o1, o2])
                                for g in grades
                            )
                        )
                total += w[first][g1] * head * (b2 + b3)
        return total

    return p_a, p_b, p_c


# --- The identical-result reroll, from its definition (docs/model.md#expected-cost) -------


def brute_boards(
    chart: Chart, locked: list[int], counts: dict[int, np.ndarray], target
):
    """Walk the free lines (the keys of `counts`, in line order) cell by cell: per board (the
    free lines' option tuple), P(board) and the part where `target` shows on a line at a
    grade `counts[line]` accepts."""
    q, w = chart.option, chart.line_grade
    free = sorted(counts)
    mass, success = {}, {}

    def walk(i, excluded, board, p, hit):
        if p == 0:
            return
        if i == len(free):
            mass[board] = mass.get(board, 0.0) + p
            success[board] = success.get(board, 0.0) + (p if hit else 0.0)
            return
        line = free[i]
        for g in range(len(chart.grades)):
            if w[line][g] == 0:
                continue
            for o in range(len(chart.keys)):
                step = w[line][g] * brute_draw(q, o, g, excluded)
                ok = hit or (o == target and counts[line][g] > 0)
                walk(i + 1, excluded + [o], board + (o,), p * step, ok)

    walk(0, list(locked), (), 1.0, False)
    return mass, success


def chain_rolls(mass: dict, success: dict) -> float:
    """Expected rolls from a failed board drawn like one roll, by solving the chain's own
    equations `n(x) = 1 + Σ_{y≠x} f(y) n(y) / (1 − P(x))` over every board as one linear
    system — no closed form."""
    boards = list(mass)
    P = np.array([mass[b] for b in boards])
    f = P - np.array([success[b] for b in boards])
    step = f[None, :] / (1 - P)[:, None]
    np.fill_diagonal(step, 0.0)
    n = np.linalg.solve(np.eye(len(boards)) - step, np.ones(len(boards)))
    return float((f * n).sum() / f.sum())


def board_rolls(mass: dict, success: dict) -> float:
    """The same, through the derivation's first form (one unknown `S`), for boards too many
    to solve as a system: `n(x)(1 − s(x)) = 1 − P(x) + S`, `S = Σ f(x) n(x)`."""
    P = np.array(list(mass.values()))
    s = np.array([success[b] for b in mass])
    f = P - s
    total = f / (1 - s)
    S = (total * (1 - P)).sum() / (1 - total.sum())
    return float(S / (1 - s.sum()))


def rel(a: float, b: float) -> float:
    return 0.0 if a == b else abs(a - b) / abs(b)


# --- The strategy model, transcribed literally from docs/strategy.md ---------------------

COMBOS = (
    ("passive_skill_level", "boss_damage", "abnormal_status_damage"),
    ("boss_damage", "abnormal_status_damage", "attack"),
)
# Per-target goals (minimum grade per target position), beside the positional `GOALS`.
PER_TARGET = (
    ("legendary", "legendary", "unique"),
    ("unique", "legendary", "unique"),
)


def brute_roll(chart: Chart, accept, targets, state) -> dict:
    """P(hit set) for one reset, by walking every (grade, option) of every free line."""
    q, w = chart.option, chart.line_grade
    locked = {line: targets[t] for line, t in state}
    free = [line for line in chart.lines if line not in locked]
    out: dict = {}

    def d(o, g, excluded):
        return brute_draw(q, o, g, excluded)

    def walk(i, excluded, prob, hits):
        if i == len(free):
            key = frozenset(hits)
            out[key] = out.get(key, 0.0) + prob
            return
        line = free[i]
        for g in range(len(chart.grades)):
            if w[line][g] == 0:
                continue
            for o in range(len(chart.keys)):
                p = d(o, g, excluded)
                if p == 0:
                    continue
                hit = (
                    [(line, targets.index(o))]
                    if o in targets and accept[line][targets.index(o)][g]
                    else []
                )
                walk(i + 1, excluded + [o], prob * w[line][g] * p, hits + hit)

    walk(0, list(locked.values()), 1.0, [])
    return out


def bellman_residual(sol: st.Solution, prices, meso_value) -> float:
    """max |V(s) - (c(s) + Σ P(shown) · min over next lock sets V)| over every state."""
    problem = sol.problem
    full = st.evaluate_everywhere(problem, sol.policy, prices, meso_value)
    worst = 0.0
    for s in problem.states:
        if len(s) == len(problem.targets):
            continue
        c = sum(meso_value[cur] * v for cur, v in prices[len(s)].items())
        total = c
        for shown, p in problem.shown[s]:
            if len(shown) == len(problem.targets):
                continue  # every target on display: done, nothing more to pay
            keep = [h for h in shown if h[0] in problem.lockable_lines]
            best = min(
                full[frozenset(sub)]
                for r in range(len(keep) + 1)
                for sub in combinations(keep, r)
            )
            total += p * best
        worst = max(worst, abs(full[s] - total) / full[s])
    return worst


def spread_residual(problem: st.Problem, policy, prices, spread: st.Spread) -> float:
    """Max relative gap of the moment recursions, one (state, column) at a time.

    Remaining spend C(s) = c + C(next), so E[C] = Σ P (c + E[C(next)]) and
    E[C²] = Σ P (c² + 2c E[C(next)] + E[C(next)²]); a complete board leaves nothing.
    """
    worst = 0.0
    for s in problem.states:
        if len(s) == len(problem.targets):
            continue
        for col, c in {**prices[len(s)], st.RESETS: 1.0}.items():
            mean, second = 0.0, 0.0
            for shown, p in problem.shown[s]:
                if len(shown) == len(problem.targets):
                    v, v2 = 0.0, 0.0
                else:
                    nxt = policy[s][shown]
                    v = spread.mean[nxt][col]
                    v2 = spread.std[nxt][col] ** 2 + v**2
                mean += p * (c + v)
                second += p * (c * c + 2 * c * v + v2)
            got = spread.mean[s][col]
            got2 = spread.std[s][col] ** 2 + got**2
            worst = max(worst, abs(got - mean) / got, abs(got2 - second) / got2)
    return worst


def reset_count_by_tail(problem: st.Problem, policy) -> dict:
    """Mean and std of the reset count from the survival curve, one reset at a time.

    E[T] = Σ_n P(T > n) and E[T²] = Σ_n (2n + 1) P(T > n): no linear solve, no moment
    algebra, so it checks `spread`'s reset column independently.
    """
    live = [s for s in problem.states if len(s) < len(problem.targets)]
    index = {s: i for i, s in enumerate(live)}
    move = np.zeros((len(live), len(live)))
    for s in live:
        for shown, p in problem.shown[s]:
            nxt = policy[s][shown]
            if nxt in index:
                move[index[s], index[nxt]] += p
    alive = np.ones(len(live))  # P(T > n) from every state
    first, second, n = np.zeros(len(live)), np.zeros(len(live)), 0
    while alive.max() > 1e-16:
        first += alive
        second += (2 * n + 1) * alive
        alive = move @ alive
        n += 1
    std = np.sqrt(second - first**2)
    return {s: (first[i], std[i]) for s, i in index.items()}


def stage_sum(chart: Chart, masks, targets, order, prices) -> float:
    """The stage tables chained: a, then b on the other non-first line, then c on line 1.

    Per-roll `c / p`, without A2, since the strategy does not model it yet.
    """
    a, b, c = (targets[t] for t in order)
    accepted = masks[chart.other_lines[0]]
    free = chart.other_lines[1]
    scalar = st.scalar_prices(prices, MESO_VALUE)
    return (
        scalar[0] / stage_one(chart, accepted)[a]
        + scalar[1] / stage_two(chart, [a], free, accepted=accepted)[b]
        + scalar[2] / stage_three(chart, [a, b])[c]
    )


# --- Chart variants ----------------------------------------------------------------------


def variant(base: Chart, **rows: list[float]) -> Chart:
    """A chart with some line-grade rows replaced, given as published percent."""
    line_grade = dict(base.line_grade)
    for name, percents in rows.items():
        line_grade[int(name.removeprefix("line"))] = (
            np.array(percents, dtype=float) / 100
        )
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


def main() -> None:
    real = {rt: load_chart(ABILITY_GRADE, rt) for rt in reset_types()}
    base = next(iter(real.values()))
    probes = [base.keys.index(k) for k in PROBES]

    #                  rare  epic  uni   leg
    charts = {
        **{f"real, {rt}": chart for rt, chart in real.items()},
        "patched, lines 2 and 3 alike": variant(
            base, line2=[0, 70, 25, 5], line3=[0, 70, 25, 5]
        ),
        "patched, lines 2 and 3 differ": variant(
            base, line2=[0, 80, 18, 2], line3=[0, 60, 30, 10]
        ),
        "patched, line 1 no longer certain": variant(
            base, line1=[0, 0, 20, 80], line2=[0, 70, 25, 5], line3=[0, 70, 25, 5]
        ),
    }

    for (label, chart), (goal, grades) in product(charts.items(), ACCEPTED.items()):
        print(f"\n{label} — {goal}")
        accepted = chart.grade_mask(grades)
        every = np.arange(
            len(chart.keys)
        )  # structural checks: every option a lock choice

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
        locked = [
            chart.lockable(line, accepted)[i].item()
            for i, line in enumerate(chart.other_lines)
        ]
        va = stage_three(chart, locked)
        vb = stage_one(chart, accepted)
        worst = 0.0
        for t in probes:
            p_a, p_b, p_c = brute(chart, t, accepted)
            worst = max(worst, abs(p_a(locked) - va[t]), abs(p_b() - vb[t]))
            for lk, free in permutations(chart.other_lines, 2):
                vc = stage_two(chart, [locked[0]], free, accepted=accepted)
                worst = max(worst, abs(p_c([locked[0]], free) - vc[t]))
        check(
            "stages match the transcribed model",
            worst < TOLERANCE,
            f"max Δ = {worst:.2e}",
        )

        # 1b. A2: expected rolls equal the reroll chain solved from its own equations
        everything = np.ones(len(chart.grades))
        nothing = np.zeros(len(chart.grades))
        lock_line, free = chart.other_lines
        three = rolls_three(chart, np.array([locked]))[0]
        two = rolls_two(chart, [locked[0]], free, accepted)
        gap = 0.0
        for t in probes:
            if t in locked:
                continue
            boards = brute_boards(chart, locked, {FIRST_LINE: everything}, t)
            gap = max(gap, rel(chain_rolls(*boards), three[t]))
        for t in probes[1:3]:
            counts = {FIRST_LINE: nothing, free: accepted}
            boards = brute_boards(chart, [locked[0]], counts, t)
            gap = max(gap, rel(chain_rolls(*boards), two[t]))
        check(
            "A2: stages 2 and 3 equal the reroll chain solved board by board",
            gap < 1e-9,
            f"max rel Δ = {gap:.2e}",
        )
        if goal == next(iter(ACCEPTED)):  # 41³ boards: one goal per chart is enough
            one = rolls_one(chart, accepted)
            counts = {FIRST_LINE: nothing, lock_line: accepted, free: accepted}
            gap = max(
                rel(board_rolls(*brute_boards(chart, [], counts, t)), one[t])
                for t in probes[1:3]
            )
            check(
                "A2: stage 1 equals the board-by-board sum",
                gap < 1e-9,
                f"max rel Δ = {gap:.2e}",
            )

        # 2. the lockable set is derived, not listed
        counts = {
            line: len(chart.lockable(line, accepted)) for line in chart.other_lines
        }
        expect = {
            line: sum(
                any(
                    chart.option[o, g] > 0
                    and chart.line_grade[line][g] > 0
                    and accepted[g] > 0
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
            np.all(
                np.isinf(hi)
                | ((lo >= f_lo * (1 - TOLERANCE)) & (hi <= f_hi * (1 + TOLERANCE)))
            )
            for lo, hi, f_lo, f_hi in (
                (r_lo, r_hi, a_lo, a_hi),
                (s_lo, s_hi, c_lo, c_hi),
            )
        )
        pools = [
            [o for o in chart.lockable(line, accepted).tolist() if o in listed]
            for line in chart.other_lines
        ]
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
            v = np.array(
                [
                    stage_two(chart, [int(k)], free, accepted=accepted)
                    for k in chart.lockable(lk, accepted)
                ]
            )
            spans[(lk, free)] = np.nanmax(np.where(v > 0, v, np.nan)[:, probes[1]])
        # nan: unreachable goal
        alike = np.allclose(
            list(spans.values()), next(iter(spans.values())), equal_nan=True
        )
        symmetric = np.allclose(*[chart.line_grade[i] for i in chart.other_lines])
        check(
            "stage two covers both lock/roll directions",
            alike == symmetric,
            "identical rows -> identical"
            if symmetric
            else f"rows differ -> {len(set(spans.values()))} distinct spans",
        )

    # 5. the strategy: roll distribution, plan = stage sum, optimality
    for label, chart in charts.items():
        print(f"\nstrategy — {label}")
        prices = price_table(chart, event=False)
        rows_alike = np.allclose(*[chart.line_grade[i] for i in chart.other_lines])
        line_one_certain = chart.line_grade[FIRST_LINE].max() == 1.0
        sums, gaps, optimal_ok, bellman, mass = 0.0, 0.0, True, 0.0, 0.0
        roll_gap, moments, tail = 0.0, 0.0, 0.0
        for goal, keys in product([*GOALS, *PER_TARGET], COMBOS):
            targets = tuple(chart.index_of(keys))
            if goal in GOALS:
                masks = chart.goal_masks(goal)
                accept = st.positional(masks, len(targets))
            else:
                masks, accept = None, st.exact_grades(chart, goal)
            problem = st.build(chart, accept, targets)
            mass = max(
                [mass] + [abs(sum(p for _, p in o) - 1) for o in problem.shown.values()]
            )
            for s in problem.shown:
                if len(s) == 1 or (len(s) == 0 and label.startswith("real")):
                    if len(s) == 0 and goal not in (next(iter(GOALS)), PER_TARGET[0]):
                        continue  # two start states per chart keep the brute force fast
                    want = brute_roll(chart, accept, targets, s)
                    got = st.roll_outcomes(chart, accept, targets, s)
                    roll_gap = max(
                        [roll_gap]
                        + [
                            abs(want.get(k, 0) - got.get(k, 0))
                            for k in set(want) | set(got)
                        ]
                    )
            sol = st.solve(problem, prices, MESO_VALUE)
            if sol is None:
                continue
            bellman = max(bellman, bellman_residual(sol, prices, MESO_VALUE))
            sp = st.spread(problem, sol.policy, prices)
            moments = max(moments, spread_residual(problem, sol.policy, prices, sp))
            if label.startswith("real"):
                for s, (mean, std) in reset_count_by_tail(problem, sol.policy).items():
                    want = sp.mean[s][st.RESETS], sp.std[s][st.RESETS]
                    tail = max(
                        tail,
                        abs(mean - want[0]) / want[0],
                        abs(std - want[1]) / want[1],
                    )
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
            "the optimal values satisfy the Bellman equation",
            bellman < 1e-9,
            f"max rel Δ = {bellman:.2e}",
        )
        check(
            "per-currency spend adds up to the ranked scalar",
            sums < 1e-9,
            f"max rel Δ = {sums:.2e}",
        )
        check(
            "spread's mean and std satisfy the moment recursions",
            moments < 1e-9,
            f"max rel Δ = {moments:.2e}",
        )
        if label.startswith("real"):
            check(
                "reset count mean/std match the survival-curve sums",
                tail < 1e-6,
                f"max rel Δ = {tail:.2e}",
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
        chart = load_chart(ABILITY_GRADE, TABLES[goal])
        prices = price_table(chart, event=True)
        for keys in COMBOS:
            targets = tuple(chart.index_of(keys))
            pos = st.solve(
                st.build(chart, st.positional(chart.goal_masks(goal), 3), targets),
                prices,
                MESO_VALUE,
            )
            per = st.solve(
                st.build(chart, st.exact_grades(chart, (grade,) * 3), targets),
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

    # 6. reset types: loader integrity and the cross-type identity
    print("\nreset types")
    first_rows = [c.line_grade[FIRST_LINE] for c in real.values()]
    if all(np.array_equal(r, first_rows[0]) for r in first_rows):
        common = sorted(
            set.intersection(
                *(
                    set(c.lockable(FIRST_LINE + 1, np.ones(len(c.grades))).tolist())
                    for c in real.values()
                )
            )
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
        all(
            all(v > 0 for prices in c.cost.values() for v in prices.values())
            for c in real.values()
        ),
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
    check(
        "no hardcoded grade distribution or grade test", not offenders, str(offenders)
    )

    print(f"\n{passed} passed, {failed} failed")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
