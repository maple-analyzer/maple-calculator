# Each calculator keeps its own recipes: `just scroll tui`, `just chuop check`, `just ability verify`.
# `just --list --list-submodules` shows them all. They run inside that calculator's folder.
mod chuop 'crates/chuop'
mod scroll 'crates/scroll'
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

# Re-record docs/demo/<app>.gif (app: scroll, ability or chuop). Needs agg and
# assets/fonts/D2Coding*.ttf, both local only.
demo-gif app:
    cargo build --release -p {{app}}-tui
    /usr/bin/python3 scripts/record-demo.py {{app}}

# Build the website's wasm module into web/src/wasm. Needs the wasm32-unknown-unknown
# target and .tools/bin/wasm-bindgen (same version as the wasm-bindgen crate), both local only.
wasm:
    cargo build --profile wasm --locked -p maple-wasm --target wasm32-unknown-unknown
    .tools/bin/wasm-bindgen --target web --out-dir web/src/wasm target/wasm32-unknown-unknown/wasm/maple_wasm.wasm

# The wasm module must give the same text as the native build over a sweep of inputs; also
# times the 어빌리티 solve on both sides. Needs node.
wasm-check: wasm
    mkdir -p target/wasm-check
    cargo run --release -p maple-wasm --example sweep -- target/wasm-check
    node crates/maple-wasm/check.mjs web/src/wasm target/wasm-check

# Type-check and build the website into web/dist (needs `just wasm` first).
web: wasm
    cd web && npx --no-install tsc && npx --no-install vite build

# Look at the built website in headless Firefox: page text and screenshots into
# target/web-check. Serves on 127.0.0.1 only and stops everything when done.
web-check *args: web
    /usr/bin/python3 scripts/web-check.py {{args}}

# Serve the built website on 127.0.0.1:41573 until Ctrl-C, to look at it yourself through an
# SSH tunnel: ssh -N -L 41573:127.0.0.1:41573 <server>, then open
# http://localhost:41573/maple-calculator/
web-preview: web
    cd web && npx --no-install vite preview
