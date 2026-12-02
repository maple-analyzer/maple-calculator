# Rust lock guide (TUI)

A Rust port of `just guide` that ships as one downloadable binary, so players without
Python can use it. Python stays for the tables and the README (`just main`, `just check`).
Status: built (2026-12-02); `just tui` runs it, `just test` holds it to Python. Decisions
below are the user's, 2026-12-02.

## Follow `../jh` first

When `tools/guide.py` and `../jh` (the scroll-trace calculator) disagree, follow `jh`:

- crossterm only, drawn by hand: `prompt.rs`, `theme.rs` (Catppuccin Mocha), `table.rs`
  (`unicode-width`), `main.rs` (panic hook restores the terminal). No inquire, no ratatui.
- Same keys (j/k/arrows move, Enter/l answer, h/←/Esc back, Ctrl+C quits) and colours —
  the list cursor is jh's bold Mauve. Add a multi-select prompt in jh's style for the targets.
- CSVs embedded in the binary. Same `[profile.release]`, same `rustfmt.toml`.
- Dependencies are added by the user with `cargo add`, never by an agent.
- The compute side (chart, strategy, spread) is a Rust rewrite of `ability/`; a parity test
  checks it against the Python numbers, as `jh/tests/parity.rs` does.

## Screens

- Answered questions need not stay on screen: clear and redraw each step, with a small box
  at the top summarising the setup (targets, grades, reset type, event).
- Setup: pick 3 target options, then a minimum grade per target, then the event. The reset
  type follows from the grades ([strategy.md § per-target](strategy.md#per-target-reset-type-a-hardcoded-exception)).
- Current state box: one row per line, `1  <option>`; an empty line is a dim `·`. Remaining
  expected spend per currency, std, expected resets.
- "이번에 뜨면" table: for each single new hit (target × free line), the policy's advice
  (lock or pass, plus any lock it releases) and the remaining cost after following it. Outcomes
  with two or more new hits are rare; they are shown only after "결과 입력", where the
  player says what showed on each line and sees that one outcome's lock choices, each
  choice boxed as one 3-line bundle.
- No Markdown export.

## Code

| module | role |
| --- | --- |
| `data.rs` | the embedded CSVs, a quote-aware splitter |
| `config.rs` | mirror of `ability/config.py`: `MESO_VALUE`, `EVENT_MULTIPLIER`, `MINIMUM_GRADES`, the per-target reset rule, display names and units |
| `chart.rs` | `Chart::load`, prices per lock count |
| `strategy.rs` | `ability/strategy.py` for per-target goals: the roll as a recursive walk, policy iteration, spread |
| `guide.rs` | `Goal` → `Session`; target and grade choices, single-hit outcomes, ranked lock choices |
| `theme.rs`, `table.rs` | from `../jh` (adds `YELLOW` for unique) |
| `prompt.rs` | jh's `select`, plus `multi_select` and `select_blocks`; lists scroll to fit the terminal |
| `display.rs`, `tui.rs` | the screens; `main.rs` the panic hook |

Parity: `tools/rust_goldens.py` (`just goldens`) writes `tests/parity/cases.rs` from the
Python strategy; `tests/parity.rs` compares every state's value, mean and std at 1e-9.
Regenerate it after changing the strategy, the CSVs or the mirrored config. Values ignore
A2 for now, as the Python ones do ([todo.md](todo.md)).

Release, as in jh: pushing a `v*` tag runs `.github/workflows/release.yml`, which tests and
builds `ability-guide.exe` (Windows) and `ability-guide` (Apple Silicon) into a draft
GitHub release; notes are written and published by hand.
