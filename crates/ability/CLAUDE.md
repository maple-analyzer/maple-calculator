# CLAUDE.md

Expected-value calculator for MapleStory ability resets. Start at [README.md](README.md);
the model is specified in [docs/model.md](docs/model.md).

## Hard rules

- **`uv run python` is the only way to run Python here** — including throwaway checks.
  Never `python` / `python3` / `.venv/bin/python`, never activate the venv.
- **Never install.** The environment is the user's, managed with `uv`. Third-party packages
  are welcome (numpy, pandas, …) — when one is needed, ask the user to `uv add` it and wait.
  Do not run `uv add`/`uv sync`/`pip install` yourself, and do not edit `pyproject.toml`.
- **Never hardcode game numbers.** Probabilities, grade distributions and costs come from
  `data/*.csv` at runtime. In particular: no literal `0.15` / `0.85`, no `== "unique"`
  grade test, no assumption that lines 2/3 cannot be legendary. See
  [docs/problem.md](docs/problem.md#generalization-requirements).
- **CSV is the single source of truth.** Do not restate a CSV's numbers in Markdown or in
  Python literals. Docs link to the file.
- **Key on `option_key`, never on `option_ko`.** Korean names are display text.

## Conventions

- Option probabilities come from `data/option_weight.csv` (exact integer weights, columns
  sum to 1 by construction). `option_probability.csv` is the audit copy of the published
  percents; the loader checks the weights round back to it. Never renormalize.
- Blank CSV cell = option unavailable at that grade = `0.0`.
- Which lines exist, which options can sit on them, and which can be locked there are all
  **derived from the chart**, never listed. See [docs/patch-readiness.md](docs/patch-readiness.md).
- Vectorize with `numpy`; the stage one sum is `O(|G|²·|O|²)` and should be matrix
  products, not nested Python loops.

## Glossary

User shorthand, as used in conversation:

| shorthand | option | `option_key` |
| --- | --- | --- |
| 보공 | 보스 몬스터 공격 시 데미지 % 증가 | `boss_damage` |

## Language

- Anything the user reads — terminal replies, summaries, changelogs, PR descriptions — in
  **Korean**.
- Everything else — these docs, specs, code, comments, commit messages — in **English**.
  Korean stays only where it is data (option names).

## Output

`just main` runs `uv run python main.py`, which writes `table.md` — expected fame per
option per stage, at list price and at 반값 이벤트 price (a cost multiplier, not a
second price table). Full contract in [docs/output.md](docs/output.md).

## Checks

`just check` runs `check.py`: every stage against a literal transcription of
[docs/model.md](docs/model.md), under the real chart and three hypothetical patched charts
(lines 2/3 rolling legendary, lines 2/3 differing from each other, line 1 no longer certain).
Run it after touching `main.py` or any CSV. Adding a stage means adding its brute-force
twin there too — that cross-check is the only thing standing between a vectorization slip
and a silently wrong table.

## Validation

Compare results against [docs/reference.md](docs/reference.md). Our values should sit a few
percent below the reference; a gap beyond ~5% (excluding `boss_damage`, whose reference row
uses probabilities that disagree with the official table) means our bug. Never adjust the
model to match the reference exactly — it uses two-decimal-rounded probabilities and
ignores the exclusion rule, as its author states.

The reference sheet lives at `docs/assets/ref.md`. Check claims about it by re-deriving its
cells arithmetically across the whole table, not by reading individual numbers — it contains
both genuine input errors and transcription slips, and only the sweep separates them.
