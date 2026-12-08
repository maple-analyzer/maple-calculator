# Development

The README is for players who download the lock guide (user decision, 2026-12-04); everything
for working on the code lives here and in [CLAUDE.md](../CLAUDE.md).

## Commands

```sh
just main        # write table.md and the README results block
just tui         # build and run the lock guide (Rust)
just check       # correctness and patch-readiness checks (Python)
just test        # the Rust port against the Python numbers
just goldens     # regenerate the goldens `just test` uses
just format      # ruff, rustfmt, clippy
just weights     # re-derive data/option_weight.csv from the published percents
just verify      # 372 goals of the guide in the real game, solved exactly (~5.5 min, one process)
just verify-toy  # the solver behind it against a second solver (~3 min, up to ~2.3 GB)
just verify-sim  # the same, simulated on the GPU with JAX (minutes)
```

Python always runs through `uv run python`; the environment is managed with `uv`. The lock
guide builds with `cargo`; its only dependencies are `crossterm` and `unicode-width`.
Pushing a tag `ability-v*` builds the Windows and macOS (Apple Silicon) binaries into a draft
release (the root `.github/workflows/release.yml`).

To add a row to the README's 옵션 조합 table, add a line to
[option-selection.md § Combinations](option-selection.md#combinations) and run `just main`.

## Documents

Every number lives only in the CSVs under [`data/`](../data/).

| document | contents |
| --- | --- |
| [domain.md](domain.md) | game rules: reset types, grades, locking, exclusion, currencies; the assumption index |
| [problem.md](problem.md) | what the three stages are |
| [model.md](model.md) | the probability model and the stage formulas |
| [strategy.md](strategy.md) | the optimal strategy for a set of options, A2, how close it is to the full game |
| [data.md](data.md) | CSV layout |
| [rationalization.md](rationalization.md) | recovering exact weights from the rounded percents |
| [output.md](output.md) | `table.md` format |
| [readme-results.md](readme-results.md) | the README results block |
| [option-selection.md](option-selection.md) | rows and combinations shown in the tables |
| [patch-readiness.md](patch-readiness.md) | absorbing a game patch through the CSVs alone |
| [tui.md](tui.md) | the Rust lock guide |
| [verify.md](verify.md) | checking the guide in the real game: exact solve, Bellman check, JAX simulation |
| [todo.md](todo.md) | open work |
