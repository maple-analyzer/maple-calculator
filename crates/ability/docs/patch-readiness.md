# Patch readiness

Lines 2 and 3 will start rolling legendary options. This document states what that patch
touches, what it must not touch, and how `check.py` proves the difference.

## The patch, as data

Editing the two rows of [line_grade_probability.csv](../data/line_grade_probability.csv) is
the whole change:

```csv
legendary,2,,85.00,15.00,        ->   legendary,2,,70.00,25.00,5.00
legendary,3,,85.00,15.00,        ->   legendary,3,,70.00,25.00,5.00
```

No code edit, no new column, no new file.

## What silently depends on it

Four things follow from those two rows and must be derived rather than written down.

| derived quantity | today | after the patch | where |
| --- | --- | --- | --- |
| which options can sit on lines 2/3 | 36 — the five legendary-only types are impossible there | all 41 | `Chart.lockable` |
| which options can therefore be *locked* there | the same 36 | the same 41 | `stage_three_range`, `stage_two_range` |
| whether a line 2/3 hit counts | `unique` only, since `legendary` has probability 0 | `unique` or `legendary` | `ACCEPTED_GRADES` mask |
| whether locking line 2 differs from locking line 3 | no, the rows are identical | not necessarily | `stage_two_range` enumerates both |

The five options that cannot currently appear on lines 2 or 3 are `attack_speed`,
`level_attack`, `level_magic_attack`, `passive_skill_level` and `multi_target`. They are
never listed in code; `Chart.lockable` recomputes the set from the chart each run.

`ACCEPTED_GRADES` already contains `legendary`. It contributes nothing today because
`w[2][legendary] = 0`, which is exactly why the parameter is safe to leave as-is — the patch
turns it on by itself.

## What must stay out of the code

Restating [problem.md §Generalization requirements](problem.md#generalization-requirements)
in the form the checks enforce:

- no literal `0.15` / `0.85`, and no `== "unique"` grade comparison
- no list of which options exist at which grade
- no assumption that `w[2] == w[3]`
- no assumption that the first line is certainly legendary
- no reliance on stage two being monotone in any one quantity — see
  [lock-range.md](lock-range.md)

## How `check.py` proves it

`just check` runs every check against four charts: the real one, a patched chart where lines
2 and 3 both roll legendary, a patched chart where they roll *different* distributions, and
one where even the first line is no longer certainly legendary.

| check | what it would catch |
| --- | --- |
| stages match a literal transcription of [model.md](model.md) | any vectorization mistake, under every chart |
| lockable sets follow the line-grade chart | a hardcoded option list; the count must go 36 → 41 by itself |
| range endpoints ordered and finite | a lock enumeration that produced nothing, or crossed |
| locking always helps stage three | a sign error in the renormalization |
| stage two covers both lock/roll directions | assuming `w[2] == w[3]`; the two directions must coincide exactly when the rows do, and diverge when they differ |
| every grade column sums to exactly 1 | a bad weight in `option_weight.csv` |
| no hardcoded grade distribution or grade test | the literals above, by grep |

The third chart is the load-bearing one. With lines 2 and 3 given different distributions,
locking line 3 and locking line 2 stop agreeing — by more than a factor of two — so any code
that assumed the two lines were interchangeable fails there rather than shipping a quietly
wrong table.
