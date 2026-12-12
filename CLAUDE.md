# CLAUDE.md

MapleStory calculators in one Cargo workspace: `crates/chuop` (추가옵션), `crates/scroll`
(주문서: 주문의 흔적, 놀라운 긍정의 혼돈 주문서), `crates/ability` (어빌리티), `crates/starforce` (스타포스, website only),
`crates/hexa-stats` (헥사스탯, website only). Those crates only compute. `apps/<name>-tui` is each TUI calculator's terminal program, built on the
shared `crates/maple-tui` (colours, tables, prompts).
The palette is written once, in `theme/mocha.css`; Rust reads it through `crates/maple-theme`.
SVG figures are drawn with `crates/maple-chart`; each calculator's `chart.rs` decides what is
drawn, in which colours and words.
`web/` is the website (Vite + TypeScript, no framework), which calls the same crates through
`crates/maple-wasm`.
The plan towards a website is [roadmap.md](roadmap.md). Each crate's own `CLAUDE.md` and `docs/`
hold its model and rules; read them before touching that crate.

## Commands

```sh
just test                 # every Rust test
just format               # rustfmt, clippy, ruff
just scroll tui           # a calculator's own recipe: just <chuop|scroll|ability> <recipe>
just --list --list-submodules
just demo-gif chuop       # re-record docs/demo/<app>.gif
just wasm-check           # build crates/maple-wasm and diff its output against native
just web                  # build the website into web/dist (wasm, tsc, vite build)
just web-check            # page text and screenshots from headless Firefox, into target/web-check
```

Release: push a tag `<name>-v<version>` (`scroll-v0.1.3`, the version in `apps/scroll-tui/Cargo.toml`);
`.github/workflows/release.yml` builds only that program into a draft release.
Each README links its own program's releases (`releases?q=<name>`), because GitHub's single
"Latest" badge lands on whichever program was released last.

Website: every push to `main` runs `.github/workflows/pages.yml`, which builds with `just web`
and deploys to <https://maple-analyzer.github.io/maple-calculator/>.

## Direction

The website comes first (user decision, 2026-12-08): new features and screens are designed
and judged there. The TUIs stay and follow through the shared `view` text, but get no polish
of their own, and a TUI release is cut only when it is worth one.

## Hard rules

- **Never install.** No `cargo add`, `cargo install`, `rustup target add`, `uv add`,
  `uv sync`, `npm install`, and no edits to dependency lists. Propose the command; the user
  runs it.
- **`uv run python` only**, never bare `python`.
- **Never hardcode game numbers.** They come from each crate's `data/*.csv`.
- **Features a player uses are Rust.** Python is for verification and maintainer tools.
- Compute crates never touch the terminal; apps may read them, never the reverse.
- A TUI behaviour shared by the calculators is changed in `crates/maple-tui`, never copied
  into an app.
- How a number is written (rounding, 억/만, percent) lives in each crate's `format` module,
  and every word a screen shows (labels, questions, titles, advice) in its `view` module, so
  the TUI and the website show the same text. `apps/` and `web/` add colour and layout only;
  `crates/maple-wasm` only hands `view` over to the page.
- The website's servers (`vite`, `vite preview`, Firefox's Marionette) listen on 127.0.0.1
  only, on fixed ports, and are stopped after a check. Never pass `--host`. A
  `just web-preview` the user left running is theirs: `web-check` uses it and must not stop it.
- Shared settings live once at the root (`Cargo.toml` versions, `Cargo.lock`,
  `rustfmt.toml`, `ruff.toml`, release workflow). Do not add per-crate copies.

## Language

Anything the user reads (terminal replies, TUI, README, roadmap, release notes) is Korean,
in 해요체. Docs, code, comments and commit messages are English.
