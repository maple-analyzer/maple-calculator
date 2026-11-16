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
`just main` overwrites it — and never delete the markers; `main.py` raises if either is
missing or they are out of order.

## Tables

One table per `table.md` section — (goal, reset type, currency) — in the same order. Each
table shows **one cost mode**, named in its heading:

- the 반값 이벤트 multiplier when announced for that pair — `### 유니크 이상 · 재설정 · 명성치 (반값 이벤트)`;
- otherwise 정가 — `### 레전드리 · 고급 재설정 · 메소 (정가 — 반값 이벤트 적용 여부 미공지)`.

Rows and labels follow [option-selection.md](option-selection.md).

## Columns

| column | value |
| --- | --- |
| 옵션 | the row label |
| 1단계<br>(2·3번 줄 중 하나) | stage 1 |
| 2단계<br>(2·3번 줄 완성) | stage 2 range, `최선~최악` |
| 3단계<br>(1번 줄 레전드리) | stage 3 range, `최선~최악` |

Line numbers in the headers come from the chart, as in `table.md`. A range whose two ends
render identically is shown once. Unreachable is `—`.

## Number format

Readable units instead of full integers; the unit is chosen per currency, not per value, so
a column never mixes units.

| currency | unit | digits after the point | rounding | example |
| --- | --- | --- | --- | --- |
| fame | 만 (10⁴) | 0 | half up on the value in 만 | `691,116` → `69만` |
| meso | 억 (10⁸) | 1 | half up on the value in 억 | `8,041,234,567` → `80.4억` |

The currency-to-unit mapping is a display parameter in `main.py`, like the Korean section
names. A currency without a unit entry is an error.
