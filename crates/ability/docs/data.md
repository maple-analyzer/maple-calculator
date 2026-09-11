# Data files

## Storage strategy

**CSV under `data/` is the single source of truth. Markdown never duplicates a number that
lives in a CSV — it links to the file instead.**

Rationale:

- Duplicating a 41 × 4 table in Markdown guarantees drift the moment a patch lands. One
  copy, one place to edit.
- `numpy` / `pandas` read CSV directly; no parser to write, no schema to maintain.
- CSV diffs are readable in `git`, so a probability revision shows up as a one-line diff
  and is reviewable. A pasted Markdown table diff is not.
- The tables are pure numbers keyed by a stable ID — nothing here needs the expressiveness
  of JSON/TOML.

Where a human-readable table genuinely helps (the reference values in
[reference.md](reference.md)), it is *derived* data that is never read back by the code,
so a Markdown table is the right home for it. If a rendered version of an *input* table is
ever wanted in the docs, generate it from the CSV in a script — do not hand-maintain it.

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

41 rows. Column sums: see [domain.md §5](domain.md#5-rounding). This file is **not** what
the calculation reads — it is the audit copy of the disclosure. `main.py` loads
`option_weight.csv` and refuses to run unless every weight rounds back to the cell here.

## `data/option_weight.csv`

The integer weights recovered from the file above — the exact form of the same chart, and
what the calculation actually uses. Derivation and evidence: [rationalization.md](rationalization.md).

| column | type | notes |
| --- | --- | --- |
| `option_key` | str | same rows, same order, as `option_probability.csv` |
| `rare`, `epic`, `unique`, `legendary` | int \| blank | weight; blank = unavailable |

A grade's probability is `weight / column sum`, and the column sum *is* the denominator
(1156 / 1079 / 213 / 1081). Regenerate with `just weights` if the disclosure is revised;
never hand-edit.

## `data/line_grade_probability.csv`

P(option grade | ability grade, line index), in percent.

| column | type | notes |
| --- | --- | --- |
| `ability_grade` | str | `epic` / `unique` / `legendary` |
| `line` | int | 1, 2 or 3 |
| `rare`, `epic`, `unique`, `legendary` | float \| blank | percent; each row sums to 100 |

**This is the file the upcoming patch changes.** Adding legendary to lines 2/3 means
editing `legendary,2` and `legendary,3` and nothing else.

## `data/reset_cost.csv`

Fame per reset.

| column | type | notes |
| --- | --- | --- |
| `ability_grade` | str | |
| `locked_count` | int | 0, 1 or 2 |
| `fame_cost` | int | 명성치 |

Rows absent from the file are impossible in game (locking below `unique`).

## `data/grade_upgrade_probability.csv`

P(ability grade upgrade per reset), in percent. Recorded for completeness; **not used** —
we assume the ability is already legendary.

| column | type |
| --- | --- |
| `from_grade` | str |
| `to_grade` | str |
| `probability` | float |
