# TODO

Open items only. Delete an item in the same change that finishes it.

| Item | Proposed | Done |
| --- | --- | --- |
| 반값 이벤트 coverage for `advanced` (fame, meso) — waiting on the user | 2026-09-17 | |

## 반값 이벤트 coverage for `advanced`

Until the user reports it, `EVENT_MULTIPLIER` in `main.py` holds `None` for
(`advanced`, `fame`) and (`advanced`, `meso`): `table.md` prints a note instead of a 반값
table, and the README shows 정가 for those two tables. Do not guess `0.5` or `1.0`. When
answered, set the two values, run `just main`, and delete this item.
