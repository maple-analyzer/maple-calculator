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

import numpy as np

from verify.expect import Policy, Summary, action_for, edges, entry
from verify.game import Action, Model

ROUNDINGS = ("up", "down", "split")
SHARE = 0.002  # unit = sd * SHARE / sqrt(expected roundings)
STOP = 0.99  # the curve is drawn up to its 99% point
FINE_MESO = 100_000  # fine lattice step of the easy paths (user decision)
TAIL = 1e-16  # attempts at an easy star are listed until this much chance is left
BLOCK = 32  # budgets filled together by the lattice DP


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

    meso, items, first = entry(model, policy)
    start = (model.total(meso, items), first)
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
    fine = fine_step(unit)
    out = []
    for row_in in graph.edges:
        row = []
        for p, to, what in row_in:
            if isinstance(what, list):
                spend = path_pmf(what, fine, rounding)
                cells = np.arange(len(spend), dtype=np.int64) * fine
                row.append((p, to, _lattice(cells, spend, unit, rounding)))
            else:
                row.append((p, to, _lattice(np.array([what]), np.ones(1), unit, rounding)))
        out.append(row)
    return Chain(unit, graph.target, graph.states, out, graph.start)


def expected_total(
    target: int, states: list[int], edges: list[list[tuple]], start: int, reward: Callable[[int, int], float]
) -> float:
    """Expected sum of `reward(i, k)` (node `i`'s edge `k`) over the edges taken from node
    `start` to the target: one linear solve over the nodes."""
    if start == target:
        return 0.0
    index = {s: i for i, s in enumerate(states)}
    a, r = np.eye(len(states)), np.zeros(len(states))
    for i, out in enumerate(edges):
        for k, (p, to, _) in enumerate(out):
            r[i] += p * reward(i, k)
            if to != target:
                a[i, index[to]] -= p
    return float(np.linalg.solve(a, r)[index[start]])


def lattice_mean(chain: Chain) -> float:
    """Mean (meso) of the lattice model's total, from a linear solve."""
    offset, to = chain.start

    def units(i: int, k: int) -> float:
        pmf = chain.edges[i][k][2]
        return float(pmf @ np.arange(len(pmf)))

    return offset + chain.unit * expected_total(chain.target, chain.states, chain.edges, to, units)


def roundings(model: Model, policy: Policy) -> float:
    """Expected number of rounded costs: one per chain edge taken."""
    g = chain_graph(model, policy)
    return expected_total(g.target, g.states, g.edges, g.start[1], lambda i, k: 1.0)


def fine_step(unit: int) -> int:
    """Fine lattice step of the easy paths: `FINE_MESO`, never above `unit`."""
    return max(1, min(FINE_MESO, unit))


def round_down(x: float) -> int:
    """`x` floored to its leading digit (711만 -> 700만), at least 1, so round budgets
    often land on lattice points."""
    if x < 1:
        return 1
    power = 10 ** math.floor(math.log10(x))
    if power > x:  # log10 rounds up just below a power of ten
        power //= 10
    return max(1, int(x // power) * power)


def fixed_cost(summary: Summary) -> int | None:
    """The cost when every path costs the same (sd exactly 0, as when 100%-success and 1+1
    events leave one path): the CDF is a single step there, so no lattice is needed."""
    return int(summary.cost) if summary.second_moment == summary.cost**2 else None


def choose_unit(summary: Summary, rounded: float) -> int:
    """Lattice step: `sd * SHARE / sqrt(rounded)`, floored to its leading digit.

    `rounded` is the expected number of rounded costs (`roundings`). The rounding errors
    partly cancel, so the error bound (`freedman`) grows like `sqrt(rounded) * unit`; this
    unit keeps it near `SHARE * sd` whatever the target. A fixed cost (`fixed_cost`) has no
    sd to scale by and needs no lattice.
    """
    if fixed_cost(summary) is not None:
        raise ValueError("the cost is fixed; answer from fixed_cost instead of a lattice")
    return round_down(summary.sd * SHARE / math.sqrt(max(rounded, 1.0)))


@dataclass(frozen=True)
class Curve:
    unit: int  # meso per lattice step
    rounding: str
    offset: int  # fixed meso spent before the first node
    start: np.ndarray  # F from the case's start at budgets offset + b * unit


def read(curve: Curve, budget: float, beyond: float) -> float:
    """`F` at a meso budget: 0 before the lattice, `beyond` past it."""
    if budget < curve.offset:
        return 0.0
    b = (budget - curve.offset) / curve.unit
    return float(curve.start[math.floor(b)]) if b < len(curve.start) else beyond


def cdf(
    model: Model,
    policy: Policy,
    unit: int,
    rounding: str,
    steps: int | None = None,
    stop: float = STOP,
    budget: int = 0,
    compress: bool = True,
) -> Curve:
    """`F` on the lattice, for `steps` budgets, or until the start's `F` reaches `stop` and
    the lattice reaches past `budget`, so `estimate` can read the step after it; budget `b`
    is `offset + b * unit`.

    Budgets are filled in blocks of `BLOCK`. Inside a block, `F(., b)` reads earlier
    budgets of the same block only through lags below `BLOCK`, one small matrix product per
    budget; lags of `BLOCK` or more read finished blocks only, so they are one convolution
    per block and node pair.
    """
    chain = compile_chain(model, policy, unit, rounding, compress)
    target, states = chain.target, chain.states
    n, index = len(states), {s: i for i, s in enumerate(states)}

    # kernel[i][j]: sum of prob * pmf of the edges i -> j (lag 0 goes to `a`); to the target
    # only the cumulative sum is needed
    kernel: dict[tuple[int, int], np.ndarray] = {}
    to_target = [np.zeros(1) for _ in states]
    for i, out in enumerate(chain.edges):
        for p, to, pmf in out:
            if to == target:
                to_target[i] = _add(to_target[i], p * pmf)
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
    to_target = [np.cumsum(pmf) for pmf in to_target]
    inv = np.linalg.inv(np.eye(n) - a) if a.any() else None
    near = near.reshape(n, -1)
    pad = max([BLOCK] + [lag + len(h) for _, _, lag, h in far])
    offset, start_to = chain.start

    rows = np.zeros((n, pad + 4 * BLOCK))  # column pad + b holds F(., b)
    blocks = []
    end = None  # number of budgets kept
    b0 = 0
    while end is None:
        b1 = b0 + BLOCK
        if pad + b1 > rows.shape[1]:
            rows = np.concatenate([rows, np.zeros_like(rows)], axis=1)
        bs = np.arange(b0, b1)
        g = np.zeros((n, BLOCK))
        for i, cum in enumerate(to_target):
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
        blocks.append(block.copy())
        if steps is not None:
            end = steps if b1 >= steps else None
        else:
            done = np.flatnonzero((block >= stop) & (offset + bs * unit > budget))
            end = b0 + int(done[0]) + 1 if len(done) else None
        b0 = b1
    return Curve(unit, rounding, offset, np.concatenate(blocks)[:end])


def curves(
    model: Model, policy: Policy, unit: int, stop: float = STOP, lead: str = "split", compress: bool = True
) -> dict[str, Curve]:
    """The three roundings over one range, whose length the `lead` rounding sets: "split"
    (the estimate) for the page, "up" (the slowest to rise) where every curve must get near
    `stop`."""
    first = cdf(model, policy, unit, lead, stop=stop, compress=compress)
    out = {lead: first}
    for r in ROUNDINGS:
        if r != lead:
            out[r] = cdf(model, policy, unit, r, steps=len(first.start), compress=compress)
    return out


def at_budget(curve: Curve, budget: int) -> float:
    """`F` at a meso budget: P(lattice total <= budget). For "up" a lower bound of the true
    chance, for "down" an upper bound. Past the lattice the last value stays a lower bound,
    and 1 is the only upper bound."""
    return read(curve, budget, 1.0 if curve.rounding == "down" else float(curve.start[-1]))


def estimate(curve: Curve, budget: int) -> float:
    """Point estimate from a "split" curve: lattice point `b` spread evenly over
    `[b - 1/2, b + 1/2]` units, then read at the budget. No path costs less than the offset."""
    if budget < curve.offset:
        return 0.0
    x = (budget - curve.offset) / curve.unit - 0.5
    b = math.floor(x)
    lo, hi = (read(curve, curve.offset + k * curve.unit, float(curve.start[-1])) for k in (b, b + 1))
    return lo + (x - b) * (hi - lo)


def mean_from(curve: Curve) -> float:
    """`E[C] = offset + unit * sum_b P(C > offset + b unit)` on the lattice, truncated at the
    last step."""
    return curve.offset + curve.unit * float((1.0 - curve.start).sum())


def quantile(curve: Curve, q: float) -> int | None:
    """Least lattice budget (meso) with F >= q, or None past the lattice."""
    b = int(np.searchsorted(curve.start, q))
    return curve.offset + b * curve.unit if b < len(curve.start) else None
