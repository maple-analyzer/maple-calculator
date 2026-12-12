# 놀긍작: the model

The game rules and the assumptions the user settled are in [info.md](info.md#놀긍작). This is
how [src/chaos.rs](../src/chaos.rs) turns them into an optimal strategy.

## Inputs

The 놀긍's success chance and price are typed by the player (a 100% scroll, a free one at 0
meso), starting at the row of `chaos.csv`; `ChaosConfig::rate` keeps the chance in thousandths of
a percent. A chance of 0% or over 100% is refused (`ChaosError::BadRate`). At 100% nothing fails,
so no white is ever used; `sure_scroll_never_whites` checks it.

## Score

The player gives a weight (스탯 효율) to each of STR, DEX, INT, LUK, 공격력 and 마력, with up to
three decimals, and a target score. A success raises each stat by an independent draw from
`chaos_gains.csv`; the score gained is the weighted sum.

Weights are kept in thousandths and divided by their greatest common divisor `g`, so a score
is a whole number of *units* (`g` each): weights 1 and 3.5 give units of 0.5. The target in
units is `ceil(target / g)`; a typed current score is `floor(score / g)` units. The gain of one
success in units is the convolution of each weighted stat's draw. A gain at or past the
target is kept in the target's own cell: the run ends there whatever came before, and the
vector stays no longer than the goal, however the weights compare.

## States and actions

A level is (free whites left, free innocents left), as in the 주흔 solver. Within it a state is
(successes s, failures f, score x) with x below the target; reaching the target ends the run.
After s successes x is at most `s * top_gain`, so higher scores are never stored.

| action | when | cost | to |
| --- | --- | --- | --- |
| attempt | a slot is open | one 놀긍 | w.p. p: (s+1, f, x+k) with chance gain[k]; else (s, f+1, x) |
| white | no slot open, f > 0 | one white | (s, f-1, x) |
| innocent | not at (0, 0, 0) | one innocent | (0, 0, 0) |

At (n, 0, x) below the target only innocent is left.

The 주흔 solver's argument that a white is best kept until no slot is open holds unchanged: the
score does not enter it.

## Solving

- Successes only grow, so one pass with s descending, then f descending, finds what each action
  needs, except two loops.
- **Paid white**: white then attempt, returning on failure, is solved in closed form.
- **Paid innocent**: it returns to the start of the same level. Under a fixed policy every
  state's value is linear in what resetting costs, V = A + c·R, with c the chance of resetting
  before the target. One pass with a marker in the free-innocent component (empty on a level
  whose innocents are paid) reads A and c at once; the start's own value then fixes R, and every
  state follows without another pass. Policy iteration improves the policy until it stops
  changing (or, against ties, the start's total stops falling). In the second case the result
  is the greedy pass under that last reset, not the last evaluated policy: a state the start
  cannot reach (every failure of a 100% 놀긍) moves no total, so the evaluated policy can keep
  its starting actions there, while the greedy pass is optimal at every state.
- **Ties**: options within rounding of each other (1e-9 of the total) tie, however the sums
  were added, and innocent wins a tie (attempt and white are never both legal). Ties are real
  when 놀긍 cost nothing: resetting an item that can no longer reach the target now or after
  going on costs the same. Innocent then reads as the table does for the smallest 놀긍 price:
  going on for nothing is not advice.
- **Levels**: solved row by row. A level needs the level with one white fewer in full, and only
  the start of the level with one innocent fewer, so two levels are kept at a time.
- Costs are kept per component (놀긍, free and paid whites, free and paid innocents), so the same
  pass gives the expected count of each. The total is their dot product with the meso prices.

## The shape of the policy

The score never lowers what is left to pay, and the innocent's value does not depend on it. So
at each (s, f) the best action is "innocent below some score, go on (attempt or white) from it".
The policy table shows that score per cell. `tests/chaos_checks.rs` checks the shape over a
sweep of inputs, because the table relies on it.

## Limits

- **Free items**: at most `MAX_CHAOS_FREE_ITEMS` free whites (and, separately, innocents). Every
  pair of counts is a level, each the size of the whole state space.
- **Target**: at most `MAX_TARGET_UNITS` units.
- **Chance**: a target that a run of `n` successes reaches with chance below
  `MIN_ROUND_CHANCE` is refused, since its expectation would be astronomical.

## Checks

`tests/chaos_checks.rs`:

- **Brute force**: value iteration over the same states on small items, independent of the
  pass order and loop formulas.
- **Monte Carlo**: playing the optimal policy reproduces its expected cost.
- **Shape**: the threshold shape above, over a sweep of inputs.
- **Options**: the chosen option's total is the state's value.
- **Sure-success limit**: a 100% scroll that gains a fixed amount matches a closed form.
- **100% 놀긍**: no white in any state without a failure, free whites change nothing, and a small
  item matches brute force, at a price and at 0 meso.
