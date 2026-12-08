# Verification

Two independent checks of the Rust numbers. Both live in `verify/` and read `data/*.csv`
themselves (`verify/game.py`); neither shares code with `src/`.

| check | how | passes when |
| --- | --- | --- |
| brute force | `verify/exact.py`: every set of 4 options with every tier assignment, no junk grouping, integer weights | the exported scores are exactly the brute-force scores within the cutoff, with equal numerators |
| Monte Carlo | `verify/monte_carlo.py`: numpy, seeded, 4,000,000 uses, scores in the same scaled integers | simulated probability within 4 standard errors of the exact one (standard error from the exact probability; an impossible goal must have no simulated hit) |

The brute force is what catches a small error in a rare goal (a wrong junk multiplicity
moves a 0.05% probability by far less than a simulation can resolve); the simulation is
what catches a misreading of the rules that both exact computations could share.

`just verify` builds the release binary, runs each row of `verify/cases.csv` (one `export`
argument string) through it, runs both checks once per distinct tier row (as the export has them), and writes
`verify/results.md`. It exits non-zero on a failure.

`cargo test` (`just check`, `tests/reference.rs`) additionally pins reference values
supplied by the user (2026-12-07), both for 검은 환생의 불꽃:

| goal | expected uses |
| --- | --- |
| weapon, attack tier 7, no score | 475 (4/19 * 1%) |
| level 160 armor, `str=1 attack=3 all_stat=10`, target 120 | 119 (118.45 rounded up; the user remembered "about 119") |
