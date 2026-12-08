# Compute the expected-value table into ./table.md
main:
    uv run python main.py

# Correctness and patch-readiness checks
check:
    uv run python -m tools.check

# Re-derive data/option_weight.csv from the published disclosure
weights:
    uv run python -m tools.derive_weights

# Lock guide TUI (the Rust release binary, built if needed)
tui:
    cargo run --release

# Rust checks: the port against the Python strategy (tests/parity)
test:
    cargo test --release

# Regenerate tests/parity/cases.rs from the Python strategy
goldens:
    uv run python -m tools.rust_goldens

# ruff + rustfmt + clippy
format:
    uv run ruff check --fix .
    uv run ruff format .
    cargo fmt
    cargo clippy --all-targets

# The lock guide in the real, board-remembering game, every goal it offers: exact solve +
# Bellman check (~30 s; goals run in parallel, one BLAS thread each)
verify:
    OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1 uv run python -m verify.exact

# The same goals simulated on the GPU with JAX (a few minutes); pinned to CUDA so a
# missing GPU fails instead of silently running on CPU
verify-sim *args:
    JAX_PLATFORMS=cuda uv run python -m verify.simulate {{args}}

# Re-record docs/demo.gif (needs agg and assets/fonts/D2Coding*.ttf, both local only)
# Rendered at 2x (32px) and shown at half width in README, so it reads as 16px but stays
# sharp on HiDPI screens. Keep README's width= at half the GIF width.
demo-gif:
    cargo build --release
    uv run python scripts/record-demo.py target/release/ability-guide target/demo.cast
    agg target/demo.cast docs/demo.gif \
        --font-dir assets/fonts --font-family D2Coding --font-size 32 \
        --theme 1e1e2e,cdd6f4,45475a,f38ba8,a6e3a1,f9e2af,89b4fa,f5c2e7,94e2d5,bac2de,585b70,f38ba8,a6e3a1,f9e2af,89b4fa,f5c2e7,94e2d5,a6adc8 \
        --last-frame-duration 6
