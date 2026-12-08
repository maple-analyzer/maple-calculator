# CLAUDE.md

Expected number of uses of a 환생의 불꽃 / 추가옵션 재설정 to reach a bonus-stat (추가옵션)
goal in MapleStory. Rust computes, draws the figures and runs the TUI; Python only verifies.

Read [docs/model.md](docs/model.md) before touching the computation. Other specs:
[docs/data.md](docs/data.md), [docs/tui.md](docs/tui.md), [docs/verify.md](docs/verify.md).
The user's original notes are in `docs/notes/`.

## Commands

```sh
just tui      # the calculator
just check    # cargo test: reference values, model properties
just verify   # brute force + Monte Carlo -> verify/results.md (~40 s)
just format   # ruff, rustfmt, clippy
```

Release: push a `chuop-v*` tag; the root `.github/workflows/release.yml` builds `chuop-windows.exe` and
`chuop-macos` into a draft release, and the notes are written and published by hand.
User-facing Korean (README, TUI, release notes) is written in 해요체.

## Hard rules

- **The docs are the spec.** If a judgement call conflicts with `docs/`, ask. If a doc is
  wrong, fix the doc first.
- **Never install.** No `cargo add`, `uv add`, `uv sync`, `pip install`, and no edits to
  the dependency lists in `Cargo.toml` / `pyproject.toml`. Ask the user.
- **`uv run python` only**, never bare `python`.
- **Never hardcode game numbers.** They come from `data/*.csv`.
- **Integers until the last division** ([model.md](docs/model.md#exact-integer-arithmetic)).
- Key on `option_key`, never on `option_ko`.
- This crate only computes. The TUI is `apps/chuop-tui`, on the shared `crates/maple-tui`
  (keys, colours, prompts, tables); change shared behaviour there, once.
- Figures are SVG text built in `src/chart.rs`; their colours come only from its `mocha`
  module, which takes them from `theme/mocha.css` through `crates/maple-theme`.

## Glossary

| shorthand | meaning |
| --- | --- |
| 추옵 | 추가옵션, the bonus stats |
| 검환불 | 검은 환생의 불꽃 |
| 보공 | 보스 몬스터 데미지% (option `boss_damage`) |
| 스탯 효율 | a weight: what one unit of a component is worth in main stat |
| 추가옵션 값 | score: weighted sum of the option values (formerly 환산치) |
| 보총뎀 | 데미지% + 보스 몬스터 데미지%, one component (`damage`) |
| 잡옵 | junk option |

## Language

Anything the user reads (terminal replies, the TUI, README, `verify/results.md`) is Korean.
Docs, code, comments and commit messages are English; Korean stays only where it is data.
