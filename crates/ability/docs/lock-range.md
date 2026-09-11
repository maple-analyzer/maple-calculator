# Why stages 2 and 3 are ranges

[model.md](model.md) treats the locked option types `K` as an input. The generated table
cannot know what a particular player has locked, and the answer genuinely depends on it —
so the table reports the **range** of expected costs over every lock choice the player
could have made. Stage one locks nothing and stays a single number.

## The effect is real

Locking a type removes it from the pool, and the remaining probabilities are renormalized
upward ([domain.md §3.2](domain.md#32-renormalization)). Lock a common type and everything
else — including the target — gets a bigger share.

Over the current chart the swing is:

| stage | spread from cheapest to dearest lock choice |
| --- | --- |
| 2단계 | 3.44% – 3.93% |
| 3단계 | 6.05% – 7.57% depending on the target |

Small, but larger than the difference between several of the options themselves, so it is
not noise to be papered over with a single representative number.

## Stage three is monotone; stage two is not

For stage 3 the rerolled line is the first one and the formula collapses to

```
p₃ = Σ_g w[1][g] · q[T][g] / (1 − Σ_{k ∈ K} q[k][g])
```

Under the current chart the first line is certainly legendary, so this is a function of one
scalar — the locked types' combined *legendary* probability — and it increases in it. Lock
the two commonest types and you get the cheapest roll; lock the two rarest and the dearest.

Stage 2 does not work that way. Writing it out with `K = {k}` and `f` the free line:

```
p₂ = Σ_{g_f ∈ G⁺} w[f][g_f] · q[T][g_f] · Σ_{o₁ ∉ {T,k}}  q[o₁][leg] / (1 − q[k][leg])
                                                          · 1 / (1 − q[k][g_f] − q[o₁][g_f])
                                             └── effect ② ──┘   └───── effect ① ─────┘
```

`k` enters through **two different grade columns with opposite signs**:

- **① a larger `q[k][accepted grade]`** shrinks the free line's denominator — the target
  becomes likelier there. This is the helpful effect.
- **② a larger `q[k][first-line grade]`** inflates *every* first-line probability including
  the target's, so the first line steals the target more often. Stage 2 fails when that
  happens,
  so this effect hurts.

Neither cancels the other in general. Sorting the 36 lockable types by their legendary
probability and checking every pair against the resulting `p₂`, **23 of 595 pairs are
inverted** — the ordering is not monotone. Effect ① happens to dominate by roughly 40× on
the current chart, and the legendary and unique columns happen to correlate at 0.92, which
is why the overall direction still matches the naive intuition. The ratio of the two columns
ranges over 0.41–1.27 across options, so that is a property of this data, not of the model.

**Consequence:** there is no single "correction factor" whose minimum and maximum can be
computed up front and fed through the formula twice. The quantity being varied is not
one-dimensional.

## So it is enumerated

It does not need to be monotone, because the choice set is tiny. Lines other than the first
can only hold what their grade distribution can roll, which `Chart.lockable` derives from
the chart:

| stage | choices enumerated | why that many |
| --- | --- | --- |
| 2단계 | 72 | lockable type × which non-first line is the locked one |
| 3단계 | 1,260 | ordered pairs of distinct lockable types, one per non-first line |

Both are matrix operations over the full option set; the whole table builds in well under a
second. Enumerating rather than reasoning about monotonicity is also what makes the code
survive the coming patch — see [patch-readiness.md](patch-readiness.md).

### Both lock/roll directions count in stage 2

Stage 2 locks one of the non-first lines and rerolls the other. The player decides which, so both
assignments are enumerated and the range is their union. Today lines 2 and 3 share a grade
row and the two directions give identical answers. They will not always:

```
lines 2 and 3 alike      lock L3 / roll L2   4,954,371 … 5,146,430
                         lock L2 / roll L3   4,954,371 … 5,146,430

lines 2 and 3 differ     lock L3 / roll L2   3,492,586 … 3,642,447
                         lock L2 / roll L3   1,602,022 … 1,668,928
```

## Is the range exact?

Two different questions, with two different answers.

**Are the endpoints attained?** Yes. Each is produced by enumeration, so each corresponds to
a concrete, nameable lock choice — for target 공격력, the cheapest 3단계 comes from locking
`str` and `dex`, the dearest from locking `crit_rate` and `buff_duration`. These are tight
bounds, not loose ones.

**Is every value in between attained?** No. The value depends on a finite set of choices, so
only finitely many values occur, and far fewer than the number of choices because many
options share a probability (`str`/`dex`/`int`/`luk` are identical, as are the twelve
dual-stat types):

| target | 3단계: choices → distinct values | 2단계: choices → distinct values |
| --- | --- | --- |
| 공격력 | 1,190 → **13** | 70 → **9** |
| 크리티컬 확률 | 1,190 → **11** | 70 → **8** |
| 보공 | 1,190 → **13** | 70 → **8** |

So the interval is the min and max of a short finite list, not a continuum. A player's
actual expected cost is one of those 8–13 values; a number strictly between two of them is
not reachable by any lock choice.

## What this replaces

Earlier the table supplied an empty lock set and printed one value per stage. That value
is not merely imprecise, it is **unreachable**: with nothing locked,
`p₃ = q[T][leg] ≤ q[T][leg] / (1 − s)` for any `s > 0`, so the no-lock figure is a strict
upper bound on cost that no real game state produces. `check.py` asserts this ordering on
every run.
