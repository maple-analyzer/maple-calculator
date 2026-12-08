"""Play the real game with the lock guide's policy, many episodes at once, with JAX.

Written from docs/domain.md alone, sharing no roll code with `ability` or `verify.game`:

- each free line draws a grade from its line's grade row (§2.2), then an option at that
  grade, renormalized over the options not already on the ability (§3.1, §3.2), then a
  value of that option at that grade (data.md, `option_value.csv`);
- if the free lines come out exactly as they were, options and values, the roll is redrawn
  (A2, §3.3); every line keeps what it shows across lock changes, a released line the value
  it held, so this is the board-remembering game;
- the guide's policy picks the next lock set from (lock set, shown set) only.

Each lane plays `episodes` complete episodes, so no episode is cut short. Per lane the
kernel sums the episode costs, their squares and the resets by locked line count.
"""

from __future__ import annotations

from dataclasses import dataclass

import jax
import jax.numpy as jnp
import numpy as np

from verify.sim.tables import Tables

jax.config.update("jax_enable_x64", True)  # accumulators; the draws stay float32


@dataclass(frozen=True)
class Totals:
    episodes: int
    cost_sum: float
    cost_sq: float
    resets: np.ndarray  # (lines + 1,): resets by locked line count, over all episodes
    off_policy: int  # (lock set, shown) pairs the policy has no entry for; must be 0

    def merge(self, other: Totals) -> Totals:
        return Totals(
            self.episodes + other.episodes,
            self.cost_sum + other.cost_sum,
            self.cost_sq + other.cost_sq,
            self.resets + other.resets,
            self.off_policy + other.off_policy,
        )


def make_play(t: Tables, lanes: int, episodes: int):
    """A jitted `play(key) -> Totals arrays` for `lanes` lanes of `episodes` episodes."""
    option = jnp.asarray(t.option)
    log_grade = jnp.log(jnp.asarray(t.line_grade))
    targets = jnp.asarray(t.targets)
    accept = jnp.asarray(t.accept) > 0
    log_value = jnp.log(jnp.asarray(t.value_share))
    value_of = jnp.asarray(t.value)
    floor = jnp.asarray(t.floor)
    next_lock = jnp.asarray(t.next_lock)
    price = jnp.asarray(t.price)
    n_lines, n_targets = accept.shape[:2]
    n_options = option.shape[0]
    none = n_targets
    powers = (none + 1) ** jnp.arange(n_lines)
    ids = jnp.arange(n_options)

    def draw(key, locked, locked_option, held):
        """One pass over the lines: (option, grade, value) per line; locked lines keep
        their option and the value they `held`."""
        keys = jax.random.split(key, 3 * n_lines)
        on_ability = jnp.zeros(n_options, bool)
        for i in range(n_lines):
            on_ability |= (ids == locked_option[i]) & locked[i]
        options, grades, values = [], [], []
        for i in range(n_lines):
            g = jax.random.categorical(keys[3 * i], log_grade[i])
            weight = jnp.where(on_ability, 0.0, option[:, g])
            o = jax.random.categorical(keys[3 * i + 1], jnp.log(weight))
            v = value_of[o, g, jax.random.categorical(keys[3 * i + 2], log_value[o, g])]
            o = jnp.where(locked[i], locked_option[i], o)
            v = jnp.where(locked[i], held[i], v)
            on_ability |= (ids == o) & ~locked[i]
            options.append(o)
            grades.append(g)
            values.append(v)
        return jnp.stack(options), jnp.stack(grades), jnp.stack(values)

    def roll(key, locked, locked_option, board, shown):
        """A reset: redraw while the free lines repeat the board exactly (A2). `board` is
        the option and `shown` the value on every line."""

        def same(carry):
            return jnp.all(jnp.where(locked, True, (carry[1] == board) & (carry[3] == shown)))

        def again(carry):
            key, sub = jax.random.split(carry[0])
            return (key, *draw(sub, locked, locked_option, shown))

        return jax.lax.while_loop(same, again, again((key, board, board, shown)))

    def step(lane):
        key, locks, board, shown_value, current, done, cost_sum, cost_sq, resets, off = lane
        active = done < episodes
        digits = (locks // powers) % (none + 1)
        locked = digits < none
        locked_option = jnp.where(locked, targets[jnp.minimum(digits, none - 1)], -1)
        key, options, grades, values = roll(key, locked, locked_option, board, shown_value)

        counts = accept[jnp.arange(n_lines)[:, None], jnp.arange(n_targets), grades[:, None]]
        counts &= values[:, None] >= floor[None, :]
        hit = (options[:, None] == targets[None, :]) & counts & ~locked[:, None]
        shown_digits = jnp.where(locked, digits, jnp.where(hit.any(axis=1), jnp.argmax(hit, axis=1), none))
        shown = jnp.sum(shown_digits * powers)
        current = current.at[jnp.sum(locked)].add(active)

        complete = jnp.all(shown_digits < none)
        nxt = next_lock[locks, shown]
        off = off + (active & ~complete & (nxt < 0))
        finish = active & complete
        cost = jnp.sum(current * price)
        cost_sum = cost_sum + jnp.where(finish, cost, 0.0)
        cost_sq = cost_sq + jnp.where(finish, cost * cost, 0.0)
        resets = resets + jnp.where(finish, current, 0)
        current = jnp.where(finish, 0, current)
        done = done + finish
        locks = jnp.where(complete | (nxt < 0), t.empty, nxt)
        board = jnp.where(complete, -1, options)  # a finished ability starts over fresh
        shown_value = jnp.where(complete, -1, values)
        return key, locks, board, shown_value, current, done, cost_sum, cost_sq, resets, off

    batched = jax.vmap(step)

    @jax.jit
    def play(key):
        lane = (
            jax.random.split(key, lanes),
            jnp.full(lanes, t.empty),
            jnp.full((lanes, n_lines), -1),
            jnp.full((lanes, n_lines), -1),
            jnp.zeros((lanes, n_lines + 1), jnp.int64),
            jnp.zeros(lanes, jnp.int64),
            jnp.zeros(lanes, jnp.float64),
            jnp.zeros(lanes, jnp.float64),
            jnp.zeros((lanes, n_lines + 1), jnp.int64),
            jnp.zeros(lanes, jnp.int64),
        )
        lane = jax.lax.while_loop(lambda ln: jnp.any(ln[5] < episodes), batched, lane)
        _, _, _, _, _, done, cost_sum, cost_sq, resets, off = lane
        return done.sum(), cost_sum.sum(), cost_sq.sum(), resets.sum(axis=0), off.sum()

    return play


def run(t: Tables, key, lanes: int, episodes: int, play=None) -> Totals:
    play = play or make_play(t, lanes, episodes)
    done, cost_sum, cost_sq, resets, off = jax.device_get(play(key))
    return Totals(int(done), float(cost_sum), float(cost_sq), np.asarray(resets), int(off))
