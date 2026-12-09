"""Exact expectations under a stationary policy, and the policy minimising expected cost.

For a fixed policy every expectation is a linear system over the transient stars:

    V(s) = sum over edges e of P(e) * (r(e) + V(next(e))),    V(target) = 0

solved in exact fractions. The second moment of the total cost follows the same system with
`r^2 + 2 r V(next)` as the reward:

    W(s) = sum over edges e of P(e) * (r(e)^2 + 2 r(e) V(next(e)) + W(next(e)))
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from fractions import Fraction

from verify.game import Action, Exit, Model


@dataclass(frozen=True)
class Policy:
    """Choices where the model offers two options; a fixed (single-option) star ignores it."""

    protect: frozenset[int]  # stars attempted with destroy protection
    recover: frozenset[int]  # destroyed-at stars that recover instead of restarting


@dataclass(frozen=True)
class Edge:
    prob: Fraction
    to: int
    meso: int
    spare_items: int
    destroyed: int  # 1 on a destroy edge


def action_for(model: Model, s: int, policy: Policy) -> Action:
    options = model.actions[s]
    return options[1] if s in policy.protect and len(options) > 1 else options[0]


def edges(model: Model, s: int, policy: Policy) -> list[Edge]:
    """Outcomes of one attempt at `s`; a destroy edge already includes the chosen exit."""
    action = action_for(model, s, policy)
    out = [Edge(action.success, action.up, action.cost, 0, 0)]
    if action.fail:
        out.append(Edge(action.fail, s, action.cost, 0, 0))
    if action.destroy:
        exit_ = exit_for(model, s, policy)
        out.append(Edge(action.destroy, exit_.to, action.cost + exit_.meso, exit_.spare_items, 1))
    return out


def exit_for(model: Model, s: int, policy: Policy) -> Exit:
    options = model.exits[s]
    return options[1] if s in policy.recover and len(options) > 1 else options[0]


def solve(model: Model, policy: Policy, reward: Callable[[Edge], Fraction]) -> dict[int, Fraction]:
    """Exact solution of `V = r + P V` over the transient stars (Gaussian elimination)."""
    index = {s: i for i, s in enumerate(model.states)}
    n = len(index)
    a = [[Fraction(0)] * n + [Fraction(0)] for _ in range(n)]
    for s, i in index.items():
        a[i][i] += 1
        for e in edges(model, s, policy):
            a[i][n] += e.prob * reward(e)
            if e.to in index:
                a[i][index[e.to]] -= e.prob
    for col in range(n):
        pivot = next(r for r in range(col, n) if a[r][col] != 0)
        a[col], a[pivot] = a[pivot], a[col]
        inv = 1 / a[col][col]
        a[col] = [x * inv for x in a[col]]
        for r in range(n):
            if r != col and a[r][col] != 0:
                f = a[r][col]
                a[r] = [x - f * y for x, y in zip(a[r], a[col], strict=True)]
    values = {s: a[i][n] for s, i in index.items()}
    values[model.case.target] = Fraction(0)
    return values


@dataclass(frozen=True)
class Summary:
    """Expectations from the case's start (a destroyed start includes its exit)."""

    cost: Fraction  # meso + spare items * spare value
    meso: Fraction
    spare_items: Fraction
    destroyed: Fraction
    attempts: Fraction
    second_moment: Fraction

    @property
    def sd(self) -> float:
        return float(self.second_moment - self.cost**2) ** 0.5


def entry(model: Model, policy: Policy) -> tuple[int, int, int]:
    """(meso, spare items) spent before the first attempt, the same on every path, and the
    star of that attempt: a destroyed start's exit, else nothing."""
    case = model.case
    if not case.destroyed:
        return 0, 0, case.start
    x = exit_for(model, case.start, policy)
    return x.meso, x.spare_items, x.to


def evaluate(model: Model, policy: Policy) -> tuple[Summary, dict[int, Fraction]]:
    """Exact expectations under `policy`, and the expected cost from every star."""

    def total(e: Edge) -> Fraction:
        return Fraction(model.total(e.meso, e.spare_items))

    v = solve(model, policy, total)
    meso = solve(model, policy, lambda e: Fraction(e.meso))
    items = solve(model, policy, lambda e: Fraction(e.spare_items))
    destroyed = solve(model, policy, lambda e: Fraction(e.destroyed))
    attempts = solve(model, policy, lambda e: Fraction(1))
    w = solve(model, policy, lambda e: total(e) ** 2 + 2 * total(e) * v[e.to])

    first_meso, first_items, to = entry(model, policy)
    c = Fraction(model.total(first_meso, first_items))
    summary = Summary(
        cost=c + v[to],
        meso=first_meso + meso[to],
        spare_items=first_items + items[to],
        destroyed=destroyed[to],
        attempts=attempts[to],
        second_moment=c * c + 2 * c * v[to] + w[to],
    )
    return summary, v


def optimal(model: Model) -> Policy:
    """Policy iteration for the least expected cost, over the choices the model leaves open.

    Exact values make every improvement strict, so it terminates. Ties keep the cheaper
    default (no protection, restart).
    """
    protect_stars = frozenset(s for s, a in model.actions.items() if len(a) > 1)
    policy = Policy(frozenset(), frozenset())
    while True:
        v = solve(model, policy, lambda e: Fraction(model.total(e.meso, e.spare_items)))

        def q(s: int, p: Policy, v: dict[int, Fraction] = v) -> Fraction:
            return sum(
                (e.prob * (model.total(e.meso, e.spare_items) + v[e.to]) for e in edges(model, s, p)), Fraction(0)
            )

        new_protect = set(policy.protect)
        for s in protect_stars:
            on = Policy(policy.protect | {s}, policy.recover)
            off = Policy(policy.protect - {s}, policy.recover)
            q_on, q_off = q(s, on), q(s, off)
            if s in policy.protect and q_off < q_on:
                new_protect.discard(s)
            elif s not in policy.protect and q_on < q_off:
                new_protect.add(s)
        new_recover = set(policy.recover)
        for s, options in model.exits.items():
            if len(options) < 2:
                continue
            restart, recover = (model.total(x.meso, x.spare_items) + v[x.to] for x in options)
            if s in policy.recover and restart < recover:
                new_recover.discard(s)
            elif s not in policy.recover and recover < restart:
                new_recover.add(s)
        new = Policy(frozenset(new_protect), frozenset(new_recover))
        if new == policy:
            return policy
        policy = new
