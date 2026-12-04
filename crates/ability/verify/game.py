"""The exact optimum of the real, board-remembering game (docs/verify.md#the-exact-game).

The lock guide's model enters every lock set on an empty board (docs/strategy.md). The
real game remembers the board: a node is `(L, x)`, lock set `L` with its free lines showing
the option tuple `x`, and the identical-result reroll (A2) forbids the next roll from
showing `x` again. A roll from `(L, x)` therefore draws `(y, h)` (tuple, hit set) with
probability `P(y, h) / (1 - P(x))` for `y != x`.

The value of an outcome, `Q(L, y, h) = min_o W(o, proj_o(y))`, does not depend on `x`.
With `T_L = sum_e P_e Q_e` and `Lv(x)` the leaving part of the outcomes on tuple `x`,

    W(L, x) = [c (1 - P(x)) + T_L - Lv(x)] / (1 - leave(x)),

exact for outcomes that stay on `L` too. Each lock set's `T_L` is solved exactly given
the other lock sets' `W`, and the sweep repeats until nothing moves.
"""

from __future__ import annotations

import time
from dataclasses import dataclass

import numpy as np

from ability import strategy as st
from ability.chart import safe_div

TOL = 1e-13  # relative change of every T_L at which the sweep stops
KEEP = 1e-13  # a choice is kept unless another beats it by more than this, relatively


@dataclass(frozen=True)
class Cells:
    """One reset from a lock set, entry by entry (an entry is one (tuple, hit set))."""

    free: list[int]  # the free lines, in order
    tuple_id: np.ndarray  # per entry: sum_i option_i * n^i over the free lines
    hit_code: np.ndarray  # per entry: sum_i target_i * (none + 1)^i, `none` for no hit
    mass: np.ndarray  # per entry: probability
    hits: dict[int, st.State]  # hit code -> hit set


def roll_cells(
    chart, accept: st.Accept, targets: tuple[int, ...], state: st.State
) -> Cells:
    """The joint of one reset from `state` over (free-line tuple, hit set), vectorized.

    Free lines draw in line order: a grade from the line's grade row, then an option
    renormalized over those not already on the ability (locked or drawn before).
    """
    q = chart.option
    n_opt, n_grade = q.shape
    locked = {line: targets[t] for line, t in state}
    free = [line for line in chart.lines if line not in locked]
    excluded = list(locked.values())
    base = chart.remaining(excluded)
    joint = np.ones(())
    removed = np.zeros(n_grade)
    for i, line in enumerate(free):
        counts = np.zeros_like(
            q
        )  # option x grade: 1 where the option counts as a target
        for t, o in enumerate(targets):
            counts[o] = accept[line][t]
        draw = safe_div(chart.line_grade[line], base - removed)
        cond = np.stack([draw @ (q * counts).T, draw @ (q * (1 - counts)).T], axis=-1)
        cond[..., excluded, :] = 0.0
        for j in range(i):  # no option twice
            shape = [1] * (i + 1)
            shape[j] = shape[i] = n_opt
            same = np.eye(n_opt, dtype=bool).reshape(shape)[..., None]
            cond = np.where(same, 0.0, cond)
        for j in range(i):
            cond = np.expand_dims(cond, 2 * j + 1)
        joint = joint[..., None, None] * cond
        removed = removed[..., None, :] + q.reshape((1,) * i + (n_opt, n_grade))

    none = len(targets)
    label = np.full((n_opt, 2), none)  # (option, counts?) -> target position or none
    for t, o in enumerate(targets):
        if o not in excluded:
            label[o, 0] = t
    code = np.zeros(joint.shape, dtype=np.int64)
    tuple_id = np.zeros(joint.shape, dtype=np.int64)
    for i in range(len(free)):
        shape = [1] * joint.ndim
        shape[2 * i], shape[2 * i + 1] = n_opt, 2
        code = code + label.reshape(shape) * (none + 1) ** i
        option = np.repeat(np.arange(n_opt)[:, None], 2, axis=1)
        tuple_id = tuple_id + (option * n_opt**i).reshape(shape)

    live = joint.ravel() > 0
    n_codes = (none + 1) ** len(free)
    key = tuple_id.ravel()[live] * n_codes + code.ravel()[live]
    keys, inverse = np.unique(key, return_inverse=True)
    mass = np.bincount(inverse, weights=joint.ravel()[live], minlength=len(keys))
    codes = keys % n_codes
    hits = {}
    for c in np.unique(codes):
        digits = [(c // (none + 1) ** i) % (none + 1) for i in range(len(free))]
        hits[int(c)] = frozenset(
            (line, int(t)) for line, t in zip(free, digits) if t != none
        )
    return Cells(free, keys // n_codes, codes, mass, hits)


@dataclass
class Group:
    """The entries of one lock set that show the same hit set, and what can be kept."""

    entries: np.ndarray
    shown: st.State
    # per option: the next lock set and, unless it is complete, each entry's tuple on
    # that lock set's free lines (an index into its W)
    options: list[tuple[st.State, np.ndarray | None]]
    pick: np.ndarray | None = None  # per entry: index into `options`


@dataclass
class Node:
    """Everything one non-terminal lock set needs for a sweep."""

    tuple_id: np.ndarray
    mass: np.ndarray
    size: int  # number of tuples the free lines can show (n^free)
    P: np.ndarray  # per tuple: probability one reset shows it
    groups: list[Group]


class Game:
    """The board-remembering game of one problem at meso-equivalent `price`."""

    def __init__(self, problem: st.Problem, price: dict[int, float]):
        self.problem, self.price = problem, price
        chart, targets = problem.chart, problem.targets
        n = len(chart.keys)
        self.live = [s for s in problem.states if not problem.terminal(s)]
        free_of = {
            s: [line for line in chart.lines if line not in {ln for ln, _ in s}]
            for s in problem.states
        }
        self.nodes: dict[st.State, Node] = {}
        for s in self.live:
            cells = roll_cells(chart, problem.accept, targets, s)
            ids = cells.tuple_id
            on_line = {ln: np.full(len(ids), targets[t]) for ln, t in s}
            on_line.update({ln: (ids // n**i) % n for i, ln in enumerate(cells.free)})
            groups = []
            for code, h in cells.hits.items():
                entries = np.flatnonzero(cells.hit_code == code)
                options = []
                for o in problem.options(s | h):
                    if problem.terminal(o):
                        options.append((o, None))
                        continue
                    proj = np.zeros(len(entries), dtype=np.int64)
                    for i, ln in enumerate(free_of[o]):
                        proj += on_line[ln][entries] * n**i
                    options.append((o, proj))
                groups.append(Group(entries, s | h, options))
            size = n ** len(cells.free)
            P = np.bincount(ids, weights=cells.mass, minlength=size)
            self.nodes[s] = Node(ids, cells.mass, size, P, groups)
        self.T = dict.fromkeys(self.live, 0.0)
        self.W = {s: np.full(self.nodes[s].size, price[len(s)]) for s in self.live}

    def values(self, group: Group) -> np.ndarray:
        """Per option and entry: the remaining cost after keeping that option."""
        return np.stack(
            [
                np.zeros(len(group.entries)) if proj is None else self.W[o][proj]
                for o, proj in group.options
            ]
        )

    def sweep(self, fixed: st.Policy | None) -> tuple[float, int]:
        """One Gauss-Seidel pass; (max relative change of T, choices changed)."""
        change, flips = 0.0, 0
        for s in sorted(self.live, key=len, reverse=True):
            node, c = self.nodes[s], self.price[len(s)]
            stay = np.zeros(len(node.tuple_id), bool)
            q = np.zeros(len(node.tuple_id))
            for group in node.groups:
                vals = self.values(group)
                cols = np.arange(len(group.entries))
                if fixed is not None:
                    keys = [o for o, _ in group.options]
                    pick = np.full(
                        len(group.entries), keys.index(fixed[s][group.shown])
                    )
                else:
                    pick = np.argmin(vals, axis=0)
                    if group.pick is not None:  # keep the old choice unless beaten
                        keep = vals[group.pick, cols] <= vals[pick, cols] * (1 + KEEP)
                        pick = np.where(keep, group.pick, pick)
                        flips += int((pick != group.pick).sum())
                group.pick = pick
                stay[group.entries] = np.array([o == s for o, _ in group.options])[pick]
                q[group.entries] = vals[pick, cols]
            ids, m, P = node.tuple_id, node.mass, node.P
            stayed = np.bincount(ids, weights=m * stay, minlength=node.size)
            leaving = np.bincount(ids, weights=m * ~stay * q, minlength=node.size)
            leave = P - stayed
            kept = 1 - leave
            rate = safe_div(leave * (1 - P), kept).sum()
            held = safe_div(stayed * (1 - P), kept).sum()
            # an early sweep can stay on every board (rate 0): T is inf until picks move
            with np.errstate(divide="ignore", invalid="ignore"):
                T = (c * held + safe_div((1 - P) * leaving, kept).sum()) / rate
                change = max(change, abs(T - self.T[s]) / max(T, 1e-300))
            self.T[s] = T
            self.W[s] = (c * (1 - P) + T - leaving) / kept
        return change, flips

    def solve(self, fixed: st.Policy | None = None, rounds: int = 100_000) -> float:
        """Expected total cost from a fresh ability: the optimum, or `fixed`'s value.

        `fixed` is a lock-guide policy (lock set -> shown -> next lock set): it ignores the
        board, so the same choice applies on every tuple.
        """
        start = time.monotonic()
        change = float("inf")
        for k in range(1, rounds + 1):
            change, flips = self.sweep(fixed)
            if change < TOL and flips == 0 and k > 2:
                self.sweeps, self.seconds = k, time.monotonic() - start
                return self.price[0] + self.T[st.EMPTY]
        raise RuntimeError(f"no convergence after {rounds} sweeps: ΔT {change:.1e}")
