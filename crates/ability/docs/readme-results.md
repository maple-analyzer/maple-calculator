# README results

The contract for the `## Results` section of [README.md](../README.md): a compact,
human-rounded view of [`table.md`](../table.md). `table.md`'s own contract is
[output.md](output.md).

## Generated, not hand-written

`just main` rewrites the README between the markers

```
<!-- results:start -->
<!-- results:end -->
```

and leaves everything outside them alone. Never edit inside the markers by hand — the next
`just main` overwrites it — and never delete the markers; `ability/render.py` raises if either is
missing or they are out of order.

## Tables

One table per `table.md` section — (goal, reset type) — in the same order, always at
**반값 이벤트** prices (user decision, 2026-11-16): `### 레전드리 / 유니크 / 유니크 · 재설정`,
`### 레전드리 / 레전드리 / 레전드리 · 고급 재설정`. Rows and labels follow [option-selection.md](option-selection.md).

Then `### 옵션 조합`: one row per entry of
[option-selection.md § Combinations](option-selection.md#combinations), with the optimal
strategy's expected spend and the cheapest fixed stage order's
([strategy.md](strategy.md)), both at 반값 이벤트 prices.

## Columns

| column | value |
| --- | --- |
| 옵션 | the row label |
| 1단계<br>(2·3번 줄 중 하나) | stage 1 |
| 2단계<br>(2·3번 줄 완성) | stage 2 at its **최악** (dearest) lock choice |
| 3단계<br>(1번 줄 레전드리) | stage 3 at its **최악** lock choice |

Stages 2 and 3 are ranges ([model.md](model.md#the-locked-types-are-a-range-not-a-constant)),
but the README shows only the dearest end — the expected cost under the lock choice least
favourable to the player, so no lock choice has a higher expected cost (user decision,
2026-12-02). It is still an expectation, not a bad-luck outcome; the README says so in
those words. The hand-written text above the
markers says so; the full range stays in `table.md`.

Line numbers in the headers come from the chart, as in `table.md`. Unreachable is `—`
(em dash). A reset that charges several currencies shows them as `fame/meso`, e.g.
`3,993만/159.7억`.

## Number format

Readable units instead of full integers; the unit is chosen per currency, not per value, so
a column never mixes units.

| currency | unit | digits after the point | rounding | example |
| --- | --- | --- | --- | --- |
| fame | 만 ($10^4$) | 0 | half up on the value in 만 | `691,116` → `69만` |
| meso | 억 ($10^8$) | 1 | half up on the value in 억 | `8,041,234,567` → `80.4억` |

The currency-to-unit mapping is a display parameter in `ability/config.py`, like the Korean section
names. A currency without a unit entry is an error.
