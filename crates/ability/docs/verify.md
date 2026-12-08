# Verification in the real game

The lock guide models the identical-result reroll (A2) only where one line is rerolled, and
starts every lock set on an empty board ([strategy.md](strategy.md)). The real game applies
the rule on every reset and remembers the board, options and values, across lock changes.
`verify/` checks the guide against that real game, apart from the shipped program and from
`just check`.

| command | what | cost |
| --- | --- | --- |
| `just verify` | every verified goal (372): exact solve of the real game + Bellman check | ~5.5 min at ~0.15 GB, one process |
| `just verify 10` | the same on the first 10 goals | ~10 s |
| `just verify-toy` | the solver itself: a second solver on toy charts, then one real goal without the solver's savings | toy charts ~2.5 min at ~2.3 GB (measured before the grade rule changed), the real goal ~20 s at ~0.7 GB; one process |
| `just verify-toy 2` | only the first 2 toy goals | ~15 s at ~0.6 GB |
| `just verify-sim` | two goals: the guide's policy played in the real game on the GPU (JAX) | not run since values were added ([todo.md](todo.md)) |

Goals come from `verify/cases.py`: three targets, each at its grade or above, the per-target reset
type, 반값 이벤트 prices, meso-equivalent cost. `all_cases()` is narrower than what the lock
guide offers (user decision, 2026-12-08): three of the `TARGET_OPTIONS` that are not
`HUNTING` (drop rate, meso rate, normal-monster damage), or those three together; one
target at the top grade (any of the three) or all three: 186 goals. Each is verified twice
(user decision, 2026-12-08): asking no value, and asking every target the second-lowest
value of its grade (`FLOOR_STEP`; a target whose grade shows one value asks none), 372 in
all. All `unique`, solvable since a grade or above counts, is not in the list. `CASES`
names the two goals the simulation plays.

Measured 2026-12-08 by `just verify`: the guide's estimate is 0.0012–0.0053% above the real
value of its policy (median 0.0035%); the policy costs the same as the optimum in all 372
goals (within $10^{-6}$); Bellman residuals stay below $10^{-15}$.

`WORKERS` in `verify/exact.py` is 1 on purpose: the machine is shared, and one process
finishes in minutes.

## The exact game

`verify/game.py`. A node is $(L, v, x)$: lock set $L$, the values $v$ its locked lines show,
and the (option, value) tuple $x$ its free lines show. A2 forbids the next roll from
showing $x$ again, so a roll from $(L, v, x)$ draws outcome $(y, h)$ (tuple, hit set) with
probability $P_L(y, h) / (1 - P_L(x))$ for $y \ne x$. Keeping option $o \subseteq L \cup h$
moves to $o$ with every line showing what it shows after the roll: a released line joins
the board with the value it held. A complete board is worth 0.

The value of an outcome, $Q_L(y, h) = \min_o W(o, \dots)$, does not depend on $x$. So per
lock set and locked values one number $T = \sum_e P_e Q_e$ and a per-board correction solve
the game:

$$
W(L, v, x) = \frac{c_L\,(1 - P_L(x)) + T - \text{Lv}(x)}{1 - \text{leave}(x)}
$$

with $\text{Lv}(x)$ the mass-weighted value of the outcomes on board $x$ that leave $L$
and $\text{leave}(x)$ their mass. Gauss–Seidel sweeps over lock sets (largest first)
repeat until every $T$ settles to $10^{-13}$ and no choice changes. Passing the guide's
policy instead of the minimum gives that policy's exact value in the real game; the policy
ignores the board, so the same choice applies on every tuple.

Three symmetries keep it small, none of them an approximation (a three-free-line state of
the `advanced` chart has about 51 million boards; a goal solves in about a second at
~0.15 GB):

- **Values of equal probability.** The values an option shows at a grade with the same
  probability, on the same side of the target's floor, give boards of equal $P$, hits and
  value. They are one class that stands for several boards; the rule still excludes one
  board, so a class of $k$ boards of probability $p$ repeats with $k p^2$, not $(k p)^2$.
- **Options that roll alike.** Options that are not targets and share a weight row and
  their values' probabilities are one kind. A line showing a kind already on $m$ earlier
  lines has $m$ fewer options left, since no option shows twice.
- **Boards with no hit.** With nothing locked, a board showing no target can only be
  rolled again, and nothing carries onto it (a released line shows a target). Such boards
  get no entry: only their total $P$ and total $P^2$ enter $T$.

`Game(problem, price, merge=False)` skips the last two.

## Checks

- **Bellman equations** (`verify/bellman.py`). The sweep's closed form is not reused: from
  the stored $W$, the plain definition is evaluated on every board the game can show (or
  carry over onto),

  $$
  W(L, x) = c_L + \sum_{(y, h):\,y \ne x} \frac{P_L(y, h)}{1 - P_L(x)}\, Q_L(y, h),
  $$

  with $Q$ the best option (optimality equation, for the optimum) or the policy's option
  (evaluation equation, for the guide). The maximum relative residual must stay below
  $10^{-9}$, and for the optimum no option may beat the one taken.
  A board with no entry is rolled again, so its equation holds exactly when $T$ equals
  that sum over every board: checked too.
- **Second solver** (`verify/chain.py`). On toy charts (four to six options with made-up
  values) the same game is built as one explicit Markov chain: the roll walked option by
  option and value by value, no classes or kinds, costs by dense linear solves, policy
  iteration. It must match `verify/game.py` to $10^{-9}$, for the optimum and for the
  guide's policy. The toy charts cover equal and unequal values, floors, a kind on two
  lines and on all three, and both reset types. The dense chain is heavy, so it runs
  apart, under `just verify-toy`.
- **Without the savings.** `just verify-toy` also solves one real goal with
  `merge=False`: every option its own kind, every board its entry. Both values must match
  the merged solve to $10^{-9}$.
- **Simulation** (`verify/sim/`). JAX plays the real game from the rules in
  [domain.md](domain.md) alone (line grade, option at that grade renormalized without the
  options already on the ability, a value, A2 by redrawing an identical tuple, board kept across
  lock changes) with the guide's policy, about a million complete episodes per goal. The
  mean cost must lie within 4 standard errors of the exact value of the guide's policy.

## What a pass means

The exact solver and the Bellman check are what confirm the optimum and the guide's loss;
the toy chain confirms the solver's symmetries. The simulation's 95% interval is about
±0.13%, far wider than the gaps above: it only confirms the game mechanics the exact solver
assumes (exclusion, values, A2, the kept board, prices).
