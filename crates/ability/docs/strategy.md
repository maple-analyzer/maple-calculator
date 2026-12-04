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
  $\text{shown} = s \cup \text{hits}$.
- **Choice**: after seeing `shown`, the player picks the next lock set: any subset of
  `shown` on lockable lines. Releasing a lock is allowed (it is a subset too). If `shown`
  is complete, the game is over.
- **Ranking**: a strategy is ranked by its expected **meso-equivalent** cost,
  $\sum_{\text{currency}} \text{meso value} \times \text{price}$. One `advanced` reset charges fame **and** meso, so a
  scalar is needed to compare strategies; per-currency expected spend is reported under the
  chosen strategy.

$P(\text{shown} \mid s)$ is computed exactly by walking the free lines in line order with the
exclusion-aware draw, keeping per line (option, counts?) — vectorized as a tensor over the
free lines' options in Python, a plain recursive walk in Rust. The walk keeps the **board**
too (the free lines' option tuple), which A2 needs, below.

## The identical-result reroll (A2)

A reset never shows the same free-line option tuple as the one on display
([domain.md §3.3](domain.md#33-identical-result-reroll)), so the odds of a roll depend on
the board, not only on the lock set. The model (user decision, 2026-12-04):

1. **Every lock state is entered on an empty board.** The free lines' options are unknown
   to the model when a lock set is first taken or changed (the player runs 자동 재설정 and
   only sees the roll that stops it), so the first roll after entering is never blocked.
2. **While the lock set stays the same**, A2 applies exactly: each roll is conditioned on
   the previous board, including a free line that shows a target at a grade that does not
   count.
3. **Choices compare the values of the lock sets as entered**, $V(s')$ for every option
   $s'$, staying included. No choice depends on the board, so the policy maps
   (state, shown) to a lock set as before: no junk input, no tie rule.

Per state $s$ with price $c$, over every board $y$ of its free lines and every hit set $g$:
$P(y, g)$ is the chance one roll shows them, $P(y) = \sum_g P(y, g)$, and $\text{stay}(y)$ /
$\text{leave}(y)$ split $P(y)$ by whether the policy's pick keeps the lock set $s$.
From a board $x$ the policy stays on,

$$W(s, x) = \frac{c\,(1 - P(x)) + S_s - \sum_{g \text{ leaves}} P(x, g)\, V(s'_{x,g})}{1 - \text{leave}(x)},
\qquad V(s) = c + S_s,$$

$$S_s = \sum_{(y, g) \text{ stays}} P(y, g)\, W(s, y) + \sum_{(y, g) \text{ leaves}} P(y, g)\, V(s'_{y,g}),$$

with $V = 0$ for a complete board. $S_s$ is one number per state, so substituting $W$ turns
it into an ordinary chain over lock sets: a visit to $s$ costs $n_s$ resets and moves on
with weights $Q$,

$$n_s = 1 + \frac{\sum_y a(y)\,(1 - P(y))}{1 - A}, \qquad
Q(s \to s'_{y,g}) = \frac{P(y, g)\,(1 - P(y))}{(1 - \text{leave}(y))\,(1 - A)}\ \text{(leaving } (y, g)\text{ only)},$$

$$a(y) = \frac{\text{stay}(y)}{1 - \text{leave}(y)}, \qquad
1 - A = \sum_y \frac{\text{leave}(y)\,(1 - P(y))}{1 - \text{leave}(y)},$$

the last written so that nothing cancels (the stay mass is close to 1). Without A2 these are
$n_s = 1/(1 - \text{stay})$ and $Q = P(g)/(1 - \text{stay})$. The value solves

$$V(s) = n_s\, c(s) + \sum_{s'} Q(s \to s')\, V(s').$$

Rule 1 forgets what the free lines showed when the lock set changes. The real game keeps it,
so the model misses a little A2 benefit on the first roll of each lock state (dearer) and
cannot see a target left at an uncounted grade on the only free line (cheaper).

Measured 2026-12-04 against the **full board-remembering game** (node = lock set and every
free line's option; choices may look at the board) with a one-off script, not in
`check.py`. Its optimum is computable on the real charts because a roll from board $x$ is
the fresh distribution with $x$ removed: the value of an outcome does not depend on $x$, so
per lock set one number $T_L$ plus a per-board correction $W(L, x) =
[c(1 - P(x)) + T_L - \text{Lv}(x)] / (1 - \text{leave}(x))$ is solved by sweeps (about 50,
under a second per goal); it matched the dense solve of the same game on 4- and 6-option
charts to $10^{-13}$. Over all 1,020 lock-guide goals (`TARGET_OPTIONS` triples ×
`TARGET_GRADES`, per-target reset type, 반값 이벤트 prices): the model's value is 0.001–0.27%
above the optimum (median 0.005%), and its board-blind policy played in the full game costs
the same as the optimum in 989 goals and at most 0.26% more (normal; `buff_duration` at
legendary with two unique targets). On small charts, where A2 is far stronger, the gaps are
larger (8 options: model up to 1.4%, policy up to 1.1%).

## Solving

Policy iteration:

1. Start from a proper policy: lock the largest still-completable set, preferring to keep
   what is locked. It grows the lock set with positive probability, so it terminates.
2. Evaluate: the chain above is one linear solve over the non-complete states (at most a
   few dozen).
3. Improve: at every (state, shown) pick the $s'$ with the smallest $V$; keep the current
   choice unless strictly beaten.
4. Repeat until nothing changes (capped at `MAX_ROUNDS`). Without A2 the result satisfies
   the Bellman equation $V(s) = c(s) + \sum_{\text{shown}} P(\text{shown} \mid s)
   \min_{s'} V(s')$ and is optimal. With A2, step 3 values staying at $V(s)$ while its true
   worth is $W(s, y)$, so optimality among board-blind policies is not guaranteed; the
   checks confirm the result is no dearer than the no-A2 optimum's policy and than any
   fixed-order plan, both evaluated with A2.

The guide `just combo` prints is `V(s)` per visited state plus which single new hits the
policy declines. Comparing `V(locked)` against `V(current)` is exactly the "lock it or
start over" question.

## Remaining spend

`remaining` reports, for every state under a fixed policy, the expected remaining spend per
currency and the expected number of resets. With $c(s)$ one reset's price in state $s$
(1 for the reset count), each column solves the chain of the A2 section:

$$V(s) = n_s\, c(s) + \sum_{s'} Q(s \to s')\, V(s').$$

The policy stays the cost-optimal one; the reset count is only evaluated under it, never
optimized. No standard deviation is reported (user decision, 2026-12-04): each phase is
near-geometric with a small success chance, so the deviation is close to the mean itself
and tells the player little.

The lock guide (TUI, [tui.md](tui.md)) shows, per state, the policy's pick after the
no-hit outcome and after every single new hit, with the remaining mean per currency; and
every choice after a multi-hit outcome with its remaining mean and reset count. When even the no-hit
outcome releases a lock, the state is not worth holding and the TUI says so.

## Fixed-order plans

The stage tables chained (stage 1 option `a` on any non-first line, then `b` on the other
non-first line, then `c` on the first line) is one particular policy: lock only the next
planned target on its planned line(s), ignore every other hit, even a complete board shown
early. Each stage starts on an empty board in both models, so its expected cost is exactly
the sum of the three stages' $c \cdot n$ ([model.md](model.md#expected-cost)); the README
shows the cheapest of the orders next to the optimum.

## Assumptions

- **A5 — every line can be locked**, line 1 included (confirmed by the user, 2026-11-16).
  Still a parameter (`lockable_lines`). For the two combinations checked that day the
  optimum skips line-1 hits from the empty state, and from a line-1-locked state releases
  that lock as soon as a line 2/3 hit shows.
- **A6 — only targets are locked.** Locking a non-target to thin the pool is never
  considered.
- **A2** ([domain.md §3.3](domain.md#33-identical-result-reroll)) is modelled with every
  lock state entered on an empty board ([above](#the-identical-result-reroll-a2)).
- **A7 — exchange rate.** `MESO_VALUE` is the user's valuation (2026-11-16: 5,000 fame for
  2.5M meso). It only ranks strategies; it is not a game number.

## Checks

`tools/check.py` §5, under every chart, for positional and per-target goals: the roll
distribution against a literal walk over every (grade, option) of every free line; outcomes
summing to 1; a fixed-order plan equal to the stage-function sum (charts where lines 2/3
match and line 1 is certain); the optimum no dearer than any plan, nor than the no-A2
optimum's policy re-evaluated with A2; the A2 equations ($W$, $S_s$) as literal loops for
the value and for every `remaining` column; no outcome offering a lock set cheaper than the
policy's pick; per-currency spend adding up to the scalar. §5a, on 8-option charts built
from each real chart (two pairs of identical weight rows): the (lock set, board) chain of
the A2 rules, built from a literal walk and solved node by node, equals the values for the
optimal policy and every fixed-order plan, and its survival-curve sum
$\sum_n P(T > n)$ equals the reset count. §5b: uniform per-target grades equal the
positional table goals exactly. The Rust port is held to the Python numbers by
`tests/parity.rs` (goldens from `tools/rust_goldens.py`).
