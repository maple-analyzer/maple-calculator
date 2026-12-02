# Probability model

Read [domain.md](domain.md) (mechanics, assumptions A1–A4) and [problem.md](problem.md)
(the three stages) first.

## Notation

| symbol | meaning | source |
| --- | --- | --- |
| `O` | set of option types (41) | `option_probability.csv` |
| `G` | option grades, `{rare, epic, unique, legendary}` | — |
| `q[o][g]` | P(option `o` \| grade `g`), exact, `Σ_o q[o][g] = 1` | `option_weight.csv` |
| `m` | reset type, `normal` / `advanced` | parameter |
| `w[i][g]` | P(line `i` has grade `g`), ability grade `legendary`, reset type `m` | `line_grade_probability.csv` |
| `G⁺` | accepted grades for lines 2/3, one per goal ([problem.md](problem.md#target-grade-set)) | parameter |
| `c(k)` | price per reset with `k` locked lines, reset type `m`, in every currency it charges | `reset_cost.csv` |
| `T` | the target option type | parameter |
| `K` | set of locked option types (possibly empty) | parameter |

Blank cells in the CSVs are `0` — except a blank price, which means that currency is not
charged by reset type `m`.

**Every formula below is for one fixed `m`**, written without the subscript to keep it
readable: `w` means `w_m`. The option chart `q` has no `m` — both reset types share it. `c` is
a bundle (one price per charged currency), and `p` does not depend on the currency, so each
`p` is computed once per reset type and divided into every currency's price.

### The exclusion-aware draw

Per [domain.md §3.2](domain.md#32-renormalization):

```
d(o | g, E) = 0                                     if o ∈ E
            = q[o][g] / (1 - Σ_{e ∈ E} q[e][g])     otherwise
```

`E` is the set of option types already fixed (locked) or already drawn by an earlier line.
`d(· | g, E)` is a proper distribution over `O \ E`.

### Expected cost

Each stage below computes `p`, the success probability of one roll from a fresh board.
Without the identical-result reroll that would be the whole answer, `E[cost] = c / p`.
With it ([domain.md §3.3](domain.md#33-identical-result-reroll), A2) the next roll depends on
the **board** `x`: the option types the stage's free lines show now, as a tuple.

For one stage, over every board `x` of its free lines:

| symbol | meaning |
| --- | --- |
| `P(x)` | P(one roll shows board `x`), every grade summed |
| `s(x)` | the part of `P(x)` that succeeds (the target at an accepted grade) |
| `f(x)` | `P(x) − s(x)` |

A roll from board `x` draws board `y ≠ x` with probability `P(y) / (1 − P(x))`, at the
grades it would have had. A board that repeats in option types is rerolled whatever its
grades, so a board showing the target at an unaccepted grade blocks it on the next roll
(that is the `s(x)` in the denominator below). Expected rolls from a failed board:

```
n(x) = (1 − P(x) + S) / (1 − s(x)),    S = Σ_y f(y) n(y)
```

`S` is one number, so substituting gives it in closed form. The stage **starts on a failed
board drawn like one roll of the stage** (weights `f(x) / (1 − p)`: the board the player
just failed on); the expected number of rolls is then `n = S / (1 − p)`. With
`R = Σ_x P(x)²`, the chance one roll repeats the board before it:

```
n = (1 − R − Σ_x s(x)(1 − P(x))² / (1 − s(x)))  /  ((1 − p) · Σ_x s(x)(1 − P(x)) / (1 − s(x)))

E[cost] = c · n
```

Only boards with `s(x) > 0` enter the two sums, and `R` does not depend on the target.
With every `P(x) → 0` (no reroll), `n = 1/p`. Derivation, from the first line: multiply by
`1 − P(x)` and move `f(x) n(x)` across to get `n(x)(1 − s(x)) = 1 − P(x) + S`; summing
`f(x) n(x)` gives `S`; the two sums are `A = Σ f(1 − P)/(1 − s)` and
`1 − B = 1 − Σ f/(1 − s)`, rewritten so that no `1 − (≈1)` cancels.

---

## Stage one — the target on line 2 **or** line 3 at an accepted grade, nothing locked

"Accepted" means exactly `G⁺`, not "this grade or better": under 레전드리 / 유니크 / 유니크
`G⁺ = {unique}`, so a `legendary` line 2/3 would not count; under 레전드리 / 레전드리 / 레전드리
`G⁺ = {legendary}`.

All three lines reroll, resolved in order 1 → 2 → 3, each excluding what came before.
`T` cannot appear twice, so "L2 hits" and "L3 hits" are mutually exclusive and we may add.

```
p₁ = Σ_{g₁} w[1][g₁] · Σ_{o₁ ∈ O, o₁ ≠ T} d(o₁ | g₁, ∅) · [ h₂(o₁) + h₃(o₁) ]

h₂(o₁) = Σ_{g₂ ∈ G⁺} w[2][g₂] · d(T | g₂, {o₁})

h₃(o₁) = Σ_{g₂ ∈ G} w[2][g₂] · Σ_{o₂ ∉ {T, o₁}} d(o₂ | g₂, {o₁})
         · Σ_{g₃ ∈ G⁺} w[3][g₃] · d(T | g₃, {o₁, o₂})

E₁ = c(0) · n₁        (n from p₁'s boards: lines 1, 2, 3)
```

- `o₁ ≠ T`: if line 1 already took `T`, no other line can have it — that roll fails.
- `h₂` requires `g₂ ∈ G⁺`; a line 2 that draws `T` at an unaccepted grade is a failure
  *and* blocks line 3, which is why `h₃` sums `o₂` over `O \ {T, o₁}`.

Cost: `O(|G|² · |O|²)` ≈ 27k terms. Express it as numpy matrix products over the
`(|O| × |G|)` probability matrix rather than nested Python loops.

---

## Stage two — the target on the remaining line 2/3 at an accepted grade, one locked

One of L2/L3 is locked and holds a known type `k` (`K = {k}`). The rerolled lines are L1
and the other of L2/L3 — call it `f`. Free lines resolve in line order, so L1 first,
then `f`.

```
p₂ = Σ_{g₁} w[1][g₁] · Σ_{o₁ ≠ T} d(o₁ | g₁, K) · Σ_{g_f ∈ G⁺} w[f][g_f] · d(T | g_f, K ∪ {o₁})

E₂ = c(1) · n₂        (boards: line 1 and f)
```

`f` ranges over the non-first lines, and which one is locked is the player's choice, so both
assignments are evaluated. `w[2][·]` and `w[3][·]` are identical rows under both reset types
today, so the two agree; they will not once lines 2 and 3 diverge, and the implementation indexes the real row
rather than assuming otherwise.

---

## Stage three — legendary option on line 1

L2 and L3 are locked (`K = {k₂, k₃}`), only L1 is rerolled. Its grade is whatever
`w[1][·]` says (today: `legendary` with probability 1, under both reset types — so for a
given `K`, `p₃` is the same for both).

```
p₃ = Σ_{g ∈ G} w[1][g] · d(T | g, K)

E₃ = c(2) · n₃        (boards: line 1)
```

With `K = ∅` and no reroll this collapses to `c(2) / q[T][legendary]`, which is what the
reference sheet computed (for `normal`, the only reset type it knew).

---

## The locked types are a range, not a constant

`K` is an input, and a table cannot know a particular player's, so stages 2 and 3 are
reported as the **min and max over every lock choice** the player could have made: every
option that can sit on the locked line(s) **at a grade the goal accepts there**
(`Chart.lockable(line, G⁺)`), and for stage 2 both choices of which non-first line is locked.

A lock holds a hit, and a hit is the goal's grade: the player locks a line because it shows
an option they want at the grade they want. An option the line can only roll at an
unaccepted grade (e.g. an `epic`-only option under 레전드리 / 유니크 / 유니크) is never locked,
so it is not a lock choice (user decision, 2026-12-02). If some locked line has no lock
choice at all (e.g. a `legendary`-only `G⁺` on lines 2/3 under `normal`), the goal is out of
reach and stages 2 and 3 are reported as unreachable (`—`). 최선 is the cheapest, 최악 the dearest. Both endpoints
are real lock choices; values in between are not continuous.

The choices are enumerated rather than derived, because stage 2 is not monotone in any
single property of the locked option, and enumeration is cheap.

`K = ∅` is not used: it is not a reachable state, and since locking only removes competitors
from the pool, it is an upper bound on cost that no real roll attains.

---

## Relationship to the reference sheet

The reference sheet ([reference.md](reference.md)) predates `advanced` and covers `normal`
fame only. Its formulas are in
[reference.md](reference.md#how-these-numbers-were-produced); two things are missing versus
the model above:

1. **No exclusion/renormalization.** Every `d(· | g, E)` is replaced by bare `q[o][g]`.
   This understates `p`, so it *overstates* the expected cost. The sheet's author says so
   explicitly — see [reference.md](reference.md#the-authors-own-caveat).
2. **`2 · p` instead of the exact two-line probability.** Linear in the number of chances,
   ignoring that the two lines interact. Slight overstatement of `p`.
3. **No identical-result reroll.** `c / p` instead of `c · n`: overstates the cost, by ~3%
   in stage three and ~0.1% in stage two.

(1) and (3) dominate (2), so our values land a few percent **below** the reference. Measured
agreement: [reference.md](reference.md#expected-agreement).

## Extension points

| change | what to touch |
| --- | --- |
| a line grade revision within an existing reset type | that reset type's rows in `line_grade_probability.csv` |
| a new reset type | new `reset_type` rows in `line_grade_probability.csv` and `reset_cost.csv`; see [patch-readiness.md](patch-readiness.md) |
| a new currency | a new `*_cost` column in `reset_cost.csv` |
| reset types with different option charts | a `reset_type` column on `option_probability.csv` / `option_weight.csv`, and `q` gains an `m` index |
| accept epic as well | pass `G⁺ = {epic, unique, legendary}` |
| a new option type, or a probability revision | `option_probability.csv`, then `just weights` |
| a cost revision | `reset_cost.csv` |
| a discount event | `EVENT_MULTIPLIER` in `ability/config.py` ([output.md](output.md#cost-modes)) |
| non-legendary ability grade | `w`/`c` lookups already key on ability grade; widen the entry point |
