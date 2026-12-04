"""Exact check of the lock guide in the real, board-remembering game (`just verify`).

Per goal in `verify.cases`: the guide's own estimate (fresh-board model), the exact value
of its policy in the real game, and the real game's optimum, plus the Bellman residuals
of both solves. Then, on a toy chart, `verify.game` against the independent explicit
chain of `verify.chain`. Exits non-zero when a check fails.

    uv run python -m verify.exact
"""

from __future__ import annotations

import sys
import time

from ability import strategy as st
from ability.chart import load_chart
from ability.config import ABILITY_GRADE, MESO_VALUE
from ability.pricing import price_table
from verify.bellman import residual
from verify.cases import CASES
from verify.chain import chain_value, toy_chart
from verify.game import Game

BELLMAN_TOL = 1e-9  # relative
CHAIN_TOL = 1e-9  # relative, game vs chain on the toy chart

# Toy chart: the real advanced chart cut to six options, every grade served by at least
# three of them so no line runs out of options.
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

failures: list[str] = []


def check(label: str, ok: bool, detail: str) -> None:
    print(f"  [{'ok  ' if ok else 'FAIL'}] {label:44} {detail}")
    if not ok:
        failures.append(label)


def real_goals() -> None:
    for case in CASES:
        start = time.monotonic()
        sol = case.solution
        optimum_game = Game(case.problem, case.price)
        optimum = optimum_game.solve()
        policy_game = Game(case.problem, case.price)
        policy = policy_game.solve(fixed=sol.policy)
        print(f"\n{case.name} ({case.chart.reset_type}, 반값 이벤트, 메소 환산)")
        print(f"  guide's estimate (fresh-board model)  {sol.start:>18,.0f}")
        print(
            f"  guide's policy, real game (exact)     {policy:>18,.0f}"
            f"   {policy / optimum - 1:+.5%} vs optimum"
        )
        print(f"  optimum, real game (exact)            {optimum:>18,.0f}")
        print(
            f"  estimate vs its real value            {sol.start / policy - 1:+.5%}"
            f"   ({time.monotonic() - start:.1f}s)"
        )
        best = residual(optimum_game)
        check(
            "Bellman optimality equation (optimum)",
            best.equation < BELLMAN_TOL and best.improvement < BELLMAN_TOL,
            f"residual {best.equation:.1e}, better option {best.improvement:.1e}",
        )
        ours = residual(policy_game, fixed=sol.policy)
        check(
            "Bellman evaluation equation (guide policy)",
            ours.equation < BELLMAN_TOL,
            f"residual {ours.equation:.1e}",
        )
        check(
            "the optimum is no worse than the policy",
            optimum <= policy * (1 + BELLMAN_TOL),
            f"{optimum / policy - 1:+.2e}",
        )


def toy_goals() -> None:
    print("\nToy chart: verify.game against the explicit chain (verify.chain)")
    chart = toy_chart(load_chart(ABILITY_GRADE, "advanced"), TOY_KEYS)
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
