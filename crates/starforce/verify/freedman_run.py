"""Compare the up/down bracket with the coupled (Bennett, Hoeffding) ranges, and time them.

Run with `uv run python -m verify.freedman_run [max_target]` from `crates/starforce`.
Writes `verify/freedman.md` (or `freedman_<max_target>.md` with a cap), one case at a time.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

from verify import budget
from verify.budget import STOP, at_budget, choose_unit, roundings
from verify.expect import evaluate, optimal
from verify.freedman import answer, coupled_range, radii
from verify.game import Case, build, load
from verify.run import ALL_EVENTS, EOK, curves

HERE = Path(__file__).resolve().parent
SHARES = (0.005, 0.002)
POINTS = (0.5, 1.0, 2.0)  # budgets as multiples of the mean
CHECK_SPLIT = 10  # the cross-check bracket uses a unit this many times finer
CHECK_MAX_STEPS = 400_000  # ... when it fits
CASES = [
    Case(200, 12, 22, 3 * EOK),
    Case(200, 12, 23, 3 * EOK),
    Case(200, 21, 22, 3 * EOK, destroyed=True),
    Case(150, 0, 22, 1 * EOK, **ALL_EVENTS),
    Case(250, 0, 15, 5 * EOK, plus_one=True),
    Case(250, 12, 17, 5 * EOK),
    Case(140, 12, 22, 1 * EOK),
    Case(200, 12, 25, 3 * EOK),
    Case(200, 12, 27, 3 * EOK),
    Case(200, 12, 30, 3 * EOK),
]


def eok(x: float) -> str:
    return f"{x / EOK:,.2f}억"


def label(c: Case) -> str:
    events = " 이벤트 전부" if c.discount else (" 1+1" if c.plus_one else "")
    return f"{c.level}제 {c.start}{'(파괴)' if c.destroyed else ''}→{c.target}{events}"


def run_case(c: Case, out: list[str]) -> None:
    model = build(load(), c)
    policy = optimal(model)
    s, _ = evaluate(model, policy)
    mean, sd = float(s.cost), s.sd
    n = roundings(model, policy)
    out += [f"### {label(c)}", "", f"평균 {eok(mean)}, 표준편차 {eok(sd)}, 기대 반올림 {n:,.1f}회", ""]
    out += [
        "| 비율 | 한 칸 | 칸 수 | DP 3번 | 범위 계산 | a(1e-6)/σ B·H | 예산 | 추정 | 기존 폭 | Bennett 폭 | Hoeffding 폭 | 최종 범위 |",
        "|---|---:|---:|---:|---:|---|---|---:|---:|---:|---:|---|",
    ]
    for share in SHARES:
        budget.SHARE = share
        unit = choose_unit(s, n)
        tic = time.perf_counter()
        cv = curves(model, policy, unit, STOP)
        t_dp = time.perf_counter() - tic
        tic = time.perf_counter()
        rad = radii(model, policy, unit)
        t_rad = time.perf_counter() - tic
        a = f"{rad.bennett[1e-6] / sd:.4f}·{rad.hoeffding[1e-6] / sd:.4f}"
        for k, f in enumerate(POINTS):
            b = int(mean * f)
            lo_d, hi_d = at_budget(cv["up"], b), at_budget(cv["down"], b)
            lo_b, hi_b = coupled_range(cv["split"], rad.bennett, rad.tail, b)
            lo_h, hi_h = coupled_range(cv["split"], rad.hoeffding, rad.tail, b)
            est, lo, hi = answer(cv, rad, b)
            head = (
                f"| {share:.1%} | {unit:,} | {len(cv['up'].start):,} | {t_dp:.2f}초 | {t_rad:.2f}초 | {a} "
                if k == 0
                else "| | | | | | "
            )
            out.append(
                head + f"| {f}×평균 | {est:.2%} | {hi_d - lo_d:.2%}p | {hi_b - lo_b:.2%}p | {hi_h - lo_h:.2%}p "
                f"| {lo:.2%}–{hi:.2%} ({hi - lo:.2%}p) |"
            )
        print(f"  {label(c)} share {share}: unit {unit:,}, dp {t_dp:.1f}s, radii {t_rad:.1f}s", file=sys.stderr)
    out.append("")
    # cross-check: the truth lies in a finer up/down bracket, so the final range must meet it
    budget.SHARE = SHARES[0]
    unit = choose_unit(s, n)
    fine = max(unit // CHECK_SPLIT, 1)
    if (mean + 10 * sd) / fine <= CHECK_MAX_STEPS:
        cv = curves(model, policy, unit, STOP)
        rad = radii(model, policy, unit)
        fc = curves(model, policy, fine, STOP)
        lines = []
        for f in POINTS:
            b = int(mean * f)
            _, lo, hi = answer(cv, rad, b)
            flo, fhi = at_budget(fc["up"], b), at_budget(fc["down"], b)
            ok = lo <= fhi + 1e-12 and flo <= hi + 1e-12
            lines.append(f"{f}×: {lo:.2%}–{hi:.2%} vs {flo:.2%}–{fhi:.2%} {'겹침' if ok else '안 겹침!'}")
        out += [f"검사 (한 칸 {fine:,}의 기존 범위와 겹치는지): " + "; ".join(lines), ""]


def main() -> None:
    cap = int(sys.argv[1]) if len(sys.argv) > 1 else None
    path = HERE / (f"freedman_{cap}.md" if cap else "freedman.md")
    out = [
        "# 칸 선택과 결합 범위 비교",
        "",
        "한 칸 = 평균 × 비율 ÷ √(기대 반올림 횟수), 1·2·5 단위로 내림. 폭은 그 예산에서 위 − 아래 확률.",
        "a(1e-6)/σ: δ = 10⁻⁶일 때 반올림 오차 한계 ÷ 표준편차 (B = Bennett, H = Hoeffding).",
        "",
    ]
    for c in CASES:
        if cap is not None and c.target > cap:
            continue
        run_case(c, out)
        path.write_text("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()
