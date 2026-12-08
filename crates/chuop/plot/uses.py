"""Draw how many uses the entered target takes: the chance of being done within n uses.

Reads the same `out/curve.csv` as `plot.curve`; run with `uv run python -m plot.uses [csv] [png]`.
The count of uses until the first success is geometric in p = P[goal], so p is all it needs
(docs/tui.md § Uses for the entered target).
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.ticker import FuncFormatter, PercentFormatter

from plot import mocha
from plot.curve import DEFAULT_CSV, read_curve, uses_at

# Chances of being done that get a guide line and a number in the legend.
MARKS = (0.5, 0.9, 0.99)


def uses_for(chance: float, p: float) -> int:
    """Smallest n with 1 - (1 - p)^n >= chance."""
    if p >= 1:
        return 1
    return max(1, math.ceil(math.log(1 - chance) / math.log(1 - p)))


def draw(settings: dict[str, str], successes: dict[str, float], png: Path) -> None:
    """`successes`: per source name, the chance that one use reaches the target."""
    mocha.apply()
    fig, ax = plt.subplots(figsize=(10, 6), dpi=150)
    # Stop where even the slowest source has less than the cutoff's chance left of not being done.
    tail = 1 / float(settings["max_expected_uses"])
    last = max(uses_for(1 - tail, p) for p in successes.values())
    uses = np.arange(0, last + 1)
    for name, p in successes.items():
        marks = " · ".join(f"{chance:.0%} {uses_for(chance, p):,}" for chance in MARKS)
        done = 1 - (1 - p) ** uses
        # Uses are whole, so the chance only changes at whole numbers: a staircase.
        (line,) = ax.step(uses, done, where="post", linewidth=1.8, label=f"{name}: {marks}")
        for chance in MARKS:
            ax.plot(uses_for(chance, p), chance, "o", color=line.get_color(), markersize=5)
    for chance in MARKS:
        ax.axhline(chance, color=mocha.PALETTE["overlay0"], linestyle=":", linewidth=1)
    ax.set_xlim(0, last)
    ax.set_ylim(0, 1.02)
    ax.set_xlabel("사용 횟수")
    ax.set_ylabel("그 안에 목표를 달성할 확률")
    ax.xaxis.set_major_formatter(FuncFormatter(lambda value, _: f"{value:,.0f}"))
    ax.yaxis.set_major_formatter(PercentFormatter(xmax=1))
    ax.set_yticks([0, 0.25, *MARKS])  # 100% would sit on top of 99%
    target = settings.get("target", "0")
    goal = f" | 목표 환산치 {target} 이상" if float(target) > 0 else ""
    ax.set_title(f"{settings.get('title', '')}{goal}", fontsize=11)
    ax.legend(loc="lower right", title="이 확률로 달성하는 데 필요한 횟수")
    fig.tight_layout()
    png.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(png)


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_CSV
    png = Path(sys.argv[2]) if len(sys.argv) > 2 else source.with_name("uses.png")
    settings, curves = read_curve(source)
    target = float(settings.get("target", "0"))
    expected = {name: uses_at(points, target) for name, points in curves.items()}
    successes = {name: float(1 / uses) for name, uses in expected.items() if uses is not None}
    if not successes:
        sys.exit("이 목표는 어떤 종류로도 잘라내는 기준 안에 들지 않아서 그릴 게 없어요.")
    draw(settings, successes, png)
    print(png)


if __name__ == "__main__":
    main()
