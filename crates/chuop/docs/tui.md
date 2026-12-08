# TUI, export and plot

## Follow `../jh` and `../ability`

The terminal code is not in this crate: the screens are `apps/chuop-tui` (`main.rs`, `tui.rs`,
`display.rs`), built on the shared `crates/maple-tui` (`prompt.rs`, `theme.rs`, `table.rs`).

- crossterm only, drawn by hand (`maple-tui`); `main.rs` has the panic hook that restores
  the terminal. No ratatui.
- Same keys (j/k/arrows move, Enter/l answer, h/Left/Esc back, Ctrl+C quits), same colour
  roles (`LABEL`, `VALUE`, `EMPHASIS`, `NOTE`), same form flow as `jh/src/tui.rs`: ask the
  steps once, show the result, then 입력값 수정 / 처음부터 다시 입력 / 종료.
- The form flow itself (`run_form`, `edit_form`) is still a copy of jh's in each app; sharing
  it is the next step of [roadmap.md](../../../roadmap.md).
- Compute side (`data`, `config`, `model`, `report`) never touches the terminal; the
  display side may read it, never the reverse.

One prompt of its own: a typed **decimal** (digits, one `.`, at most 3 decimals),
`maple_tui::prompt::decimal` with `Milli::parse` deciding what can be typed.

## Steps

| step | options | asked when |
| --- | --- | --- |
| 장비 종류 | 무기 / 그 외 장비 | always |
| 아이템 레벨 | 250 ... 130, highest first | always |
| 데몬 어벤져 | X / O | always |
| 공격력/마력 단계 | 7단계 이상 ... 3단계 이상, default 6 | weapon |
| 최대 HP 단계 | 7단계 이상 ... 3단계 이상 / 상관없음 | 데몬 어벤져 |
| 환산치, one per component | typed decimal, default 0 (`all_stat`: 10, `DEFAULT_WEIGHTS`, user decision 2026-12-08) | always |
| 목표 환산치 | typed decimal, default 0 | some weight is non-zero |

The weapon's attack tier has no "상관없음": a weapon without its attack option is never a
goal (user decision 2026-12-07).

## Result screen

- Header: the answers, as in jh.
- One row per source: probability, expected uses with the source's unit, and for a priced
  source the meso (`340회 / 10.2억 메소`). 검은 환생의 불꽃 and 추가옵션 재설정 have the
  same probability and are both shown.
- A table of nearby targets against the sources (headed by their `short_ko`: 타환불, 검환불,
  재설정, 심환불; user decision 2026-12-08), expected uses in each cell: the entered
  target and 4 targets on each side, spaced by the largest of 1, 2, 5, 10, 20, 50, ... not
  above a twentieth of the target. A cell past the cutoff ([model.md](model.md#cutoff))
  shows `-`; a row where every source is past it is left out. Skipped when no weight is set.
  A priced source is followed by a 메소 column, always in 억 with one decimal so the
  column lines up (user decision 2026-12-08).
- Menu adds "그래프용 CSV 저장". A save says where the file
  went and points to the README for drawing (the binary alone cannot draw; that needs this
  repository and uv). A failed save prints the error and returns to the menu.

Expected uses: whole numbers, rounded up (user decision 2026-12-07). Meso: the rounded
uses times the price, in 조 / 억 with one decimal, whole 만 below 1억.

## Export

`out/curve.csv`, written from the menu or by

    cargo run --release -- export kind=armor level=160 str=1 attack=3 all_stat=10 target=120

(`key=value` arguments, parsed by hand; a weight left out takes its `DEFAULT_WEIGHTS`
value, so `all_stat` is 10 unless given, `all_stat=0` turns it off; `demon_avenger=1`, `attack_tier=6`, `hp_tier=5`
for the rest). A key given twice is an error. When every weight is 0 the target is taken as
0, as in the TUI. The same subcommand feeds `verify/`.

Lines starting with `#` carry the settings (one `# key=value` per line, used for the plot
title; plus `# title=...`); given back as arguments they reproduce the goal, so a weight is listed whenever it
differs from its default. Then `source_key,source_ko,score,numerator,denominator`: one row per attainable
score per distinct tier row: sources with equal tier rows are written once, under the first
one's `source_key` and with their names joined by ` / ` in `source_ko`
(`black,검은 환생의 불꽃 / 추가옵션 재설정,...`; user decision 2026-12-08); `numerator/denominator = P[goal with target = score]`, already cut at
`MAX_EXPECTED_USES`. `score` is the unscaled decimal.

## Plot

`just plot` draws two figures from `out/curve.csv`: `out/curve.png` (expected uses against
the target, below) and `out/uses.png` (how many uses the entered target takes, further below).

`just plot` runs `uv run python -m plot.curve`: reads `out/curve.csv`, writes
`out/curve.png`. `just plot kind=armor level=160 ...` runs the export with those arguments
first, so a figure needs no TUI.

- x: target score. y: expected uses, **linear** (user decision 2026-12-07).
- A step line per exported curve (a step function; sources with equal tier rows already
  share one, see Export); a vertical line at the entered target, and each source's
  expected uses for that target in the legend.
- The x axis starts at the first target that takes some source `MIN_USES_DRAWN` (100)
  uses, or at the entered target if that is lower: below it the curve is flat on a linear
  scale.
- Colours come only from `plot/mocha.py`, the Catppuccin Mocha palette stored once
  (palette dict + a function that applies it to matplotlib's rcParams). No colour literal
  anywhere else.
- Each source has a fixed colour (`SOURCE_COLOURS` in `plot/mocha.py`, user decision
  2026-12-08): 타오르는 = red, 검은 = blue, 심연의 = green. Colours matched to the item icons
  were tried and rejected. A source without an
  entry takes the next colour of the cycle. Both figures use it, so a source keeps its
  colour when another one is not drawn.

### Uses for the entered target (`plot/uses.py`, user decision 2026-12-08)

The number of uses until the first success is geometric in `p = P[goal]`, so `p` alone
gives its whole distribution. Drawn as the **cumulative** chance, not the probability of
each exact count: `P[done within n uses] = 1 - (1 - p)^n`. The exact-count probabilities
only ever fall from `n = 1` (the likeliest single count is always 1), which reads as "it
usually takes one"; the cumulative curve answers what a player asks, "how many do I need to
be 90% sure".

- x: uses `n`. y: chance of having reached the target within `n` uses, in percent, linear.
- A step line per exported curve, `p` taken at the entered target. A source whose target is
  past the cutoff has no row there and is left out.
- The legend holds only each source's expected uses (user decision 2026-12-08: anything
  more made it crowded).
- Dotted guides at 90% and 99%. Where a line crosses one there is a dot with the number of
  uses written beside it in the line's colour (smallest `n` with `1 - (1 - p)^n >= q`).
  No vertical guides and no extra x ticks: the numbers of different sources fall too close
  together on the axis.
- The x axis ends at the uses 검은 환생의 불꽃 (`REFERENCE_SOURCE = "black"`, the flame players
  actually plan around) needs for 99% (user decision 2026-12-08; cutting at a 0.01% tail left
  the right half of the figure flat). If it is not drawn, the slowest drawn source's 99% is
  used instead.
- A source that has not reached 99% by then (타오르는 환생의 불꽃) gets a dot at the right
  edge, a dotted guide at that height and a y tick with the chance (`84.4%`), all in its colour.
  The tick is left out when it would sit on another tick.
- Works for a target of 0 too (a weapon aimed at by tier only), where the other figure is flat.
