# Output specification

## Entry points

```
just main       →   uv run python main.py           →   writes ./table.md, refreshes README results
just check      →   uv run python check.py          →   correctness + patch-readiness
just weights    →   uv run python tools/…           →   regenerates data/option_weight.csv
```

`main.py` loads `data/*.csv`, evaluates the three stages from [model.md](model.md) for
**every** option under every reset type, writes `table.md` for the options selected in
[option-selection.md](option-selection.md), and rewrites the README results block
([readme-results.md](readme-results.md)). It prints one line per file written.

## `table.md` layout

One section per **(goal, reset type, currency)**: goals in `ACCEPTED_GRADES` order, then
reset types in CSV order, then the currencies `reset_cost.csv` makes available, in column
order. A currency is a section, never a
column. Each section holds one table per cost mode:

```markdown
# 어빌리티 옵션별 기대 비용

<header: ability grade, goals and their grades, what the ranges mean>

## 유니크 이상 · 재설정 · 명성치

잠글 수 있는 옵션 수: 2번 줄 <n>개, 3번 줄 <n>개

### 정가

| 옵션 | 1단계<br>(2·3번 줄 중 하나) | 2단계 최선<br>(2·3번 줄 완성) | 2단계 최악 | 3단계 최선<br>(1번 줄 레전드리) | 3단계 최악 |
| --- | ---: | ---: | ---: | ---: | ---: |
| <label> | <cost> | <cost> | <cost> | <cost> | <cost> |

### 반값 이벤트

<same table at the event multiplier, or the note "반값 이벤트 적용 여부가 아직 공지되지 않았습니다.">

## 유니크 이상 · 고급 재설정 · 명성치
...

## 레전드리 · 재설정 · 명성치
...
```

Section titles come from display maps in `main.py` (`RESET_TYPE_NAMES`, `CURRENCY_NAMES`);
a key missing from a map is an error, not an English heading.

Rules:

- **Rows, order and labels follow [option-selection.md](option-selection.md).** Every option
  is still computed.
- **Columns run in roll order: 1단계 → 2단계 → 3단계**, which is also increasing lock count.
- **Stages 2 and 3 are ranges (최선 = cheapest), stage 1 is a single value** — see
  [model.md](model.md#the-locked-types-are-a-range-not-a-constant). Lock choices are derived
  per reset type, so the two reset types enumerate different sets.
- `—` where the option cannot occur in that stage under that reset type (`p = 0`): never
  `inf`, never a division error.
- Values are whole units of their currency, thousands-separated. (The README uses 만 / 억 —
  [readme-results.md](readme-results.md).)
- **No cross-section comparison** ([problem.md](problem.md#reset-type-and-currency)).

## Cost modes

`reset_cost.csv` holds the list price (정가). The 반값 이벤트 is a multiplier on the cost,
given **per (reset type, currency)** in `EVENT_MULTIPLIER` in `main.py` — an event may cover
one pair and not another. A pair the CSV makes available but `EVENT_MULTIPLIER` does not
mention is an error, never a silent `1.0`.

**`None` means unannounced**, not `1.0` or `0.5`: that section shows its 정가 table and a
one-line note in place of the event table, because a guessed number would look exactly like
a real one.

## Parameters used for the table

| parameter | value in `table.md` | why |
| --- | --- | --- |
| ability grade | `legendary` | project scope |
| reset types | every `reset_type` in the CSVs | [domain.md §1](domain.md#1-structure-of-an-ability) |
| currencies | every non-blank `*_cost` column per reset type | [domain.md §4](domain.md#4-cost) |
| goals (accepted grades for the non-first lines) | 유니크 이상 `{unique, legendary}`, 레전드리 `{legendary}` | [problem.md](problem.md#target-grade-set) |
| locked option types (stages 2, 3) | every admissible choice, reduced to min/max | [model.md](model.md#the-locked-types-are-a-range-not-a-constant) |
