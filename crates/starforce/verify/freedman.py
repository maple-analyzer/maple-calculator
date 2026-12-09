"""A guaranteed range around the "split" estimate, from a martingale bound on the rounding error.

Put the true total X and the split-rounded lattice total S on one probability space: each
time the chain rounds a cost, a coin sends it up or down with the chance that keeps its mean.
Then `D = S - X` is a sum of increments, each zero-mean given the past and at most
`R = unit` in size. For any `a >= 0`, always:

    P(X <= B) >= P(S <= B - a) - P(D < -a)
    P(X <= B) <= P(S <= B + a) + P(D > a)

`P(S <= .)` is the split curve. The tails of `D` come from a Chernoff bound. For `λ > 0`, one
increment `d` with variance `v` (given the past) has

    Bennett:   E[exp(λ d)] <= exp(ψ(λ) v),       ψ(λ) = (exp(λ R) - 1 - λ R) / R²
    Hoeffding: E[exp(λ d)] <= exp(λ² r² / 8),    r = the range of d

so by the tower property `E[exp(λ D)] <= Φ(λ) = E[exp(sum over the path of the edge
exponents)]`, which solves a linear system over the chain (the number of roundings being
random is part of that expectation). Hence, for every δ, `P(D > a(δ)) <= δ` with

    a(δ) = min over λ of (ln(1/δ) + ln Φ(λ)) / λ,

and the same for `-D`. Freedman's inequality is a corollary of the Bennett form (it caps the
summed variance instead of averaging over it). Each δ gives a valid range, so the best over a
few δ is valid too.

Per edge: a hard-star edge rounds one cost, `q + f` units, so `v = f (1 - f) unit²`,
`r = unit` (both 0 when `f = 0`). An easy path rounds each star's spend to the fine lattice
(`v <= fine² / 4`, `r = fine`) and the path total to the unit (`v <= unit² / 4`, `r = unit`).
The easy paths list attempts until `TAIL` chance is left; the coupling can fail there, which
adds `TAIL` per star of every path taken to δ.
"""

from __future__ import annotations

import math
from dataclasses import dataclass

import numpy as np

from verify.budget import TAIL, Chain, Curve, at_budget, compile_chain, easy, easy_path, estimate, fine_step
from verify.expect import Policy, edges, exit_for
from verify.game import Model

DELTAS = tuple(10.0**-k for k in range(2, 13))  # the δ tried for each range
LAMBDAS = np.logspace(-10, 1, 441)  # λ * unit tried before refining
REFINE = 60  # golden-section steps around the best λ


@dataclass(frozen=True)
class Exponents:
    """Per chain edge, aligned with `chain.edges`: Bennett variance sum, Hoeffding r² sum,
    and stars listed with a `TAIL` cut. `start` holds the same for a destroyed start's exit."""

    bennett: list[list[float]]
    hoeffding: list[list[float]]
    tails: list[list[float]]
    start: tuple[float, float]


def _rounding(meso: int, unit: int) -> tuple[float, float]:
    f = (meso % unit) / unit
    return f * (1 - f) * unit**2, (unit**2 if f else 0.0)


def exponents(model: Model, policy: Policy, chain: Chain) -> Exponents:
    unit, fine = chain.unit, fine_step(chain.unit)
    bennett, hoeffding, tails = [], [], []
    for s in chain.states:
        if easy(model, policy, s):
            path, _ = easy_path(model, policy, s)
            k = len(path)
            bennett.append([unit**2 / 4 + k * fine**2 / 4])
            hoeffding.append([unit**2 + k * fine**2])
            tails.append([float(sum(a.success < 1 for a in path))])
        else:
            pairs = [_rounding(model.total(e.meso, e.spare_items), unit) for e in edges(model, s, policy)]
            bennett.append([b for b, _ in pairs])
            hoeffding.append([h for _, h in pairs])
            tails.append([0.0] * len(pairs))
    start = (0.0, 0.0)
    if model.case.destroyed:
        x = exit_for(model, model.case.start, policy)
        start = _rounding(model.total(x.meso, x.spare_items), unit)
    return Exponents(bennett, hoeffding, tails, start)


def _expect_exp(chain: Chain, weights: list[list[float]], scale: float, start: float) -> float:
    """`E[exp(scale * sum of the weights of the edges taken)]` from the start, or inf when the
    sum is too heavy-tailed for this scale (the system has no positive solution)."""
    index = {s: i for i, s in enumerate(chain.states)}
    n = len(index)
    m, b = np.zeros((n, n)), np.zeros(n)
    with np.errstate(over="ignore"):
        for i, out in enumerate(chain.edges):
            for (p, to, _), w in zip(out, weights[i], strict=True):
                g = p * math.exp(min(scale * w, 700.0))
                if to == chain.target:
                    b[i] += g
                else:
                    m[i, index[to]] += g
    if not np.isfinite(m).all() or (n and np.abs(np.linalg.eigvals(m)).max() >= 1 - 1e-12):
        return math.inf
    phi = np.linalg.solve(np.eye(n) - m, b) if n else b
    to = chain.start[1]
    value = 1.0 if to == chain.target else float(phi[index[to]])
    return value * math.exp(scale * start) if value > 0 else math.inf


def _log_phi(chain: Chain, ex: Exponents, kind: str, lam: float) -> float:
    unit = chain.unit
    if kind == "bennett":
        x = lam * unit
        scale = (math.expm1(x) - x) / unit**2
        value = _expect_exp(chain, ex.bennett, scale, ex.start[0])
    else:
        value = _expect_exp(chain, ex.hoeffding, lam**2 / 8, ex.start[1])
    return math.log(value) if value < math.inf else math.inf


def radius(chain: Chain, ex: Exponents, kind: str, delta: float) -> float:
    """`a(δ)`: the least `(ln(1/δ) + ln Φ(λ)) / λ` over λ, in meso."""

    def a(lam: float) -> float:
        return (math.log(1 / delta) + _log_phi(chain, ex, kind, lam)) / lam

    lams = LAMBDAS / chain.unit
    values = [a(lam) for lam in lams]
    best = int(np.argmin(values))
    if not math.isfinite(values[best]):
        return math.inf
    lo, hi = lams[max(best - 1, 0)], lams[min(best + 1, len(lams) - 1)]
    ratio = (math.sqrt(5) - 1) / 2
    for _ in range(REFINE):  # golden section on [lo, hi]
        x1, x2 = hi - ratio * (hi - lo), lo + ratio * (hi - lo)
        if a(x1) <= a(x2):
            hi = x2
        else:
            lo = x1
    return min(values[best], a((lo + hi) / 2))


def tail_delta(chain: Chain, ex: Exponents) -> float:
    """`TAIL` times the expected number of geometric stars listed along the paths taken."""
    index = {s: i for i, s in enumerate(chain.states)}
    n = len(index)
    m, r = np.eye(n), np.zeros(n)
    for i, out in enumerate(chain.edges):
        for (p, to, _), t in zip(out, ex.tails[i], strict=True):
            r[i] += p * t
            if to != chain.target:
                m[i, index[to]] -= p
    v = np.linalg.solve(m, r) if n else r
    to = chain.start[1]
    return TAIL * (0.0 if to == chain.target else float(v[index[to]]))


@dataclass(frozen=True)
class Radii:
    """`a(δ)` for each δ in `DELTAS`, per method, and the extra δ of the `TAIL` cut."""

    bennett: dict[float, float]
    hoeffding: dict[float, float]
    tail: float


def radii(model: Model, policy: Policy, unit: int) -> Radii:
    chain = compile_chain(model, policy, unit, "split")
    ex = exponents(model, policy, chain)
    return Radii(
        {d: radius(chain, ex, "bennett", d) for d in DELTAS},
        {d: radius(chain, ex, "hoeffding", d) for d in DELTAS},
        tail_delta(chain, ex),
    )


def _f(curve: Curve, x: float, beyond: float) -> float:
    if x < 0:
        return 0.0
    b = math.floor(x / curve.unit)
    return curve.start[b] if b < len(curve.start) else beyond


def coupled_range(split: Curve, r: dict[float, float], tail: float, budget: int) -> tuple[float, float]:
    """The best range over δ: `[F(B - a) - δ, F(B + a) + δ]` on the split curve. Past the
    lattice, `F` is at least its last value and at most 1."""
    lo = max(_f(split, budget - a, split.start[-1]) - d - tail for d, a in r.items())
    hi = min(_f(split, budget + a, 1.0) + d + tail for d, a in r.items())
    return max(lo, 0.0), min(hi, 1.0)


def answer(curves: dict[str, Curve], rad: Radii, budget: int) -> tuple[float, float, float]:
    """(estimate, lower, upper): the narrowest of the up/down bracket and both coupled ranges."""
    lo, hi = at_budget(curves["up"], budget), at_budget(curves["down"], budget)
    for r in (rad.bennett, rad.hoeffding):
        a, c = coupled_range(curves["split"], r, rad.tail, budget)
        lo, hi = max(lo, a), min(hi, c)
    return min(max(estimate(curves["split"], budget), lo), hi), lo, hi
