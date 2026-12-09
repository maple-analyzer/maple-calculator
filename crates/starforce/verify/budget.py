"""The cost distribution of a fixed policy, on a lattice of `unit` meso.

`F(s, b)` = P(reach the target from star `s` spending at most `b` lattice units). Each cost
is put on the lattice by one of three roundings:

- "up": rounded up. Paths only get dearer, so `F` is a lower bound of the true CDF.
- "down": rounded down; an upper bound. Together they bracket the truth.
- "split": a cost of `q + f` units goes to `q` with chance `1 - f` and `q + 1` with chance
  `f`. Every cost keeps its exact mean, so the total keeps its exact mean; the point estimate.

The bracket is about (number of rounded costs) * unit wide, so costs are rounded as rarely
as possible. A star is *easy* when the policy's attempt there cannot destroy: the item stays
until it succeeds, so its spend there is `cost * N`, `N` geometric, and it then moves to a
fixed star. A run of easy stars (0→15 below the first destroy star, 12→15 after every
restart, 15→18 with protection) is therefore a fixed path. An easy star the item can enter
becomes a node with one edge, the whole path to the first hard star (or the target): the
path's `cost_s * N_s` terms, each put on a fine lattice (`fine_step`, 10만 meso) once,
convolved, and rounded to `unit` once. The same rounding direction at both levels keeps the bounds. The
other easy stars drop out.

The lattice DP then runs over the nodes. An edge part of `k >= 1` units needs
smaller budgets only, so `F(., b)` is filled for b = 0, 1, ... The parts that round to 0
units link states at the same `b`; there `F(., b)` solves `x = A x + g`, with `A` fixed.
"""

from __future__ import annotations

import math
from collections.abc import Callable
from dataclasses import dataclass
from functools import cache

import numpy as np

from verify.expect import Policy, Summary, action_for, edges, exit_for
from verify.game import Action, Model, load

ROUNDINGS = ("up", "down", "split")
SHARE = 0.002  # unit = scale * SHARE / sqrt(expected roundings)
SCALE = "sd"  # "mean" or "sd", the scale of `choose_unit`
STOP = 0.99  # the curve is drawn up to its 99% point
FINE_MESO = 100_000  # fine lattice step of the easy paths (user decision)
FINE_MODE = "fixed"  # "fixed" or "level" (scaled by level^3), see `fine_step`
TAIL = 1e-16  # attempts at an easy star are listed until this much chance is left
BLOCK = 32  # budgets filled together by the lattice DP


def quantize(meso: int, unit: int, rounding: str) -> list[tuple[float, int]]:
    """(weight, lattice units) pairs for one cost."""
    q, r = divmod(meso, unit)
    if rounding == "up":
        return [(1.0, q + (r > 0))]
    if rounding == "down" or r == 0:
        return [(1.0, q)]
    if rounding == "split":
        return [(1 - r / unit, q), (r / unit, q + 1)]
    raise ValueError(f"rounding must be one of {ROUNDINGS}")


def _lattice(meso: np.ndarray, weight: np.ndarray, step: int, rounding: str) -> np.ndarray:
    """Dense pmf over lattice steps of `step` meso, from weighted meso amounts."""
    q, r = np.divmod(meso, step)
    if rounding == "up":
        return np.bincount(q + (r > 0), weight)
    if rounding == "down":
        return np.bincount(q, weight)
    if rounding == "split":
        f = r / step
        size = int(q.max()) + 2
        return np.bincount(q, weight * (1 - f), size) + np.bincount(q + 1, weight * f, size)
    raise ValueError(f"rounding must be one of {ROUNDINGS}")


def _add(x: np.ndarray, y: np.ndarray) -> np.ndarray:
    if len(x) < len(y):
        x, y = y, x
    out = x.copy()
    out[: len(y)] += y
    return out


def _convolve(x: np.ndarray, sparse: np.ndarray) -> np.ndarray:
    """pmf of a sum, directly: one shifted copy of `x` per nonzero entry of `sparse`."""
    out = np.zeros(len(x) + len(sparse) - 1)
    for k in np.flatnonzero(sparse):
        out[k : k + len(x)] += sparse[k] * x
    return out


def _single(meso: int, unit: int, rounding: str) -> np.ndarray:
    pmf = np.zeros(1)
    for w, k in quantize(meso, unit, rounding):
        pmf = _add(pmf, np.pad([w], (k, 0)))
    return pmf


def easy(model: Model, policy: Policy, s: int) -> bool:
    return s != model.case.target and not action_for(model, s, policy).destroy


def easy_path(model: Model, policy: Policy, s: int) -> tuple[list[Action], int]:
    """Attempts made once each from `s` while the stars are easy, and the star reached."""
    path = []
    while easy(model, policy, s):
        action = action_for(model, s, policy)
        path.append(action)
        s = action.up
    return path, s


def path_pmf(path: list[Action], fine: int, rounding: str) -> np.ndarray:
    """pmf of the spend along an easy path, over `fine` steps.

    "up" drops the chance left after the listed attempts (it can only lower `F`); "down"
    and "split" put it at the next attempt count, which costs no more than the truth.
    """
    total = np.ones(1)
    for a in path:
        p = float(a.success)
        if p >= 1:
            n, prob, rest, last = np.ones(1, dtype=np.int64), np.ones(1), 0.0, 1
        else:
            last = math.ceil(math.log(TAIL) / math.log(1 - p))
            n = np.arange(1, last + 1, dtype=np.int64)
            prob = p * (1 - p) ** (n - 1)
            rest = (1 - p) ** last
        pmf = _lattice(n * a.cost, prob, fine, rounding)
        if rest and rounding != "up":
            k = (last + 1) * a.cost // fine
            pmf = np.pad(pmf, (0, max(0, k + 1 - len(pmf))))
            pmf[k] += rest
        total = _convolve(total, pmf)
    return total


@dataclass(frozen=True)
class Chain:
    """The lattice model: each node's edges are (prob, to, pmf over units).

    Nodes are the hard stars, plus each easy star the item can enter (the start, or where
    an edge from a hard star lands). An easy node has one edge, its whole easy path.
    """

    unit: int
    rounding: str
    target: int
    states: list[int]
    edges: list[list[tuple[float, int, np.ndarray]]]
    start: tuple[int, int]  # exact meso spent before the first node, that node


@dataclass(frozen=True)
class Graph:
    """The chain's nodes and edges before any lattice: an edge is (prob, to, meso) for one
    rounded cost, or (1, to, path) for an easy node's whole easy path. `start` is the fixed
    meso spent before the first node (a destroyed start's exit, else 0) and that node. Its
    cost is the same on every path, so it shifts the curve and is never rounded."""

    target: int
    states: list[int]
    edges: list[list[tuple[float, int, int | list[Action]]]]
    start: tuple[int, int]


def chain_graph(model: Model, policy: Policy, compress: bool = True) -> Graph:
    """Nodes and edges of the lattice chain, from the first node on (no unreachable node:
    its terms would only loosen the `freedman` bound); `compress=False` rounds every
    attempt."""
    target = model.case.target

    def easy_star(s: int) -> bool:
        return compress and easy(model, policy, s)

    case = model.case
    if case.destroyed:
        x = exit_for(model, case.start, policy)
        start = (model.total(x.meso, x.spare_items), x.to)
    else:
        start = (0, case.start)
    found: dict[int, list] = {}
    todo = [start[1]]
    while todo:
        s = todo.pop()
        if s == target or s in found:
            continue
        if easy_star(s):
            path, land = easy_path(model, policy, s)
            found[s] = [(1.0, land, path)]
        else:
            found[s] = [(float(e.prob), e.to, model.total(e.meso, e.spare_items)) for e in edges(model, s, policy)]
        todo += [to for _, to, _ in found[s]]
    states = sorted(found)
    return Graph(target, states, [found[s] for s in states], start)


def compile_chain(model: Model, policy: Policy, unit: int, rounding: str, compress: bool = True) -> Chain:
    """The lattice chain; `compress=False` rounds every attempt (for cross-checks)."""
    graph = chain_graph(model, policy, compress)
    fine = fine_step(model.case.level, unit)
    out = []
    for row_in in graph.edges:
        row = []
        for p, to, what in row_in:
            if isinstance(what, list):
                spend = path_pmf(what, fine, rounding)
                cells = np.arange(len(spend), dtype=np.int64) * fine
                row.append((p, to, _lattice(cells, spend, unit, rounding)))
            else:
                row.append((p, to, _single(what, unit, rounding)))
        out.append(row)
    return Chain(unit, rounding, graph.target, graph.states, out, graph.start)


def chain_solve(chain: Chain, reward: Callable[[np.ndarray], float]) -> dict[int, float]:
    """Expected total of `reward(pmf)` over the chain's edges, from every hard star."""
    index = {s: i for i, s in enumerate(chain.states)}
    n = len(index)
    a, r = np.eye(n), np.zeros(n)
    for i, out in enumerate(chain.edges):
        for p, to, pmf in out:
            r[i] += p * reward(pmf)
            if to != chain.target:
                a[i, index[to]] -= p
    v = np.linalg.solve(a, r) if n else r
    values = {s: float(v[i]) for s, i in index.items()}
    values[chain.target] = 0.0
    return values


def _mean_units(pmf: np.ndarray) -> float:
    return float(pmf @ np.arange(len(pmf)))


def lattice_mean(chain: Chain) -> float:
    """Mean (meso) of the lattice model's total, from a linear solve."""
    v = chain_solve(chain, _mean_units)
    offset, to = chain.start
    return offset + v[to] * chain.unit


def roundings(model: Model, policy: Policy) -> float:
    """Expected number of rounded costs: one per chain edge taken."""
    graph = chain_graph(model, policy)
    index = {s: i for i, s in enumerate(graph.states)}
    n = len(index)
    a, r = np.eye(n), np.zeros(n)
    for i, out in enumerate(graph.edges):
        for p, to, _ in out:
            r[i] += p
            if to != graph.target:
                a[i, index[to]] -= p
    v = np.linalg.solve(a, r) if n else r
    to = graph.start[1]
    return 0.0 if to == graph.target else float(v[index[to]])


@cache
def _base_level() -> int:
    return min(load().max_star)


def fine_step(level: int, unit: int) -> int:
    """Fine lattice step of the easy paths: `FINE_MESO`, or with `FINE_MODE = "level"`
    `FINE_MESO` at the lowest level scaled by `level^3` (attempt costs grow so) and floored
    to a multiple of `FINE_MESO`; never above `unit`."""
    step = FINE_MESO
    if FINE_MODE == "level":
        step = FINE_MESO * level**3 // _base_level() ** 3 // FINE_MESO * FINE_MESO
    return max(1, min(step, unit))


def round_down(x: float) -> int:
    """`x` floored to its leading digit (711만 -> 700만), at least 1, so round budgets
    often land on lattice points."""
    if x < 1:
        return 1
    power = 10 ** math.floor(math.log10(x))
    return int(x // power) * power


def choose_unit(summary: Summary, rounded: float) -> int:
    """Lattice step: `scale * SHARE / sqrt(rounded)`, floored to its leading digit, where
    `scale` is the sd (`SCALE = "sd"`) or the mean.

    `rounded` is the expected number of rounded costs (`roundings`). The rounding errors
    partly cancel, so the error bound (`freedman`) grows like `sqrt(rounded) * unit`; this
    unit keeps it near `SHARE * scale` whatever the target.
    """
    scale = summary.sd if SCALE == "sd" else float(summary.cost)
    return round_down(scale * SHARE / math.sqrt(max(rounded, 1.0)))


@dataclass(frozen=True)
class Curve:
    unit: int  # meso per lattice step
    rounding: str
    offset: int  # fixed meso spent before the first node
    start: list[float]  # F from the case's start at budgets offset + b * unit


def _cells(curve: Curve, budget: float) -> float:
    return (budget - curve.offset) / curve.unit


def cdf(
    model: Model,
    policy: Policy,
    unit: int,
    rounding: str,
    steps: int | None = None,
    stop: float = STOP,
    budget: int = 0,
    max_steps: int | None = None,
    compress: bool = True,
) -> Curve:
    """`F` on the lattice, for `steps` budgets, or until the start's `F` reaches `stop` and
    the lattice reaches past `budget`, so `estimate` can read the step after it (at most
    `max_steps`); budget `b` is `offset + b * unit`.

    Budgets are filled in blocks of `BLOCK`. Inside a block, `F(., b)` reads earlier
    budgets of the same block only through lags below `BLOCK`, one small matrix product per
    budget; lags of `BLOCK` or more read finished blocks only, so they are one convolution
    per block and node pair.
    """
    chain = compile_chain(model, policy, unit, rounding, compress)
    target, states = chain.target, chain.states
    n, index = len(states), {s: i for i, s in enumerate(states)}

    # kernel[i][j]: sum of prob * pmf of the edges i -> j (lag 0 goes to `a`); to the target
    # only the cumulative sums are needed
    kernel: dict[tuple[int, int], np.ndarray] = {}
    to_target: list[list[np.ndarray]] = [[] for _ in states]
    for i, out in enumerate(chain.edges):
        for p, to, pmf in out:
            if to == target:
                to_target[i].append(np.cumsum(p * pmf))
            else:
                key = (i, index[to])
                kernel[key] = _add(kernel.get(key, np.zeros(1)), p * pmf)
    a = np.zeros((n, n))
    near = np.zeros((n, n, BLOCK - 1))  # near[i, j, k - 1] = kernel lag k, 1 <= k < BLOCK
    far = []  # (i, j, first lag, kernel run from that lag), lags >= BLOCK
    for (i, j), h in kernel.items():
        a[i, j] = h[0]
        m = min(len(h), BLOCK)
        near[i, j, : m - 1] = h[1:m]
        # nonzero runs of the far part, split at gaps over BLOCK: a fail and a destroy edge
        # between the same nodes would otherwise make one long, mostly empty kernel
        nz = np.flatnonzero(h[BLOCK:])
        for run in np.split(nz, np.flatnonzero(np.diff(nz) > BLOCK) + 1) if len(nz) else []:
            far.append((i, j, BLOCK + run[0], h[BLOCK + run[0] : BLOCK + run[-1] + 1]))
    inv = np.linalg.inv(np.eye(n) - a) if a.any() else None
    near = near.reshape(n, -1)
    pad = max([BLOCK] + [lag + len(h) for _, _, lag, h in far])
    offset, start_to = chain.start

    rows = np.zeros((n, pad + 4 * BLOCK))  # column pad + b holds F(., b)
    start = np.zeros(0)
    end = None  # number of budgets kept
    b0 = 0
    while end is None:
        b1 = b0 + BLOCK
        if pad + b1 > rows.shape[1]:
            rows = np.concatenate([rows, np.zeros_like(rows)], axis=1)
        bs = np.arange(b0, b1)
        g = np.zeros((n, BLOCK))
        for i, cums in enumerate(to_target):
            for cum in cums:
                g[i] += cum[np.minimum(bs, len(cum) - 1)]
        for i, j, lag, h in far:
            lo = pad + b0 - lag - len(h) + 1
            g[i] += np.convolve(rows[j, lo : pad + b1 - lag], h, "valid")
        for c in range(BLOCK):
            col = pad + b0 + c
            window = rows[:, col - BLOCK + 1 : col][:, ::-1]  # F(., b - 1), ..., F(., b - BLOCK + 1)
            x = g[:, c] + near @ window.reshape(-1)
            rows[:, col] = x if inv is None else inv @ x
        block = np.ones(BLOCK) if start_to == target else rows[index[start_to], pad + b0 : pad + b1]
        start = np.concatenate([start, block])
        if steps is not None and len(start) >= steps:
            end = steps
        elif max_steps is not None and len(start) >= max_steps:
            end = max_steps
        elif steps is None:
            done = np.flatnonzero((start >= stop) & (offset + np.arange(len(start)) * unit > budget))
            if len(done):
                end = int(done[0]) + 1
        b0 = b1
    return Curve(unit, rounding, offset, start[:end].tolist())


def at_budget(curve: Curve, budget: int) -> float:
    """`F` at a meso budget: P(lattice total <= budget). For "up" a lower bound of the true
    chance, for "down" an upper bound. Past the lattice the last value stays a lower bound,
    and 1 is the only upper bound."""
    if budget < curve.offset:
        return 0.0
    b = int(_cells(curve, budget))
    if b >= len(curve.start):
        return 1.0 if curve.rounding == "down" else curve.start[-1]
    return curve.start[b]


def estimate(curve: Curve, budget: int) -> float:
    """Point estimate from a "split" curve: lattice point `b` spread evenly over
    `[b - 1/2, b + 1/2]` units, then read at the budget."""
    x = _cells(curve, budget) - 0.5
    b = math.floor(x)
    f = curve.start
    lo = f[b] if 0 <= b < len(f) else (0.0 if b < 0 else f[-1])
    hi = f[b + 1] if 0 <= b + 1 < len(f) else (0.0 if b + 1 < 0 else f[-1])
    return lo + (x - b) * (hi - lo)


def mean_from(curve: Curve) -> float:
    """`E[C] = offset + unit * sum_b P(C > offset + b unit)` on the lattice, truncated at the
    last step."""
    return curve.offset + curve.unit * sum(1.0 - f for f in curve.start)


def quantile(curve: Curve, q: float) -> int | None:
    """Least lattice budget (meso) with F >= q, or None past the lattice."""
    b = int(np.searchsorted(curve.start, q))
    return curve.offset + b * curve.unit if b < len(curve.start) else None
