# Rust lock guide (TUI)

The lock guide: one downloadable binary, so players without Python can use it. It
replaced the Python `just guide` (removed 2026-12-02). Python stays for the tables and the README (`just main`, `just check`).
Status: built (2026-12-02); `just tui` runs it, `just test` holds it to Python. Decisions
below are the user's, 2026-12-02.

## Follow `../scroll` first

Follow `../scroll` (the scroll-trace calculator):

- crossterm only, drawn by hand, in the shared `crates/maple-tui` (`prompt.rs`, `theme.rs`
  (Catppuccin Mocha), `table.rs` (`unicode-width`)); the app's `main.rs` has the panic hook
  that restores the terminal. No inquire, no ratatui.
- Same keys (j/k/arrows move, Enter/l answer, h/←/Esc back, Ctrl+C quits) and colours —
  the list cursor is scroll's bold Mauve. Add a multi-select prompt in scroll's style for the targets.
- CSVs embedded in the binary. Same `[profile.release]`, same `rustfmt.toml`.
- Dependencies are added by the user with `cargo add`, never by an agent.
- The compute side (chart, strategy, remaining spend) is a Rust rewrite of `ability/`; a parity test
  checks it against the Python numbers, as `scroll/tests/parity.rs` does.

## Screens

- Answered questions need not stay on screen: clear and redraw each step, with a small box
  at the top summarising the setup (targets, grades, reset type, event).
- Setup: pick 3 target options from `TARGET_OPTIONS` (`src/config.rs`, mirrored from
  `ability/config.py`, where it also limits the stage tables' lock choices: the 11 options from
  보공 to 일몹뎀, user decision 2026-12-02; stats, HP/MP and the rest are left out), then a
  grade per target (레전드리 or 유니크, that grade or above; asked only when the option rolls both,
  otherwise shown at once), then the event. The reset type follows from the grades
  ([strategy.md § per-target](strategy.md#per-target-reset-type-a-hardcoded-exception)).
  Once every grade is known (before the event question) the goal box shows the goal
  reordered top grade first, then by option name (`Goal::ordered`; 유/레/유 reads 레/유/유,
  user decision 2026-12-04); the value does not depend on target order.
  When that reset charges two currencies (`advanced`), the exchange rate the ranking uses is
  asked last: "명성치 1만을 몇 만 메소로" (default 400, `MESO_VALUE`), shown in the goal box
  as 추천 기준 환산.
- Current state box: one row per line, `1  <option>`; an empty line is a dim `·`. While
  locks or a reset's result are entered line by line, the asked line is `▸ n ?` in the
  cursor colour, answered empty lines read 잠그지 않음 / 목표 옵션이 아님, and the box updates
  with every answer. Unchosen goal-box names are white (yellow is unique).
- Amounts are whole 만 / 억, rounded up (the player's worse side; user decision 2026-12-04).
  They carry their currency name in the summary, one row per currency, amounts
  right-aligned (`3,002만 명성치`); the "이번에 뜨면" cost column is headed "추천대로 할 때 남은
  비용" (user decision 2026-12-04). Remaining
  expected spend per currency, expected resets; no standard deviation (user decision
  2026-12-04, [strategy.md](strategy.md#remaining-spend)).
- "이번에 뜨면" table: each single new useful hit (target × free line, [strategy.md](strategy.md)); the no-hit outcome is left out, since the
  game's auto-reset skips it (user decision 2026-12-04). Per row the policy's advice
  as the lines left locked ("2·3번 잠금", "3번만 잠금", "모두 풀기"; user decision 2026-12-04) and the remaining cost after following it. Outcomes
  with two or more new hits are rare; they are shown only after "결과 입력", where the
  player says what showed on each line and sees that one outcome's lock choices, each
  choice boxed as one 3-line bundle; the cost and reset numbers beside the boxes are
  right-aligned per column (each currency, the reset count) across all boxes.
- When the no-hit outcome releases a lock, a three-line notice says so: that the state is not
  worth holding, the advice ("추천: 1번 줄 해제"), and how the remaining spend and resets change
  (kept → released; the kept values are already in the summary above). The menu offers
  "추천대로 잠금 풀기". Both are skipped when the shown (rounded-up) costs are the same: the
  lock costs nothing visible and a held target keeps the character stronger (user decision
  2026-12-04).
- Lock and result questions remember each line's answer, so h back to a line points at what
  was chosen there.
- `name · grade` lists align their dots.
- No Markdown export.

## Code

| module | role |
| --- | --- |
| `data.rs` | the embedded CSVs, a quote-aware splitter |
| `config.rs` | mirror of `ability/config.py`: `MESO_VALUE`, `EVENT_MULTIPLIER`, `TARGET_GRADES`, `TARGET_OPTIONS` (checked by `just check`), the per-target reset rule, display names and units |
| `chart.rs` | `Chart::load`, prices per lock count |
| `strategy.rs` | `ability/strategy.py` for per-target goals: the roll as a recursive walk, policy iteration, remaining spend |
| `guide.rs` | `Goal` → `Session`; target and grade choices, single-hit outcomes, ranked lock choices |
| `apps/ability-tui`: `display.rs`, `tui.rs` | the screens; `main.rs` the panic hook |
| `crates/maple-tui`: `theme.rs`, `table.rs`, `prompt.rs` | shared with the other calculators: `select`, `number`, `multi_select`, `select_blocks`; lists scroll to fit the terminal |

Parity: `tools/rust_goldens.py` (`just goldens`) writes `tests/parity/cases.rs` from the
Python strategy; `tests/parity.rs` compares every state's value and remaining means at 1e-9.
Regenerate it after changing the strategy, the CSVs or the mirrored config. Values include
A2 the way the Python strategy does: where one line is rerolled, entered on an empty board
([strategy.md](strategy.md#the-identical-result-reroll-a2)).

Release, as in scroll: pushing an `ability-v*` tag runs the root `.github/workflows/release.yml`, which tests and
builds on Windows and macOS (Apple Silicon) and attaches
`ability-guide-windows.exe` and `ability-guide-macos` to a draft GitHub
release; notes are written and published by hand.
