# Probability model

Read [domain.md](domain.md) (mechanics; the assumption index A1–A7) and [problem.md](problem.md)
(the three stages) first.

## Notation

| symbol | meaning | source |
| --- | --- | --- |
| $O$ | set of option types (41) | `option_probability.csv` |
| $G$ | option grades, $\{$rare, epic, unique, legendary$\}$ | — |
| $q[o][g]$ | $P(\text{option } o \mid \text{grade } g)$, exact, $\sum_o q[o][g] = 1$ | `option_weight.csv` |
| $m$ | reset type, `normal` / `advanced` | parameter |
| $w[i][g]$ | $P(\text{line } i \text{ has grade } g)$, ability grade `legendary`, reset type $m$ | `line_grade_probability.csv` |
| $G^+$ | accepted grades for lines 2/3, one per goal ([problem.md](problem.md#target-grade-set)) | parameter |
| $c(k)$ | price per reset with $k$ locked lines, reset type $m$, in every currency it charges | `reset_cost.csv` |
| $T$ | the target option type | parameter |
| $K$ | set of locked option types (possibly empty) | parameter |

Blank cells in the CSVs are `0` — except a blank price, which means that currency is not
charged by reset type `m`.

**Every formula below is for one fixed $m$**, written without the subscript to keep it
readable: $w$ means $w_m$. The option chart $q$ has no $m$ — both reset types share it. $c$ is
a bundle (one price per charged currency), and $p$ does not depend on the currency, so each
$p$ (and $n$) is computed once per reset type and applied to every currency's price.

### The exclusion-aware draw

Per [domain.md §3.2](domain.md#32-renormalization):

$$d(o \mid g, E) = \begin{cases} 0 & o \in E \\[2pt] \dfrac{q[o][g]}{1 - \sum_{e \in E} q[e][g]} & \text{otherwise} \end{cases}$$

$E$ is the set of option types already fixed (locked) or already drawn by an earlier line.
$d(\cdot \mid g, E)$ is a proper distribution over $O \setminus E$.

### Expected cost

Each stage below computes $p$, the success probability of one roll from a fresh board, and
$E[\text{cost}] = c \cdot n$ with $n$ the expected number of rolls. For stages one and two,
which reroll more than one line, $n = 1/p$: the identical-result reroll is left out there
([domain.md §3.3](domain.md#33-identical-result-reroll), A2).

Stage three rerolls one line, and there the next roll depends on the **board** $x$: the
option and value the free line shows now. A value names its grade, so a board is one
(option, grade, value) cell,

$$P(x) = w[1][g]\; d(o \mid g, K)\; v(x), \qquad v(x) = P(\text{value} \mid o, g)
\text{ from } \texttt{option\_value.csv},$$

and it either shows the target or does not. A roll from board $x$ draws board $y \ne x$ with
probability $P(y) / (1 - P(x))$. With $F$ the failed boards and $S = \sum_{y \in F} P(y)\,n(y)$,
the expected rolls from a failed board are $n(x) = 1 + (S - P(x)\,n(x)) / (1 - P(x))$, that is
$n(x) = 1 - P(x) + S$. The stage **starts on an empty board** (user decision, 2026-12-04):
what the free line shows is unknown when it begins, so nothing blocks its first roll, and

$$n = 1 + S = \frac{1 - R_F}{p}, \qquad R_F = \sum_{x \in F} P(x)^2
= \sum_{o \ne T} \sum_g \big(w[1][g]\, d(o \mid g, K)\big)^2 \sum_{\text{values}} v^2 .$$

$R_F$ is the chance two rolls show the same failed board. With every $P(x) \to 0$ (no
reroll), $n = 1/p$. This is the strategy's rule too: a lock state that rerolls one line is
entered on an empty board ([strategy.md](strategy.md#the-identical-result-reroll-a2)), so a
fixed-order plan costs exactly the sum of its stages.

---

## Stage one — the target on line 2 **or** line 3 at an accepted grade, nothing locked

"Accepted" means exactly $G^+$, not "this grade or better": under 레전드리 / 유니크 / 유니크
$G^+ = \{\text{unique}\}$, so a `legendary` line 2/3 would not count; under 레전드리 / 레전드리 / 레전드리
$G^+ = \{\text{legendary}\}$.

All three lines reroll, resolved in order 1 → 2 → 3, each excluding what came before.
$T$ cannot appear twice, so "L2 hits" and "L3 hits" are mutually exclusive and we may add.

$$p_1 = \sum_{g_1} w[1][g_1] \sum_{o_1 \in O,\ o_1 \ne T} d(o_1 \mid g_1, \emptyset)\,\bigl[h_2(o_1) + h_3(o_1)\bigr]$$

$$h_2(o_1) = \sum_{g_2 \in G^+} w[2][g_2]\, d(T \mid g_2, \{o_1\})$$

$$h_3(o_1) = \sum_{g_2 \in G} w[2][g_2] \sum_{o_2 \notin \{T, o_1\}} d(o_2 \mid g_2, \{o_1\}) \sum_{g_3 \in G^+} w[3][g_3]\, d(T \mid g_3, \{o_1, o_2\})$$

$$E_1 = c(0) \cdot n_1, \qquad n_1 = 1 / p_1$$

- $o_1 \ne T$: if line 1 already took $T$, no other line can have it — that roll fails.
- $h_2$ requires $g_2 \in G^+$; a line 2 that draws $T$ at an unaccepted grade is a failure
  *and* blocks line 3, which is why $h_3$ sums $o_2$ over $O \setminus \{T, o_1\}$.

Cost: $O(|G|^2 |O|^2) \approx$ 27k terms. Express it as numpy matrix products over the
$|O| \times |G|$ probability matrix rather than nested Python loops.

---

## Stage two — the target on the remaining line 2/3 at an accepted grade, one locked

One of L2/L3 is locked and holds a known type $k$ ($K = \{k\}$). The rerolled lines are L1
and the other of L2/L3 — call it $f$. Free lines resolve in line order, so L1 first,
then $f$.

$$p_2 = \sum_{g_1} w[1][g_1] \sum_{o_1 \ne T} d(o_1 \mid g_1, K) \sum_{g_f \in G^+} w[f][g_f]\, d(T \mid g_f, K \cup \{o_1\})$$

$$E_2 = c(1) \cdot n_2, \qquad n_2 = 1 / p_2$$

$f$ ranges over the non-first lines, and which one is locked is the player's choice, so both
assignments are evaluated. $w[2][\cdot]$ and $w[3][\cdot]$ are identical rows under both reset types
today, so the two agree; they will not once lines 2 and 3 diverge, and the implementation indexes the real row
rather than assuming otherwise.

---

## Stage three — legendary option on line 1

L2 and L3 are locked ($K = \{k_2, k_3\}$), only L1 is rerolled. Its grade is whatever
$w[1][\cdot]$ says (today: `legendary` with probability 1, under both reset types — so for a
given $K$, $p_3$ is the same for both).

$$p_3 = \sum_{g \in G} w[1][g]\, d(T \mid g, K)$$

$$E_3 = c(2) \cdot n_3, \qquad n_3 = (1 - R_F) / p_3 \quad (\text{boards: line 1's option and value})$$

With $K = \emptyset$ and no reroll this collapses to $c(2) / q[T][\text{legendary}]$.

---

## The locked types are a range, not a constant

$K$ is an input, and a table cannot know a particular player's, so stages 2 and 3 are
reported as the **min and max over every lock choice** the player could have made: every
option of `TARGET_OPTIONS` (`ability/config.py`, the lock guide's target list) that can sit
on the locked line(s) **at a grade the goal accepts there** (`lock_pool`: `TARGET_OPTIONS`
$\cap$ `Chart.lockable(line, accepted)` with `accepted` $= G^+$), and for stage 2 both choices of which non-first line is
locked. The rest of the 41 options are 꽝 nobody locks, so a lock set holding one is not a
lock choice either (user decision, 2026-12-04). The target itself need not be in the list.

A lock holds a hit, and a hit is the goal's grade: the player locks a line because it shows
an option they want at the grade they want. An option the line can only roll at an
unaccepted grade (e.g. an `epic`-only option under 레전드리 / 유니크 / 유니크) is never locked,
so it is not a lock choice (user decision, 2026-12-02). If some locked line has no lock
choice at all (e.g. a `legendary`-only $G^+$ on lines 2/3 under `normal`), the goal is out of
reach and stages 2 and 3 are reported as unreachable (`—`); likewise if no option of the
list fits there. 최선 is the cheapest, 최악 the dearest. Both endpoints
are real lock choices; values in between are not continuous.

The choices are enumerated rather than derived, because stage 2 is not monotone in any
single property of the locked option, and enumeration is cheap.

$K = \emptyset$ is not used: it is not a reachable state, and since locking only removes competitors
from the pool, it is an upper bound on cost that no real roll attains.

---

## Extension points

| change | what to touch |
| --- | --- |
| a line grade revision within an existing reset type | that reset type's rows in `line_grade_probability.csv` |
| a new reset type | new `reset_type` rows in `line_grade_probability.csv` and `reset_cost.csv`; see [patch-readiness.md](patch-readiness.md) |
| a new currency | a new `*_cost` column in `reset_cost.csv` |
| reset types with different option charts | a `reset_type` column on `option_probability.csv` / `option_weight.csv`, and `q` gains an `m` index |
| accept epic as well | pass $G^+ = \{$epic, unique, legendary$\}$ |
| a new option type, or a probability revision | `option_probability.csv`, then `just weights` |
| a cost revision | `reset_cost.csv` |
| a discount event | `EVENT_MULTIPLIER` in `ability/config.py` ([output.md](output.md#cost-modes)) |
| non-legendary ability grade | $w$ / $c$ lookups already key on ability grade; widen the entry point |
