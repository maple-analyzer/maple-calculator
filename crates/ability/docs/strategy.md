# Strategy for a set of target options

The stage tables ([model.md](model.md)) price one option at a time. A player usually wants a
**set** of options, e.g. 패시브 / 보공 / 상추뎀 on a 레/레/레 ability, and does not care which
one shows first. This document specifies the cheapest way to complete such a set, and its
expected cost. Code: `ability/strategy.py` (Rust port: `src/strategy.rs`); CLI: `just combo`, the
lock guide TUI (`just tui`); README rows:
[option-selection.md](option-selection.md#combinations).

## Inputs

| input | meaning |
| --- | --- |
| chart | one reset type's `Chart` (`load_chart`) |
| goal | which grades count, per (line, target) — positional or per-target, below |
| targets | 1 to (number of lines) distinct `option_key`s |
| prices | per locked-line count, per currency, after the cost mode's multiplier |
| meso value | meso worth of one unit of each currency (`MESO_VALUE`) |

The ability is complete when every target is **shown at once**, each on a distinct line at a
grade that counts for it there. Which target ends on which line is free.

The goal is an acceptance table `accept[line][target][grade]` (`strategy.Accept`). Two ways
to fill it:

- **Positional** (`st.positional`): a goal in `GOALS` names accepted grades per line, and
  every target is held to its line's grades. The README, `table.md` and `just combo` use it.
- **Per-target** (`st.exact_grades`): each target has one grade from `TARGET_GRADES`, the
  same on every line, and counts **only at exactly that grade** (user decision, 2026-12-02:
  no "unique or better"). The lock guide (TUI) uses it, e.g. 패(레)/보(유)/상(유). All
  `legendary` under `advanced` is exactly 레/레/레. A one-legendary goal under `normal` puts
  that target on line 1 (the only line rolling legendary) and the others on lines 2/3, so
  it is stricter than positional 레/유/유, which lets any target take line 1. All `unique`
  is unsolvable under `normal` (line 1 never rolls unique).

### Per-target reset type: a hardcoded exception

A per-target goal also picks its reset type, and that choice is **hardcoded**, against the
"never branch on a reset type" rule (user decision, 2026-12-02): at most
`NORMAL_MAX_TOP_TARGETS` (1) targets at the top grade → `normal`, otherwise `advanced`.
A goal with one legendary target is never cheaper with `advanced`. The rule lives in
`per_target_reset_type` (`ability/config.py`) and its mirror in `src/config.rs`, nowhere else.

A grade a target cannot roll at all is not offered (e.g. `passive_skill_level` has no
`unique` weight, so it is `legendary` without a question), so the count of top-grade targets
is honest.

## Why a single number, not a range

The stage tables are ranges because they cannot know what the player already locked. Here
the lock contents are always targets, so every state is known and the answer is one
expected value. The randomness of *which target shows first* is averaged inside it.

## Decision model

- **State** `s`: the locked lines, as a set of (line, target) pairs. A non-full state is
  only reachable on lockable lines (default: all lines, see A5).
- **One reset from `s`** costs `price(|s|)` and re-draws every free line by the usual rules
  ([domain.md §3](domain.md#3-option-type-mechanics)). It shows a set of **hits**: free
  lines holding a not-yet-locked target at a grade that counts for it on that line.
  `shown = s ∪ hits`.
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
exclusion-aware draw, keeping per line only (option, counts?) — vectorized as a tensor
over the free lines' options in Python, a plain recursive walk in Rust.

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

The lock guide (TUI, [tui.md](tui.md)) shows, per state, the policy's pick after the
no-hit outcome and after every single new hit, with the remaining mean per currency; and
every choice after a multi-hit outcome with its std and reset count. When even the no-hit
outcome releases a lock, the state is not worth holding and the TUI says so.

## Fixed-order plans

The stage tables chained (stage 1 option `a` on any non-first line, then `b` on the other
non-first line, then `c` on the first line) is one particular policy: lock only the next
planned target on its planned line(s), ignore every other hit, even a complete board shown
early. Its expected cost is exactly the sum of the three stages' `c / p`; the README shows
the cheapest of the orders next to the optimum. (Not the stage tables' `c · n`: this model
does not include A2 yet, below.)

## Assumptions

- **A5 — every line can be locked**, line 1 included (confirmed by the user, 2026-11-16).
  Still a parameter (`lockable_lines`). For the two combinations checked that day the
  optimum skips line-1 hits from the empty state, and from a line-1-locked state releases
  that lock as soon as a line 2/3 hit shows.
- **A6 — only targets are locked.** Locking a non-target to thin the pool is never
  considered.
- **A2 is not modelled here yet** ([domain.md §3.3](domain.md#33-identical-result-reroll)):
  every roll from a state has the same odds, whatever the free lines show. This overstates
  the cost by up to ~3% (most where two lines are locked), and can understate it a little
  where a free line shows a target at an unaccepted grade. The stage tables do model it.
  Open in [todo.md](todo.md).
- **A7 — exchange rate.** `MESO_VALUE` is the user's valuation (2026-11-16: 5,000 fame for
  2.5M meso). It only ranks strategies; it is not a game number.

## Checks

`tools/check.py` §5, under every chart, for positional and per-target goals: the roll
distribution against a literal walk over every
(grade, option) of every free line; outcomes summing to 1; a fixed-order plan equal to the
stage-function sum (charts where lines 2/3 match and line 1 is certain); the optimum no
dearer than any plan; the Bellman equation as literal loops; per-currency spend adding up
to the scalar; `spread` against the moment recursions as literal loops, and (real charts)
its reset count against survival-curve sums `Σ P(T > n)`, `Σ (2n+1) P(T > n)`. §5b: uniform
per-target grades equal the positional table goals exactly. The Rust port is held to the
Python numbers by `tests/parity.rs` (goldens from `tools/rust_goldens.py`).
