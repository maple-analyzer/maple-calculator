# Model

What is computed and how. Game numbers live in [`data/`](../data/) ([data.md](data.md));
the user's original notes are in [`notes/`](notes/).

## Game rules

- One use of a source (a flame item, or 추가옵션 재설정) replaces the item's bonus stats
  with **4 distinct options**, drawn uniformly from the item kind's option list. Both kinds
  (weapon, armor = everything else) have 19 options, so there are C(19,4) = 3876 equally
  likely sets. `STR` and `STR+DEX` are different options and can appear together.
- Each of the 4 options independently gets a **tier** from the source's row in
  `tiers.csv`. Tiers are 3 to 7.
- An option's value is `per_tier * tier`. `per_tier` depends on the item level for single
  and double stats and is constant otherwise. A double-stat option gives that value to
  both of its stats.
- Only item levels 130, 135, 140, 145, 150, 160, 200, 250 exist.
- 추가옵션 재설정 has the same tier row as 검은 환생의 불꽃 but is paid in meso per use;
  flames have no price, only a count.

## Goal

A goal has two parts, both must hold:

1. **Required options**: zero or more `(option, min_tier)`. Each must be among the 4 and
   have tier >= `min_tier`.
2. **Score**: `sum(weight[component] * value)` over the 4 options >= `target`.

Which options can be required is a user decision (2026-12-07), fixed in `src/config.rs`:

| case | required option | why |
| --- | --- | --- |
| weapon | `attack` | weapon attack's value depends on the weapon's base attack, so players aim at its tier (usually 6+) |
| 데몬 어벤져, weapon or armor | `max_hp` | HP is that job's main stat and is aimed at by tier |

A required option's `min_tier` can be "none": the option then need not appear. "tier >= 3"
is not the same thing; it still demands that the option appears.

`attack` and `magic` on a weapon are symmetric (same probability, same tiers, a player
wants exactly one of them), so the weapon's required option is computed once as `attack`
and labelled 공격력/마력. The other one is junk. Do **not** compute "attack or magic >= k":
that is a different, larger event.

Weights are entered per component, default 0 (`str`: 1, `attack`: 3, `all_stat`: 10, `damage`: 14; `DEFAULT_WEIGHTS` in
`src/config.rs`, in the TUI and in `export` alike; user decision 2026-12-08): `str`, `dex`, `int`, `luk`, `all_stat`, plus
`attack`, `magic` on armor and `damage` on a weapon. `damage` is 보총뎀: the 데미지% and the
보스 몬스터 데미지% options both go to it, since against a boss 1% of either is the same gain
(데미지 4% + 보공 8% is worth what 보공 12% is; user decision 2026-12-08). Which of them
apply to an item is derived from `options.csv` (components of the kind's scored options);
`COMPONENTS` in `src/config.rs` only fixes their order; `view::component_unit` holds their
Korean labels.
Options that are `tier_only` or `junk` have no weight.

## Expected uses

Uses are independent, so the number of uses until the first success is geometric and

    expected_uses = 1 / P[goal]

Shown rounded **up** to a whole use, computed as an integer ceiling of
`denominator / numerator`.

Uses on which a required option did not appear still count: they are failures in the
denominator, not excluded cases. (Weapon, attack tier 7, 검은 환생의 불꽃:
4/19 * 1% -> 475 uses.)

## Exact integer arithmetic

No floating point until the final division.

- **Probability.** Tier chances are integer percents, so an outcome (a set of 4 options
  with a tier each) has integer weight `product of its 4 tier percents`, over the fixed
  denominator `C(19,4) * 100^4 = 387,600,000,000`. Fits `u64`. The loader asserts each
  `tiers.csv` row is integer and sums to 100.
- **Score.** Weights and the target are parsed from decimal text with at most 3 decimal
  places and always scaled by 1000 (`src/fixed.rs`). `STR 1, DEX 0.03, target 120` becomes
  `1000, 30, 120000`. Scores are `i64`; a weight or target above `MAX_WHOLE` (1,000,000) is
  rejected on input so that no score can overflow. The comparison `score >= target` is then
  exact, which is where floats would actually go wrong.

## Enumeration

Per goal, split the kind's options into:

- `required` (set Q): must all be present,
- `scored`: per-tier score != 0 under the given weights,
- `junk`: everything else (count J). Only how many junk options appear matters.

For each subset S of `scored` with `|S| + |Q| <= 4`, and each tier assignment to S and Q
(Q's tiers restricted to >= `min_tier`):

    weight = product(tier percent over S and Q) * C(J, 4-|Q|-|S|) * 100^(4-|Q|-|S|)
    score  = sum over S of per_tier_score * tier

Accumulate `score -> weight` in a sorted map. This is the whole distribution of the score
on outcomes that satisfy the required options; the mass missing from the denominator is
the outcomes that fail them. `P[goal with target x]` is the suffix sum from `x`, so one
pass gives every target at once (the curve).

Before enumeration each scored option is reduced to one integer per tier
(`weights . components * per_tier`); the loop only adds integers. Worst case (every option
scored) is 3876 * 5^4 = 2.4M outcomes.

Every source is reported for every goal; the source is not an input. Sources whose tier
rows are equal (검은 환생의 불꽃 and 추가옵션 재설정) have the same distribution, so it is
computed once and shared; they differ only in name and price (user decision 2026-12-08).
Equality is read from `tiers.csv`, never assumed from the names.

## Cutoff

Targets needing more than `MAX_EXPECTED_USES` expected uses (10,000, i.e. probability below 0.01%;
user decision 2026-12-07) are dropped from tables, the exported curve and
the figures. One constant in `src/config.rs`.
