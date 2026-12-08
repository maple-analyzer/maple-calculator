"""The exact optimum of the real, board-remembering game (docs/verify.md#the-exact-game).

The lock guide models the identical-result reroll (A2) only where one line is rerolled,
and enters every lock set on an empty board (docs/strategy.md). The real game applies it
on every reset and remembers the board: a node is `(L, v, x)`, lock set `L` whose locked
lines show the values `v`, with its free lines showing the (option, value) tuple `x`. The
next roll cannot show `x` again, so a roll from `(L, v, x)` draws `(y, h)` (tuple, hit set)
with probability `P(y, h) / (1 - P(x))` for `y != x`. The locked values matter only once a
lock is released: the line then joins the board with the value it held.

The value of an outcome, `Q(L, v, y) = min_o W(o, ...)`, does not depend on `x`. With
`T = sum_y P(y) Q(y)` and `Lv(x)` the leaving part of board `x`,

    W(L, v, x) = [c (1 - P(x)) + T - Lv(x)] / (1 - leave(x)),

exact for outcomes that stay on `L` too. Each lock set's `T` is solved exactly given the
other lock sets' `W`, and the sweep repeats until nothing moves.

Boards are not walked one by one. The values an option shows at a grade with the same
probability (and the same answer to "does it count") are interchangeable: every board built
from them has the same `P`, the same hits and the same value. A line's alphabet is these
classes (`Symbols`), a tuple of classes stands for `mult` boards, and sums over boards
weigh a tuple by `mult`.

Two more exact savings, both symmetries:

- Options that are not targets and share a weight row and the probabilities of their values
  are interchangeable too (a *kind*). A class then covers the same values of every option of
  its kind; a line showing a kind that `m` earlier lines already show has `size - m` options
  left, since no option shows twice.
- Where a board with no hit can only be rolled again (no lock to release), it needs no
  entry: nothing carries onto it, since a released line shows a target, and such boards
  enter the sweep only through their total mass and their total `P^2` (`Node.rest`).
"""

from __future__ import annotations

import time
from dataclasses import dataclass, field
from itertools import product

import numpy as np
from ability import strategy as st
from ability.chart import Chart, safe_div

TOL = 1e-13  # relative change of every T at which the sweep stops
KEEP = 1e-13  # a choice is kept unless another beats it by more than this, relatively
SAME = 12  # decimals at which two value probabilities are the same class


@dataclass(frozen=True)
class Symbols:
    """Every class of values: one (kind, grade), one probability, counting or not."""

    option: np.ndarray  # one option of the kind: they share everything the roll reads
    kind: np.ndarray
    size: np.ndarray  # how many options the kind holds
    grade: np.ndarray
    share: np.ndarray  # P(the value is in the class | option, grade)
    count: np.ndarray  # how many values of one option the class holds
    counted: np.ndarray  # a target's values at or above its floor


def symbols(chart: Chart, targets: tuple[int, ...], floors: st.Floors, merge: bool = True) -> Symbols:
    kinds: dict = {}  # what the roll reads of an option -> the options
    for o, key in enumerate(chart.keys):
        shares = tuple(
            tuple(sorted(round(p, SAME) for _, p in chart.value.get((key, grade), ()))) for grade in chart.grades
        )
        same = (tuple(chart.option[o]), shares) if merge and o not in targets else o
        kinds.setdefault(same, []).append(o)
    rows = []
    for k, members in enumerate(kinds.values()):
        o = members[0]
        t = targets.index(o) if o in targets else None
        for g, grade in enumerate(chart.grades):
            classes: dict = {}
            for value, p in chart.value.get((chart.keys[o], grade), ()):
                ok = t is not None and (floors[t] is None or value >= floors[t])
                share, count = classes.get((round(p, SAME), ok), (0.0, 0))
                classes[round(p, SAME), ok] = (share + p, count + 1)
            rows.extend((o, k, len(members), g, share, count, ok) for (_, ok), (share, count) in classes.items())
    return Symbols(*(np.array(column) for column in zip(*rows)))


def roll_mass(chart: Chart, sym: Symbols, alphabet: dict[int, np.ndarray], free: list[int], excluded: list[int]):
    """Per tuple of classes, one axis per free line: P(the free lines show one of its
    boards), and how many boards it stands for.

    Free lines draw in line order: a grade from the line's grade row, an option
    renormalized over those not already on the ability (locked or drawn before), then a
    value of that option at that grade. A kind already on `m` earlier lines has `m` fewer
    options to draw.
    """
    q = chart.option
    base = chart.remaining(excluded)
    joint, mult = np.ones(()), np.ones(())
    removed = np.zeros(len(chart.grades))  # axes: earlier lines, then grade
    earlier: list[np.ndarray] = []
    for i, line in enumerate(free):
        a = alphabet[line]
        o, g, kind = sym.option[a], sym.grade[a], sym.kind[a]
        den = base[g] - removed[..., g]
        num = chart.line_grade[line][g] * q[o, g] * sym.share[a]
        cond = safe_div(np.broadcast_to(num, den.shape), den)
        cond[..., np.isin(o, excluded)] = 0.0
        left = np.broadcast_to(sym.size[a], den.shape).copy()  # options of the kind not shown yet
        for j, before in enumerate(earlier):
            shape = [1] * (i + 1)
            shape[j] = len(before)
            left -= before.reshape(shape) == kind
        left = np.maximum(left, 0)
        joint = joint[..., None] * cond * left
        mult = mult[..., None] * sym.count[a] * left
        removed = removed[..., None, :] + q[o]
        earlier.append(kind)
    return joint, mult


@dataclass
class Choice:
    """One lock set that can be kept after an outcome, and where it lands in that lock
    set's `W`: row (its locked values) and column (its board), each the part the roll
    decides plus a term per lock held before the roll."""

    lock: st.State
    terminal: bool
    row: np.ndarray | int = 0
    column: np.ndarray | int = 0
    row_terms: list[tuple[tuple[int, int], int]] = field(default_factory=list)
    column_terms: list[tuple[tuple[int, int], int]] = field(default_factory=list)


@dataclass
class Group:
    """The tuples of one lock set that show the same hit set, and what can be kept."""

    entries: np.ndarray
    shown: st.State
    options: list[Choice]
    pick: dict[int, np.ndarray] = field(default_factory=dict)  # per locked values: index into `options`


@dataclass
class Node:
    """Everything one non-terminal lock set needs for a sweep."""

    locks: list[tuple[int, int]]  # its (line, target) pairs, sorted
    held: tuple[int, ...]  # per lock: how many classes the locked line can show
    mass: np.ndarray  # per tuple: probability one reset shows one of its boards
    mult: np.ndarray  # per tuple: how many boards it stands for
    P: np.ndarray  # per tuple: probability one reset shows one given board of it
    groups: list[Group]
    # the boards given no entry (they are rolled again): their total P and total P^2
    rest: tuple[float, float] = (0.0, 0.0)
    entry: np.ndarray | None = None  # tuple -> its entry, -1 for none; `None`: every tuple has one


class Game:
    """The board-remembering game of one problem at meso-equivalent `price`."""

    def __init__(self, problem: st.Problem, price: dict[int, float], merge: bool = True):
        """`merge=False` keeps every option its own kind and every tuple its entry: the
        same game the long way, to check the savings against."""
        self.problem, self.price = problem, price
        chart, targets = problem.chart, problem.targets
        sym = symbols(chart, targets, problem.floors, merge)
        lines = chart.lines
        alphabet = {ln: np.flatnonzero(chart.line_grade[ln][sym.grade] > 0) for ln in lines}
        # the classes a locked line can show, as positions in its line's alphabet
        self.held: dict[tuple[int, int], np.ndarray] = {}
        for ln in lines:
            o, g = sym.option[alphabet[ln]], sym.grade[alphabet[ln]]
            for t, target in enumerate(targets):
                counts = (o == target) & (problem.accept[ln][t][g] > 0) & sym.counted[alphabet[ln]]
                self.held[ln, t] = np.flatnonzero(counts)
        none = len(targets)
        self.live = [s for s in problem.states if not problem.terminal(s)]
        free_of = {s: [ln for ln in lines if ln not in {x for x, _ in s}] for s in problem.states}
        shape_of = {s: tuple(len(alphabet[ln]) for ln in free_of[s]) for s in problem.states}
        self.nodes: dict[st.State, Node] = {}
        for s in self.live:
            free, shape = free_of[s], shape_of[s]
            mass, mult = roll_mass(chart, sym, alphabet, free, [targets[t] for _, t in s])
            code = np.zeros((), dtype=np.int32)
            for i, ln in enumerate(free):
                label = np.full(len(alphabet[ln]), none, dtype=np.int32)
                for t in range(none):
                    if not any(t == locked for _, locked in s):
                        label[self.held[ln, t]] = t
                code = code[..., None] + label * (none + 1) ** i
            mass, mult, code = mass.ravel(), mult.ravel(), np.broadcast_to(code, shape).ravel()
            rest, entry, tuples = (0.0, 0.0), None, None
            no_hit = sum(none * (none + 1) ** i for i in range(len(free)))
            if merge and problem.options(s) == [s]:  # a board with no hit can only be rolled again
                dropped = code == no_hit
                rest = (float(mass[dropped].sum()), float((mass[dropped] * safe_div(mass, mult)[dropped]).sum()))
                tuples = np.flatnonzero(~dropped)
                entry = np.full(len(code), -1, dtype=np.int32)
                entry[tuples] = np.arange(len(tuples), dtype=np.int32)
                mass, mult, code = mass[tuples], mult[tuples], code[tuples]
            groups = []
            for c in np.unique(code[mass > 0]):
                entries = np.flatnonzero((code == c) & (mass > 0))
                digits = [(int(c) // (none + 1) ** i) % (none + 1) for i in range(len(free))]
                hits = frozenset((ln, t) for ln, t in zip(free, digits) if t != none)
                whole = entries if tuples is None else tuples[entries]
                at = dict(zip(free, np.unravel_index(whole, shape)))  # line -> alphabet position
                options = []
                for o in problem.options(s | hits):
                    if problem.terminal(o):
                        options.append(Choice(o, True))
                        continue
                    choice = Choice(o, False)
                    stride = 1
                    for lock in sorted(o, reverse=True):  # C order over the locks
                        if lock in s:
                            choice.row_terms.append((lock, stride))
                        else:  # locked now: the class the roll showed, among those it can hold
                            position = np.searchsorted(self.held[lock], at[lock[0]])
                            choice.row = choice.row + position * stride
                        stride *= len(self.held[lock])
                    stride = 1
                    was = {ln: (ln, t) for ln, t in s}
                    for ln, size in reversed(list(zip(free_of[o], shape_of[o]))):
                        if ln in was:  # released: the line shows the value it held
                            choice.column_terms.append((was[ln], stride))
                        else:
                            choice.column = choice.column + at[ln] * stride
                        stride *= size
                    options.append(choice)
                groups.append(Group(entries, s | hits, options))
            locks = sorted(s)
            held = tuple(len(self.held[lock]) for lock in locks)
            self.nodes[s] = Node(locks, held, mass, mult, safe_div(mass, mult), groups, rest, entry)
        rows = {s: int(np.prod(self.nodes[s].held, dtype=int)) for s in self.live}
        self.T = {s: np.zeros(rows[s]) for s in self.live}
        self.W = {s: np.full((rows[s], len(self.nodes[s].mass)), price[len(s)]) for s in self.live}

    def held_values(self, s: st.State):
        """Every choice of locked values of `s`: (row of its `W`, lock -> class position)."""
        node = self.nodes[s]
        for row, positions in enumerate(product(*(range(n) for n in node.held))):
            yield row, dict(zip(node.locks, positions))

    def values(self, group: Group, holds: dict) -> np.ndarray:
        """Per option and entry: the remaining cost after keeping that option."""
        out = []
        for choice in group.options:
            if choice.terminal:
                out.append(np.zeros(len(group.entries)))
                continue
            row = choice.row + sum(holds[lock] * stride for lock, stride in choice.row_terms)
            column = choice.column + sum(
                int(self.held[lock][holds[lock]]) * stride for lock, stride in choice.column_terms
            )
            entry = self.nodes[choice.lock].entry
            if entry is not None:
                column = entry[column]
            out.append(np.broadcast_to(self.W[choice.lock][row, column], len(group.entries)))
        return np.stack(out)

    def sweep(self, fixed: st.Policy | None) -> tuple[float, int]:
        """One Gauss-Seidel pass; (max relative change of T, choices changed)."""
        change, flips = 0.0, 0
        for s in sorted(self.live, key=len, reverse=True):
            node, c = self.nodes[s], self.price[len(s)]
            show = node.P
            for row, holds in self.held_values(s):
                stay = np.zeros(len(node.mass), bool)
                q = np.zeros(len(node.mass))
                for group in node.groups:
                    vals = self.values(group, holds)
                    cols = np.arange(len(group.entries))
                    if fixed is not None:
                        keys = [choice.lock for choice in group.options]
                        pick = np.full(len(group.entries), keys.index(fixed[s][group.shown]))
                    else:
                        pick = np.argmin(vals, axis=0)
                        old = group.pick.get(row)
                        if old is not None:  # keep the old choice unless beaten
                            keep = vals[old, cols] <= vals[pick, cols] * (1 + KEEP)
                            pick = np.where(keep, old, pick)
                            flips += int((pick != old).sum())
                    group.pick[row] = pick
                    stay[group.entries] = np.array([choice.lock == s for choice in group.options])[pick]
                    q[group.entries] = vals[pick, cols]
                # per board of each tuple; a tuple with no mass can only be carried onto
                stayed = np.where(stay, show, 0.0)
                leaving = np.where(stay, 0.0, show * q)
                leave = show - stayed
                kept = 1 - leave
                weight = node.mult * (1 - show) / kept
                rate = (weight * leave).sum()
                # an early sweep can stay on every board (rate 0): T is inf until picks move
                with np.errstate(divide="ignore", invalid="ignore"):
                    stays = (weight * stayed).sum() + node.rest[0] - node.rest[1]
                    state_cost = (c * stays + (weight * leaving).sum()) / rate
                    change = max(change, abs(state_cost - self.T[s][row]) / max(state_cost, 1e-300))
                self.T[s][row] = state_cost
                self.W[s][row] = (c * (1 - show) + state_cost - leaving) / kept
        return change, flips

    def solve(self, fixed: st.Policy | None = None, rounds: int = 100_000) -> float:
        """Expected total cost from a fresh ability: the optimum, or `fixed`'s value.

        `fixed` is a lock-guide policy (lock set -> shown -> next lock set): it ignores the
        board and the locked values, so the same choice applies on every tuple.
        """
        start = time.monotonic()
        change = float("inf")
        for k in range(1, rounds + 1):
            change, flips = self.sweep(fixed)
            if change < TOL and flips == 0 and k > 2:
                self.sweeps, self.seconds = k, time.monotonic() - start
                return self.price[0] + float(self.T[st.EMPTY][0])
        raise RuntimeError(f"no convergence after {rounds} sweeps: ΔT {change:.1e}")
