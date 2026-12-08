# Output specification

## Entry points

```
just main       →   uv run python main.py           →   writes ./table.md, refreshes README results
just check      →   uv run python -m tools.check    →   correctness + patch-readiness
just weights    →   uv run python tools/…           →   regenerates data/option_weight.csv
```

`main.py` loads `data/*.csv` (through `ability/`), evaluates the three stages from [model.md](model.md) for
**every** option under each (goal, reset type) in `TABLES`, writes `table.md` for the options selected in
[option-selection.md](option-selection.md), and rewrites the README results block
([readme-results.md](readme-results.md)). It prints one line per file written.

## `table.md` layout

One section per entry of **`TABLES`** — a (goal, reset type) pair — in that order. A cell
holds every currency the reset charges, joined as `fame/meso` in `reset_cost.csv` column
order. Each section holds one table per cost mode:

```markdown
# 어빌리티 옵션별 기대 비용

<header: ability grade, goals and their grades, what the ranges mean>

## 레전드리 / 유니크 / 유니크 · 재설정

잠글 수 있는 옵션 수: 2번 줄 <n>개, 3번 줄 <n>개   (lock choices: `lock_pool`, per line)

### 정가

| 옵션 | 1단계<br>(2·3번 줄 중 하나) | 2단계 최선<br>(2·3번 줄 완성) | 2단계 최악 | 3단계 최선<br>(1번 줄 레전드리) | 3단계 최악 |
| --- | ---: | ---: | ---: | ---: | ---: |
| <label> | <cost> | <cost> | <cost> | <cost> | <cost> |

### 반값 이벤트

<same table at the event multipliers>

## 레전드리 / 레전드리 / 레전드리 · 고급 재설정
...
```

Section titles spell each goal out line by line from `GOALS` through the display map
`GRADE_NAMES` (`레전드리 / 유니크 / 유니크`, never the `GOALS` key), then add
`RESET_TYPE_NAMES`, both in `ability/config.py`; a key missing from a map is an error, not an
English heading. The same title is used by the README.

Rules:

- **Rows, order and labels follow [option-selection.md](option-selection.md).** Every option
  is still computed.
- **Columns run in roll order: 1단계 → 2단계 → 3단계**, which is also increasing lock count.
- **Stages 2 and 3 are ranges (최선 = cheapest), stage 1 is a single value** — see
  [model.md](model.md#the-locked-types-are-a-range-not-a-constant). Lock choices are derived
  per reset type, so the two reset types enumerate different sets.
- `—` where the option cannot occur in that stage under that reset type (`p = 0`): never
  `inf`, never a division error.
- Values are whole units of their currency, rounded up (the player's worse side),
  thousands-separated. (The README uses 만 / 억 —
  [readme-results.md](readme-results.md).)
- **No cross-section comparison** ([problem.md](problem.md#reset-type-and-currency)).
- `TABLES` naming a reset type absent from the CSVs is an error.

## Cost modes

`reset_cost.csv` holds the list price (정가). The 반값 이벤트 is a multiplier on the cost,
given **per (reset type, currency)** in `EVENT_MULTIPLIER` in `ability/config.py` — the 2026 event
halves fame on both reset types and leaves `advanced`'s meso at `1.0` (user, 2026-11-16). A
currency the CSV prices but `EVENT_MULTIPLIER` does not mention is an error, never a silent
`1.0`.

## Parameters used for the table

| parameter | value in `table.md` | why |
| --- | --- | --- |
| ability grade | `legendary` | project scope |
| (goal, reset type) | `TABLES`: 레/유/유 · `normal`, 레/레/레 · `advanced` | [problem.md](problem.md#reset-type-and-currency) |
| currencies | every non-blank `*_cost` column of the reset type, together | [domain.md §4](domain.md#4-cost) |
| goals (accepted grades per line) | `GOALS` | [problem.md](problem.md#target-grade-set) |
| locked option types (stages 2, 3) | every admissible choice among `TARGET_OPTIONS`, reduced to min/max | [model.md](model.md#the-locked-types-are-a-range-not-a-constant) |
