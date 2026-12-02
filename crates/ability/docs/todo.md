# TODO

Open items only. Delete an item in the same change that finishes it.

| Item | Proposed | Done |
| --- | --- | --- |
| A2 (identical-result reroll, [domain.md §3.3](domain.md#33-identical-result-reroll)) in the strategy MDP; the stage tables have it. State = (lock set `L`, board `x` = the free lines' option tuple). With the choice after a roll a pure argmin over the full display (option tuple + accepted hits), never dependent on the source state, `W(L, x)(1 − P_L(x) + P_stay(x)) = c_L(1 − P_L(x)) + U_L − Σ_{g leaves} P_L(x, g) W(next)`, `U_L = Σ_{y,g} P_L(y, g) W(next(y, g))`: one unknown `U_L` per lock state; boards only enter the sums, and the `W(next)` of a same-board grade variant (`P_stay` / leaves) couples lock states only within one display. Verified against a board-augmented brute force on 6-option charts (1e-13, 14 charts, with and without targets at several grades). Dropping the grade-variant term (`V = c_L(1 − P_L(x)) + U_L`) is wrong: −2.4% on 2번 줄 `abnormal_status_damage` under `normal`, larger than A2 itself. Options with identical weight rows are interchangeable (41 → 14 classes + the targets), which shrinks the sums to ~17³ boards. Then: Rust port, goldens, and the TUI shows values averaged over the boards consistent with the hits; count `(state, hits)` where the best choice depends on the board (it did on a 6-option chart). | 2026-12-02 | |
