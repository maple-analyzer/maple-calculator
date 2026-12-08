# Data files

## Storage strategy

**CSV under `data/` is the single source of truth. Markdown never duplicates a number that
lives in a CSV — it links to the file instead.**

One copy means a patch is one reviewable CSV diff, and `pandas` reads it directly.
Markdown tables are fine for *derived* data the code never reads back; a rendered *input* table must be generated, not hand-kept.

## Conventions

- **Units: percent, exactly as published.** `4.1705` means 4.1705%. Divide by 100 at load
  time, in one place. Keeping the published digits makes a CSV diff directly checkable
  against the official page.
- **Blank cell = the option does not exist at that grade**, and is read as `0.0`
  (`pandas.read_csv(...).fillna(0.0)`). Blank rather than `0` so "unavailable" stays
  visually distinct from a genuine zero.
- **`option_key` is the stable programmatic ID**; `option_ko` is display text and may be
  re-worded by a patch without breaking anything. Never key on the Korean name.
- Grade names are always the lowercase English `rare` / `epic` / `unique` / `legendary`.
- **A schema change lands in the same commit as the loader change.** The loader builds
  dicts from filtered rows, so a new key column or duplicate key rows can silently overwrite
  instead of failing. Every key below must be checked for duplicates on load.
- **Probabilities come from `option_weight.csv`, not from the published percents.** The
  weights are exact, so no renormalization step is needed; the percent file is the audit
  copy. See [rationalization.md](rationalization.md).

## `data/option_probability.csv`

P(option type | option grade), in percent.

| column | type | notes |
| --- | --- | --- |
| `option_key` | str | stable ID, snake_case, unique |
| `option_ko` | str | official Korean name; quoted when it contains a comma |
| `rare`, `epic`, `unique`, `legendary` | float \| blank | percent; blank = unavailable |

41 rows. This file is **not** what
the calculation reads — it is the audit copy of the disclosure. `ability/chart.py` loads
`option_weight.csv` and refuses to run unless every weight rounds back to the cell here.

## `data/option_weight.csv`

The integer weights recovered from the file above — the exact form of the same chart, and
what the calculation actually uses. Derivation and evidence: [rationalization.md](rationalization.md).

| column | type | notes |
| --- | --- | --- |
| `option_key` | str | same rows, same order, as `option_probability.csv` |
| `rare`, `epic`, `unique`, `legendary` | int \| blank | weight; blank = unavailable |

A grade's probability is `weight / column sum`. Regenerate with `just weights` if the disclosure is revised;
never hand-edit.

## `data/option_value.csv`

P(value | option type, option grade): the disclosure's 옵션 수치 설정 확률 table, one row per
(option, tier), transcribed 2026-12-08.

| column | type | notes |
| --- | --- | --- |
| `option_key` | str | the options of `option_weight.csv` |
| `tier` | int | the row's place in the published table, 1 first; `(option_key, tier)` is the key |
| `probability` | float | percent; an option's tiers sum to 100 |
| `rare`, `epic`, `unique`, `legendary` | int \| blank | the value this tier shows at that grade; blank = unavailable |

Two tiers may show the same value (their probabilities add up), and an option may have one
value only. The loader rejects a duplicate key, tiers that do not sum to 100, a value where
the option chart has no weight (or the reverse), and an option whose values at a higher
grade are not all above those at a lower one: a value then names its grade (confirmed by
the user, 2026-12-08). A higher value is not always the better one (`level_attack` counts
levels per point), so nothing may assume a direction.

Options that pair a second stat (`str_dex`, …) publish a second value in parentheses; it
moves with the first and is not stored. The four options only circulators roll (점프력,
이동속도, 방어력 %, 방어력) are not in the option chart and not here.

## Reset types

Tables that depend on the reset type ([domain.md §1](domain.md#1-structure-of-an-ability))
carry a `reset_type` column. The option chart does **not**: both reset types share it
(verified cell by cell on 2026-09-17). If a future disclosure splits it, the two option
files gain the column too.

## `data/line_grade_probability.csv`

P(option grade | reset type, ability grade, line index), in percent.

| column | type | notes |
| --- | --- | --- |
| `reset_type` | str | `normal` / `advanced` |
| `ability_grade` | str | `epic` / `unique` / `legendary` |
| `line` | int | 1, 2 or 3 |
| `rare`, `epic`, `unique`, `legendary` | float \| blank | percent; each row sums to 100 |

`(reset_type, ability_grade, line)` is a key: the loader must reject a duplicate rather than
let a later row overwrite an earlier one. `advanced` rows exist only for `legendary` — the
only grade whose advanced numbers are known, and the only one in scope.

## `data/reset_cost.csv`

Price per reset, one column per currency.

| column | type | notes |
| --- | --- | --- |
| `reset_type` | str | `normal` / `advanced` |
| `ability_grade` | str | |
| `locked_count` | int | 0, 1 or 2 |
| `fame_cost` | int \| blank | 명성치; blank = this reset does not charge fame |
| `meso_cost` | int \| blank | 메소; blank = this reset does not charge meso |

Rows absent from the file are impossible in game (locking below `unique`). A reset charges
every non-blank currency of its row, all at once. Today meso is blank on every `normal`
row, so `normal` charges fame only.

Event discounts are not stored here; see [output.md](output.md#cost-modes).

## `data/grade_upgrade_probability.csv`

P(ability grade upgrade per reset), in percent. Recorded for completeness; **not used** —
we assume the ability is already legendary. No `reset_type` column while unused.

| column | type |
| --- | --- |
| `from_grade` | str |
| `to_grade` | str |
| `probability` | float |
