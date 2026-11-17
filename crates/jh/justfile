# Interactive: item info once, then any state -> expectation and best next move
tui:
    uv run python -m scroll.tui

# One-shot, e.g. `just trace 방어구 --모자 --level 160 --kind 30 --no-fever --no-half --no-ark --state 0/3`
trace *args:
    uv run python -m scroll.cli {{args}}

# Solver self-checks (closed forms, optimal <= every threshold rule, option values, Monte Carlo)
check:
    uv run python -m scroll.checks
