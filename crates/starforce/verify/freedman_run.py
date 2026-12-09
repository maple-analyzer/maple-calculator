"""Compare unit rules and range methods over many cases, and time them.

Run with `uv run python -m verify.freedman_run` from `crates/starforce`. Cases run in
parallel processes; writes `verify/freedman.md`.

For each case and unit rule: the widest range (upper - lower) over budgets at the 5%, 10%,
..., 95% points of the estimate, for the up/down bracket, the coupled range (mixed, Bennett,
Hoeffding) and the final answer (narrower of bracket and mixed), plus the largest gap between
the estimate and the exponential distribution with the same mean.
"""

from __future__ import annotations

import math
import sys
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from verify import budget
from verify.budget import STOP, at_budget, cdf, choose_unit, estimate, quantile, roundings
from verify.expect import evaluate, optimal
from verify.freedman import answer, coupled_range, radii
from verify.game import Case, build, load
from verify.run import ALL_EVENTS, EOK

HERE = Path(__file__).resolve().parent
RULES = (("mean", 0.002, "fixed"), ("sd", 0.002, "fixed"), ("sd", 0.003, "fixed"), ("sd", 0.002, "level"))
LEVELS = tuple(k / 20 for k in range(1, 20))  # budgets at these points of the estimate
SLOW_TARGET = 28  # from here only the first sd rule runs (sd ≈ mean there, so the rules agree)
CASES = [
    Case(130, 10, 20, 1 * EOK),
    Case(130, 15, 20, 1 * EOK),
    Case(130, 0, 18, 1 * EOK),
    Case(140, 12, 22, 1 * EOK),
    Case(140, 17, 22, 1 * EOK, sunday=True),
    Case(140, 22, 25, 1 * EOK),
    Case(150, 0, 22, 1 * EOK, **ALL_EVENTS),
    Case(150, 12, 21, 1 * EOK),
    Case(160, 15, 18, 2 * EOK, mvp="gold", pc_room=True),
    Case(160, 22, 23, 2 * EOK),
    Case(200, 0, 15, 3 * EOK),
    Case(200, 12, 17, 3 * EOK),
    Case(200, 12, 22, 3 * EOK),
    Case(200, 12, 23, 3 * EOK),
    Case(200, 21, 22, 3 * EOK, destroyed=True),
    Case(200, 17, 22, 3 * EOK, destroyed=True, recover={17: False}),
    Case(200, 12, 25, 3 * EOK),
    Case(200, 22, 25, 3 * EOK),
    Case(200, 25, 27, 3 * EOK),
    Case(200, 26, 27, 3 * EOK),
    Case(200, 12, 27, 3 * EOK),
    Case(200, 25, 27, 3 * EOK, destroyed=True),
    Case(250, 0, 15, 5 * EOK, plus_one=True),
    Case(250, 12, 17, 5 * EOK),
    Case(250, 17, 22, 5 * EOK, protect={17: True}),
    Case(250, 12, 22, 5 * EOK),
    Case(250, 12, 25, 5 * EOK),
    Case(200, 12, 30, 3 * EOK),
    Case(200, 28, 30, 3 * EOK),
]


def label(c: Case) -> str:
    tags = []
    if c.discount:
        tags.append("이벤트 전부")
    elif c.plus_one:
        tags.append("1+1")
    if c.sunday and not c.discount:
        tags.append("썬데이")
    if c.mvp != "none" and not c.discount:
        tags.append(f"MVP {c.mvp}")
    if c.protect:
        tags.append("파방 고정")
    if c.recover:
        tags.append("복구 고정")
    extra = f" ({', '.join(tags)})" if tags else ""
    return f"{c.level}제 {c.start}{'(파괴)' if c.destroyed else ''}→{c.target}{extra}"


def run_case(c: Case) -> list[dict]:
    model = build(load(), c)
    policy = optimal(model)
    s, _ = evaluate(model, policy)
    mean, sd = float(s.cost), s.sd
    n = roundings(model, policy)
    rows = []
    rules = RULES[1:2] if c.target >= SLOW_TARGET else RULES
    for scale, share, fine in rules:
        budget.SCALE, budget.SHARE, budget.FINE_MODE = scale, share, fine
        unit = choose_unit(s, n)
        tic = time.perf_counter()
        split = cdf(model, policy, unit, "split", stop=STOP)
        t_split = time.perf_counter() - tic
        steps = len(split.start)
        tic = time.perf_counter()
        up = cdf(model, policy, unit, "up", steps=steps)
        down = cdf(model, policy, unit, "down", steps=steps)
        t_updown = time.perf_counter() - tic
        rad, t_rad = {}, {}
        for kind in ("mixed", "bennett", "hoeffding"):
            tic = time.perf_counter()
            rad[kind] = radii(model, policy, unit, kind)
            t_rad[kind] = time.perf_counter() - tic
        widths = {k: 0.0 for k in ("bracket", "mixed", "bennett", "hoeffding", "final")}
        exp_gap = 0.0
        for q in LEVELS:
            b = quantile(split, q)
            if b is None:
                continue
            widths["bracket"] = max(widths["bracket"], at_budget(down, b) - at_budget(up, b))
            for kind in ("mixed", "bennett", "hoeffding"):
                lo, hi = coupled_range(split, rad[kind], b)
                widths[kind] = max(widths[kind], hi - lo)
            _, lo, hi = answer({"split": split, "up": up, "down": down}, rad["mixed"], b)
            widths["final"] = max(widths["final"], hi - lo)
            exp_gap = max(exp_gap, abs(estimate(split, b) - (1 - math.exp(-b / mean))))
        rows.append(
            {
                "case": label(c),
                "target": c.target,
                "mean": mean,
                "sd": sd,
                "n": n,
                "rule": f"{scale} {share:.1%} 촘촘한 칸 {fine}",
                "unit": unit,
                "steps": steps,
                "t_split": t_split,
                "t_updown": t_updown,
                "t_rad": t_rad["mixed"],
                "solves": rad["mixed"].solves,
                "widths": widths,
                "exp_gap": exp_gap,
            }
        )
        print(
            f"  {label(c)} {scale} {share} {fine}: unit {unit:,} steps {steps:,} split {t_split:.1f}s", file=sys.stderr
        )
    return rows


def eok(x: float) -> str:
    return f"{x / EOK:,.1f}억"


def main() -> None:
    with ProcessPoolExecutor(max_workers=len(CASES)) as pool:
        results = list(pool.map(run_case, CASES))
    out = [
        "# 칸 규칙과 범위 방식 비교",
        "",
        "한 칸 = (평균 또는 표준편차) × 비율 ÷ √(기대 반올림 횟수 N), 맨 앞자리로 내림 (711만 → 700만).",
        "촘촘한 칸: fixed = 10만, level = 10만 × (레벨/130)³을 10만 단위로 내림.",
        "폭: 추정값의 5%, 10%, …, 95% 지점 예산에서 (위 − 아래)의 최댓값.",
        "최종 = 기존 위·아래 범위와 혼합 범위 중 좁은 쪽. 혼합 = 반올림마다 Bennett·Hoeffding 중 작은 쪽.",
        "지수분포 차이: 같은 평균의 지수분포 CDF와 추정값의 최대 차이.",
        "시간은 Python (DP: 추정 곡선 1번 / 위·아래 2번, 범위: 혼합 1번).",
        "",
        (
            "| 경우 | N | σ/평균 | 규칙 | 한 칸 | 칸 수 | DP 추정 | DP 위·아래 | 범위 계산 (풀이 수) "
            "| 기존 폭 | 혼합 폭 | Bennett 폭 | Hoeffding 폭 | 최종 폭 | 지수분포 차이 |"
        ),
        "|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for rows in results:
        for k, r in enumerate(rows):
            w = r["widths"]
            head = f"| {r['case']} | {r['n']:,.1f} | {r['sd'] / r['mean']:.2f} " if k == 0 else "| | | "
            out.append(
                head + f"| {r['rule']} | {r['unit']:,} | {r['steps']:,} | {r['t_split']:.2f}초 | {r['t_updown']:.2f}초 "
                f"| {r['t_rad']:.2f}초 ({r['solves']}) | {w['bracket']:.2%}p | {w['mixed']:.2%}p | {w['bennett']:.2%}p "
                f"| {w['hoeffding']:.2%}p | {w['final']:.2%}p | {r['exp_gap']:.2%}p |"
            )
    out.append("")
    for rule in sorted({r["rule"] for rows in results for r in rows}):
        sel = [r for rows in results for r in rows if r["rule"] == rule]
        over = [r["case"] for r in sel if r["widths"]["final"] > 0.01]
        out.append(f"- {rule}: 최종 폭 1%p 초과 {len(over)}/{len(sel)}건 {over or ''}")
    (HERE / "freedman.md").write_text("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()
