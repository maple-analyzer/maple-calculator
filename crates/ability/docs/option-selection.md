# Option selection

Which options appear in the output tables, in what order, under what label.

Most of the 41 option types are 꽝 — nobody rolls for them — and a 41-row table buries the
handful that matter. The list below is the user's curation (2026-09-17), taken from the
README table they kept by hand. It is a **display decision, not a derivation**: nothing in
the chart says which options are worth rolling for.

## Rules

- **Display only.** The list filters rows at render time and nothing else. Every stage is
  still computed for all 41 options, and `check.py` still cross-checks against the brute
  force on its own probes regardless of this list. (Lock choices range over a different
  list, `TARGET_OPTIONS`: [model.md](model.md#the-locked-types-are-a-range-not-a-constant).) Removing an option here must never change another option's value.
- **The keys are exactly `TARGET_OPTIONS`** (`ability/config.py`, the lock guide's list):
  the tables show what the TUI offers, nothing more or less (user decision, 2026-12-04;
  `attack_speed` is 꽝). `load_selection` raises on any difference, so the two lists change
  together.
- **This file is read by `ability/selection.py`.** The table under [Rows](#rows) is the only copy of the
  list; do not mirror it in code. Keep its shape: one Markdown table, columns `label` and
  `option_key`, keys in backticks, comma-separated.
- **Order is the row order** of both `table.md` and the README tables.
- **`label` is display text** and may differ from `option_ko` (e.g. `공격력/마력 증가`).
  Rows are still keyed by `option_key`; an unknown key is an error.
- **A row with several keys is a merged row.** It is only valid while those options produce
  the same expected cost in every column of every table; the renderer raises otherwise, so a
  patch that splits them fails loudly instead of printing one of the two values.

## Rows

| label | option_key |
| --- | --- |
| 보스 몬스터 공격 시 데미지 % 증가 | `boss_damage` |
| 상태 이상에 걸린 대상 공격 시 데미지 % 증가 | `abnormal_status_damage` |
| 패시브 스킬 레벨 증가 | `passive_skill_level` |
| 스킬 사용 시 % 확률로 재사용 대기시간이 미적용 | `cooldown_skip` |
| 버프 스킬의 지속 시간 증가 | `buff_duration` |
| 크리티컬 확률 % 증가 | `crit_rate` |
| 공격력/마력 증가 | `attack`, `magic_attack` |
| 아이템 드롭률 % 증가 | `item_drop_rate` |
| 메소 획득량 % 증가 | `meso_rate` |
| 일반 몬스터 공격 시 데미지 % 증가 | `normal_damage` |

## Combinations

Target sets for the README's 옵션 조합 table, each solved by [strategy.md](strategy.md) under
the reset type `TABLES` pairs with its goal. Same shape rules as Rows: one table, keys in
backticks, comma-separated; a goal must be a key of `GOALS` that `TABLES` renders. Added
one at a time as the user asks (first: 2026-11-16).

| goal | option_key |
| --- | --- |
| 레/레/레 | `passive_skill_level`, `boss_damage`, `abnormal_status_damage` |
| 레/레/레 | `cooldown_skip`, `boss_damage`, `abnormal_status_damage` |
| 레/레/레 | `boss_damage`, `abnormal_status_damage`, `attack` |
| 레/레/레 | `cooldown_skip`, `boss_damage`, `buff_duration` |
