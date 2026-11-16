# Strategy for a set of target options

The stage tables ([model.md](model.md)) price one option at a time. A player usually wants a
**set** of options, e.g. 패시브 / 보공 / 상추뎀 on a 레/레/레 ability, and does not care which
one shows first. This document specifies the cheapest way to complete such a set, and its
expected cost. Code: `ability/strategy.py`; CLI: `just combo`, `just guide`; README rows:
[option-selection.md](option-selection.md#combinations).

## Inputs

| input | meaning |
| --- | --- |
| chart | one reset type's `Chart` (`load_chart`) |
| goal | accepted grades per line, in line order (`GOALS` in `ability/config.py`) |
| targets | 1 to `|lines|` distinct `option_key`s |
| prices | per locked-line count, per currency, after the cost mode's multiplier |
| meso value | meso worth of one unit of each currency (`MESO_VALUE`) |

The ability is complete when every target is **shown at once**, each on a distinct line at a
grade that line accepts. Which target ends on which line is free.

## Why a single number, not a range

The stage tables are ranges because they cannot know what the player already locked. Here
the lock contents are always targets, so every state is known and the answer is one
expected value. The randomness of *which target shows first* is averaged inside it.

## Decision model

- **State** `s`: the locked lines, as a set of (line, target) pairs. A non-full state is
  only reachable on lockable lines (default: all lines, see A5).
- **One reset from `s`** costs `price(|s|)` and re-draws every free line by the usual rules
  ([domain.md §3](domain.md#3-option-type-mechanics)). It shows a set of **hits**: free
  lines holding a not-yet-locked target at an accepted grade. `shown = s ∪ hits`.
- **Choice**: after seeing `shown`, the player picks the next lock set: any subset of
  `shown` on lockable lines. Releasing a lock is allowed (it is a subset too). If `shown`
  is complete, the game is over.
- **Ranking**: a strategy is ranked by its expected **meso-equivalent** cost,
  `Σ_currency meso_value × price`. One `advanced` reset charges fame **and** meso, so a
  scalar is needed to compare strategies; per-currency expected spend is reported under the
  chosen strategy.

Bellman equation, for every non-complete `s` (complete states have `V = 0`):

```
V(s) = c(s) + Σ_shown P(shown | s) · min_{s' ⊆ shown, lockable} V(s')
```

`P(shown | s)` is computed exactly by walking the free lines in line order with the
exclusion-aware draw, keeping per line only (option, accepted?) — vectorized as a tensor
over the free lines' options.

## Solving

Policy iteration, exact at every step:

1. Start from a proper policy: lock the largest still-completable set, preferring to keep
   what is locked. It grows the lock set with positive probability, so it terminates.
2. Evaluate: `V = c + P_π V` is one linear solve over the non-complete states (at most a few
   dozen).
3. Improve: at every (state, shown) pick the `s'` with the smallest `V`; keep the current
   choice unless strictly beaten.
4. Repeat until nothing changes. The result satisfies the Bellman equation, so it is optimal.

The guide `just combo` prints is `V(s)` per visited state plus which single new hits the
policy declines. Comparing `V(locked)` against `V(current)` is exactly the "lock it or
start over" question.

## Spread

`spread` reports, for every state under a fixed policy, the remaining spend's mean and
standard deviation per currency, and the same for the number of resets. With `c(s)` one
reset's price in state `s` (1 for the reset count) and `P` the policy's transitions:

```
mean           (I − P) V = c
second moment  (I − P) M = 2·c·V − c²
std            sqrt(M − V²)
```

The second line follows from `C(s) = c + C(next)`: squaring gives
`c² + 2c·C(next) + C(next)²`, and `E[C(next)] = V(s) − c`. Putting `c²` alone on the right
would drop the cross term. The policy stays the cost-optimal one; the reset count is only
evaluated under it, never optimized.

`just guide` ranks every lock set by meso-equivalent `V` and shows it per currency with the
std and reset count, so a player can take a near-tie with fewer resets by judgement. It
also writes the whole policy to `guides/*.md`: per state, where the policy departs from
"lock every target that shows" (hits passed on, locks released), then every choice.

## Fixed-order plans

The stage tables chained (stage 1 option `a` on any non-first line, then `b` on the other
non-first line, then `c` on the first line) is one particular policy: lock only the next
planned target on its planned line(s), ignore every other hit, even a complete board shown
early. Its expected cost is exactly `E₁(a) + E₂(b | a) + E₃(c | a, b)`; the README shows the
cheapest of the orders next to the optimum.

## Assumptions

- **A5 — every line can be locked**, line 1 included (confirmed by the user, 2026-11-16).
  Still a parameter (`lockable_lines`). For the two combinations checked that day the
  optimum skips line-1 hits from the empty state, and from a line-1-locked state releases
  that lock as soon as a line 2/3 hit shows.
- **A6 — only targets are locked.** Locking a non-target to thin the pool is never
  considered.
- **A7 — exchange rate.** `MESO_VALUE` is the user's valuation (2026-11-16: 5,000 fame for
  2.5M meso). It only ranks strategies; it is not a game number.

## Checks

`check.py` §5, under every chart: the roll distribution against a literal walk over every
(grade, option) of every free line; outcomes summing to 1; a fixed-order plan equal to the
stage-function sum (charts where lines 2/3 match and line 1 is certain); the optimum no
dearer than any plan; the Bellman equation as literal loops; per-currency spend adding up
to the scalar; `spread` against the moment recursions as literal loops, and (real charts)
its reset count against survival-curve sums `Σ P(T > n)`, `Σ (2n+1) P(T > n)`.
