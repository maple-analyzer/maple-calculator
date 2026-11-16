"""Cheapest strategy for one set of target options. Run with `just combo <option_key>...`.

Prints the expected cost of the optimal policy (docs/strategy.md), every fixed stage order
for comparison, and a per-state guide: remaining expected cost, and which single new hit
to pass on. Prices are 반값 이벤트 prices unless `--list-price` is given.
"""

from __future__ import annotations

import argparse
from itertools import permutations

import main as m
import strategy as st


def labels(chart: m.Chart) -> dict[int, str]:
    """Display label per option index: the curated label if selected, else `option_ko`."""
    out = dict(enumerate(chart.names))
    for label, keys in m.load_selection():
        for i in chart.index_of(keys):
            out[i] = label
    return out


def describe(state: st.State, names: list[str]) -> str:
    if not state:
        return "없음"
    return ", ".join(f"{line}번 줄 {names[t]}" for line, t in sorted(state))


def bundle(spend: dict[str, float]) -> str:
    return m.format_bundle(spend, 1.0, compact=True)


def guide(sol: st.Solution, names: list[str]) -> list[str]:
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
                verdict = f"잠금을 [{describe(nxt, names)}]로"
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
            f"| {describe(s, names)} | {bundle(sol.spend[s])} | {text or '없음 (뜨면 잠금)'} |"
        )
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Cheapest strategy for a set of target options."
    )
    parser.add_argument("options", nargs="+", help="option_key per target")
    parser.add_argument("--goal", choices=list(m.GOALS), default=next(iter(m.GOALS)))
    parser.add_argument(
        "--reset", help="reset type (default: the one TABLES pairs with the goal)"
    )
    parser.add_argument(
        "--list-price", action="store_true", help="정가 instead of 반값 이벤트"
    )
    args = parser.parse_args()

    reset = args.reset or dict(m.TABLES)[args.goal]
    chart = m.load_chart(m.ABILITY_GRADE, reset)
    targets = tuple(chart.index_of(tuple(args.options)))
    by_index = labels(chart)
    names = [by_index[o] for o in targets]
    multiplier = (
        {c: 1.0 for c in chart.cost} if args.list_price else m.event_multiplier(chart)
    )
    prices = {k: m.prices(chart, k, multiplier) for k in range(len(chart.lines))}

    problem = st.build(chart, chart.goal_masks(args.goal), targets)
    sol = st.solve(problem, prices, m.MESO_VALUE)
    mode = m.LIST_PRICE if args.list_price else m.EVENT
    print(f"{args.goal} · {m.RESET_TYPE_NAMES[reset]} · {mode}")
    print("목표 옵션: " + ", ".join(names))
    if sol is None:
        print("이 목표로는 옵션을 모두 배치할 수 없습니다.")
        return
    print(f"\n최적 전략: {bundle(sol.spend[st.EMPTY])}")

    print("\n고정 순서 (단계별 합; 마지막 옵션이 1번 줄):")
    for order in permutations(range(len(targets))):
        policy = st.plan_policy(problem, order, m.FIRST_LINE)
        label = " → ".join(names[t] for t in order)
        if policy is None:
            print(f"  {label}: 불가능")
            continue
        plan = st.evaluate(problem, policy, prices, m.MESO_VALUE)
        print(f"  {label}: {bundle(plan.spend[st.EMPTY])}")

    print("\n상태별 판단 (최적 전략이 거치는 상태만):\n")
    print("\n".join(guide(sol, names)))


if __name__ == "__main__":
    main()
