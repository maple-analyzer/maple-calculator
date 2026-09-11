"""Recover exact integer weights behind the rounded probability disclosure.

Every cell in `data/option_probability.csv` is published as a percentage rounded to four
decimals, so a grade column sums to 1 only to within ~6e-6. The underlying numbers are
almost certainly integer weights over a per-column total, and that total is recoverable:
for each grade column we search for the smallest `N` such that every published cell admits
an integer `n` with `|n/N - p| <= 5e-7` (the rounding half-width) *and* the `n` sum to `N`.

Writes `data/option_weight.csv`. Run with `just weights`; `check.py` re-verifies the result
on every run, so regenerating is only needed when the disclosure itself changes.
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
ID_COLUMNS = ("option_key", "option_ko")

HALF_WIDTH = 5e-7  # published to 4 decimals of percent => +-0.00005pp
MAX_DENOMINATOR = 4_000_000


def smallest_denominator(p: np.ndarray, limit: int = MAX_DENOMINATOR, chunk: int = 20_000) -> int:
    """Smallest `N` with integer numerators inside the rounding window summing to `N`."""
    for start in range(1, limit + 1, chunk):
        n = np.arange(start, min(start + chunk, limit + 1), dtype=np.int64)
        scaled = n[:, None] * p[None, :]
        num = np.rint(scaled)
        inside = np.abs(num - scaled) <= n[:, None] * HALF_WIDTH + 1e-9
        ok = inside.all(axis=1) & (num.sum(axis=1) == n)
        if ok.any():
            return int(n[ok][0])
    raise ValueError(f"no denominator <= {limit:,} reproduces the column")


def main() -> None:
    options = pd.read_csv(DATA / "option_probability.csv")
    grades = [c for c in options.columns if c not in ID_COLUMNS]

    weights = pd.DataFrame({"option_key": options["option_key"]})
    for grade in grades:
        column = options[grade].dropna()
        p = column.to_numpy(dtype=float) / 100.0
        total = smallest_denominator(p)
        numerators = np.rint(total * p).astype(np.int64)
        print(
            f"{grade:<10} N = {total:>5}  options = {len(p):>2}  "
            f"gcd = {math.gcd(*numerators.tolist())}  sum = {numerators.sum()}"
        )
        weights[grade] = pd.Series(numerators, index=column.index).astype("Int64")

    out = DATA / "option_weight.csv"
    weights.to_csv(out, index=False)
    print(f"wrote {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
