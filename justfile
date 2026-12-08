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
    ruff check --fix .
    ruff format .

# Re-record docs/demo/<app>.gif (app: jh, ability or chuop). Needs agg and
# assets/fonts/D2Coding*.ttf, both local only.
demo-gif app:
    cargo build --release -p {{app}}-tui
    /usr/bin/python3 scripts/record-demo.py {{app}}

# Build the website's wasm module into target/wasm-pkg. Needs the wasm32-unknown-unknown
# target and .tools/bin/wasm-bindgen (same version as the wasm-bindgen crate), both local only.
wasm:
    cargo build --profile wasm --locked -p maple-wasm --target wasm32-unknown-unknown
    .tools/bin/wasm-bindgen --target web --out-dir target/wasm-pkg target/wasm32-unknown-unknown/wasm/maple_wasm.wasm

# The wasm module must give the same text as the native build over a sweep of inputs; also
# times the 어빌리티 solve on both sides. Needs node.
wasm-check: wasm
    mkdir -p target/wasm-check
    cargo run --release -p maple-wasm --example sweep -- target/wasm-check
    node crates/maple-wasm/check.mjs target/wasm-pkg target/wasm-check
