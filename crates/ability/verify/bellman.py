"""Check a solved `Game` against the Bellman equations, written from the game's rules.

The sweep gets `W` through a closed form (`T_L`, stay / leave masses). This check doesn't
use it. It recomputes the plain definition from the stored `W`, for every board the
game can show:

    W(L, v, x) = c_L + sum over boards y != x of P(y) / (1 - P(x)) * Q(y)

where `Q` is the value of the choice made on `y`: the best option (optimality equation) or
the fixed policy's (evaluation equation). A complete board is worth 0. A tuple of classes
stands for several boards of equal `P` and `Q` (`verify.game`), of which `x` is one.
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
    """How far `game.W` is from satisfying its Bellman equation, relatively.

    Checked on every tuple of every lock set and choice of locked values, whether a roll
    can show it or a lock change can only carry onto it.
    """
    worst_equation, worst_gain = 0.0, 0.0
    for s in game.live:
        node, c = game.nodes[s], game.price[len(s)]
        for row, holds in game.held_values(s):
            q = np.zeros(len(node.mass))
            for group in node.groups:
                vals = game.values(group, holds)
                cols = np.arange(len(group.entries))
                if fixed is None:
                    taken = vals.min(axis=0)
                else:
                    keys = [choice.lock for choice in group.options]
                    taken = vals[keys.index(fixed[s][group.shown])]
                best = vals.min(axis=0)
                gain = (taken - best) / np.maximum(taken, 1e-300)
                if fixed is None:  # the solver's own picks must be (near) optimal too
                    picked = vals[group.pick[row], cols]
                    gain = np.maximum(gain, (picked - best) / np.maximum(picked, 1e-300))
                worst_gain = max(worst_gain, float(gain.max(initial=0.0)))
                q[group.entries] = taken
            total = (node.mass * q).sum()
            # boards with no entry are rolled again: W(y) = c (1 - P(y)) + T, which is their
            # equation exactly when T is the total (checked below)
            total += c * (node.rest[0] - node.rest[1]) + game.T[s][row] * node.rest[0]
            if node.entry is not None:
                worst_equation = max(worst_equation, abs(game.T[s][row] - total) / total)
            rhs = c + (total - node.P * q) / (1 - node.P)  # one board of the tuple cannot repeat
            gap = np.abs(game.W[s][row] - rhs) / game.W[s][row]
            worst_equation = max(worst_equation, float(gap.max(initial=0.0)))
    return Residual(worst_equation, worst_gain)
