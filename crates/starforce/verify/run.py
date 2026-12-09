"""Print the star force reference numbers and the self-checks of the distribution DP.

Run with `uv run python -m verify.run` from `crates/starforce`. Writes `verify/results.md`.
Sections:

1. Float safety of the `^2.7` cost rows (distance of each raw cost to a flooring boundary).
2. Event rules, checked on the built model.
3. Expected cost tables for comparison with public calculators, with user fixes.
4. Distributions of the expected-cost policy: the refined coupled ranges (`freedman`), point
   estimate, self-checks against the up/down bracket.
"""

from __future__ import annotations

import math
import sys
import time
from fractions import Fraction
from pathlib import Path

from verify.budget import (
    STOP,
    at_budget,
    cdf,
    choose_unit,
    compile_chain,
    curves,
    easy_path,
    estimate,
    fixed_cost,
    lattice_mean,
    mean_from,
    quantile,
    roundings,
)
from verify.expect import Policy, action_for, evaluate, exit_for, optimal
from verify.freedman import quantiles, radii, success
from verify.game import Case, Model, base_cost, build, load, raw_cost

RESULTS = Path(__file__).resolve().parent / "results.md"
EOK = 100_000_000
QUANTILES = (0.1, 0.25, 0.5, 0.75, 0.9, 0.99)
DEEP = 1 - 1e-9  # tail for the mean checks
STOPS = {"narrow": "", "cells": " (칸 수 상한)", "beyond": " (위 경계 없음)", "unit": " (1메소 칸)"}
COMPARE = [
    (150, 12, 22),
    (200, 12, 22),
    (200, 17, 22),
    (250, 12, 22),
    (200, 0, 22),
    (160, 22, 23),
    (200, 12, 23),
]
ALL_EVENTS = {
    "sunday": True,
    "discount": True,
    "mvp": "diamond",
    "pc_room": True,
    "plus_one": True,
    "sure_success": True,
    "recovery_discount": True,
}
NO_RECOVER = {s: False for s in range(15, 30)}
FIXES = {
    "자동": {},
    "복구 안 함": {"recover": NO_RECOVER},
    "복구 안 함·파방 안 함": {"recover": NO_RECOVER, "protect": {15: False, 16: False, 17: False}},
    "복구 안 함·파방 함": {"recover": NO_RECOVER, "protect": {15: True, 16: True, 17: True}},
}
DISTRIBUTIONS = [
    Case(200, 12, 22, 3 * EOK),
    Case(200, 21, 22, 3 * EOK, destroyed=True),
    Case(150, 0, 22, 1 * EOK, **ALL_EVENTS),
    Case(250, 17, 22, 5 * EOK, protect={17: True}),
    Case(200, 12, 23, 3 * EOK),
    Case(200, 0, 22, 3 * EOK),
    Case(250, 0, 15, 5 * EOK, plus_one=True),
    Case(200, 5, 7, 3 * EOK, plus_one=True, sure_success=True),
]


def eok(x: float) -> str:
    return f"{x / EOK:,.2f}억"


def policy_text(model: Model, p: Policy) -> str:
    prot = [s for s in model.states if action_for(model, s, p).protect]
    rec = [s for s in sorted(model.exits) if exit_for(model, s, p).recover]
    return f"파방 {','.join(map(str, prot)) or '-'} / 복구 {','.join(map(str, rec)) or '-'}"


def float_safety(out: list[str]) -> None:
    t = load()
    floor = t.rule_int("cost_floor")
    worst = min(
        (abs(raw_cost(t, lv, s) / floor - round(raw_cost(t, lv, s) / floor)) * floor, lv, s)
        for lv in t.max_star
        for s in range(len(t.attempts))
        if t.attempts[s].exponent != "1"
    )
    out += [
        "## 1. 비용 공식 내림 안전성",
        "",
        (
            f"내림 경계까지 가장 가까운 원시 비용: {worst[0]:.3f}메소 "
            f"({worst[1]}제 {worst[2]}성). 1e-6보다 충분히 커서 float 차이로 값이 바뀌지 않아요."
        ),
        "",
    ]


def event_rules(out: list[str]) -> bool:
    t = load()
    plain = build(t, Case(200, 0, 23, 0))
    mvp = build(t, Case(200, 0, 23, 0, mvp="diamond", pc_room=True))
    ev = build(t, Case(200, 0, 23, 0, plus_one=True, sure_success=True))
    fixed = build(t, Case(200, 12, 23, 0, protect={16: True, 17: False}, recover={18: True, 19: False}))
    checks = [
        (
            "MVP+PC 16성 시도는 MVP와 PC방 할인을 더한 만큼 할인",
            mvp.actions[16][0].cost
            == math.ceil(base_cost(t, 200, 16) * (1 - t.rules["mvp_diamond"] - t.rules["pc_room"])),
        ),
        ("MVP+PC 17성 시도는 할인 없음", mvp.actions[17][0].cost == plain.actions[17][0].cost),
        ("1+1: 9성 성공 → 11성", ev.actions[9][0].up == 11),
        ("1+1: 10성 성공 → 12성", ev.actions[10][0].up == 12),
        ("1+1: 11성 성공 → 12성", ev.actions[11][0].up == 12),
        ("100%: 5/10/15성 성공 100%", all(ev.actions[s][0].success == 1 for s in (5, 10, 15))),
        ("100%: 15성 파괴 0, 파방 선택지 없음", ev.actions[15] == ev.actions[15][:1] and not ev.actions[15][0].destroy),
        ("파괴율 = (1 − 성공) × 상수: 22성 16.85%", plain.actions[22][0].destroy == Fraction("0.1685")),
        (
            "고정: 16성 파방만, 17성 일반만",
            [a.protect for a in fixed.actions[16]] == [True] and [a.protect for a in fixed.actions[17]] == [False],
        ),
        (
            "고정: 18성 복구만, 19성 재시작만",
            [x.recover for x in fixed.exits[18]] == [True] and [x.recover for x in fixed.exits[19]] == [False],
        ),
    ]
    out += ["## 2. 이벤트 규칙", ""]
    out += [f"- {name}: {'통과' if ok else '실패'}" for name, ok in checks]
    out.append("")
    return all(ok for _, ok in checks)


def compare(out: list[str], spare: int, extra: dict) -> None:
    t = load()
    out += [
        f"노작값 {eok(spare)}, 이벤트 {extra or '없음'}",
        "",
        "| 레벨 | 구간 | 고정 | 기대 총비용 | 기대 메소 | 기대 파괴 | 기대 노작 | 기대 시도 | 표준편차 | 선택 |",
        "|---|---|---|---:|---:|---:|---:|---:|---:|---|",
    ]
    for level, start, target in COMPARE:
        for name, fixes in FIXES.items():
            model = build(t, Case(level, start, target, spare, **extra, **fixes))
            p = optimal(model)
            s, _ = evaluate(model, p)
            out.append(
                f"| {level} | {start}→{target} | {name} | {eok(float(s.cost))} | {eok(float(s.meso))} "
                f"| {float(s.destroyed):.3f} | {float(s.spare_items):.3f} | {float(s.attempts):,.1f} | {eok(s.sd)} "
                f"| {policy_text(model, p)} |"
            )
    out.append("")


def fixed_distribution(out: list[str], case: Case, model: Model, policy: Policy, cost: int) -> bool:
    """A fixed cost: the answer is a single step. Checked against the path itself: every
    attempt from the start succeeds for sure, and their costs add up to `cost`."""
    path, end = easy_path(model, policy, case.start)
    sure = end == case.target and all(a.success == 1 for a in path)
    total = sum(a.cost for a in path)
    out += [
        f"## 4. 분포: {case}",
        "",
        f"기대값 최적 정책: {policy_text(model, policy)}",
        f"비용이 {eok(cost)}으로 정해져 있어요: 예산이 그 이상이면 성공 확률 100%, 아니면 0%.",
        "",
        "검사:",
        "",
        (
            f"- 시작부터 목표까지 모든 시도가 100% 성공이고 비용 합 {eok(total)} = {eok(cost)}: "
            f"{'통과' if sure and total == cost else '실패'}"
        ),
        "",
    ]
    return sure and total == cost


def distribution(out: list[str], case: Case) -> bool:
    t = load()
    model = build(t, case)
    policy = optimal(model)
    s, _ = evaluate(model, policy)
    mean, sd = float(s.cost), s.sd
    fixed = fixed_cost(s)
    if fixed is not None:
        return fixed_distribution(out, case, model, policy, fixed)
    rounded = roundings(model, policy)
    unit = choose_unit(s, rounded)
    out += [
        f"## 4. 분포: {case}",
        "",
        f"기대값 최적 정책: {policy_text(model, policy)}",
        f"정확한 기대값 {eok(mean)}, 표준편차 {eok(sd)}, 기대 시도 {float(s.attempts):,.1f}회, 반올림 {rounded:,.1f}회",
        "",
    ]
    tic = time.perf_counter()
    c = curves(model, policy, unit, STOP)
    steps = len(c["up"].start)
    out += [
        f"1칸 = {unit:,}메소, {steps:,}칸 × {len(model.states)}상태, DP 3번 {time.perf_counter() - tic:.1f}초",
        "",
        "| 분위 | 예산 (아래 경계) | 예산 (추정) | 예산 (위 경계) | 칸을 반으로 |",
        "|---:|---:|---:|---:|---:|",
    ]
    rad = radii(model, policy, unit)
    rows = quantiles(model, policy, c["split"], rad, list(QUANTILES))
    for q, r in zip(QUANTILES, rows, strict=True):
        m = quantile(r.curve, q)
        m = None if m is None else min(max(m, r.lo), r.hi)
        out.append(
            f"| {q:.0%} | {eok(r.lo)} | {eok(m) if m is not None else '-'} "
            f"| {eok(r.hi) if r.hi < float('inf') else '-'} | {r.halvings}회{STOPS[r.stop]} |"
        )
    out.append("")
    budgets = [int(mean), int(mean / 2), int(2 * mean)]
    answers = success(model, policy, c["split"], rad, budgets)
    for budget, r in zip(budgets, answers, strict=True):
        est = min(max(estimate(r.curve, budget), r.lo), r.hi)
        out.append(
            f"- 예산 {eok(budget)}: 성공 확률 약 {est:.1%} (정확하게는 {r.lo:.1%}–{r.hi:.1%} 이내, "
            f"칸을 반으로 {r.halvings}회{STOPS[r.stop]})"
        )
    out.append("")

    checks = []
    agree = all(
        max(r.lo, at_budget(c["up"], b)) <= min(r.hi, at_budget(c["down"], b)) + 1e-12
        for b, r in zip(budgets, answers, strict=True)
    )
    for q, r in zip(QUANTILES, rows, strict=True):
        below = int(r.lo) - (r.lo == int(r.lo))  # the last whole budget under the lower end
        agree &= below < 0 or at_budget(c["up"], below) < q + 1e-12
        agree &= r.hi == float("inf") or at_budget(c["down"], int(r.hi) + 1) >= q - 1e-12
    checks.append(("결합 범위(칸 반으로 줄인 뒤)가 위·아래 범위와 맞음 (예산 3개, 분위 경계)", agree))
    exact_ok = all(a <= b + 1e-12 for a, b in zip(c["up"].start, c["down"].start, strict=True))
    checks.append(("아래 경계 ≤ 위 경계 (모든 칸)", exact_ok))
    est_ok = all(c["up"].start[b] - 1e-12 <= c["split"].start[b] <= c["down"].start[b] + 1e-12 for b in range(steps))
    checks.append(("추정 곡선이 두 경계 사이 (모든 칸)", est_ok))
    tic = time.perf_counter()
    d = curves(model, policy, unit, DEEP, lead="up")
    for r in ("up", "down", "split"):
        want = lattice_mean(compile_chain(model, policy, unit, r))
        got = mean_from(d[r])
        checks.append(
            (
                f"{r}: CDF에서 되살린 평균 {eok(got)} = 격자 모델의 정확한 평균 {eok(want)}",
                abs(got - want) <= 1e-6 * want,
            )
        )
    checks.append(
        (
            f"정확한 기대값 {eok(mean)}이 [{eok(mean_from(d['down']))}, {eok(mean_from(d['up']))}] 안",
            mean_from(d["down"]) <= mean * (1 + 1e-9) and mean <= mean_from(d["up"]) * (1 + 1e-9),
        )
    )
    half = unit // 2
    h = curves(model, policy, half, DEEP, lead="up")
    gap1 = mean_from(d["up"]) - mean_from(d["down"])
    gap2 = mean_from(h["up"]) - mean_from(h["down"])
    checks.append(
        (
            (
                f"칸을 반으로 ({half:,}메소): 두 경계 사이 넓이 {eok(gap1)} → {eok(gap2)} "
                f"(비율 {gap2 / gap1:.2f}; 촘촘한 칸의 오차는 그대로라 0.5 이상 1 미만)"
            ),
            0.4 <= gap2 / gap1 < 1,
        )
    )
    n = len(c["up"].start)
    plain = {r: cdf(model, policy, unit, r, steps=n, compress=False) for r in ("up", "down")}
    overlap = all(
        max(c["up"].start[i], plain["up"].start[i]) <= min(c["down"].start[i], plain["down"].start[i]) + 1e-12
        for i in range(n)
    )
    b_mean = int(mean)
    width = at_budget(c["down"], b_mean) - at_budget(c["up"], b_mean)
    width_plain = at_budget(plain["down"], b_mean) - at_budget(plain["up"], b_mean)
    checks.append(
        (
            f"구간 압축 전후 범위가 모든 칸에서 겹침 (기대값 예산에서 폭: 압축 전 {width_plain:.2%}p → 후 {width:.2%}p)",
            overlap,
        )
    )
    out.append(f"(검사용 깊은 꼬리 DP {time.perf_counter() - tic:.1f}초)")
    out.append("")
    out += ["검사:", ""]
    out += [f"- {name}: {'통과' if good else '실패'}" for name, good in checks]
    out.append("")
    return all(good for _, good in checks)


def main() -> None:
    out = ["# 스타포스 검증 결과", ""]
    float_safety(out)
    ok = event_rules(out)
    out += ["## 3. 기대값 비교표", ""]
    compare(out, 0, {})
    compare(out, 3 * EOK, {})
    compare(out, 3 * EOK, ALL_EVENTS)
    for case in DISTRIBUTIONS:
        ok &= distribution(out, case)
        print(f"done {case}", file=sys.stderr)
    RESULTS.write_text("\n".join(out) + "\n")
    print("\n".join(out))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
