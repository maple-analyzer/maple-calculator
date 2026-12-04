"""Exact check of the lock guide in the real, board-remembering game (`just verify`).

For every goal the lock guide offers (`verify.cases.all_cases`): the guide's own estimate
(fresh-board model), the exact value of its policy in the real game, and the real game's
optimum, plus the Bellman residuals of both solves. Then, on a toy chart, `verify.game`
against the independent explicit chain of `verify.chain`. Exits non-zero when a check
fails.

    uv run python -m verify.exact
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
    per_target_reset_type,
)
from ability.pricing import price_table
from verify.bellman import residual
from verify.cases import Case, all_cases
from verify.chain import chain_value, toy_chart
from verify.game import Game

BELLMAN_TOL = 1e-9  # relative
CHAIN_TOL = 1e-9  # relative, game vs chain on the toy chart
NO_LOSS = 1e-6  # a policy within this of the optimum, relatively, loses nothing
WORKERS = 16  # goals solved in parallel; each is single-threaded (see `just verify`)
SHOWN = 5  # goals listed with the largest loss

# Toy chart: the real chart cut to six options, every grade served by at least three of
# them so no line runs out of options.
TOY_KEYS = (
    "boss_damage",
    "crit_rate",
    "abnormal_status_damage",
    "buff_duration",
    "meso_rate",
    "normal_damage",
)
TOY_GOALS = (
    (
        ("crit_rate", "boss_damage", "abnormal_status_damage"),
        ("legendary", "unique", "unique"),
    ),
    (("boss_damage", "crit_rate", "meso_rate"), ("legendary", "legendary", "unique")),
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


def real_goals() -> None:
    start = time.monotonic()
    with ProcessPoolExecutor(WORKERS) as pool:
        rows = [
            r for r in pool.map(solve_goal, all_cases(), chunksize=4) if r is not None
        ]
    by_type: dict[str, int] = {}
    for r in rows:
        by_type[r.case.chart.reset_type] = by_type.get(r.case.chart.reset_type, 0) + 1
    print(
        f"{len(rows):,} lock-guide goals ({', '.join(f'{t} {n}' for t, n in by_type.items())}),"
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


def toy_goals() -> None:
    print("\nToy chart: verify.game against the explicit chain (verify.chain)")
    # the chart of a goal with every target at the top grade
    chart = toy_chart(load_chart(ABILITY_GRADE, per_target_reset_type(3)), TOY_KEYS)
    price = st.scalar_prices(price_table(chart, event=True), MESO_VALUE)
    for keys, grades in TOY_GOALS:
        problem = st.build(
            chart, st.exact_grades(chart, grades), tuple(chart.index_of(keys))
        )
        sol = st.solve(problem, price_table(chart, event=True), MESO_VALUE)
        assert sol is not None, keys
        name = "·".join(k[:6] for k in keys) + " " + "/".join(g[0] for g in grades)
        for label, fixed in (("optimum", None), ("guide policy", sol.policy)):
            game = Game(problem, price).solve(fixed=fixed)
            chain = chain_value(problem, price, fixed=fixed)
            check(
                f"{name}: {label}",
                abs(game / chain - 1) < CHAIN_TOL,
                f"rel Δ {game / chain - 1:+.1e}",
            )


def main() -> None:
    real_goals()
    toy_goals()
    print(f"\n{'all checks passed' if not failures else f'{len(failures)} failed'}")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
