# Compute the expected-value table into ./table.md
main:
    uv run python main.py

# Correctness and patch-readiness checks
check:
    uv run python check.py

# Re-derive data/option_weight.csv from the published disclosure
weights:
    uv run python tools/derive_weights.py
