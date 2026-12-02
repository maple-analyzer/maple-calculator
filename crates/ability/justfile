# Compute the expected-value table into ./table.md
main:
    uv run python main.py

# Correctness and patch-readiness checks
check:
    uv run python -m tools.check

# Re-derive data/option_weight.csv from the published disclosure
weights:
    uv run python tools/derive_weights.py

# Cheapest strategy for a set of target options, e.g. `just combo --goal 레/레/레 boss_damage ...`
combo *args:
    uv run python -m tools.combo {{args}}

# Interactive lock guide: pick goal, targets and current locks with the arrow keys
guide:
    uv run python -m tools.guide
