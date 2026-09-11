# Probability model

Read [domain.md](domain.md) (mechanics, assumptions A1–A3) and [problem.md](problem.md)
(the three stages) first.

## Notation

| symbol | meaning | source |
| --- | --- | --- |
| `O` | set of option types (41) | `option_probability.csv` |
| `G` | option grades, `{rare, epic, unique, legendary}` | — |
| `q[o][g]` | P(option `o` \| grade `g`), exact, `Σ_o q[o][g] = 1` | `option_weight.csv` |
| `w[i][g]` | P(line `i` has grade `g`), ability grade `legendary` | `line_grade_probability.csv` |
| `G⁺` | accepted grades for lines 2/3 — currently `{unique, legendary}` | parameter |
| `c(k)` | fame per reset with `k` locked lines — 8,000 / 11,000 / 16,000 | `reset_cost.csv` |
| `T` | the target option type | parameter |
| `K` | set of locked option types (possibly empty) | parameter |

Blank cells in the CSVs are `0`.

### The exclusion-aware draw

Per [domain.md §3.2](domain.md#32-renormalization):

```
d(o | g, E) = 0                                     if o ∈ E
            = q[o][g] / (1 - Σ_{e ∈ E} q[e][g])     otherwise
```

`E` is the set of option types already fixed (locked) or already drawn by an earlier line.
`d(· | g, E)` is a proper distribution over `O \ E`.

### Expected cost

Rolls are i.i.d.; the number of rolls until the first success is geometric, so for a
per-roll success probability `p` and cost `c`:

```
E[fame] = c / p
```

All three stages below compute `p`; `E` follows immediately.

---

## Stage one — unique-or-better on line 2 **or** line 3, nothing locked

All three lines reroll, resolved in order 1 → 2 → 3, each excluding what came before.
`T` cannot appear twice, so "L2 hits" and "L3 hits" are mutually exclusive and we may add.

```
p₁ = Σ_{g₁} w[1][g₁] · Σ_{o₁ ∈ O, o₁ ≠ T} d(o₁ | g₁, ∅) · [ h₂(o₁) + h₃(o₁) ]

h₂(o₁) = Σ_{g₂ ∈ G⁺} w[2][g₂] · d(T | g₂, {o₁})

h₃(o₁) = Σ_{g₂ ∈ G} w[2][g₂] · Σ_{o₂ ∉ {T, o₁}} d(o₂ | g₂, {o₁})
         · Σ_{g₃ ∈ G⁺} w[3][g₃] · d(T | g₃, {o₁, o₂})

E₁ = c(0) / p₁ = 8,000 / p₁
```

- `o₁ ≠ T`: if line 1 already took `T`, no other line can have it — that roll fails.
- `h₂` requires `g₂ ∈ G⁺`; a line 2 that draws `T` at an unaccepted grade is a failure
  *and* blocks line 3, which is why `h₃` sums `o₂` over `O \ {T, o₁}`.

Cost: `O(|G|² · |O|²)` ≈ 27k terms. Express it as numpy matrix products over the
`(|O| × |G|)` probability matrix rather than nested Python loops.

---

## Stage two — unique-or-better on the remaining line 2/3, one locked

One of L2/L3 is locked and holds a known type `k` (`K = {k}`). The rerolled lines are L1
and the other of L2/L3 — call it `f`. Free lines resolve in line order, so L1 first,
then `f`.

```
p₂ = Σ_{g₁} w[1][g₁] · Σ_{o₁ ≠ T} d(o₁ | g₁, K) · Σ_{g_f ∈ G⁺} w[f][g_f] · d(T | g_f, K ∪ {o₁})

E₂ = c(1) / p₂ = 11,000 / p₂
```

`f` ranges over the non-first lines, and which one is locked is the player's choice, so both
assignments are evaluated. `w[2][·]` and `w[3][·]` are identical rows today, so the two
agree; they will not once lines 2 and 3 diverge, and the implementation indexes the real row
rather than assuming otherwise.

---

## Stage three — legendary option on line 1

L2 and L3 are locked (`K = {k₂, k₃}`), only L1 is rerolled. Its grade is whatever
`w[1][·]` says (today: `legendary` with probability 1).

```
p₃ = Σ_{g ∈ G} w[1][g] · d(T | g, K)

E₃ = c(2) / p₃ = 16,000 / p₃
```

With `K = ∅` this collapses to `c(2) / q[T][legendary]`, which is what the reference sheet
computed.

---

## The locked types are a range, not a constant

`K` is an input, and a table cannot know a particular player's. It also matters: the choice
moves the answer by 6–8% in stage 3 and 3–4% in stage 2. Rather than pick a representative `K`, the
table enumerates every admissible one and reports the resulting min and max.

Both endpoints are attained by real lock choices, but the interior is not continuous — each
option has only 8–13 attainable values. Stage two is also **not** monotone in any single
property of the locked type, so the range cannot be obtained by evaluating the formula at a
"best" and "worst" correction factor. [lock-range.md](lock-range.md) works this out.

---

## Relationship to the reference sheet

The reference sheet ([reference.md](reference.md)) used a simpler model:

```
ref₃ = 16,000 / p̂[T][legendary]
ref₁ =  8,000 / (2 · ŵ_unique · p̂[T][unique])
ref₂ = 11,000 / (     ŵ_unique · p̂[T][unique])
```

where `p̂` is the probability printed in the sheet rounded to two decimals and
`ŵ_unique = 0.15`. Two things are missing versus the model above:

1. **No exclusion/renormalization.** Every `d(· | g, E)` is replaced by bare `q[o][g]`.
   This understates `p`, so it *overstates* the expected cost. The sheet's author says so
   explicitly — see [reference.md](reference.md#the-authors-own-caveat).
2. **`2 · p` instead of the exact two-line probability.** Linear in the number of chances,
   ignoring that the two lines interact. Slight overstatement of `p`.

(1) dominates (2), so the exact values should land a few percent **below** the reference
for stages 1 and 2, and below it for stage 3 whenever locked types are supplied. With no
locked types supplied, stage 3 reduces to `ref₃` and should agree to within the two-decimal
rounding.
Matching the reference to the last digit is not a goal; being inside a few percent of it is
the sanity check.

## Extension points

| change | what to touch |
| --- | --- |
| legendary appears on lines 2/3 | `line_grade_probability.csv` rows `legendary,2` / `legendary,3` — nothing else; see [patch-readiness.md](patch-readiness.md) |
| accept epic as well | pass `G⁺ = {epic, unique, legendary}` |
| a new option type, or a probability revision | `option_probability.csv` |
| a cost revision | `reset_cost.csv` |
| non-legendary ability grade | `w`/`c` lookups already key on ability grade; widen the entry point |
