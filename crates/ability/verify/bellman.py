"""Check a solved `Game` against the Bellman equations, written from the game's rules.

The sweep gets `W` through a closed form (`T_L`, stay / leave masses). This check doesn't
use it. It recomputes the plain definition from the stored `W`, for every board the
game can show:

    W(L, x) = c_L + sum over outcomes (y, h) with y != x of P(y, h) / (1 - P(x)) * Q(y, h)

where `Q` is the value of the choice made on `(y, h)`: the best option (optimality
equation) or the fixed policy's (evaluation equation). A complete board is worth 0.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from ability import strategy as st
from verify.game import Game


@dataclass(frozen=True)
class Residual:
    equation: float  # max relative |W - right-hand side| over every showable board
    improvement: float  # max relative gain of another option over the one taken


def residual(game: Game, fixed: st.Policy | None = None) -> Residual:
    """How far `game.W` is from satisfying its Bellman equation, relatively."""
    # boards a roll can show, plus every board a lock change carries over onto
    showable = {s: game.nodes[s].P > 0 for s in game.live}
    for s in game.live:
        for group in game.nodes[s].groups:
            for o, proj in group.options:
                if proj is not None:
                    showable[o][proj] = True

    worst_equation, worst_gain = 0.0, 0.0
    for s in game.live:
        node, c = game.nodes[s], game.price[len(s)]
        q = np.zeros(len(node.tuple_id))
        for group in node.groups:
            vals = game.values(group)
            cols = np.arange(len(group.entries))
            if fixed is None:
                taken = vals.min(axis=0)
            else:
                keys = [o for o, _ in group.options]
                taken = vals[keys.index(fixed[s][group.shown])]
            best = vals.min(axis=0)
            gain = (taken - best) / np.maximum(taken, 1e-300)
            if fixed is None:  # the solver's own picks must be (near) optimal too
                picked = vals[group.pick, cols]
                gain = np.maximum(gain, (picked - best) / np.maximum(picked, 1e-300))
            worst_gain = max(worst_gain, float(gain.max(initial=0.0)))
            q[group.entries] = taken
        total = (node.mass * q).sum()
        on_tuple = np.bincount(
            node.tuple_id, weights=node.mass * q, minlength=node.size
        )
        rhs = c + (total - on_tuple) / (1 - node.P)
        gap = np.abs(game.W[s] - rhs) / game.W[s]
        worst_equation = max(worst_equation, float(gap[showable[s]].max(initial=0.0)))
    return Residual(worst_equation, worst_gain)
