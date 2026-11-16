# Compute the expected-value table into ./table.md
main:
    uv run python main.py

# Correctness and patch-readiness checks
check:
    uv run python check.py

# Re-derive data/option_weight.csv from the published disclosure
weights:
    uv run python tools/derive_weights.py

# Cheapest strategy for a set of target options, e.g. `just combo --goal 레/레/레 boss_damage ...`
combo *args:
    uv run python combo.py {{args}}

# Interactive lock guide: pick goal, targets and current locks with the arrow keys
guide:
    uv run python guide.py
