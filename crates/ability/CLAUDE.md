# CLAUDE.md

Expected-value calculator for MapleStory ability resets. Start at [README.md](README.md);
the model is specified in [docs/model.md](docs/model.md).

## Hard rules

- **`uv run python` is the only way to run Python here** — including throwaway checks.
  Never `python` / `python3` / `.venv/bin/python`, never activate the venv.
- **Never install.** The environment is the user's, managed with `uv`. Third-party packages
  are welcome (numpy, pandas, …) — when one is needed, ask the user to `uv add` it and wait.
  Do not run `uv add`/`uv sync`/`pip install` yourself, and do not edit `pyproject.toml`.
  `uv run` installs from `pyproject.toml` / `uv.lock` on its own when `.venv` is missing or
  out of date; that is uv, not you, and is fine.
- **Never hardcode game numbers.** Probabilities, grade distributions and costs come from
  `data/*.csv` at runtime. In particular: no literal grade split (`0.15` / `0.85` or the
  `advanced` one), no `== "unique"` grade test, no reset-type or currency list, no
  assumption that lines 2/3 cannot be legendary. See
  [docs/problem.md](docs/problem.md#generalization-requirements).
  One authorized exception (user decision, 2026-12-02): `per_target_reset_type` in
  `ability/config.py` and `src/config.rs` names `normal`/`advanced` to pick a per-target
  goal's reset type. Keep it there; do not "fix" it, and do not copy the pattern
  ([strategy.md](docs/strategy.md#per-target-reset-type-a-hardcoded-exception)).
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
- Open work lives in [docs/todo.md](docs/todo.md), open items only, with absolute dates.
  Add an item when it is raised; delete it in the change that finishes it.
- Vectorize with `numpy`; the stage one sum is `O(|G|²·|O|²)` and should be matrix
  products, not nested Python loops.

## Glossary

User shorthand, as used in conversation:

| shorthand | option | `option_key` |
| --- | --- | --- |
| 보공 | 보스 몬스터 공격 시 데미지 % 증가 | `boss_damage` |

## Language

- Anything the user reads — terminal replies, summaries, changelogs, PR descriptions,
  `README.md` — in **Korean**.
- Everything else — these docs, specs, code, comments, commit messages — in **English**.
  Korean stays only where it is data (option names).

## Output

`just main` runs `uv run python main.py`, which writes `table.md` — expected cost per
stage for the options in [docs/option-selection.md](docs/option-selection.md), one section
per (goal, reset type) in `TABLES` (레전드리 / 유니크 / 유니크 · 재설정, 레전드리 / 레전드리 / 레전드리 · 고급 재설정), every charged
currency in one cell (`fame/meso`), at list price and at 반값 이벤트 price (a multiplier per
(reset type, currency)) — and regenerates the README block between the
`<!-- results:* -->` markers (반값 이벤트 only, stages 2/3 at their dearest lock choice, plus
the 옵션 조합 table). Contracts:
[docs/output.md](docs/output.md), [docs/readme-results.md](docs/readme-results.md).

`just combo [--goal 레/레/레] <option_key>...` prints the cheapest strategy for a set of
targets ([docs/strategy.md](docs/strategy.md)). One `advanced` reset charges fame **and**
meso; strategies are ranked by meso-equivalent cost via `MESO_VALUE`. `just guide`
(`tools/guide.py`, questionary prompts) lists, for a chosen state, every lock choice after every
outcome with its remaining mean/std per currency and reset count (`strategy.spread`).

Reset types differ only in data (line grade rows, prices); every reset type goes through the
same `load_chart` → stage functions → renderer path. Never branch on a reset type. (The
per-target reset rule above is the one exception.)

## Layout

`just` runs thin entry points: `main.py` at the root, the rest under `tools/` (`check.py`,
`combo.py`, `guide.py`, `derive_weights.py`), started as `python -m tools.<name>` so the root
is on `sys.path`. The work lives in the `ability/` package, imported by absolute path:

| module | role |
| --- | --- |
| `config.py` | paths and table parameters (`GOALS`, `TABLES`, `EVENT_MULTIPLIER`, `MESO_VALUE`), display names |
| `chart.py` | `data/*.csv` → `Chart` (`load_chart`, `table_chart`) |
| `stages.py` | the three stage probabilities of docs/model.md |
| `pricing.py` | price per reset (`price_table(chart, event)`), meso-equivalent |
| `strategy.py` | the optimal locking policy and its spread (docs/strategy.md) |
| `selection.py` | docs/option-selection.md rows, target sets, display labels |
| `render.py` | Markdown text: cost formatting, titles, `table.md` and the README block |
| `lock_guide.py`, `prompts.py` | `just guide`'s numbers and Markdown export; its terminal widgets |

Dependencies point one way (config → chart → stages/pricing → strategy → selection →
render → entry points); nothing imports an entry point.

The Rust lock guide (`src/`, `just tui`) is the downloadable port of `just guide` for
per-target goals; its modules and parity test are in [docs/tui.md](docs/tui.md). Its
dependencies are added by the user with `cargo add`, never by an agent. After changing the
strategy, a CSV or a value `src/config.rs` mirrors, run `just goldens` and `just test`.

## Checks

`just check` runs `tools/check.py`: every stage against a literal transcription of
[docs/model.md](docs/model.md), under every real reset type's chart and three hypothetical
ones (lines 2/3 rolling legendary, lines 2/3 differing from each other, line 1 no longer
certain), each under every goal, plus loader checks (duplicate keys, reset type missing from one CSV).
Run it after touching `main.py`, anything in `ability/` or any CSV. Adding a stage means adding its brute-force
twin there too — that cross-check is the only thing standing between a vectorization slip
and a silently wrong table.

## Validation

Compare the `normal` · fame results against [docs/reference.md](docs/reference.md) — it
predates `advanced`, which has no external reference. Our values should sit a few
percent below the reference; a gap beyond ~5% (excluding `boss_damage`, whose reference row
uses probabilities that disagree with the official table) means our bug. Never adjust the
model to match the reference exactly — it uses two-decimal-rounded probabilities and
ignores the exclusion rule, as its author states.

The reference sheet lives at `docs/assets/ref.md`. Check claims about it by re-deriving its
cells arithmetically across the whole table, not by reading individual numbers — it contains
both genuine input errors and transcription slips, and only the sweep separates them.
