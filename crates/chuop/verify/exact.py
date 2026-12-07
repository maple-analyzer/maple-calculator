"""Brute force: every set of options with every tier assignment, no junk grouping.

Integers throughout, so the result must equal the Rust numerators exactly.
"""

from __future__ import annotations

from itertools import combinations
from math import comb

import numpy as np

from verify.game import PERCENT, Case, Source


def score_mass(case: Case, source: Source) -> tuple[dict[int, int], int]:
    """Weight per score over the outcomes that satisfy the required options, and the denominator."""
    tiers = np.array(source.tiers, dtype=np.int64)
    percents = np.array(source.percents, dtype=np.int64)
    n_options, n_slots = len(case.per_tier_score), case.n_slots
    required = {index for index, tier in enumerate(case.min_tier) if tier is not None}
    mass: dict[int, int] = {}
    for chosen in combinations(range(n_options), n_slots):
        if not required <= set(chosen):
            continue
        # One axis per chosen option; broadcasting spans every tier assignment at once.
        score = np.zeros((1,) * n_slots, dtype=np.int64)
        weight = np.ones((1,) * n_slots, dtype=np.int64)
        for axis, option in enumerate(chosen):
            shape = [1] * n_slots
            shape[axis] = len(tiers)
            accepted = tiers >= (case.min_tier[option] or 0)
            score = score + (case.per_tier_score[option] * tiers).reshape(shape)
            weight = weight * (percents * accepted).reshape(shape)
        values, inverse = np.unique(score.ravel(), return_inverse=True)
        sums = np.zeros(len(values), dtype=np.int64)
        np.add.at(sums, inverse, weight.ravel())
        for value, total in zip(values.tolist(), sums.tolist()):
            if total:
                mass[value] = mass.get(value, 0) + total
    return mass, comb(n_options, n_slots) * PERCENT**n_slots


def numerator_at_least(mass: dict[int, int], score: int) -> int:
    return sum(weight for value, weight in mass.items() if value >= score)
