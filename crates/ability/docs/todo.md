# TODO

Open items only. Delete an item in the same change that finishes it.

| Item | Proposed | Done |
| --- | --- | --- |
| Model the identical-result reroll (domain.md §3.3, A2) where exactly one line rerolls: a Markov chain over that line's previous option. Stage three and the strategy's one-free-line states drop ~3%. Stage tables need a `check.py` brute twin. | 2026-12-02 | |
| Per-target grades in the strategy (user proposal): the player gives each target a minimum grade (`legendary`, or `unique` meaning unique-or-better); a hit is (line, target) at a grade ≥ that target's minimum. Replaces positional goals for `just guide`/the TUI and makes 레/레/유 expressible. Reset type is a deliberate hardcoded exception (user decision 2026-12-02, overriding the no-reset-type-branch rule for this one choice): at most one `legendary` target → `normal` (레/유/유), otherwise `advanced`. Document the exception where it lands. Spec in strategy.md first. | 2026-12-02 | |
| A2 in states with two or more free lines: the reroll conditions on "not the current free lines' options as a tuple" (P ≈ 1e-3 for two lines, 1e-5 for three). Exact treatment needs the free lines' current options in the state (41² / 41³), because the next roll's odds depend on the board on display. Proposed instead, for every state alike: scale the per-roll success probability by `1 / (1 − r)`, `r` the repeat probability averaged over the failure board; against the exact one-line chain this is off by ~0.005% (stage three, 보공) — user to decide. | 2026-12-02 | |
| Rust TUI port, per [tui.md](tui.md). Waiting on the user's `cargo add crossterm@0.29.0 unicode-width@0.2.3`. | 2026-12-02 | |
