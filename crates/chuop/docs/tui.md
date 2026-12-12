# TUI, figures and export

## Follow `../scroll` and `../ability`

The terminal code is not in this crate: the screens are `apps/chuop-tui` (`main.rs`, `tui.rs`,
`display.rs`), built on the shared `crates/maple-tui` (`prompt.rs`, `theme.rs`, `table.rs`).

- crossterm only, drawn by hand (`maple-tui`); `main.rs` has the panic hook that restores
  the terminal. No ratatui.
- Same keys (j/k/arrows move, Enter/l answer, h/Left/Esc back, Ctrl+C quits), same colour
  roles (`LABEL`, `VALUE`, `EMPHASIS`, `NOTE`), same form flow as `scroll/src/tui.rs`: ask the
  steps once, show the result, then 입력값 수정 / 처음부터 다시 입력 / 종료.
- The form flow is `maple_tui::form`, shared with scroll: the app gives its steps and its result
  screen (plus the menu item that saves the figures).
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
| 최대 HP | the tiers 7 ... 3 as the HP they give at the item's level (`4,900 이상` ... `2,100 이상` at 250; `values.csv` `max_hp`, user decision 2026-12-08) / 상관없음 | 데몬 어벤져 |
| 스탯 효율 (the weights), one per component | typed decimal, default 0 (`str`: 1, `attack`: 3, `all_stat`: 10, `damage`: 14; `DEFAULT_WEIGHTS`, user decision 2026-12-08) | always |
| 목표 추가옵션 값 (the target score) | typed decimal, default 0 | some weight is non-zero |

The website asks the same questions in one form (`crates/maple-wasm/src/chuop_page.rs`), but
always shows all of them so that the form keeps its shape (user decision 2026-12-08): a
question that is not asked for the item is disabled and its answer is not sent. The weights
sit two to a row under the heading `view::weights_heading` (스탯 효율 입력), each labelled by
its unit alone (`STR 1`); the TUI, which asks one at a time, says `STR 1 스탯 효율`.
The page keeps one 목표 추가옵션 값 per item kind (a weapon and other equipment are aimed at
different scores) and shares the weights (user decision 2026-12-08).

The weapon's attack tier has no "상관없음": a weapon without its attack option is never a
goal (user decision 2026-12-07).

## Result screen

- Header: the answers, as in scroll. It always has the same four rows (아이템, 필수 옵션, 스탯 효율,
  목표 추가옵션 값); a row the goal has nothing for says `없음`, dimmed (user decision
  2026-12-08: the screen must not change shape between goals).
- One row per source: probability and expected uses with the source's unit. A priced source
  (추가옵션 재설정) shows what those uses cost instead (`3.6억 메소`): its uses are those of
  the unpriced source with the same tier row (검은 환생의 불꽃), which a footnote says
  (`view::sources_notes`; user decision 2026-12-08, replacing a separate 메소 column).
- A table of nearby targets against the sources (headed by their `short_ko`: 타환불, 검환불,
  재설정, 심환불; user decision 2026-12-08), expected uses in each cell: the entered
  target and 4 targets on each side, spaced by the largest of 1, 2, 5, 10, 20, 50, ... not
  above a twentieth of the target. A cell past the cutoff ([model.md](model.md#cutoff))
  shows `—`; a row where every source is past it is left out. Skipped when no weight is set.
  A priced source's column holds the cost, always in 억 with one decimal so the column lines
  up. Footnotes (`view::nearby_notes`) explain `—` and the cost column.
- Menu adds "그래프 저장": writes the [figures](#figures) as `out/curve.svg` and
  `out/uses.svg` under the folder the program was started in, and says where they went. A goal
  with no figure says so. A failed save prints the error and returns to the menu.

Expected uses: whole numbers, rounded up (user decision 2026-12-07). Meso: the rounded
uses times the price, in 조 / 억 with one decimal, whole 만 below 1억.

## Figures

Two figures, drawn from the report as SVG text by `src/chart.rs` (`chart::charts`) on the
shared `crates/maple-chart`, with no file access. The website shows the text as it is, under the tables; the
TUI saves it. Both therefore show the same figure. They replace the matplotlib figures of
`plot/` (removed 2026-12-08); `tests/reference.rs` holds numbers recorded from those.

- Words come from `view`, number text from `format`; `chart.rs` decides what is drawn and its
  colours, and `maple_chart` places it.
- Colours come only from the `mocha` module in `chart.rs`, which takes them from
  `theme/mocha.css` through `crates/maple-theme`, like the rest of the project. Each source
  has a fixed colour (`SOURCE_COLOURS`, user decision 2026-12-08): 타오르는 = red, 검은 = blue,
  심연의 = green. Colours matched to the item icons were tried and rejected. A source without
  an entry takes one of `OTHER_COLOURS` by its position. Both figures use it, so a source
  keeps its colour when another one is not drawn.
- One line per distinct tier row (`Report::lines`): sources with equal tier rows share a
  line, named after the first of them only (검은 환생의 불꽃; user decision 2026-12-08,
  naming them all was cluttered).
- The goal is written above each figure on one line, set smaller when it is long.
- There is no font to measure text with (a saved file is drawn with the reader's fonts), so
  nothing is laid out by a text's width: the legend has no box, its numbers are set flush in
  a column of fixed width (so they line up without a colon after names of different
  lengths), its other texts are anchored at the corner it sits in, and text over lines gets
  an outline in the background colour. The one estimate left (Hangul a full square, the rest
  about half) only decides whether a long title is set smaller.
- Both figures are cut by one number (user decision 2026-12-08): the uses 검은 환생의 불꽃
  (`REFERENCE_SOURCE = "black"`, the flame players actually plan around) needs to reach the
  entered target with a chance of 99%, the smallest `n` with `1 - (1 - p)^n >= 0.99`
  (`Chance::uses_to_be`). If that source is past the cutoff at the target, the slowest line
  that is not takes its place.

### Expected uses against the target (`curve`)

- x: target score. y: expected uses, **linear** (user decision 2026-12-07).
- A line per source, straight from one attainable score within the cutoff
  ([model.md](model.md#cutoff)) to the next (user decision 2026-12-08; drawn as a staircase
  before, which is what the numbers are: a target between two attainable scores takes the
  higher one's uses). A dashed vertical line at the entered target with a dot on each line
  where the line crosses it (between two attainable scores that is on the straight piece,
  below the exact uses), and each line's exact expected uses for that target in the legend,
  top left.
- The x axis starts one below the first target that takes some source `MIN_USES_DRAWN` (100)
  uses, or one below the entered target if that is lower (never below 0): below it the curve
  is flat on a linear scale.
- With the entered target marked (0 counts), the figure ends at the highest target the
  reference line reaches within the number above, but not before `MIN_TARGETS_PAST` (3)
  attainable targets past the entered one (user decision 2026-12-08: drawn up to the cutoff,
  the part around the target was too small to read). A flat cut at a chance of 1% was
  considered and rejected: it is 100 expected uses, below many entered targets.
- The y axis fits what is drawn between the two ends, up to that cut. Lines leave the plot
  area where they pass it.
- A target no line reaches is not marked, and the figure is neither stretched to it nor cut.
- Not drawn when no weight is set (every target is then the same goal).

### Uses for the entered target (`uses`, user decision 2026-12-08)

The number of uses until the first success is geometric in `p = P[goal]`, so `p` alone
gives its whole distribution. Drawn as the **cumulative** chance, not the probability of
each exact count: `P[done within n uses] = 1 - (1 - p)^n`. The exact-count probabilities
only ever fall from `n = 1` (the likeliest single count is always 1), which reads as "it
usually takes one"; the cumulative curve answers what a player asks, "how many do I need to
be 90% sure". Horizontal bars per source (50% / 90% / 99% uses) were tried and rejected by
the user the same day.

- x: uses `n`. y: chance of having reached the target within `n` uses, in percent, linear.
- A smooth curve per line through `SAMPLES` points of `1 - (1 - p)^x`, `p` taken at the
  entered target (not a staircase over whole uses). A line whose target is past the cutoff
  is left out, and so is one that is certain of the target (`p = 1`, e.g. a target of 0 with
  no required option: its curve would be a single point); with no line left the figure is
  not drawn.
- Dotted guides at 90% and 99% (`MARKS`). Each line carries dots with a text beside them in
  its colour: at its expected uses (`평균 119`, `view::mean_mark`) and where it crosses a
  guide (the number of uses). A dot past the right edge is left out. No vertical guides and
  no extra x ticks: the numbers of different sources fall too close together on the axis.
- The legend, at the bottom right, only names the lines; their numbers are on the curves.
- The x axis ends at the number both figures are cut by (cutting at a 0.01% tail left the
  right half of the figure flat). A line that has not reached 99% by then (타오르는 환생의
  불꽃) simply ends lower; nothing marks where.
- Works for a target of 0 too when that is not certain (a weapon aimed at by tier only).

## Export

For `verify/` only (docs/verify.md); the player-facing menu no longer writes it. `out/curve.csv`
by default (`out=` names another path), written by

    cargo run --release -p chuop-tui -- export kind=armor level=160 str=1 attack=3 all_stat=10 target=120

(`key=value` arguments, parsed by hand; a weight left out takes its `DEFAULT_WEIGHTS`
value, so `all_stat` is 10 unless given and `all_stat=0` turns it off, and likewise `str`, `attack`, `damage`; `demon_avenger=1`, `attack_tier=6`, `hp_tier=5`
for the rest). A key given twice is an error. When every weight is 0 the target is taken as
0, as in the TUI. The website builds the same goal from its form's answers.

Lines starting with `#` carry the settings (one `# key=value` per line); given back as
arguments they reproduce the goal, so a weight is listed whenever it
differs from its default. Then `source_key,source_ko,score,numerator,denominator`: one row per attainable
score per distinct tier row: sources with equal tier rows are written once, under the first
one's `source_key` and with their names joined by ` / ` in `source_ko`
(`black,검은 환생의 불꽃 / 추가옵션 재설정,...`; user decision 2026-12-08); `numerator/denominator = P[goal with target = score]`, already cut at
`MAX_EXPECTED_USES`. `score` is the unscaled decimal.
