# Problem statement

We want, for each option type `T`, the **expected fame cost of obtaining `T` on a given
line at a given grade**, by repeatedly resetting a `legendary` ability until it appears.

Every roll is i.i.d. and the player rerolls until success, so for a per-roll success
probability `p` and a per-roll cost `c`:

```
E[fame] = c / p          (geometric, mean 1/p rolls)
```

The whole project therefore reduces to computing `p` correctly for three stages.

## Target grade set

Lines 2 and 3 are accepted at **unique or better**. This is expressed as a parameter, an
*accepted grade set*, currently `{unique, legendary}` — not as an `== unique` test.
When the patch adds `legendary` to lines 2/3, the same set already covers it.
`epic` is explicitly *not* accepted (the reference sheet's "에픽 + 유니크" columns are
out of scope).

## The three stages

Notation: `L1/L2/L3` are the three lines. Cost column is from `reset_cost.csv`,
ability grade `legendary`.

They are numbered in the order a player rolls them, which is also the order of increasing
lock count and increasing price.

| stage | function | Locked | Rerolled | Cost/roll | Success condition |
| --- | --- | --- | --- | ---: | --- |
| **1단계** | `stage_one` | — | L1, L2, L3 | 8,000 | L2 **or** L3 draws `T` at an accepted grade |
| **2단계** | `stage_two` | one of L2/L3 | L1 + the other of L2/L3 | 11,000 | the rerolled L2/L3 line draws `T` at an accepted grade |
| **3단계** | `stage_three` | L2, L3 | L1 | 16,000 | L1 draws `T` (always `legendary`) |

### Why these three

They are the three moves an actual player makes, in order:

- **1단계 is the opening move** — nothing worth keeping yet, roll freely and take a hit on
  either L2 or L3.
- **2단계 is the middle move** — the line won in stage 1 gets locked; the other is hunted.
  Note the cost is 11,000 (**one** lock), which means **L1 is rerolled too and its legendary
  option is lost each roll**. That is deliberate: at this stage L1 has not been secured yet,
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

The API accepts them directly (`stage_three`, `stage_two`). A generated table cannot know a
particular player's, and the choice moves the answer measurably, so the table enumerates
every admissible lock choice and reports the resulting range instead of assuming one —
[lock-range.md](lock-range.md). An empty exclusion set is *not* used as a stand-in: it is
not a reachable game state. The reference sheet did use it; see [reference.md](reference.md).

## Generalization requirements

Hardcoding any of the following is a bug:

1. the `15% / 85%` grade split of lines 2 and 3 — read `line_grade_probability.csv`;
2. "lines 2/3 can never be legendary" — adding a number to that CSV must be sufficient to
   make legendary L2/L3 computable, with no code change;
3. the accepted grade set `{unique, legendary}` — it is a parameter;
4. the reset costs — read `reset_cost.csv`;
5. the option list or its probabilities — read `option_weight.csv`;
6. which option types can sit on, and therefore be locked on, a given line — derive it from
   the line's grade distribution;
7. that lines 2 and 3 are interchangeable — they share a row today, not by definition.

[patch-readiness.md](patch-readiness.md) turns this list into executable checks.

Intentionally fixed (documented, not accidental):

- the ability grade is `legendary`;
- L1 is drawn at `legendary` — though this too comes from the CSV, so it costs nothing to
  keep general;
- stage three locks every line but the first, and stage two locks exactly one of them — derived from
  the line set, not written as `{2, 3}`.
