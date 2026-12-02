# Reference values

Third-party expected-value sheet, used as a **sanity check only** — not as input data, and
not as ground truth. It predates 고급 어빌리티 재설정 and prices everything in fame, so it
checks the **`normal` reset type in fame only**. There is no external reference for
`advanced`; its only defence is `check.py`'s brute-force comparison, plus the cross-type
stage-3 identity check. Transcribed at [`assets/ref.md`](assets/ref.md) — read that, not the
original screenshot.

Values are expected fame (명성치). Only the three columns matching our stages were
extracted; the sheet's `에픽 + 유니크` block, and its `첫줄 고정` / `2줄고정` columns for the
unique block, are out of scope.

| 옵션 | `option_key` | A = 3단계<br>legendary L1 (L2+L3 locked, 16,000) | B = 1단계<br>unique L2/L3 (no lock, 8,000) | C = 2단계<br>unique L2/L3 (one lock, 11,000) |
| --- | --- | ---: | ---: | ---: |
| 공격력 증가 | `attack` | 692,641 | 1,891,253 | 5,200,946 |
| 마력 증가 | `magic_attack` | 692,641 | 1,891,253 | 5,200,946 |
| 크리티컬 확률 % 증가 | `crit_rate` | 3,478,261 | 5,673,759 | 15,602,837 |
| 보스 몬스터 공격 시 데미지 % 증가 (보공) | `boss_damage` | 720,721 ⚠ | 3,100,775 ⚠ | 8,527,132 ⚠ |
| 상태 이상에 걸린 대상 공격 시 데미지 % 증가 | `abnormal_status_damage` | 864,865 | 1,418,440 | 3,900,709 |
| 스킬 사용 시 % 확률로 재사용 대기시간이 미적용 | `cooldown_skip` | 864,865 | 1,418,440 | 3,900,709 |
| 버프 스킬의 지속 시간 증가 | `buff_duration` | 1,720,430 | 2,836,879 | 7,801,418 |
| 아이템 드롭률 % 증가 | `item_drop_rate` | 864,865 | 1,418,440 | 3,900,709 |
| 메소 획득량 % 증가 | `meso_rate` | 864,865 | 1,418,440 | 3,900,709 |
| 일반 몬스터 공격 시 데미지 % 증가 | `normal_damage` | 864,865 | 1,418,440 | 3,900,709 |
| 패시브 스킬 레벨 증가 | `passive_skill_level` | 2,162,162 | — | — |

`—` = the option does not exist at unique grade.

## How these numbers were produced

Reverse-engineered and confirmed **exactly, to the last digit, for every row except
`boss_damage`**:

```
A = 16,000 / p̂[T][legendary]
B =  8,000 / (2 × 0.15 × p̂[T][unique])
C = 11,000 / (    0.15 × p̂[T][unique])
```

with `p̂` the probability **as printed in the sheet's own left-hand columns**, rounded to
two decimals (e.g. `1.4085% → 1.41%`).

This pins down the sheet's column semantics, which its headers left ambiguous:

| sheet header | meaning |
| --- | --- |
| `레전 / 2줄고정` | lock L2+L3, reroll L1 — our **3단계** (the sheet's A) |
| `ONLY 유니크 / 고정 x` | lock nothing, hit on L2 *or* L3 — our **1단계** (the sheet's B) |
| `ONLY 유니크 / 한줄 고정 (첫줄 x)` | lock one of L2/L3, hit on the other; L1 rerolls and is lost — our **2단계** (the sheet's C) |

The letters are the sheet's, kept here so its columns stay identifiable. Everywhere else in
this repository the stages are numbered in roll order — see [problem.md](problem.md).

## The author's own caveat

> 옵션을 고정하고 돌릴 경우에는 고정된 옵션이 뜨지 않기에 실제 기대값은 아래의 기대값 보다 작습니다.
> 다만 차이가 크지 않고 이를 반영하면 표가 굉장히 복잡해지기에 제외하였습니다.

This is exactly the duplicate-exclusion/renormalization rule of
[domain.md §3.1–3.2](domain.md#3-option-type-mechanics), deliberately omitted. It confirms
the direction of the gap we expect: **the sheet is a uniform overestimate**, and our values
should come out slightly lower everywhere. See [model.md](model.md#relationship-to-the-reference-sheet).

It does **not** explain the `boss_damage` row — see below.

## ⚠ The `boss_damage` row disagrees with the official table

The sheet's own printed probability cells for 보공 read **`unique = 0.86%`,
`legendary = 2.22%`**. The official disclosure transcribed into
`data/option_probability.csv` gives **`0.9390%`** and **`2.3127%`**.

The omitted exclusion effect cannot be the cause:

- it would shift **every** row, yet all ten other rows reproduce the naive formula exactly;
- it would make the sheet's values *larger* than a correctly-computed one by a roughly
  constant factor, not change one row's underlying probability.

The sheet simply carries probability cells that do not match the current official table.
A full cell-by-cell check of [`assets/ref.md`](assets/ref.md) against
`data/option_probability.csv` (rounded to two decimals) finds exactly four such cells:

| 옵션 | grade | sheet | official |
| --- | --- | ---: | ---: |
| 보스 몬스터 공격 시 데미지 % 증가 | unique | 0.86% | 0.94% |
| 보스 몬스터 공격 시 데미지 % 증가 | legendary | 2.22% | 2.31% |
| 상태 이상에 걸린 대상 공격 시 데미지 % 증가 | epic | 2.80% | 2.78% |
| 버프 스킬의 지속 시간 증가 | epic | 2.78% | 1.39% |

Every other printed probability matches, and every expected-value cell in the sheet
reproduces the sheet's own formula from its own printed probabilities to the last digit. So
the sheet is internally consistent; it is its probability *inputs* that are off in four
places — a stale disclosure, a transcription slip, or both. We cannot tell which, and it
does not matter.

Of the four, only the two 보공 cells land in a column we care about (the other two are
`epic`, which we never accept). With the official numbers the 보공 row should read
**692,641 / 2,836,879 / 7,801,418**.

**`data/option_probability.csv` is authoritative. Do not "fix" it toward the sheet.**

## Expected agreement

Everything in this section is about the `normal` · fame section of `table.md`. Do not apply
the "few percent below" rule to `advanced`: its line 2/3 distribution differs, so it has no
reason to sit near the sheet.

The sheet evaluates each stage with no option types excluded, which corresponds to
`K = ∅` in [model.md](model.md). That is not a reachable game state — see
[model.md](model.md#the-locked-types-are-a-range-not-a-constant) — so the sheet should sit *above* our whole
range, closest to the 최악 end. Measured across the nine comparable rows:

| column | our 최악 vs. the sheet | our 최선 vs. the sheet |
| --- | --- | --- |
| 1단계 (single value) | −1.3% … −3.6% | |
| 2단계 | −1.1% … −3.4% | −4.8% … −6.6% |
| 3단계 | −4.3% … −6.2% | −10.6% … −11.5% |

Every value is below the sheet, as the author's own caveat predicts. Stage three sits ~3%
lower than the rest because the sheet also ignores the identical-result reroll (A2), which
is worth ~3% when one line rerolls and ~0.1% when two do
([model.md](model.md#relationship-to-the-reference-sheet)); before A2 was modelled
(2026-12-02) its 최악 column read −1.4% … −3.3%. A 최악 column that lands *above* the
sheet, or a deviation beyond ~5% in the 최악 columns (~8% in stage three; outside
`boss_damage`), means a bug in our implementation, not in the sheet.

## Transcription note on `assets/ref.md`

Six cells in `assets/ref.md` read `3,900,109` where the sheet's own formula gives
`3,900,709` (`11,000 / (0.15 × 1.88%)`) — one digit, `7` → `1`, repeated. Treated as an OCR
slip in the transcription, not a value from the sheet. The table above uses `3,900,709`.
