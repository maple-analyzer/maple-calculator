# Problem statement

We want, for each option type `T`, the **expected cost of obtaining `T` on a given line at
a given grade**, by repeatedly resetting a `legendary` ability until it appears — for each
reset type, in every currency that reset type charges ([domain.md §4](domain.md#4-cost)).
For a *set* of options, see [strategy.md](strategy.md).

The player rerolls until success. Were every roll i.i.d., a per-roll success probability
`p` and a per-roll cost `c` would give

```
E[cost] = c / p          (geometric, mean 1/p rolls)
```

The identical-result reroll ([domain.md §3.3](domain.md#33-identical-result-reroll)) makes
each roll depend on the board before it; [model.md](model.md#expected-cost) turns `p` and
the board odds into the exact expected number of rolls. The project therefore reduces to
computing each roll's odds correctly for three stages. `p` depends
on the reset type (through the line grade distribution) but not on the currency; `c` depends
on both.

## Reset type and currency

The reset type is a **parameter**. One reset charges every currency its row prices, so each
cell reports all of them together (`fame/meso`):

| reset type | currencies charged per reset | line 2/3 grade distribution |
| --- | --- | --- |
| `normal` | fame | no `legendary` |
| `advanced` | fame **and** meso | includes `legendary` |

**Comparing reset types against each other is out of scope** (user decision, 2026-09-17).
Each goal is rendered under the one reset type it is played with (`TABLES` in `ability/config.py`,
user decision 2026-11-16): 레/유/유 under `normal` (`advanced` is plainly dearer for it),
레/레/레 under `advanced` (unreachable under `normal`).

One cross-type fact is still used, as a correctness check rather than a comparison: stage 3
rerolls only line 1, and line 1's row is the same under both reset types
([domain.md §2.2](domain.md#22-option-grade-per-line)), so `p₃` is identical under both for
the same locked types. The reported stage 3 ranges still differ, because `advanced` can lock
more option types.

## Target grade set

What counts as a hit on lines 2/3 is a parameter, an *accepted grade set* — not an
`== unique` test. A goal gives the accepted grades of every line (`GOALS` in `ability/config.py`):
**레/유/유** `{legendary} / {unique} / {unique}` and **레/레/레** `{legendary}` on all three.
The keys are short names for the CLI (`--goal`); every rendered title spells the grades out
(레전드리 / 유니크 / 유니크, via `GRADE_NAMES`).
The stage tables apply the non-first lines' set and require it to be the same on both;
stage 3 does not use it.
`epic` is explicitly *not* accepted (the reference sheet's "에픽 + 유니크" columns are
out of scope).

## The three stages

Notation: `L1/L2/L3` are the three lines. `c(m, k)` is the price of one reset of type
`m` with `k` locked lines, in every currency it charges, from `reset_cost.csv`, ability grade `legendary`.

They are numbered in the order a player rolls them, which is also the order of increasing
lock count and increasing price.

| stage | function | Locked | Rerolled | Cost/roll | Success condition |
| --- | --- | --- | --- | --- | --- |
| **1단계** | `stage_one` | — | L1, L2, L3 | `c(m, 0)` | L2 **or** L3 draws `T` at an accepted grade |
| **2단계** | `stage_two` | one of L2/L3 | L1 + the other of L2/L3 | `c(m, 1)` | the rerolled L2/L3 line draws `T` at an accepted grade |
| **3단계** | `stage_three` | L2, L3 | L1 | `c(m, 2)` | L1 draws `T` (always `legendary`) |

### Why these three

They are the three moves an actual player makes, in order:

- **1단계 is the opening move** — nothing worth keeping yet, roll freely and take a hit on
  either L2 or L3.
- **2단계 is the middle move** — the line won in stage 1 gets locked; the other is hunted.
  Note the price is the **one**-lock price, which means **L1 is rerolled too and its
  legendary option is lost each roll**. That is deliberate: at this stage L1 has not been secured yet,
  and it is what the reference sheet's `한줄 고정 (첫줄 x)` column measures.
- **3단계 is the endgame move** — both good lines are secured and locked, so only the
  legendary first line is being hunted.

Stage 2 does not care *which* of L2/L3 is locked in the sense that the free line is always
"the next line resolved, excluding the locked type and L1's type". It does care which row of
the grade chart that line uses, so both assignments are evaluated — they coincide only while
L2 and L3 share a row. See [patch-readiness.md](patch-readiness.md).

The letters A/B/C appear only in [reference.md](reference.md), where they label the
third-party sheet's columns: 3단계 = A, 1단계 = B, 2단계 = C.

## Known locked options

In stages 2 and 3, the locked lines hold *known* option types, and §3.2 of [domain.md](domain.md)
says those types are excluded (and the pool renormalized) when drawing the free lines.
So the locked types are **inputs** to the calculation, not constants.

`stage_two` and `stage_three` take them directly; the table reports the range over every
admissible choice — [model.md](model.md#the-locked-types-are-a-range-not-a-constant).

## Generalization requirements

Hardcoding any of the following is a bug:

1. any grade split of lines 2 and 3 — read `line_grade_probability.csv`;
2. "lines 2/3 can never be legendary" — it is false under `advanced` and must follow from
   the CSV row, not from code;
3. the accepted grade sets — they are a parameter;
4. the reset costs — read `reset_cost.csv`;
5. the option list or its probabilities — read `option_weight.csv`;
6. which option types can be locked on a given line — derive it from the line's grade
   distribution and the goal's accepted grades there;
7. that lines 2 and 3 are interchangeable — they share a row today, not by definition;
8. the set of reset types — read the `reset_type` values from the CSVs;
9. which currencies a reset type charges — a blank cell in `reset_cost.csv` means not
   charged, so no `if reset_type == "advanced"` currency test;
10. which reset types and currencies a discount event covers — a parameter per
    (reset type, currency), see [output.md](output.md#cost-modes).

[patch-readiness.md](patch-readiness.md) turns this list into executable checks.

Intentionally fixed (documented, not accidental):

- the ability grade is `legendary`;
- L1 is drawn at `legendary` — though this too comes from the CSV, so it costs nothing to
  keep general;
- stage three locks every line but the first, and stage two locks exactly one of them — derived from
  the line set, not written as `{2, 3}`.
