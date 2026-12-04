# Patch readiness

A game patch should be a CSV edit, not a code edit. This document lists what the code derives
from the chart instead of listing, and how `check.py` enforces it. The rules themselves are
[problem.md §Generalization requirements](problem.md#generalization-requirements).

The 고급 어빌리티 재설정 patch (2026-09) was the first test: it added a reset type and a
currency rather than new values for the existing reset, so the loader and renderer needed a
`reset_type` key and a currency axis; the stage math needed no change. The lesson is in
[data.md](data.md#conventions): a schema change lands with its loader change, and the loader
rejects duplicate keys.

## Derived, never listed

| derived quantity | `normal` | `advanced` | where |
| --- | --- | --- | --- |
| which options can be locked on lines 2/3: those the line rolls at a grade the goal accepts there | 36 — the options with a `unique` cell; the legendary-only types are impossible there | all 41 — every option has a `legendary` cell | `Chart.lockable` |
| whether a line 2/3 hit counts | `unique` only, since `legendary` has probability 0 | `unique` or `legendary` | goal mask (`GOALS`) |
| whether locking line 2 differs from locking line 3 | no, the rows are identical | no, the rows are identical | `stage_two_range` enumerates both |

The legendary-only types are never named in code; `Chart.lockable` recomputes them from the
chart and the goal's accepted grades each run. The stage tables then keep only the
`TARGET_OPTIONS` among them (`lock_pool`: 10 on `normal`, 11 on `advanced`), a display
decision about what players lock, not game data
([model.md](model.md#the-locked-types-are-a-range-not-a-constant)). Every stage function takes a `Chart` and nothing else about the game.

## How `check.py` proves it

`just check` runs every check against the real `normal` and `advanced` charts plus three
hypothetical ones: lines 2 and 3 both rolling legendary, lines 2 and 3 rolling *different*
distributions, and line 1 no longer certainly legendary.

| check | what it would catch |
| --- | --- |
| stages match a literal transcription of [model.md](model.md) | any vectorization mistake, under every chart |
| lockable sets follow the line-grade chart and the accepted grades | a hardcoded option list, or a lock candidate the goal would never keep |
| range endpoints ordered and finite | a lock enumeration that produced nothing, or crossed |
| locking always helps stage three | a sign error in the renormalization |
| stage two covers both lock/roll directions | assuming `w[2] == w[3]`; the directions must coincide exactly when the rows do, and diverge when they differ |
| every grade column sums to exactly 1 | a bad weight in `option_weight.csv` |
| loader rejects duplicate key rows and a reset type missing from one CSV | a schema change that silently overwrites prices |
| no hardcoded grade distribution, grade test, reset type or currency | the literals, by grep |

The "lines differ" chart is the load-bearing one: there, locking line 2 and locking line 3
disagree by more than a factor of two, so code that assumed the lines interchangeable fails
instead of shipping a quietly wrong table.
