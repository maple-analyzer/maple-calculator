"""Measure the coupled range with refinement over many cases, and time it.

Run with `uv run python -m verify.freedman_run` from `crates/starforce`. Cases run in
parallel processes; writes `verify/freedman.md`. The 30-star cases are left to the Rust port
(about two minutes each here).

For each case: `BUDGETS` random budgets between the 5% and 95% points of the estimate (the
same seed for every case), with the range width on the first curve and after `success`'s
refinement, how many halvings each took and why it stopped; then the quantile table's rows
after `quantiles`'s refinement.
"""

from __future__ import annotations

import sys
import time
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

from verify.budget import cdf, choose_unit, quantile, roundings
from verify.expect import evaluate, optimal
from verify.freedman import WIDTH, coupled_range, quantiles, radii, success
from verify.game import Case, build, load
from verify.run import ALL_EVENTS, EOK, QUANTILES

HERE = Path(__file__).resolve().parent
BUDGETS = 400
SEED = 0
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
    return f"{c.start}{'(파괴)' if c.destroyed else ''}→{c.target}{extra}"


def widths(ranges: list[tuple[float, float]]) -> str:
    w = np.array([hi - lo for lo, hi in ranges])
    return f"{w.max():.2%}p | {w.mean():.2%}p | {(w > WIDTH).mean():.1%}"


def run_case(c: Case) -> str:
    model = build(load(), c)
    policy = optimal(model)
    s, _ = evaluate(model, policy)
    unit = choose_unit(s, roundings(model, policy))
    tic = time.perf_counter()
    first = cdf(model, policy, unit, "split")
    rad = radii(model, policy, unit)
    t_first = time.perf_counter() - tic
    lo, hi = quantile(first, 0.05), quantile(first, 0.95)
    budgets = np.random.default_rng(SEED).integers(lo, hi, BUDGETS, endpoint=True).tolist()
    tic = time.perf_counter()
    res = success(model, policy, first, rad, budgets)
    t_refine = time.perf_counter() - tic
    tic = time.perf_counter()
    rows = quantiles(model, policy, first, rad, list(QUANTILES))
    t_rows = time.perf_counter() - tic
    halvings = Counter(r.halvings for r in res)
    capped = sum(r.stop != "narrow" for r in res)
    row_text = " ".join(f"{r.halvings}" if r.stop == "narrow" else f"{r.halvings}{r.stop[0]}" for r in rows)
    print(f"  {c.level} {label(c)}: {len(first.start):,} cells, {t_first + t_refine + t_rows:.1f}s", file=sys.stderr)
    return (
        f"| {label(c)} | {unit:,} | {len(first.start):,} | {t_first:.2f}초 "
        f"| {widths([coupled_range(first, rad, b) for b in budgets])} | {widths([(r.lo, r.hi) for r in res])} "
        f"| {' · '.join(f'{k}회 {n}' for k, n in sorted(halvings.items()))} | {capped} | {t_refine:.2f}초 "
        f"| {row_text} | {t_rows:.2f}초 |"
    )


def main() -> None:
    with ProcessPoolExecutor(max_workers=len(CASES)) as pool:
        rows = list(pool.map(run_case, CASES))
    out = [
        "# 결합 범위와 칸 반으로 줄이기",
        "",
        f"예산: 추정값의 5%–95% 지점 사이에서 무작위 {BUDGETS}개 (모든 경우 같은 시드).",
        "폭 = 최대 | 평균 | 1%p 초과 비율. 처음 = 첫 곡선만, 이후 = 칸을 반으로 줄여 다시 계산한 뒤.",
        "반으로: 줄인 횟수별 예산 수. 상한: 1%p 전에 칸 수 상한(첫 곡선의 칸 수)에서 멈춘 예산 수.",
        "분위표: 10%·25%·50%·75%·90%·99% 행이 줄인 횟수 (뒤에 c = 칸 수 상한, b = 위 경계 없음).",
        "시간은 Python.",
        "",
    ]
    for level in sorted({c.level for c in CASES}):
        out += [
            f"## {level}제",
            "",
            (
                "| 경우 | 한 칸 | 칸 수 | 첫 곡선 | 처음 최대 | 평균 | 초과 | 이후 최대 | 평균 | 초과 "
                "| 반으로 | 상한 | 다시 계산 | 분위표 | 분위표 시간 |"
            ),
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|---:|",
        ]
        out += [r for c, r in zip(CASES, rows, strict=True) if c.level == level]
        out.append("")
    (HERE / "freedman.md").write_text("\n".join(out))
    print("\n".join(out))


if __name__ == "__main__":
    main()
