# CLAUDE.md

Hexa stat (헥사스탯) cost calculator for MapleStory, website only (no TUI). Given a goal
(main option at level X or above, and the larger sub option at level Y or above), the
fragment price, the reset cost and the event, it reports the expected cost until the goal
under three strategies side by side, and what pressing the rest of that round adds.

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
| `src/report.rs` | one case solved for every strategy |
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
- The strategy table (when to reset, per attempt and state) is decided after the
  calculator is in use; `Policy::resets_at` already answers it per state.

## Commands

```sh
cargo test -p hexa-stats --release
cargo run --release -p hexa-stats --example hexa_page -- 10 7 [event]
```
