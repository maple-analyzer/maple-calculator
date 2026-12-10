# CLAUDE.md

Hexa stat (헥사스탯) cost calculator for MapleStory, website only (no TUI). Given a goal
(main option at level X or above, and the larger sub option at level Y or above), the
fragment price, the reset cost and the event, it reports the expected cost until the goal
under three strategies side by side, the chance of meeting the goal within a number of
fragments (a figure, and a row for the fragments held), the optimal strategy as a table, and
what pressing the rest of that round adds.

Rust only: the model was sketched in Python during the design discussion (not kept); its
numbers are pinned in `strategy::tests::matches_the_sketch`. `info.md` is the user's own
description of the game and the request, in Korean; leave it as it is.

## Where things are

| file | what |
| --- | --- |
| `data/level.csv` | main chance and fragment cost by main level |
| `data/rules.csv` | attempts per round, reset threshold, level cap, event, default reset cost |
| `src/game.rs` | the round as a Markov chain over (main, big sub, small sub) |
| `src/strategy.rs` | the three strategies, their expectations (module doc: renewal, Dinkelbach) |
| `src/report.rs` | one case solved for every strategy; the optimal plan table |
| `src/chance.rs` | exact chance within n fragments (renewal sum, then its geometric tail) |
| `src/chart.rs` | that chance as an SVG figure, drawn with the shared `crates/maple-chart` |
| `src/format.rs`, `src/view.rs` | the page's numbers and words |
| `examples/hexa_page.rs` | the result screen as text, and the solve time (~0.3 ms) |

## Game rules (confirmed by the user, beyond the tables)

- Every attempt raises exactly one option; attempts used = sum of the levels. The subs can
  be swapped freely, so only the larger sub counts for the goal.
- Sub chance = (1 − main chance) / 2 each; a sub capped at the max level hands its share
  to the other sub, the main chance unchanged (0/10/0: main 35%, the other sub 65%).
- At main 10 the main chance is 0 and an attempt still costs its fragments.
- A reset is allowed once a round has used `reset_after` attempts; it returns to 0/0/0.
- Event: main chance × `event_factor` from main level `event_min_level` up.

## Decisions

- Objective: expected meso (fragments × fragment price + resets × reset cost), until the
  goal is met; every strategy stops there. Pressing the rest of the round is reported
  apart (expected extra fragments and final levels, given success, per strategy), and does
  not enter the optimisation.
- Strategies: naive (reset only at the round's end), reset as soon as the goal is out of
  reach, and optimal.
- Fragment price default 7,000,000 meso (`view::FRAGMENT_DEFAULT`, a market price); the
  reset cost default comes from `rules.csv`.
- The page calculates only when its button is pressed, as star force does.
- The strategy table shows the optimal strategy only: rows = attempts used from
  `reset_after`, columns = main level, cells = 계속 / 초기화 / "N↑" (press on when the larger
  sub is N or above). Attempts and main fix the subs' sum, so the larger sub is the only
  thing left; the optimal reset set is a threshold in it (`optimal_steps_are_thresholds`,
  every goal, event, reset 0–1e11). On the page, the columns that are 완료 in every row
  merge into one cell.
- Sub goals 1 to `Tables::sure_sub()` (5) are not offered (user decision 2026-12-10): a
  round pressed to its end reaches that larger sub whatever the main level, so such a goal
  is the main goal plus a few presses in the same round (goal + finish totals are equal).
- The chance counts fragments only, resets left out; the note under the figure gives the
  resets' share of the optimal total cost. Summed exactly per fragment unit (no grid) until
  the decay settles, then its geometric tail (agrees with the full sum to 1e-9).
- The figure sits right under the cost table (the user wants it seen; tables get skipped).
  No cost-table visualisation (user decision 2026-12-10): the 무지성 대비 비용 row already
  says how much a strategy saves.
- The page opens at main 7, sub 상관없음 (user decision 2026-12-10).
- Number boxes take only digits (and one point for decimals), on every page (`numbersOnly`
  in `web/src/ui.ts`). "너무 큰 금액이에요" stays as an `i64` overflow guard.

## Commands

```sh
cargo test -p hexa-stats --release
cargo run --release -p hexa-stats --example hexa_page -- 10 7 [event]
```
