"""Draw `out/curve.csv` (written by the Rust `export`) as expected uses against the target.

Run with `uv run python -m plot.curve [csv] [png]`. Computes nothing beyond 1 / p.
"""

from __future__ import annotations

import csv
import math
import sys
from fractions import Fraction
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import FuncFormatter

from plot import mocha

DEFAULT_CSV = Path("out/curve.csv")
# Targets every source reaches in fewer uses than this are left off the x axis: the curve is
# flat there on a linear scale and nobody plans around so few uses.
MIN_USES_DRAWN = 100

Curves = dict[str, list[tuple[float, Fraction]]]


def read_curve(path: Path) -> tuple[dict[str, str], Curves]:
    """Settings from the `# key=value` lines, and per source name the (score, expected uses) points."""
    settings: dict[str, str] = {}
    rows: list[str] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            key, _, value = line.removeprefix("#").strip().partition("=")
            settings[key] = value
        elif line.strip():
            rows.append(line)
    curves: Curves = {}
    for row in csv.DictReader(rows):
        uses = Fraction(int(row["denominator"]), int(row["numerator"]))
        curves.setdefault(row["source_ko"], []).append((float(row["score"]), uses))
    return settings, curves


def merge_identical(curves: Curves) -> Curves:
    """Sources with the same points share one line, named after all of them."""
    merged: Curves = {}
    for name, points in curves.items():
        twin = next((other for other, seen in merged.items() if seen == points), None)
        if twin is None:
            merged[name] = points
        else:
            merged[f"{twin} / {name}"] = merged.pop(twin)
    return merged


def draw(settings: dict[str, str], curves: Curves, png: Path) -> None:
    mocha.apply()
    fig, ax = plt.subplots(figsize=(10, 6), dpi=150)
    target = float(settings.get("target", "0"))
    for name, points in curves.items():
        at_target = next((uses for score, uses in points if score >= target), None)
        label = (
            name
            if target <= 0 or at_target is None
            else f"{name}: {math.ceil(at_target):,}"
        )
        # P[score >= x] is constant between attainable scores, so the curve is a staircase.
        (line,) = ax.step(*zip(*points), where="pre", linewidth=1.8, label=label)
        if target > 0 and at_target is not None:
            ax.plot(target, at_target, "o", color=line.get_color(), markersize=5)
    if target > 0:
        ax.axvline(target, color=mocha.PALETTE["overlay0"], linestyle="--", linewidth=1)
    busy = [
        score
        for points in curves.values()
        for score, uses in points
        if uses >= MIN_USES_DRAWN
    ]
    if busy:
        ax.set_xlim(left=min([*busy, target] if target > 0 else busy) - 1)
    ax.set_xlabel("목표 환산치 (이상)")
    ax.set_ylabel("평균 사용 횟수")
    ax.set_ylim(bottom=0)
    ax.yaxis.set_major_formatter(FuncFormatter(lambda value, _: f"{value:,.0f}"))
    ax.set_title(settings.get("title", ""), fontsize=11)
    legend_title = (
        f"목표 {settings['target']} 이상의 평균 사용 횟수" if target > 0 else None
    )
    ax.legend(loc="upper left", title=legend_title)
    fig.tight_layout()
    png.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(png)


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_CSV
    png = Path(sys.argv[2]) if len(sys.argv) > 2 else source.with_suffix(".png")
    settings, curves = read_curve(source)
    draw(settings, merge_identical(curves), png)
    print(png)


if __name__ == "__main__":
    main()
