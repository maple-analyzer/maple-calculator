# MapleStory Ability — Expected Value Calculator

Computes the expected fame (명성치) cost of rolling a desired ability option, for a
**legendary** ability, via `E[fame] = cost_per_reset / P(success per reset)`.

## Results (Half-Price event)

| 옵션 | 1단계<br>(2·3번 줄 중 하나) | 2단계<br>(2·3번 줄 완성) | 3단계<br>(1번 줄 레전드리) |
| --- | ---: | ---: | ---: |
| 스킬 사용 시 % 확률로 재사용 대기시간이 미적용 | 69만 | 185만~192만 | 40만~43만 |
| 일반 몬스터 공격 시 데미지 % 증가 | 70만 | 185만~192만 | 40만~43만 |
| 상태 이상에 걸린 대상 공격 시 데미지 % 증가 | 70만 | 185만~192만 | 40만~43만 |
| 아이템 드롭률 % 증가 | 70만 | 185만~192만 | 40만~43만 |
| 메소 획득량 % 증가 | 70만 | 185만~192만 | 40만~43만 |
| 공격력/마력 증가 | 93만 | 248만~257만 | 32만~34만 |
| 버프 스킬의 지속 시간 증가 | 138만 | 366만~381만 | 79만~84만 |
| 보스 몬스터 공격 시 데미지 % 증가 | 139만 | 372만~386만 | 32만~34만 |
| 크리티컬 확률 % 증가 | 273만 | 729만~754만 | 159만~168만 |
| 공격 속도 1단계 증가 | — | — | 159만~171만 |
| 패시브 스킬 레벨 증가 | — | — | 99만~107만 |

## The three stages

A player rolls a legendary ability in three stages, locking one more line each time. For a
target option `T`, with lines 2/3 accepted at **unique or better**:

| stage | goal | Locked | Cost/roll |
| --- | --- | --- | ---: |
| **1단계** | unique-or-better `T` on line 2 **or** 3 | nothing | 8,000 |
| **2단계** | unique-or-better `T` on the remaining line 2/3 | the line just won | 11,000 |
| **3단계** | legendary `T` on line 1 | lines 2 + 3 | 16,000 |

The stage number is the locked-line count plus one. The reference sheet calls these A/B/C
(3단계 = A, 1단계 = B, 2단계 = C); see [docs/reference.md](docs/reference.md).

## Documents

| | |
| --- | --- |
| [docs/domain.md](docs/domain.md) | Game mechanics: grades, locking, duplicate-exclusion, renormalization, rounding. Assumptions A1–A2 (A3 retired). |
| [docs/lock-range.md](docs/lock-range.md) | Why stages 2 and 3 are reported as ranges, and what the endpoints do and do not mean. |
| [docs/rationalization.md](docs/rationalization.md) | Recovering the exact integer weights behind the rounded disclosure. |
| [docs/patch-readiness.md](docs/patch-readiness.md) | The coming "legendary on lines 2/3" patch: what it touches, and how `check.py` proves it is data-only. |
| [docs/problem.md](docs/problem.md) | Precise definition of the three stages and the generalization requirements. |
| [docs/model.md](docs/model.md) | The probability model and the closed-form expression for each stage. |
| [docs/data.md](docs/data.md) | Why the data lives in CSV, and the schema of each file. |
| [docs/output.md](docs/output.md) | What `main.py` produces: `table.md`, its layout, and the 반값 이벤트 cost mode. |
| [docs/reference.md](docs/reference.md) | Third-party expected values used as a sanity check, and how they differ from ours. |

## Data

All numbers live in [`data/`](data/) as CSV — the single source of truth. See
[docs/data.md](docs/data.md).

- `option_weight.csv` — exact integer weights; **this is what the calculation reads**
- `option_probability.csv` — the disclosure as published, kept as the audit copy
- `line_grade_probability.csv` — P(option grade \| ability grade, line)
- `reset_cost.csv` — fame per reset by (ability grade, locked count)
- `grade_upgrade_probability.csv` — ability grade upgrade rates (recorded, unused)

## Usage

```sh
just main        # -> writes ./table.md
just check       # -> correctness and patch-readiness checks
just weights     # -> regenerates data/option_weight.csv from the disclosure
```

`table.md` lists the expected fame for every option × stage, at list price and at
반값 이벤트 price. Stages 2 and 3 are ranges over the player's lock choice. See
[docs/output.md](docs/output.md).

## Status

Complete. `just main` regenerates [table.md](table.md); the values agree with
[docs/reference.md](docs/reference.md) within the expected few percent, and `just check`
verifies the vectorized stages against a direct transcription of
[docs/model.md](docs/model.md) — under the current chart and under three hypothetical
patched ones.

## Environment

The virtual environment is managed by the user with `uv`. Run everything through
`uv run python`; request packages instead of installing them.
