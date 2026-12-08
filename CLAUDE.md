# CLAUDE.md

MapleStory calculators in one Cargo workspace: `crates/chuop` (추가옵션), `crates/jh`
(주문의 흔적), `crates/ability` (어빌리티). Each is a Rust TUI today; the plan towards shared
crates and a website is [roadmap.md](roadmap.md). Each crate's own `CLAUDE.md` and `docs/`
hold its model and rules; read them before touching that crate.

## Commands

```sh
just test                 # every Rust test
just format               # rustfmt, clippy, ruff
just jh tui               # a calculator's own recipe: just <chuop|jh|ability> <recipe>
just --list --list-submodules
just demo-gif chuop       # re-record docs/demo/<app>.gif
```

Release: push a tag `<package>-v<version>` (`jh-v0.1.3`); `.github/workflows/release.yml`
builds only that program into a draft release.

## Hard rules

- **Never install.** No `cargo add`, `cargo install`, `rustup target add`, `uv add`,
  `uv sync`, `npm install`, and no edits to dependency lists. Propose the command; the user
  runs it.
- **`uv run python` only**, never bare `python`.
- **Never hardcode game numbers.** They come from each crate's `data/*.csv`.
- **Features a player uses are Rust.** Python is for verification and maintainer tools.
- Compute code never touches the terminal; display code may read it, never the reverse.
- Shared settings live once at the root (`Cargo.toml` versions, `Cargo.lock`,
  `rustfmt.toml`, `ruff.toml`, release workflow). Do not add per-crate copies.

## Language

Anything the user reads (terminal replies, TUI, README, roadmap, release notes) is Korean,
in 해요체. Docs, code, comments and commit messages are English.
