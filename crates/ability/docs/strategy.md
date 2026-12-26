# Strategy for a set of target options

The stage tables ([model.md](model.md)) price one option at a time. A player usually wants a
**set** of options, e.g. 패시브 / 보공 / 상추뎀 on a 레/레/레 ability, and does not care which
one shows first. This document specifies the cheapest way to complete such a set, and its
expected cost. Code: `ability/strategy.py` (Rust port: `src/strategy.rs`); the lock guide
TUI (`just tui`); README rows:
[option-selection.md](option-selection.md#combinations).

## Inputs

| input | meaning |
| --- | --- |
| chart | one reset type's `Chart` (`load_chart`) |
| goal | which grades count, per (line, target) — positional or per-target, below |
| targets | 1 to (number of lines) distinct `option_key`s |
| floors | per target, the lowest value that counts; none = any value (below) |
| prices | per locked-line count, per currency, after the cost mode's multiplier |
| meso value | meso worth of one unit of each currency (`MESO_VALUE`) |

The ability is complete when every target is **shown at once**, each on a distinct line at a
grade that counts for it there. Which target ends on which line is free.

The goal is an acceptance table `accept[line][target][grade]` (`strategy.Accept`). Two ways
to fill it:

- **Positional** (`st.positional`): a goal in `GOALS` names accepted grades per line, and
  every target is held to its line's grades. The README's 옵션 조합 table uses it.
- **Per-target** (`st.grade_or_above`): each target has one grade from `TARGET_GRADES`, the
  same on every line, and counts **at that grade or any higher one** (user decision,
  2026-12-08, reversing the exact-grade rule of 2026-12-02: a player asking 유니크 보공 is
  as happy with 레전드리 보공). Grade order is the chart's column order, low to high. The
  lock guide uses it, e.g. 패(레)/보(유)/상(유). All `legendary` under `advanced` is exactly
  레/레/레. A one-legendary goal under `normal` puts that target on line 1 (the only line
  rolling legendary) and the others on lines 2/3: a `unique` target showing on line 1
  counts, but locking it there leaves the legendary target no line, so the goal costs what
  it did under the exact-grade rule. A goal with no `legendary` target is refused
  (`Session::new`; user decision, 2026-12-08): line 1 always rolls `legendary`, so the
  finished ability always has a legendary line and the player names it. A `unique` target under `advanced` also counts on a line 2/3 that rolls
  `legendary`. A grade's values all lie above a lower grade's (the loader asserts it), so
  "grade or above" is "value at least the grade's lowest".

### A lowest wanted value

A target may also ask for a value: it then counts only when its value is at least its
**floor** (`build(..., floors=)`; user decision, 2026-12-08: reaching the floor is the whole
goal, a higher value is worth nothing more). The grade rule above still applies first:
a floor inside the asked grade's range leaves every higher grade counting whole. A
floor adds no state: where the target shows at a grade that counts, the share
$P(\text{value} \ge \text{floor} \mid \text{option}, \text{grade})$ of it is a hit and the rest is
not (`counting`), and a lock holds a hit as before. The lowest value of the grade as floor is
the same goal as no floor. The website asks each target for a floor, beside its option
(`floor<slot>`, `crates/maple-wasm/src/ability_page.rs`); the TUI does not, and asks no value.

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
free lines' options in Python, a plain recursive walk in Rust.

## The identical-result reroll (A2)

A reset never shows the same options and values on its free lines as the ones on display
([domain.md §3.3](domain.md#33-identical-result-reroll)). The model (user decisions,
2026-12-04 and 2026-12-08):

1. **Only lock states that reroll one line model it** (`REROLL_FREE_LINES`). With more free
   lines a repeat is too rare to matter, and those states are plain: a reset costs
   $c$ and shows outcome $g$ with $P(g)$, whatever was on display.
2. **Such a state is entered on an empty board.** The free line's option and value are
   unknown to the model when the lock set is first taken or changed (the player runs 자동
   재설정 and only sees the roll that stops it), so the first roll after entering is never
   blocked.
3. **While the lock set stays the same**, A2 applies exactly: each roll is conditioned on
   the board before it, the free line's (option, value).
4. **Choices compare the values of the lock sets as entered**, $V(s')$ for every option
   $s'$, staying included. No choice depends on the board, so the policy maps
   (state, shown) to a lock set: no junk input, no tie rule.

Per state $s$ with price $c$: $\text{leave}$ is the mass of the outcomes whose pick changes
the lock set. A visit to $s$ costs $n_s$ resets and moves on with weights $Q$,

$$n_s = \frac{1 - R_s}{\text{leave}}, \qquad Q(s \to s'_g) = \frac{P(g)}{\text{leave}}
\ \text{(leaving } g \text{ only)}, \qquad V(s) = n_s\, c(s) + \sum_{s'} Q(s \to s')\, V(s'),$$

with $V = 0$ for a complete board. $R_s = 0$ where A2 is not modelled. Where it is, a board
is one (option, grade, value) cell of the free line, so it shows exactly one outcome, and
$R_s = \sum_{x \text{ stays}} P(x)^2$ is the chance two resets show the same board the policy
stays on (`roll_repeats`). Derivation: from a board $x$ the policy stays on, the next reset
shows $y \ne x$ with $P(y)/(1 - P(x))$, so
$W(s, x) = c + [S_s - P(x)\,W(s, x)] / (1 - P(x))$ with
$S_s = \sum_{y \text{ stays}} P(y)\,W(s, y) + \sum_{g \text{ leaves}} P(g)\,V(s'_g)$. That
gives $W(s, x) = c\,(1 - P(x)) + S_s$, and substituting,
$S_s\,\text{leave} = c\,(1 - \text{leave} - R_s) + \sum_{g \text{ leaves}} P(g)\,V(s'_g)$;
$V(s) = c + S_s$ is the chain above.

Rule 2 forgets what the free line showed when the lock set changes, and rule 1 drops the
rule elsewhere. The real game does neither; how close the model stays to it is measured in
[verify.md](verify.md).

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
   \min_{s'} V(s')$ and is optimal. Where A2 is modelled, step 3 values staying at $V(s)$
   while its true worth is $W(s, y)$, so optimality among board-blind policies is not
   guaranteed; the checks confirm the result is no dearer than the no-A2 optimum's policy
   and than any fixed-order plan, both evaluated with A2.

Comparing `V(locked)` against `V(current)` is exactly the "lock it or start over" question
the lock guide answers per outcome.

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
every choice after a multi-hit outcome with its remaining mean and reset count. A new hit no
board can be completed with (locked alone, it leaves some target without a line) is shown as
no hit: outcomes differing only in such hits are one row (`Session::single_hits`, user
decision, 2026-12-27). The model itself keeps them. A target is coloured by the lowest
counting grade its line can show (`Session::grade_on`). When even the no-hit
outcome releases a lock, the state is not worth holding and the TUI says so.

## Fixed-order plans

The stage tables chained (stage 1 option `a` on any non-first line, then `b` on the other
non-first line, then `c` on the first line) is one particular policy: lock only the next
planned target on its planned line(s), ignore every other hit, even a complete board shown
early. Both models apply A2 to the same stage in the same way, so its expected cost is exactly
the sum of the three stages' $c \cdot n$ ([model.md](model.md#expected-cost)); the README
shows the cheapest of the orders next to the optimum.

## Assumptions

- **A5 — every line can be locked**, line 1 included (confirmed by the user, 2026-11-16).
  Still a parameter (`lockable_lines`). For the two combinations checked that day the
  optimum skips line-1 hits from the empty state, and from a line-1-locked state releases
  that lock as soon as a line 2/3 hit shows.
- **A6 — only targets are locked.** Locking a non-target to thin the pool is never
  considered.
- **A2** ([domain.md §3.3](domain.md#33-identical-result-reroll)) is modelled in the lock
  states that reroll one line, each entered on an empty board
  ([above](#the-identical-result-reroll-a2)).
- **A7 — exchange rate.** `MESO_VALUE` is the user's valuation (2026-12-08: 10,000 fame for
  4M meso). It only ranks strategies; it is not a game number.

## Checks

`tools/check.py` §5, under every chart, for positional and per-target goals, the latter
with and without floors: the roll distribution against a literal walk over every
(grade, option) of every free line; outcomes summing to 1; a fixed-order plan equal to the
stage-function sum (charts where lines 2/3 match and line 1 is certain); the optimum no
dearer than any plan, nor than the no-A2 optimum's policy re-evaluated with A2; the
equations as literal loops, board by board (option and value) where A2 is modelled, for the
value and for every `remaining` column; no outcome offering a lock set cheaper than the
policy's pick; per-currency spend adding up to the scalar. §5a, on 8-option charts built
from each real chart: the (lock set, board) chain of the A2 rules, built from a literal walk
and solved node by node, equals the values for the optimal policy and every fixed-order
plan, and its survival-curve sum $\sum_n P(T > n)$ equals the reset count. §5b: uniform
per-target grades equal the positional table goals exactly. §5c: the lowest value as floor
equals no floor, and a higher floor is never cheaper. §5d: a target counts at its grade
and every higher one and nowhere else, can be held wherever its line rolls such a grade,
and asking a lower grade is never dearer. The Rust port is held to the Python numbers by
`tests/parity.rs` (goldens from `tools/rust_goldens.py`).
