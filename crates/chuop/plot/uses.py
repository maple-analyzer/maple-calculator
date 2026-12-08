"""Draw how many uses the entered target takes: the chance of being done within n uses.

Reads the same `out/curve.csv` as `plot.curve`; run with `uv run python -m plot.uses [csv] [png]`.
The count of uses until the first success is geometric in p = P[goal], so p is all it needs
(docs/tui.md § Uses for the entered target).
"""

from __future__ import annotations

import csv
import math
import sys
from dataclasses import dataclass
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.ticker import FuncFormatter

from plot import mocha
from plot.curve import DEFAULT_CSV

# Chances of being done that get a guide line, and the uses they take written on each curve.
MARKS = (0.9, 0.99)
# The x axis ends where this source reaches the last mark: 검은 환생의 불꽃 is the flame players
# plan around (user decision 2026-12-08).
REFERENCE_SOURCE = "black"
# A tick closer than this to another one (in chance) would overlap it and is left out.
MIN_TICK_GAP = 0.035


@dataclass(frozen=True)
class Series:
    name: str
    key: str
    success: float  # chance that one use reaches the target
    expected_uses: int
    colour: str | None


def uses_for(chance: float, p: float) -> int:
    """Smallest n with 1 - (1 - p)^n >= chance."""
    if p >= 1:
        return 1
    return max(1, math.ceil(math.log(1 - chance) / math.log(1 - p)))


def draw(settings: dict[str, str], series: list[Series], png: Path) -> None:
    mocha.apply()
    fig, ax = plt.subplots(figsize=(10, 6), dpi=150)
    reference = next((one for one in series if one.key == REFERENCE_SOURCE), None)
    slowest = min(series, key=lambda one: one.success)
    last = uses_for(MARKS[-1], (reference or slowest).success)
    uses = np.arange(0, last + 1)
    ticks: dict[float, str | None] = dict.fromkeys([0, 0.25, 0.5, *MARKS])  # chance -> label colour
    for one in series:
        done = 1 - (1 - one.success) ** uses
        # Uses are whole, so the chance only changes at whole numbers: a staircase.
        label = f"{one.name}: {one.expected_uses:,}"
        (line,) = ax.step(uses, done, where="post", linewidth=1.8, label=label, color=one.colour)
        colour = line.get_color()
        for chance in MARKS:
            needed = uses_for(chance, one.success)
            if needed <= last:
                ax.plot(needed, chance, "o", color=colour, markersize=5)
                # Beside the dot; on the left of it when the right edge is too near for the text.
                side = -1 if needed > 0.93 * last else 1
                ax.annotate(
                    f"{needed:,}",
                    (needed, chance),
                    xytext=(6 * side, -13),
                    textcoords="offset points",
                    ha="right" if side < 0 else "left",
                    color=colour,
                )
        if uses_for(MARKS[-1], one.success) > last:
            # It never gets to the last mark on this axis: mark how far it does get.
            reached = float(done[-1])
            ax.plot(last, reached, "o", color=colour, markersize=5)
            ax.axhline(reached, color=colour, linestyle=":", linewidth=1, alpha=0.6)
            if all(abs(reached - tick) >= MIN_TICK_GAP for tick in ticks):
                ticks[reached] = colour
    for chance in MARKS:
        ax.axhline(chance, color=mocha.PALETTE["overlay0"], linestyle=":", linewidth=1)
    ax.set_xlim(0, last * 1.02)  # room for the dots on the last use
    ax.set_ylim(0, 1.02)
    ax.set_xlabel("사용 횟수")
    ax.set_ylabel("그 안에 목표를 달성할 확률")
    ax.xaxis.set_major_formatter(FuncFormatter(lambda value, _: f"{value:,.0f}"))
    # 100% would sit on top of 99%. A whole percent is shown whole, the rest with one decimal.
    ax.set_yticks(list(ticks), [f"{tick:.1%}".replace(".0%", "%") for tick in ticks])
    for tick_label, colour in zip(ax.get_yticklabels(), ticks.values()):
        if colour:
            tick_label.set_color(colour)
    target = settings.get("target", "0")
    goal = f" | 목표 환산치 {target} 이상" if float(target) > 0 else ""
    ax.set_title(f"{settings.get('title', '')}{goal}", fontsize=11)
    ax.legend(loc="lower right", title="평균 사용 횟수")
    fig.tight_layout()
    png.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(png)


def read_series(path: Path) -> tuple[dict[str, str], list[Series]]:
    """The settings and, per exported curve that reaches the entered target, what is drawn."""
    settings: dict[str, str] = {}
    rows: list[str] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            key, _, value = line.removeprefix("#").strip().partition("=")
            settings[key] = value
        elif line.strip():
            rows.append(line)
    target = float(settings.get("target", "0"))
    series: dict[str, Series] = {}
    for row in csv.DictReader(rows):
        # Rows ascend by score: the first one at or above the target is the goal's own.
        if row["source_key"] not in series and float(row["score"]) >= target:
            numerator, denominator = int(row["numerator"]), int(row["denominator"])
            series[row["source_key"]] = Series(
                name=row["source_ko"],
                key=row["source_key"],
                success=numerator / denominator,
                expected_uses=-(-denominator // numerator),
                colour=mocha.source_colour(row["source_key"]),
            )
    return settings, list(series.values())


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_CSV
    png = Path(sys.argv[2]) if len(sys.argv) > 2 else source.with_name("uses.png")
    settings, series = read_series(source)
    if not series:
        sys.exit("이 목표는 어떤 종류로도 잘라내는 기준 안에 들지 않아서 그릴 게 없어요.")
    draw(settings, series, png)
    print(png)


if __name__ == "__main__":
    main()
