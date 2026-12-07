"""Simulation: draw the options and tiers the way the game does and count the successes."""

from __future__ import annotations

import numpy as np

from verify.game import PERCENT, Case, Source

BATCH = 1_000_000


def simulate(case: Case, source: Source, n_uses: int, seed: int) -> tuple[float, float]:
    """Estimated P[goal] and its standard error from `n_uses` simulated uses."""
    rng = np.random.default_rng(seed)
    per_tier_score = np.array(case.per_tier_score, dtype=np.int64)
    tiers = np.array(source.tiers, dtype=np.int64)
    chances = np.array(source.percents) / PERCENT
    required = [
        (index, tier) for index, tier in enumerate(case.min_tier) if tier is not None
    ]
    hits = 0
    for start in range(0, n_uses, BATCH):
        n = min(BATCH, n_uses - start)
        # The smallest of independent uniforms pick distinct options uniformly.
        options = np.argsort(rng.random((n, len(per_tier_score))), axis=1)[
            :, : case.n_slots
        ]
        rolled = rng.choice(tiers, size=(n, case.n_slots), p=chances)
        ok = (per_tier_score[options] * rolled).sum(axis=1) >= case.target
        for index, min_tier in required:
            ok &= ((options == index) & (rolled >= min_tier)).any(axis=1)
        hits += int(ok.sum())
    p = hits / n_uses
    return p, (p * (1 - p) / n_uses) ** 0.5
