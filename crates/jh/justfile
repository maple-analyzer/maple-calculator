# Interactive calculator (the release binary, built if needed)
tui:
    cargo run --release

# Solver checks: parity with the old Python solver, closed forms, Monte Carlo
check:
    cargo test --release

# rustfmt + clippy
format:
    cargo fmt
    cargo clippy --all-targets
