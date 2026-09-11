# Domain: MapleStory Ability Reset

Source of truth for all numbers: the official probability disclosure
(<https://maplestory.nexon.com/Guide/N23GameInformation/Articles/392>), transcribed into
[`../data/`](../data/). This document explains *what the numbers mean*; it deliberately does
not repeat them (see [data.md](data.md)).

## 1. Structure of an ability

An ability has:

- an **ability grade** (`rare` < `epic` < `unique` < `legendary`), and
- **three option lines**, each with its own **option grade** and **option type**.

A reset ("어빌리티 재설정") is one atomic roll: it re-draws every line that is not locked.
It costs **fame** (명성치); Chaos/Black Circulators roll with the same probabilities.

## 2. Grade mechanics

### 2.1 Ability grade upgrade

A reset may promote the ability grade — see `grade_upgrade_probability.csv`.
**Out of scope for this project:** we assume the ability is already `legendary`.

### 2.2 Option grade per line

Given the ability grade, each rerolled line draws an option grade from a fixed
distribution — `line_grade_probability.csv`. For a `legendary` ability today:

- line 1 is always `legendary`,
- lines 2 and 3 are `unique` with 15%, `epic` with 85%.

A **locked** line keeps both its grade and its option type.

> **Forward compatibility.** An upcoming patch is expected to allow `legendary` on lines 2
> and 3. That is a pure data change: edit the `legendary,2` / `legendary,3` rows of
> `line_grade_probability.csv`. No code may hardcode 15/85, nor assume line 2/3 ≠ legendary.

## 3. Option type mechanics

Given a line's option grade `g`, its option type is drawn from the column `g` of
`option_probability.csv`. Three rules modify this:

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

So when drawing a line of grade `g` with exclusion set `E`:

```
P(option = o | g, E) = p[o][g] / (1 - Σ_{e ∈ E} p[e][g])     for o ∉ E
```

**Assumption (A1).** The subtracted `표기확률` of an excluded option is read at the grade of
the line *currently being drawn* (`p[e][g]`), not at the grade of the line the excluded
option sits on. An excluded option that does not exist at grade `g` (blank cell) subtracts
`0`. This is the literal reading of the rule and is the only one that keeps the pool a
proper probability distribution.

### 3.3 Identical-result reroll

> 재설정 결과로 기존과 완전히 동일한 옵션이 선택될 경우, 동일한 결과가 등장하지 않도록 재설정됩니다.

**Assumption (A2).** Ignored. It conditions each roll on "not exactly the previous
three-line result", whose probability is `O(1e-5)`, and it can only ever *help* the player.
Ignoring it makes our expected values a negligibly conservative upper bound.

## 4. Cost

`reset_cost.csv` gives fame per reset as a function of (ability grade, number of locked
lines). For a `legendary` ability: 8,000 / 11,000 / 16,000 for 0 / 1 / 2 locks.
Locking is not available below `unique`.

## 5. Rounding

Published probabilities are rounded per 게임산업법 시행령. The four grade columns of
`option_probability.csv` sum to 100% only to within `6e-4` percentage points:

| grade | options available | column sum (%) |
| --- | ---: | ---: |
| rare | 28 | 99.99956 |
| epic | 31 | 100.00060 |
| unique | 36 | 100.00040 |
| legendary | 41 | 99.99930 |

**Assumption (A3) — retired.** A3 renormalized each grade column to 1.0 after loading, to
absorb this rounding. It is no longer needed: the integer weights behind the disclosure have
been recovered, so each column sums to exactly 1 by construction. See
[rationalization.md](rationalization.md). The numbers moved by ~1e-5 relative, which changes
no conclusion drawn under A3; the table above is retained as the record of what was
published.
