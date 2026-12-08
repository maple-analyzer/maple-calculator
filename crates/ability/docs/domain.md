# Domain: MapleStory Ability Reset

Source of truth for all numbers: the official probability disclosure
(<https://maplestory.nexon.com/Guide/N23GameInformation/Articles/392>), transcribed into
[`../data/`](../data/). The `advanced` reset numbers were supplied by the user on 2026-09-17. This document explains
*what the numbers mean*; it deliberately does not repeat them (see [data.md](data.md)).

## Assumptions

Numbered in the order they were made, and kept stable because code, commits and notes refer
to them; each is stated where its subject is explained.

| id | assumption | where |
| --- | --- | --- |
| A1 | an excluded option subtracts its 표기확률 at the grade of the line being drawn | [§3.2](#32-renormalization) |
| A2 | the identical-result reroll compares the free lines' options **and values** as a tuple, and is modelled only where one line is rerolled | [§3.3](#33-identical-result-reroll) |
| A3 | *retired*: columns were renormalized after loading | [§5](#5-rounding) |
| A4 | an `advanced` reset follows the same option-type mechanics as a `normal` one | [§1](#1-structure-of-an-ability) |
| A5 | every line can be locked, line 1 included | [strategy.md](strategy.md#assumptions) |
| A6 | only targets are locked | [strategy.md](strategy.md#assumptions) |
| A7 | the exchange rate `MESO_VALUE` is the user's valuation | [strategy.md](strategy.md#assumptions) |

## 1. Structure of an ability

An ability has:

- an **ability grade** (`rare` < `epic` < `unique` < `legendary`), and
- **three option lines**, each with its own **option grade** and **option type**.

A reset is one atomic roll: it re-draws every line that is not locked. There are two
**reset types**, chosen per roll:

| reset type | in game | key |
| --- | --- | --- |
| normal | 어빌리티 재설정 | `normal` |
| advanced | 고급 어빌리티 재설정 (added 2026-09) | `advanced` |

They differ only in the line grade distribution (§2.2) and in price (§4).

**Assumption (A4).** An `advanced` reset follows the same option-type mechanics as a `normal`
one — duplicate exclusion, renormalization, and the identical-result reroll (§3). Nothing
published so far says otherwise, and its option chart is identical to the `normal` one.
If the user reports a different rule, `model.md` changes, not just data.

## 2. Grade mechanics

### 2.1 Ability grade upgrade

A reset may promote the ability grade — see `grade_upgrade_probability.csv`.
**Out of scope for this project:** we assume the ability is already `legendary`.

### 2.2 Option grade per line

Given the reset type and the ability grade, each rerolled line draws an option grade from a
fixed distribution — `line_grade_probability.csv`. For a `legendary` ability, qualitatively:

- under both reset types, line 1 is always `legendary`;
- under `normal`, lines 2 and 3 roll `epic` or `unique`, never `legendary`;
- under `advanced`, lines 2 and 3 roll `epic`, `unique` **or `legendary`**, with the
  `unique` share unchanged and the `legendary` share taken out of `epic`.

The percentages live only in the CSV. Lines 2 and 3 share a distribution under both reset
types, but that is data, not a rule.

**Line 1 is legendary by scope, not by measurement.** In game, line 1 of an ability can be
`epic` or `unique` too — that is what a lower ability grade means. This project considers
only abilities whose line 1 is `legendary`, and the published line 2/3 splits for both reset
types are quoted *for that situation*. So the `legendary,1` row is 100% `legendary` under
both reset types as a consequence of the scope, and the line 2/3 rows are the distributions
conditional on it (confirmed by the user, 2026-09-17).

A **locked** line keeps both its grade and its option type.

## 3. Option type mechanics

Given a line's option grade `g`, its option type is drawn from the column `g` of
`option_probability.csv` — the same chart under both reset types. Three rules modify this:

### 3.1 No duplicate option types

A reset never produces the same option type twice. Lines are resolved **in line order**,
each excluding the option types already fixed or already drawn:

| Locked lines | Resolution order | Exclusion set when drawing a line |
| --- | --- | --- |
| none | 1 → 2 → 3 | option types drawn by earlier lines |
| one | locked line first (already fixed), then the free lines in line order | locked type + types drawn by earlier free lines |
| two | the single free line | both locked types |

### 3.2 Renormalization

> 각 옵션의 재설정 확률은 `표기확률 / (100% − 제외된 옵션의 표기 확률의 합)`으로 계산됩니다.

So when drawing a line of grade $g$ with exclusion set $E$:

$$P(\text{option} = o \mid g, E) = \frac{p[o][g]}{1 - \sum_{e \in E} p[e][g]} \qquad \text{for } o \notin E$$

**Assumption (A1).** The subtracted `표기확률` of an excluded option is read at the grade of
the line *currently being drawn* (`p[e][g]`), not at the grade of the line the excluded
option sits on. An excluded option that does not exist at grade `g` (blank cell) subtracts
`0`. This is the literal reading of the rule and is the only one that keeps the pool a
proper probability distribution.

### 3.3 Identical-result reroll

> 재설정 결과로 기존과 완전히 동일한 옵션이 선택될 경우, 동일한 결과가 등장하지 않도록 재설정됩니다.

"Identical" means the same option **and the same value** on every rerolled line: a reset can show
the held option again with a different value, but not with the same one (corrected by
the user, 2026-12-08; the note of 2026-12-02 read it as option types only). The values an
option shows at a grade, and their odds, are `option_value.csv` ([data.md](data.md)). An
option's values at different grades never overlap, so a value names its grade.

**Assumption (A2).** The rule conditions each roll on "the free lines' (option, value)
pairs, as a tuple, differ from the ones on display". Every locked line repeats by
definition, so only the free lines are compared. The odds of the next roll therefore depend
on the **board**: the option and value each free line shows now.

A failed board cannot come straight back, which helps the player a little. How much, as the
chance that one roll repeats the board before it (2026-12-08, lock choices among
`TARGET_OPTIONS`, both reset types):

| lines rerolled | P(board repeats), options only (the old reading) | P(board repeats), options and values |
| --- | --- | --- |
| 1 | 2.9–3.6% | 0.57–0.71% |
| 2 | 0.10–0.13% | 0.003–0.004% |
| 3 | $\sim 10^{-5}$ | smaller still |

With one line rerolled this chance is exactly the share of expected rolls the rule saves
([model.md](model.md#expected-cost)); with more it bounds it. So the rule is **modelled only
where one line is rerolled** (`REROLL_FREE_LINES`, user decision, 2026-12-08) and left out
elsewhere. Over the 1,020 lock-guide goals, leaving it out everywhere would have cost
0.03–0.48% (median 0.08%).

Where it is modelled, the stage tables and the strategy do it the same way: the stage, or
the lock state, starts on an empty board, and A2 applies exactly while the locks stay
([model.md](model.md#expected-cost), [strategy.md](strategy.md#the-identical-result-reroll-a2)).

## 4. Cost

`reset_cost.csv` gives the price per reset as a function of (reset type, ability grade,
number of locked lines), in one or more **currencies**:

| currency | key | `normal` | `advanced` |
| --- | --- | --- | --- |
| 명성치 | `fame` | yes | yes, at a higher price |
| 메소 | `meso` | no | yes |

**One reset charges every currency its row prices** — an `advanced` reset costs fame *and*
meso (corrected by the user, 2026-11-16; it is not a choice between them). Expected costs are
reported per currency, side by side. They are summed only to rank strategies
([strategy.md](strategy.md), A7). Locking is not available below `unique`.

Temporary discounts such as the 반값 이벤트 are not prices — they are multipliers applied on
top of this table ([output.md](output.md#cost-modes)). Which reset types and currencies a
discount covers is announced per event.

## 5. Rounding

Published probabilities are rounded per 게임산업법 시행령, so a grade column of
`option_probability.csv` sums to 100% only approximately.

**Assumption (A3) — retired.** A3 renormalized each column after loading. The exact integer
weights behind the disclosure have since been recovered, so the columns sum to 1 by
construction — see [rationalization.md](rationalization.md).
