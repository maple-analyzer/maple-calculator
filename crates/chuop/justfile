# Interactive calculator (the release binary, built if needed)
tui:
    cargo run --release

# Reference values and model properties
check:
    cargo test --release

# Draw a goal without the TUI, e.g. `just plot kind=armor level=160 str=1 attack=3 all_stat=10 target=120`.
# With no arguments: redraw the out/curve.csv last saved from the TUI.
plot *args:
    {{ if args == "" { "" } else { "cargo run --release --quiet -- export " + args } }}
    uv run python -m plot.curve
    uv run python -m plot.uses

# Brute force and Monte Carlo against the Rust numbers; writes verify/results.md (~40 s)
verify:
    cargo build --release
    uv run python -m verify.run

# ruff + rustfmt + clippy
format:
    uv run ruff check --fix .
    uv run ruff format .
    cargo fmt
    cargo clippy --all-targets
