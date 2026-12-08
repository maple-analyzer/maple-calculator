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

# Re-record docs/demo.gif (needs agg and assets/fonts/D2Coding*.ttf, both local only)
# Rendered at 2x (32px) and shown at half width in README, so it reads as 16px but stays
# sharp on HiDPI screens. Keep README's width= at half the GIF width.
demo-gif:
    cargo build --release
    /usr/bin/python3 scripts/record-demo.py target/release/jh-optimizer target/demo.cast
    agg target/demo.cast docs/demo.gif \
        --font-dir assets/fonts --font-family D2Coding --font-size 32 \
        --theme 1e1e2e,cdd6f4,45475a,f38ba8,a6e3a1,f9e2af,89b4fa,f5c2e7,94e2d5,bac2de,585b70,f38ba8,a6e3a1,f9e2af,89b4fa,f5c2e7,94e2d5,a6adc8 \
        --last-frame-duration 12
