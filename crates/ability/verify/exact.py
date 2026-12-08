"""Exact check of the lock guide in the real, board-remembering game (`just verify`).

For every goal verified (`verify.cases.all_cases`): the guide's own estimate (fresh-board
model), the exact value of its policy in the real game, and the real game's optimum, plus
the Bellman residuals of both solves. Exits non-zero when a check fails.

    uv run python -m verify.exact [goals]     # only the first `goals`, for a quick look
    uv run python -m verify.exact toy [goals] # the solver itself, checked two other ways

`toy` checks `verify.game` rather than the guide: on toy charts against the independent
explicit chain of `verify.chain`, and on one real goal against itself without the savings
(`merge=False`). Both are heavy next to the goals, so they run apart (`just verify-toy`).
"""

from __future__ import annotations

import statistics
import sys
import time
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass

from ability import strategy as st
from ability.chart import load_chart
from ability.config import (
    ABILITY_GRADE,
    MESO_VALUE,
    TARGET_GRADES,
    per_target_reset_type,
)
from ability.pricing import price_table

from verify.bellman import residual
from verify.cases import CASES, Case, all_cases
from verify.chain import chain_value, toy_chart
from verify.game import Game

BELLMAN_TOL = 1e-9  # relative
CHAIN_TOL = 1e-9  # relative, game vs chain on the toy chart
NO_LOSS = 1e-6  # a policy within this of the optimum, relatively, loses nothing
WORKERS = 1  # goals solved in parallel, each single-threaded: this is a shared machine
SHOWN = 5  # goals listed with the largest loss
TOY = "toy"  # first argument: check the solver instead of the goals

# Toy charts: the real chart cut to a few options that every grade serves, so no line runs
# out of options, each with made-up values: (keys, P(value) per key).
# Values: two equally likely (one class of two boards), two unequal, a single one.
VALUES = (
    ("crit_rate", "abnormal_status_damage", "buff_duration", "meso_rate"),
    ((0.5, 0.5), (0.3, 0.7), (1.0,), (0.25, 0.25, 0.5)),
)
# Kinds: options the real chart rolls alike, given the same values, beside the targets. Two
# of them with two values each (a kind on two lines) ...
KINDS = (
    ("crit_rate", "abnormal_status_damage", "meso_rate", "str", "dex"),
    ((1.0,), (0.3, 0.7), (1.0,), (0.5, 0.5), (0.5, 0.5)),
)
# ... and three with one value each (a kind on all three lines).
PLAIN = ((*KINDS[0], "int"), ((1.0,), (0.3, 0.7), (1.0,), (1.0,), (1.0,), (1.0,)))
# (toy chart, targets, grades, floor step): the floor is the value `step` places up each
# target's range, `None` for no floors
TOY_GOALS = (
    (VALUES, ("crit_rate", "abnormal_status_damage", "meso_rate"), ("legendary", "unique", "unique"), None),
    (VALUES, ("abnormal_status_damage", "crit_rate", "meso_rate"), ("legendary", "unique", "unique"), 1),
    (VALUES, ("crit_rate", "abnormal_status_damage", "buff_duration"), ("legendary", "legendary", "unique"), None),
    (KINDS, ("crit_rate", "abnormal_status_damage", "meso_rate"), ("legendary", "unique", "unique"), None),
    (KINDS, ("abnormal_status_damage", "crit_rate", "meso_rate"), ("legendary", "unique", "unique"), 1),
    (PLAIN, ("abnormal_status_damage", "crit_rate", "meso_rate"), ("legendary", "legendary", "legendary"), 1),
)


@dataclass(frozen=True)
class Row:
    """One goal's exact values (meso-equivalent, 반값 이벤트) and Bellman residuals."""

    case: Case
    estimate: float  # what the guide shows: its fresh-board model
    policy: float  # the guide's policy played in the real game
    optimum: float  # the real game's best
    optimality: float  # optimum: max(equation residual, better option)
    evaluation: float  # guide policy: evaluation equation residual

    @property
    def loss(self) -> float:
        return self.policy / self.optimum - 1

    @property
    def estimate_gap(self) -> float:
        return self.estimate / self.policy - 1


def solve_goal(case: Case) -> Row | None:
    """The exact values of one goal; `None` when its targets cannot all show at once."""
    sol = st.solve(case.problem, case.prices, MESO_VALUE)
    if sol is None:
        return None
    optimum_game = Game(case.problem, case.price)
    optimum = optimum_game.solve()
    policy_game = Game(case.problem, case.price)
    policy = policy_game.solve(fixed=sol.policy)
    best = residual(optimum_game)
    ours = residual(policy_game, fixed=sol.policy)
    return Row(
        case,
        sol.start,
        policy,
        optimum,
        max(best.equation, best.improvement),
        ours.equation,
    )


failures: list[str] = []


def check(label: str, ok: bool, detail: str) -> None:
    print(f"  [{'ok  ' if ok else 'FAIL'}] {label:44} {detail}")
    if not ok:
        failures.append(label)


def real_goals(limit: int | None) -> None:
    start = time.monotonic()
    cases = all_cases()[:limit]
    with ProcessPoolExecutor(WORKERS) as pool:
        rows = [r for r in pool.map(solve_goal, cases, chunksize=4) if r is not None]
    by_type: dict[str, int] = {}
    for r in rows:
        by_type[r.case.chart.reset_type] = by_type.get(r.case.chart.reset_type, 0) + 1
    print(
        f"{len(rows):,} of {len(cases):,} goals can be completed"
        f" ({', '.join(f'{t} {n}' for t, n in by_type.items())}),"
        f" 반값 이벤트, 메소 환산   ({time.monotonic() - start:.0f}s)"
    )
    gaps = [r.estimate_gap for r in rows]
    losses = [r.loss for r in rows]
    print(
        f"  guide's estimate vs its real value     min {min(gaps):+.4%}"
        f"  median {statistics.median(gaps):+.4%}  max {max(gaps):+.4%}"
    )
    print(
        f"  guide's policy vs the optimum          max {max(losses):+.4%},"
        f" no loss in {sum(x < NO_LOSS for x in losses):,} goals"
    )
    worst = max(r.optimality for r in rows)
    check(
        "Bellman optimality equation (optimum)",
        worst < BELLMAN_TOL,
        f"worst {worst:.1e}",
    )
    worst = max(r.evaluation for r in rows)
    check(
        "Bellman evaluation equation (guide policy)",
        worst < BELLMAN_TOL,
        f"worst {worst:.1e}",
    )
    worst = min(losses)
    check(
        "the optimum is no worse than the policy",
        worst > -BELLMAN_TOL,
        f"min {worst:+.1e}",
    )
    print("  largest losses:")
    for r in sorted(rows, key=lambda r: -r.loss)[:SHOWN]:
        print(f"    {r.loss:+.4%}  {r.case.chart.reset_type:8} {r.case.label}")


def toy_goals(limit: int | None) -> None:
    print("Toy chart: verify.game against the explicit chain (verify.chain)")
    for (toy_keys, shares), keys, grades, step in TOY_GOALS[:limit]:
        top = sum(g == TARGET_GRADES[0] for g in grades)
        chart = toy_chart(load_chart(ABILITY_GRADE, per_target_reset_type(top)), toy_keys, shares)
        prices = price_table(chart, event=True)
        price = st.scalar_prices(prices, MESO_VALUE)
        targets = tuple(chart.index_of(keys))
        floors = None
        if step is not None:
            ranges = (chart.value[key, grade] for key, grade in zip(keys, grades))
            floors = tuple(values[min(step, len(values) - 1)][0] for values in ranges)
        problem = st.build(chart, st.grade_or_above(chart, grades), targets, floors=floors)
        sol = st.solve(problem, prices, MESO_VALUE)
        assert sol is not None, keys
        name = f"{len(toy_keys)} options, " + "·".join(k[:4] for k in keys) + " " + "/".join(g[0] for g in grades)
        name += "" if floors is None else " floors"
        for label, fixed in (("optimum", None), ("guide policy", sol.policy)):
            game = Game(problem, price).solve(fixed=fixed)
            chain = chain_value(problem, price, fixed=fixed)
            check(
                f"{name}: {label}",
                abs(game / chain - 1) < CHAIN_TOL,
                f"rel Δ {game / chain - 1:+.1e}",
            )


def unmerged_goal() -> None:
    """One real goal solved with every option and every board kept apart."""
    case = CASES[0]
    print(f"\nReal chart, {case.name}: verify.game with and without its savings")
    for label, fixed in (("optimum", None), ("guide policy", case.solution.policy)):
        merged = Game(case.problem, case.price).solve(fixed=fixed)
        apart = Game(case.problem, case.price, merge=False).solve(fixed=fixed)
        check(label, abs(merged / apart - 1) < CHAIN_TOL, f"rel Δ {merged / apart - 1:+.1e}")


def main() -> None:
    args = sys.argv[1:]
    toy = args[:1] == [TOY]
    limit = int(args[toy]) if len(args) > toy else None
    if toy:
        toy_goals(limit)
        if limit is None:
            unmerged_goal()
    else:
        real_goals(limit)
    print(f"\n{'all checks passed' if not failures else f'{len(failures)} failed'}")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
