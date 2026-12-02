"""Cheapest strategy for one set of target options. Run with `just combo <option_key>...`.

Prints the expected cost of the optimal policy (docs/strategy.md), every fixed stage order
for comparison, and a per-state table: remaining expected cost, and which single new hit
to pass on. Prices are 반값 이벤트 prices unless `--list-price` is given.
"""

from __future__ import annotations

import argparse
from itertools import permutations

from ability import strategy as st
from ability.chart import load_chart
from ability.config import (
    ABILITY_GRADE,
    EVENT,
    FIRST_LINE,
    GOALS,
    LIST_PRICE,
    MESO_VALUE,
    TABLES,
)
from ability.pricing import price_table
from ability.render import format_spend, lock_text, section_title
from ability.selection import labels

NOTHING = "없음"


def state_table(sol: st.Solution, names: list[str]) -> list[str]:
    """One row per state the optimal policy visits, in order of lock count."""
    problem, policy = sol.problem, sol.policy
    rows = [
        "| 잠금 | 남은 기대 비용 | 잠그지 않을 새 옵션 |",
        "| --- | ---: | --- |",
    ]
    for s in sorted(sol.value, key=lambda s: (len(s), sorted(s))):
        if problem.terminal(s):
            continue
        notes = []
        for shown, _ in problem.shown[s]:
            new = shown - s
            if len(new) != 1 or problem.terminal(shown):
                continue
            ((line, t),) = new
            nxt = policy[s][shown]
            if nxt == s:
                verdict = "넘김"
            elif nxt == shown:
                verdict = "잠금"
            else:
                verdict = f"잠금을 [{lock_text(nxt, names, NOTHING)}]로"
            notes.append((line, t, verdict))
        by_line: dict[int, set[str]] = {}
        for line, _, v in notes:
            by_line.setdefault(line, set()).add(v)
        parts = []
        for line, verdicts in sorted(by_line.items()):
            if verdicts == {"잠금"}:
                continue
            if len(verdicts) == 1:
                parts.append(f"{line}번 줄 → {verdicts.pop()}")
            else:
                parts += [
                    f"{ln}번 줄 {names[t]} → {v}" for ln, t, v in notes if ln == line
                ]
        text = "; ".join(parts)
        rows.append(
            f"| {lock_text(s, names, NOTHING)} | {format_spend(sol.spend[s])} "
            f"| {text or '없음 (뜨면 잠금)'} |"
        )
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Cheapest strategy for a set of target options."
    )
    parser.add_argument("options", nargs="+", help="option_key per target")
    parser.add_argument("--goal", choices=list(GOALS), default=next(iter(GOALS)))
    parser.add_argument(
        "--reset", help="reset type (default: the one TABLES pairs with the goal)"
    )
    parser.add_argument(
        "--list-price", action="store_true", help="정가 instead of 반값 이벤트"
    )
    args = parser.parse_args()

    reset = args.reset or TABLES[args.goal]
    chart = load_chart(ABILITY_GRADE, reset)
    targets = tuple(chart.index_of(tuple(args.options)))
    by_index = labels(chart)
    names = [by_index[o] for o in targets]
    prices = price_table(chart, event=not args.list_price)

    problem = st.build(
        chart, st.positional(chart.goal_masks(args.goal), len(targets)), targets
    )
    sol = st.solve(problem, prices, MESO_VALUE)
    mode = LIST_PRICE if args.list_price else EVENT
    print(f"{section_title(args.goal, reset)} · {mode}")
    print("목표 옵션: " + ", ".join(names))
    if sol is None:
        print("이 목표로는 옵션을 모두 배치할 수 없습니다.")
        return
    print(f"\n최적 전략: {format_spend(sol.spend[st.EMPTY])}")

    print("\n고정 순서 (단계별 합; 마지막 옵션이 1번 줄):")
    for order in permutations(range(len(targets))):
        policy = st.plan_policy(problem, order, FIRST_LINE)
        label = " → ".join(names[t] for t in order)
        if policy is None:
            print(f"  {label}: 불가능")
            continue
        plan = st.evaluate(problem, policy, prices, MESO_VALUE)
        print(f"  {label}: {format_spend(plan.spend[st.EMPTY])}")

    print("\n상태별 판단 (최적 전략이 거치는 상태만):\n")
    print("\n".join(state_table(sol, names)))


if __name__ == "__main__":
    main()
