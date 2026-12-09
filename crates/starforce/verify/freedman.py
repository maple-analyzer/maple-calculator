"""A guaranteed range around the "split" estimate, from a martingale bound on the rounding error.

Put the true total X and the split-rounded lattice total S on one probability space: each
time the chain rounds a cost, a coin sends it up or down with the chance that keeps its mean.
Then `D = S - X` is a sum of increments, each zero-mean given the path so far. For any
`a >= 0`, always:

    P(X <= B) >= P(S <= B - a) - P(D < -a)
    P(X <= B) <= P(S <= B + a) + P(D > a)

`P(S <= .)` is the split curve. The tails of `D` come from a Chernoff bound. For `λ > 0`, one
increment `d` with variance `v`, `|d| <= R` and range `r` has both

    Bennett:   E[exp(λ d)] <= exp(v ψ_R(λ)),     ψ_R(λ) = (exp(λ R) - 1 - λ R) / R²
    Hoeffding: E[exp(λ d)] <= exp(λ² r² / 8)

so it has their minimum ("mixed", the default). Which costs are rounded, and how, is fixed by
the edge taken before the coin is thrown, so by the tower property

    E[exp(λ D)] <= Φ(λ) = E[exp(sum over the edges taken of their exponents)],

which solves one linear system over the chain (`x = M x + b`, as for an expected cost): the
random number of roundings is part of that expectation. Markov's inequality then gives, for
every δ, `P(D > a(δ)) <= δ` with

    a(δ) = min over λ of (ln(1/δ) + ln Φ(λ)) / λ,

and the same for `-D`. Every λ gives a valid `a(δ)`; the search only makes it small. Each δ
gives a valid range, so the best over `DELTAS` is valid too. (Freedman's inequality comes from
the same exponential supermartingale but caps the summed variance instead of averaging over it.)

Per edge: a hard-star edge rounds one cost of `q + f` units: `v = f (1 - f) unit²`,
`R = max(f, 1 - f) unit`, `r = unit` (no increment when `f = 0`). An easy path rounds each
star's spend to the fine lattice (`v <= fine² / 4`, `R = r = fine`) and the path total to the
unit (`v <= unit² / 4`, `R = r = unit`). The easy paths list attempts until `TAIL` chance is
left; the coupling can fail there, which adds `TAIL` per such star of every path taken to δ.
A destroyed start's exit cost is fixed, so it only shifts the curve and is never rounded.

Refinement: `a(δ)` is about proportional to the unit, and the range is wide only where the
true CDF jumps by much within `a` of the budget (an exact cost reached with real chance, such
as a first-try success). An answer whose range is too wide is read again from a split curve
at half the unit, computed only as far as it needs, until it is narrow enough or that curve
would have more cells than the first one. Each level gives a valid range, so they are
intersected. The cells of all levels sum to under twice the last one's.
"""

from __future__ import annotations

import math
from collections.abc import Callable
from dataclasses import dataclass

import numpy as np

from verify.budget import TAIL, Curve, Graph, cdf, chain_graph, fine_step, quantile
from verify.expect import Policy
from verify.game import Model

DELTAS = tuple(10.0**-k for k in range(2, 11))  # the δ tried for each range
KINDS = ("mixed", "bennett", "hoeffding")
GRID = np.logspace(-5, 1.5, 27)  # λ * unit tried first ...
REFINE = 25  # ... then golden-section steps around the best of them
WIDTH = 0.01  # a success chance is refined until its range is at most this wide ...
GAP = 0.01  # ... a quantile budget until its range is at most this share of its upper end

# one increment: (variance bound, |d| bound R, range r)
Increment = tuple[float, float, float]


def _cost_increment(meso: int, unit: int) -> list[Increment]:
    f = (meso % unit) / unit
    return [(f * (1 - f) * unit**2, max(f, 1 - f) * unit, float(unit))] if f else []


@dataclass(frozen=True)
class Increments:
    """Per graph edge (aligned with `graph.edges`): its increments and its `TAIL`-cut stars."""

    graph: Graph
    unit: int
    edges: list[list[list[Increment]]]
    tails: list[list[int]]


def increments(model: Model, policy: Policy, unit: int) -> Increments:
    graph = chain_graph(model, policy)
    fine = fine_step(model.case.level, unit)
    edges, tails = [], []
    for out in graph.edges:
        row, cut = [], []
        for _, _, what in out:
            if isinstance(what, list):
                fine_part = [(fine**2 / 4, float(fine), float(fine))] * len(what)
                row.append([*fine_part, (unit**2 / 4, float(unit), float(unit))])
                cut.append(sum(a.success < 1 for a in what))
            else:
                row.append(_cost_increment(what, unit))
                cut.append(0)
        edges.append(row)
        tails.append(cut)
    return Increments(graph, unit, edges, tails)


def _exponent(incs: list[Increment], lam: float, kind: str) -> float:
    total = 0.0
    for v, big_r, r in incs:
        hoeffding = lam * lam * r * r / 8
        if kind == "hoeffding":
            total += hoeffding
            continue
        x = lam * big_r
        bennett = v * (math.expm1(x) - x) / (big_r * big_r) if x < 700 else math.inf
        total += bennett if kind == "bennett" else min(bennett, hoeffding)
    return total


def log_phi(inc: Increments, lam: float, kind: str) -> float:
    """`ln Φ(λ)`, or inf when the system has no positive solution (the exponents grow faster
    than the chance of going on shrinks). A positive `x = M x + b` with `M, b >= 0` exists
    only when the spectral radius of `M` is below 1 (Collatz–Wielandt), so positivity is the
    whole check."""
    g = inc.graph
    index = {s: i for i, s in enumerate(g.states)}
    n = len(index)
    m, b = np.zeros((n, n)), np.zeros(n)
    for i, out in enumerate(g.edges):
        for (p, to, _), incs in zip(out, inc.edges[i], strict=True):
            e = _exponent(incs, lam, kind)
            if e > 700:
                return math.inf
            w = p * math.exp(e)
            if to == g.target:
                b[i] += w
            else:
                m[i, index[to]] += w
    try:
        x = np.linalg.solve(np.eye(n) - m, b) if n else b
    except np.linalg.LinAlgError:
        return math.inf
    if n and not (np.isfinite(x).all() and (x > 0).all()):
        return math.inf
    to = g.start[1]
    value = 1.0 if to == g.target else float(x[index[to]])
    return math.log(value)


def radius(inc: Increments, kind: str, delta: float) -> tuple[float, int]:
    """`a(δ)` in meso and the number of linear solves it took."""
    solves = 0

    def a(lam: float) -> float:
        nonlocal solves
        solves += 1
        return (math.log(1 / delta) + log_phi(inc, lam, kind)) / lam

    lams = GRID / inc.unit
    values = [a(lam) for lam in lams]
    best = int(np.argmin(values))
    if not math.isfinite(values[best]):
        return math.inf, solves
    lo, hi = lams[max(best - 1, 0)], lams[min(best + 1, len(lams) - 1)]
    ratio = (math.sqrt(5) - 1) / 2
    x1, x2 = hi - ratio * (hi - lo), lo + ratio * (hi - lo)
    f1, f2 = a(x1), a(x2)
    for _ in range(REFINE):
        if f1 <= f2:
            hi, x2, f2 = x2, x1, f1
            x1 = hi - ratio * (hi - lo)
            f1 = a(x1)
        else:
            lo, x1, f1 = x1, x2, f2
            x2 = lo + ratio * (hi - lo)
            f2 = a(x2)
    return min(values[best], f1, f2), solves


def tail_delta(inc: Increments) -> float:
    """`TAIL` times the expected number of geometric stars listed along the paths taken."""
    g = inc.graph
    index = {s: i for i, s in enumerate(g.states)}
    n = len(index)
    m, r = np.eye(n), np.zeros(n)
    for i, out in enumerate(g.edges):
        for (p, to, _), t in zip(out, inc.tails[i], strict=True):
            r[i] += p * t
            if to != g.target:
                m[i, index[to]] -= p
    v = np.linalg.solve(m, r) if n else r
    to = g.start[1]
    return TAIL * (0.0 if to == g.target else float(v[index[to]]))


@dataclass(frozen=True)
class Radii:
    """`a(δ)` for each δ in `DELTAS`, the extra δ of the `TAIL` cut, and the solves taken."""

    a: dict[float, float]
    tail: float
    solves: int


def radii(model: Model, policy: Policy, unit: int, kind: str = "mixed") -> Radii:
    inc = increments(model, policy, unit)
    a, solves = {}, 0
    for d in DELTAS:
        a[d], k = radius(inc, kind, d)
        solves += k
    return Radii(a, tail_delta(inc), solves)


def _f(curve: Curve, x: float, beyond: float) -> float:
    if math.isinf(x):
        return beyond if x > 0 else 0.0
    if x < curve.offset:
        return 0.0
    b = math.floor((x - curve.offset) / curve.unit)
    return curve.start[b] if b < len(curve.start) else beyond


def coupled_range(split: Curve, rad: Radii, budget: int) -> tuple[float, float]:
    """The best range over δ: `[F(B - a) - δ, F(B + a) + δ]` on the split curve. Past the
    lattice, `F` is at least its last value and at most 1."""
    lo = max(_f(split, budget - a, split.start[-1]) - d - rad.tail for d, a in rad.a.items())
    hi = min(_f(split, budget + a, 1.0) + d + rad.tail for d, a in rad.a.items())
    return max(lo, 0.0), min(hi, 1.0)


def quantile_range(curve: Curve, rad: Radii, q: float) -> tuple[float, float]:
    """The budgets between which the true `q` point lies: below the first, `coupled_range`'s
    upper end is under `q`; from the second (inf if none) its lower end is at least `q`."""

    def least(p: float, past: float) -> float:  # least budget with F >= p
        if p <= 0:
            return -math.inf
        b = quantile(curve, p)
        return past if b is None else b

    end = curve.offset + len(curve.start) * curve.unit
    lo = max(least(q - d - rad.tail, end) - a for d, a in rad.a.items())
    hi = min(least(q + d + rad.tail, math.inf) + a for d, a in rad.a.items())
    return max(lo, 0.0), hi


@dataclass
class Refined:
    """One answer after refinement: its range, the split curve it was last read from, the
    halvings taken and why they stopped: "narrow", "cells" (the next curve would be longer
    than the first), "beyond" (no finite budget to aim at) or "unit" (1 meso)."""

    lo: float
    hi: float
    curve: Curve
    halvings: int = 0
    stop: str = "narrow"


Bounds = Callable[[Curve, Radii, float], tuple[float, float]]


def refine(
    model: Model,
    policy: Policy,
    first: Curve,
    rad: Radii,
    xs: list[float],
    bounds: Bounds,
    reach: Callable[[float, Refined], float],
    narrow: Callable[[Refined], bool],
) -> list[Refined]:
    """`bounds(curve, rad, x)` for each `x`, refined while not `narrow`. Each level computes
    one split curve, as far as the farthest `reach` (meso) of the answers left plus the
    largest radius, unless that is more cells than `first` has."""
    out = [Refined(*bounds(first, rad, x), first) for x in xs]
    todo = [i for i, r in enumerate(out) if not narrow(r)]
    unit, halvings = first.unit, 0
    while todo:
        if unit == 1:
            for i in todo:
                out[i].stop = "unit"
            break
        unit, halvings = unit // 2, halvings + 1
        rad = radii(model, policy, unit)
        spread = max((a for a in rad.a.values() if math.isfinite(a)), default=0.0)
        cells = {i: (reach(xs[i], out[i]) + spread - first.offset) / unit + 2 for i in todo}
        for i in todo:
            out[i].stop = "beyond" if math.isinf(cells[i]) else "cells"
        todo = [i for i in todo if cells[i] <= len(first.start)]
        if not todo:
            break
        curve = cdf(model, policy, unit, "split", steps=int(max(cells[i] for i in todo)))
        for i in todo:
            lo, hi = bounds(curve, rad, xs[i])
            r = out[i]
            out[i] = Refined(max(r.lo, lo), min(r.hi, hi), curve, halvings)
        todo = [i for i in todo if not narrow(out[i])]
    return out


def success(model: Model, policy: Policy, first: Curve, rad: Radii, budgets: list[int]) -> list[Refined]:
    """The chance of success within each budget, refined to `WIDTH`."""
    return refine(model, policy, first, rad, budgets, coupled_range, lambda b, _: b, lambda r: r.hi - r.lo <= WIDTH)


def _gap_ok(r: Refined) -> bool:
    return math.isfinite(r.hi) and r.hi - r.lo <= GAP * r.hi


def quantiles(model: Model, policy: Policy, first: Curve, rad: Radii, qs: list[float]) -> list[Refined]:
    """The budget of each quantile, refined to `GAP` of its upper end."""
    return refine(model, policy, first, rad, qs, quantile_range, lambda _, r: r.hi, _gap_ok)
