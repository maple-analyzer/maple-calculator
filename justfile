# Each calculator keeps its own recipes: `just jh tui`, `just chuop check`, `just ability verify`.
# `just --list --list-submodules` shows them all. They run inside that calculator's folder.
mod chuop 'crates/chuop'
mod jh 'crates/jh'
mod ability 'crates/ability'

# Every Rust test in the workspace
test:
    cargo test --release --workspace

# rustfmt + clippy for the workspace, ruff for the Python tools
format:
    cargo fmt --all
    cargo clippy --workspace --all-targets
    uv run ruff check --fix .
    uv run ruff format .

# Re-record docs/demo/<app>.gif (app: jh, ability or chuop). Needs agg and
# assets/fonts/D2Coding*.ttf, both local only.
demo-gif app:
    cargo build --release -p {{app}}-tui
    /usr/bin/python3 scripts/record-demo.py {{app}}
