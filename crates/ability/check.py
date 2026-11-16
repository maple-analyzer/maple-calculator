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
from itertools import permutations, product
from pathlib import Path

import numpy as np

from main import (
    ACCEPTED_GRADES,
    DATA,
    FIRST_LINE,
    Chart,
    load_chart,
    reset_types,
    stage_three,
    stage_three_range,
    stage_one,
    stage_two,
    stage_two_range,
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

passed = failed = 0


def check(label: str, ok: bool, detail: str = "") -> None:
    global passed, failed
    mark = "ok  " if ok else "FAIL"
    passed, failed = passed + ok, failed + (not ok)
    print(f"  [{mark}] {label}{'   ' + detail if detail else ''}")


# --- The model, transcribed literally from docs/model.md ---------------------------------


def brute(chart: Chart, target: int, accepted: np.ndarray):
    q, grades = chart.option, range(len(chart.grades))
    options = range(len(chart.keys))
    w = chart.line_grade
    lines = chart.lines

    def d(o, g, excluded):
        if o in excluded:
            return 0.0
        left = 1 - sum(q[e, g] for e in excluded)
        return q[o, g] / left if left > 0 else 0.0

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
                load_chart("legendary", rt, data)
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
    real = {rt: load_chart("legendary", rt) for rt in reset_types()}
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

    for (label, chart), (goal, grades) in product(
        charts.items(), ACCEPTED_GRADES.items()
    ):
        print(f"\n{label} — {goal}")
        accepted = chart.grade_mask(grades)

        # 1. the vectorized stages agree with the transcribed model
        locked = [
            chart.lockable(line)[i].item() for i, line in enumerate(chart.other_lines)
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

        # 2. the lockable set is derived, not listed
        counts = {line: len(chart.lockable(line)) for line in chart.other_lines}
        expect = {
            line: sum(
                any(
                    chart.option[o, g] > 0 and chart.line_grade[line][g] > 0
                    for g in range(len(chart.grades))
                )
                for o in range(len(chart.keys))
            )
            for line in chart.other_lines
        }
        check(
            "lockable sets follow the line-grade chart", counts == expect, f"{counts}"
        )

        # 3. ranges are well formed and their endpoints are real choices
        a_lo, a_hi = stage_three_range(chart)
        c_lo, c_hi = stage_two_range(chart, accepted)
        check(
            "range endpoints ordered and finite",
            bool(np.all(a_lo <= a_hi + TOLERANCE) and np.all(c_lo <= c_hi + TOLERANCE)),
        )
        no_lock = stage_three(chart, [])
        check(
            "locking always helps stage three (no-lock value is an unreachable bound)",
            bool(np.all(no_lock <= a_lo + TOLERANCE)),
        )

        # 4. both lock/roll assignments are enumerated — load-bearing when lines differ
        spans = {}
        for lk, free in permutations(chart.other_lines, 2):
            v = np.array(
                [
                    stage_two(chart, [int(k)], free, accepted=accepted)
                    for k in chart.lockable(lk)
                ]
            )
            spans[(lk, free)] = np.nanmax(np.where(v > 0, v, np.nan)[:, probes[1]])
        alike = np.allclose(
            list(spans.values()), list(spans.values())[0], equal_nan=True
        )  # nan: unreachable goal
        symmetric = np.allclose(*[chart.line_grade[i] for i in chart.other_lines])
        check(
            "stage two covers both lock/roll directions",
            alike == symmetric,
            "identical rows -> identical"
            if symmetric
            else f"rows differ -> {len(set(spans.values()))} distinct spans",
        )

    # 5. reset types: loader integrity and the cross-type identity
    print("\nreset types")
    first_rows = [c.line_grade[FIRST_LINE] for c in real.values()]
    if all(np.array_equal(r, first_rows[0]) for r in first_rows):
        common = sorted(
            set.intersection(
                *(set(c.lockable(FIRST_LINE + 1).tolist()) for c in real.values())
            )
        )
        locked = common[
            :2
        ]  # the same lock choice everywhere; the lockable pools themselves differ
        threes = [stage_three(c, locked) for c in real.values()]
        check(
            "same line-1 row and lock choice -> identical stage three under every reset type",
            all(np.array_equal(t, threes[0]) for t in threes),
        )
    check(
        "a currency with a blank price is unavailable, not free",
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

    # 6. exact weights make renormalization unnecessary — checked in exact arithmetic,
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

    # 7. no game constant smuggled into the code
    banned = re.compile(
        r"0\.15|0\.85|0\.83|\b85\.|\b83\.|\b15\."
        r"|==\s*[\"'](unique|legendary|normal|advanced|fame|meso)[\"']"
    )
    offenders = [
        f"{p.name}:{i}"
        for p in (Path("main.py"), Path("check.py"))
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
