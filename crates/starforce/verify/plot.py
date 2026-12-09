"""Draw the cost CDF of the expected-cost policy (lower bound, upper bound, estimate).

Run with `uv run python -m verify.plot` from `crates/starforce`. Writes `verify/plots/*.png`.
"""

from __future__ import annotations

from pathlib import Path

import matplotlib as mpl

mpl.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import FuncFormatter, PercentFormatter

from verify.budget import cdf, choose_unit, roundings
from verify.expect import evaluate, optimal
from verify.game import Case, build, load

OUT = Path(__file__).resolve().parent / "plots"
FONT = "Noto Sans CJK KR"
EOK = 100_000_000
ALL_EVENTS = {
    "sunday": True,
    "discount": True,
    "mvp": "diamond",
    "pc_room": True,
    "plus_one": True,
    "sure_success": True,
    "recovery_discount": True,
}
CASES = {
    "200_12_22": ("200제 12→22성, 노작 3억", Case(200, 12, 22, 3 * EOK)),
    "200_21d_22": ("200제 21성 파괴 상태 → 22성, 노작 3억", Case(200, 21, 22, 3 * EOK, destroyed=True)),
    "150_0_22_events": ("150제 0→22성, 이벤트 전부, 노작 1억", Case(150, 0, 22, 1 * EOK, **ALL_EVENTS)),
    "200_12_23": ("200제 12→23성, 노작 3억", Case(200, 12, 23, 3 * EOK)),
}
CURVES = (("down", "위 경계", "#e06c75"), ("split", "추정", "#2e7d32"), ("up", "아래 경계", "#4c78c8"))


def draw(name: str, title: str, case: Case) -> Path:
    model = build(load(), case)
    policy = optimal(model)
    summary, _ = evaluate(model, policy)
    unit = choose_unit(summary, roundings(model, policy), len(model.states))
    up = cdf(model, policy, unit, "up")
    curves = {"up": up}
    for r in ("down", "split"):
        curves[r] = cdf(model, policy, unit, r, steps=len(up.start))

    fig, ax = plt.subplots(figsize=(8, 4.5), dpi=120)
    for key, label, color in CURVES:
        f = curves[key].start
        x = [(b + 1) * unit for b in range(len(f))]  # F(b) holds on [b, b + 1) units
        ax.step(x, f, where="pre", label=label, color=color, linewidth=1.2)
    mean = float(summary.cost)
    ax.axvline(mean, color="gray", linestyle="--", linewidth=0.8)
    ax.text(mean, 0.02, f" 기대값 {mean / EOK:,.1f}억", color="gray", fontsize=9)
    ax.set_xscale("log")
    ax.set_xlim(left=max(unit, 0.02 * mean))
    ax.set_ylim(0, 1)
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v / EOK:,.0f}억" if v >= EOK else f"{v / EOK:.1f}억"))
    ax.yaxis.set_major_formatter(PercentFormatter(1.0))
    ax.set_xlabel(f"예산 (1칸 = {unit / 10_000:,.0f}만 메소)")
    ax.set_ylabel("예산 안에 성공할 확률")
    ax.set_title(title)
    ax.grid(True, which="both", alpha=0.3)
    ax.legend(loc="lower right")
    fig.tight_layout()
    path = OUT / f"cdf_{name}.png"
    fig.savefig(path)
    plt.close(fig)
    return path


def main() -> None:
    plt.rcParams["font.family"] = FONT
    OUT.mkdir(exist_ok=True)
    for name, (title, case) in CASES.items():
        print(draw(name, title, case))


if __name__ == "__main__":
    main()
