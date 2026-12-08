# Data

Every game number lives in `data/*.csv`, embedded into the binary with `include_str!` and
split by hand (no quotes, no embedded commas), as in `../jh/src/data.rs`. The Python side
(`verify/`) reads the same files. Do not restate these numbers in code.

## `options.csv`

One row per option. Key on `option_key`; `option_ko` is display text.

| column | meaning |
| --- | --- |
| `option_key`, `option_ko` | id and Korean name |
| `components` | `\|`-separated component keys the value goes to (`str\|dex`); blank if none. `boss_damage` and `damage` both go to `damage` (보총뎀, [model.md](model.md)) |
| `weapon`, `armor` | how the option behaves on that item kind, see below |

A `weapon` / `armor` cell is one of:

| cell | meaning |
| --- | --- |
| blank | the option is not in this kind's list |
| a number | value per tier (`2` for boss damage) |
| a `values.csv` column name | value per tier depends on the level (`single_stat`, `double_stat`) |
| `tier_only` | value not modelled; can be a required option, otherwise junk |
| `junk` | never wanted |

## `values.csv`

`level,single_stat,double_stat`: value per tier for the 8 item levels. Tabulated from the
formulas in [`notes/values_chart.md`](notes/values_chart.md) (single stat: `floor(level/20)+1` with 250 treated as 220;
double stat: `floor(level/40)+1`, no substitution). HP/MP, defense and the other junk
options are not tabulated because nothing uses their values.

## `tiers.csv`

`source_key,source_ko,short_ko,unit,t3,t4,t5,t6,t7,meso_per_use`: integer percents per tier,
the players' abbreviation for narrow table headers, the
counting unit shown after the number (`개` for flames, `회` for the reset), and the meso
price per use (blank for flames). Tier columns are the ones headed `t<number>`; each row
must sum to 100 (asserted on load).

## `rules.csv`

`key,value`. `options_per_use`: how many options one use puts on the item.
