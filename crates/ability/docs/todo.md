# TODO

Open items only. Delete an item in the same change that finishes it.

| Item | Proposed | Done |
| --- | --- | --- |
| Let the lock guide ask each target for a lowest value (`Goal::floors`, already computed and parity-tested; needs the question, its `view` text and the page). Offer the values of the chosen grade from `option_value.csv`, lowest first as the default. | 2026-12-08 | |
| Rebuild `verify/` (exact game, Bellman check, toy chain, JAX simulation) on (option, value) boards: the real game applies the identical-result reroll on every rerolled line and remembers the board across lock changes, the locked lines' values included. Then re-measure the guide's gap and replace the notice and numbers in verify.md. | 2026-12-08 | |
