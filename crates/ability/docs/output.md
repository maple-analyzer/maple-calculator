# Output specification

## Entry points

```
just main       →   uv run python main.py           →   writes ./table.md
just check      →   uv run python check.py          →   correctness + patch-readiness
just weights    →   uv run python tools/…           →   regenerates data/option_weight.csv
```

`main.py` loads `data/*.csv`, evaluates the three stages from [model.md](model.md) for
**every** option, and writes a single Markdown file. It prints nothing to stdout beyond a
one-line "wrote table.md".

## `table.md` layout

Two tables, identical in shape, one per cost mode:

```markdown
# 어빌리티 옵션별 기대 명성치

<header note: ability grade, accepted grades, lockable counts, what the ranges mean>

## 정가

| 옵션 | 1단계 | 2단계 최선 | 2단계 최악 | 3단계 최선 | 3단계 최악 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 공격력 증가 | 1,865,848 | 4,954,371 | 5,146,430 | 634,240 | 682,240 |
...

## 반값 이벤트

(same table, every value halved)
```

Rules:

- **Row order and row set follow `option_probability.csv`** — all 41 options, official
  order. No hand-picked subset.
- **Row label is `option_ko`.** `option_key` is not shown; it is an implementation detail.
- **Columns run in roll order: 1단계 → 2단계 → 3단계**, which is also increasing lock count
  and increasing price per roll.
- **Stages 2 and 3 are ranges, stage 1 is a single value.** Stages 2 and 3 depend on which
  option types the player has locked, so both the cheapest and the dearest admissible lock
  choice are shown. 최선 is the lowest expected cost. Stage 1 locks nothing, so it has one
  answer.
  [lock-range.md](lock-range.md) explains why, and why the two endpoints cannot be obtained
  more cheaply than by enumeration.
- `—` where the option cannot occur in that stage at all: for **3단계**, no legendary
  probability; for **1·2단계**, no probability at any accepted grade. An unreachable option
  has `p = 0` and an infinite expected cost — render `—`, never `inf` and never a division
  error.
- Values are rounded to whole fame and thousands-separated.
- The half-price section is the normal section with every cost `× 0.5`. Since `E = c / p`
  is linear in `c`, this is exactly half of each value; it is applied to the **cost**, not
  to the rendered number, so the code path stays honest if a future event scales costs by
  something other than 0.5.

## Cost modes

`reset_cost.csv` holds the list price. A **cost multiplier** parameter scales it:

| mode | multiplier | legendary 0/1/2 locks |
| --- | --- | --- |
| 정가 | 1.0 | 8,000 / 11,000 / 16,000 |
| 반값 이벤트 | 0.5 | 4,000 / 5,500 / 8,000 |

The multiplier is a parameter, not a second CSV — the event is a blanket discount, not a
different price table. All three legendary prices stay integral at 0.5.

## Parameters used for the table

| parameter | value in `table.md` | why |
| --- | --- | --- |
| ability grade | `legendary` | project scope |
| accepted grades for the non-first lines | `{unique, legendary}` | see [problem.md](problem.md#target-grade-set); `legendary` currently has probability 0 there, so it costs nothing and is already patch-ready |
| locked option types (stages 2, 3) | every admissible choice, reduced to min/max | [lock-range.md](lock-range.md) |

Which lines can be locked, and which option types can be locked on them, are derived from
`line_grade_probability.csv` at runtime rather than configured — see
[patch-readiness.md](patch-readiness.md).

The library API still accepts an explicit set of locked option types; `stage_three` and
`stage_two` take one directly, and the range functions wrap them.
