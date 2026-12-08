# Verification in the real game

> **Out of date since 2026-12-08.** `verify/` still plays the identical-result reroll as it
> was read before: option types only, on every rerolled line. The rule compares options
> **and values** ([domain.md §3.3](domain.md#33-identical-result-reroll)), and the lock guide
> now models it only where one line is rerolled. Until `verify/` is rebuilt on (option,
> value) boards ([todo.md](todo.md)), its numbers below describe the old rule and
> `just verify` compares the guide with the wrong game. `just check` is unaffected.

The lock guide plans with the fresh-board model ([strategy.md](strategy.md)): every lock set
starts on an empty board. The real game remembers the board across lock changes. `verify/`
checks the guide against that real game, apart from the shipped program and from
`just check`.

| command | what | time |
| --- | --- | --- |
| `just verify` | every lock-guide goal (1,020): exact solve of the real game + Bellman check; a second solver on a toy chart | ~30 s (16 processes) |
| `just verify-sim` | two goals: the guide's policy played in the real game on the GPU (JAX) | a few minutes |

Goals come from `verify/cases.py`: three of `TARGET_OPTIONS` at exact grades, the
per-target reset type, 반값 이벤트 prices, meso-equivalent cost. `all_cases()` is every goal
the lock guide offers (1,140 rollable, 1,020 completable); `CASES` names the two the
simulation plays.

Measured 2026-12-04 by `just verify`: the guide's estimate is 0.001–0.009% above the real
value of its policy (median 0.005%); the policy costs the same as the optimum in 989 goals
and at most 0.26% more (normal; `buff_duration` at legendary with two unique targets);
Bellman residuals stay below $10^{-13}$.

## The exact game

`verify/game.py`. A node is $(L, x)$: lock set $L$ and the option tuple $x$ its free lines
show. A2 forbids the next roll from showing $x$ again, so a roll from $(L, x)$ draws
outcome $(y, h)$ (tuple, hit set) with probability $P_L(y, h) / (1 - P_L(x))$ for
$y \ne x$. Keeping option $o \subseteq L \cup h$ moves to $(o, \pi_o(y))$, where
$\pi_o(y)$ is what the roll left on $o$'s free lines; a complete board is worth 0.

The value of an outcome, $Q_L(y, h) = \min_o W(o, \pi_o(y))$, does not depend on $x$. So per
lock set one number $T_L = \sum_e P_e Q_e$ and a per-board correction solve the game:

$$
W(L, x) = \frac{c_L\,(1 - P_L(x)) + T_L - \text{Lv}_L(x)}{1 - \text{leave}_L(x)}
$$

with $\text{Lv}_L(x)$ the mass-weighted value of the outcomes on tuple $x$ that leave $L$
and $\text{leave}_L(x)$ their mass. Gauss–Seidel sweeps over lock sets (largest first)
repeat until every $T_L$ settles to $10^{-13}$ and no choice changes. Passing the guide's
policy instead of the minimum gives that policy's exact value in the real game; the policy
ignores the board, so the same choice applies on every tuple.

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
- **Second solver** (`verify/chain.py`). On a six-option toy chart the same game is built
  as one explicit Markov chain (roll walked option by option, values by dense linear
  solves, policy iteration). It must match `verify/game.py` to $10^{-9}$, for the optimum
  and for the guide's policy.
- **Simulation** (`verify/sim/`). JAX plays the real game from the rules in
  [domain.md](domain.md) alone (line grade, option at that grade renormalized without the
  options already on the ability, A2 by redrawing an identical tuple, board kept across
  lock changes) with the guide's policy, about a million complete episodes per goal. The
  mean cost must lie within 4 standard errors of the exact value of the guide's policy.

## What a pass means

The simulation's 95% interval is about ±0.13% and its two goals lose nothing to the
optimum, so it cannot resolve gaps that small: it confirms the game mechanics the exact solver assumes
(exclusion, A2, the kept board, prices), not the 0.26% bound in
[strategy.md](strategy.md#the-identical-result-reroll-a2). The exact solver and the
Bellman check are what confirm the optimum.
