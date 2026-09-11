"""Expected fame cost of rolling a target ability option.

Reads the disclosure data in `data/`, evaluates the three stages specified in
`docs/model.md`, and writes `table.md`. See `docs/output.md` for the output contract.

Nothing about the game is hardcoded: option weights, per-line grade distributions, the
grade set and the reset costs all come from CSV at runtime, and every line-role assignment
is enumerated rather than assumed. `docs/patch-readiness.md` states exactly which patches
this file is expected to survive; `check.py` proves it.
"""

from __future__ import annotations

from dataclasses import dataclass
from itertools import permutations, product
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
OUT = ROOT / "table.md"

# --- Parameters for the generated table (not game data; see docs/output.md) ---------------

ABILITY_GRADE = "legendary"
ACCEPTED_GRADES = ("unique", "legendary")  # "유니크 이상" for the non-first lines
FIRST_LINE = 1  # the line every stage rerolls and never locks
COST_MODES = (("정가", 1.0), ("반값 이벤트", 0.5))

ID_COLUMNS = ("option_key", "option_ko")
PUBLISHED_HALF_WIDTH = 5e-5  # option_probability.csv is percent rounded to 4 decimals


# --- Data -------------------------------------------------------------------------------


@dataclass(frozen=True)
class Chart:
    """Everything loaded from `data/*.csv`, as probabilities (not percent)."""

    grades: tuple[str, ...]
    keys: tuple[str, ...]
    names: tuple[str, ...]
    option: np.ndarray  # (|O|, |G|), each column sums to exactly 1
    line_grade: dict[int, np.ndarray]  # line -> (|G|,)
    cost: dict[int, int]  # locked line count -> fame

    @property
    def lines(self) -> tuple[int, ...]:
        return tuple(sorted(self.line_grade))

    @property
    def other_lines(self) -> tuple[int, ...]:
        """Lines a stage may lock — every line but the first."""
        return tuple(i for i in self.lines if i != FIRST_LINE)

    def grade_mask(self, accepted: tuple[str, ...]) -> np.ndarray:
        unknown = set(accepted) - set(self.grades)
        if unknown:
            raise ValueError(f"unknown grade(s): {sorted(unknown)}")
        return np.array([g in accepted for g in self.grades], dtype=float)

    def index_of(self, keys: tuple[str, ...]) -> list[int]:
        lookup = {k: i for i, k in enumerate(self.keys)}
        missing = [k for k in keys if k not in lookup]
        if missing:
            raise ValueError(f"unknown option_key(s): {missing}")
        return [lookup[k] for k in keys]

    def lockable(self, line: int) -> np.ndarray:
        """Options that can actually sit on `line`, so can actually be locked there.

        Derived from the chart, never listed: an option is lockable on a line iff it has
        nonzero probability at some grade that line can roll. Today that excludes the five
        legendary-only options from lines 2 and 3; the moment those lines can roll
        legendary, the same expression admits all 41.
        """
        rollable = self.line_grade[line] > 0
        return np.flatnonzero((self.option[:, rollable] > 0).any(axis=1))


def load_chart(ability_grade: str) -> Chart:
    options = pd.read_csv(DATA / "option_probability.csv")
    grades = tuple(c for c in options.columns if c not in ID_COLUMNS)
    q = _exact_option_probabilities(options, grades)

    lines = pd.read_csv(DATA / "line_grade_probability.csv")
    lines = lines[lines["ability_grade"] == ability_grade]
    if lines.empty:
        raise ValueError(f"no line_grade_probability rows for {ability_grade!r}")
    if tuple(c for c in lines.columns if c not in ("ability_grade", "line")) != grades:
        raise ValueError("grade columns differ between the option and line-grade charts")
    line_grade = {
        int(row.line): np.array([_blank_as_zero(getattr(row, g)) for g in grades]) / 100.0
        for row in lines.itertuples()
    }
    for line, w in line_grade.items():
        if abs(w.sum() - 1.0) > 1e-9:
            raise ValueError(f"line {line} grade probabilities sum to {w.sum()}, not 1")

    costs = pd.read_csv(DATA / "reset_cost.csv")
    costs = costs[costs["ability_grade"] == ability_grade]
    if costs.empty:
        raise ValueError(f"no reset_cost rows for {ability_grade!r}")

    return Chart(
        grades=grades,
        keys=tuple(options["option_key"]),
        names=tuple(options["option_ko"]),
        option=q,
        line_grade=line_grade,
        cost={int(r.locked_count): int(r.fame_cost) for r in costs.itertuples()},
    )


def _exact_option_probabilities(options: pd.DataFrame, grades: tuple[str, ...]) -> np.ndarray:
    """Integer weights over their column total — exact, so no renormalization is needed.

    `option_weight.csv` is the recovered ground truth (see docs/rationalization.md);
    `option_probability.csv` stays the audit copy of what was actually disclosed, and
    every cell is checked to round back to it.
    """
    weights = pd.read_csv(DATA / "option_weight.csv")
    if list(weights["option_key"]) != list(options["option_key"]):
        raise ValueError("option_weight.csv and option_probability.csv disagree on rows")

    w = weights[list(grades)].fillna(0).to_numpy(dtype=float)
    published = options[list(grades)].to_numpy(dtype=float)
    if np.any((w > 0) != ~np.isnan(published)):
        raise ValueError("a cell is blank in one option chart but not the other")

    totals = w.sum(axis=0)
    q = w / totals
    drift = np.abs(np.nan_to_num(published) - np.where(w > 0, q * 100, 0.0))
    if drift.max() > PUBLISHED_HALF_WIDTH + 1e-9:
        worst = np.unravel_index(drift.argmax(), drift.shape)
        raise ValueError(
            f"weight {int(w[worst])}/{int(totals[worst[1]])} does not round to the "
            f"published {published[worst]} for row {worst[0]}, grade {grades[worst[1]]}"
        )
    return q


def _blank_as_zero(value: float) -> float:
    return 0.0 if pd.isna(value) else float(value)


# --- The exclusion-aware draw -----------------------------------------------------------


def _safe_div(num: np.ndarray, den: np.ndarray) -> np.ndarray:
    """`num / den`, yielding 0 wherever the denominator leaves no probability mass."""
    return np.divide(num, den, out=np.zeros_like(num * den), where=den > 0)


def _reduce(p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Min and max over the choice axis, treating an all-invalid target as unreachable."""
    empty = np.isnan(p).all(axis=0)
    p = np.where(np.isnan(p), np.where(empty, 0.0, np.nan), p)
    return np.nanmin(p, axis=0), np.nanmax(p, axis=0)


def draw_matrix(chart: Chart, locked: list[int]) -> np.ndarray:
    """`d(o | g, K)` as an (|O|, |G|) matrix, rows in `K` zeroed."""
    q = chart.option
    remaining = 1.0 - q[locked, :].sum(axis=0) if locked else np.ones(len(chart.grades))
    d = _safe_div(q, remaining[None, :])
    d[locked, :] = 0.0
    return d
# --- Stages, in the order a player rolls them --------------------------------------------
#
#   1   nothing locked       -> an accepted option on any non-first line
#   2   one line locked      -> an accepted option on the remaining non-first line
#   3   every non-first line locked -> legendary on the first line
#
# The stage number is the number of locked lines plus one, which is exactly how
# `reset_cost.csv` is indexed. The reference sheet calls these A/B/C; the mapping is in
# docs/reference.md.


def stage_one(chart: Chart, accepted: np.ndarray) -> np.ndarray:
    """p₁ per option: nothing locked, the target lands on any line but the first."""
    lines = chart.lines
    if len(lines) != 3:
        raise ValueError(f"stage one is written for a 3-line ability, got {lines}")
    q = chart.option
    w1, w2, w3 = (chart.line_grade[i] for i in lines)

    first = q @ w1  # (o1,)
    after_one = 1.0 - q  # (o1, g): mass left once o1 is excluded

    # B2 — line 2 hits the target directly.
    b2 = _safe_div((w2 * accepted)[None, :], after_one) @ q.T  # (o1, target)

    # B3 — line 2 takes some o2 instead, then line 3 hits the target.
    second = _safe_div(w2[None, :], after_one) @ q.T  # (o1, o2)
    np.fill_diagonal(second, 0.0)  # o2 cannot repeat o1

    after_two = after_one[:, None, :] - q[None, :, :]  # (o1, o2, g)
    third = _safe_div((w3 * accepted)[None, None, :], after_two) @ q.T  # (o1, o2, target)

    b3 = np.einsum("is,ist->it", second, third)
    b3 -= second * np.diagonal(third, axis1=1, axis2=2)  # drop o2 == target

    total = b2 + b3
    np.fill_diagonal(total, 0.0)  # o1 == target means no other line can hold it
    return total.T @ first


def stage_two(
    chart: Chart,
    locked: list[int],
    free_line: int,
    first_line: int = FIRST_LINE,
    accepted: np.ndarray | None = None,
) -> np.ndarray:
    """p₂ per option: the first line draws anything but the target, then `free_line` hits."""
    q = chart.option
    first = draw_matrix(chart, locked) @ chart.line_grade[first_line]  # (|O|,) over o1

    # After o1 is drawn, the free line excludes K ∪ {o1}.
    base = 1.0 - q[locked, :].sum(axis=0) if locked else np.ones(len(chart.grades))
    remaining = base[None, :] - q  # (|O|, |G|) indexed by o1
    weight = chart.line_grade[free_line] * accepted
    hit = _safe_div(weight[None, :], remaining) @ q.T  # (o1, target)

    hit[locked, :] = 0.0  # o1 cannot be an already-locked type
    hit[:, locked] = 0.0  # nor can the target be one
    np.fill_diagonal(hit, 0.0)  # o1 == target means the first line stole it
    return hit.T @ first


def stage_two_range(chart: Chart, accepted: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """p₂ over every choice of which line to lock, what to lock there, in both directions.

    The player decides which of the non-first lines to keep, so both role assignments are
    available and both belong in the range. They coincide while lines 2 and 3 share a grade
    distribution and diverge sharply the moment they do not.
    """
    rows = []
    for locked_line, free_line in permutations(chart.other_lines, 2):
        for k in chart.lockable(locked_line).tolist():
            p = stage_two(chart, [k], free_line, accepted=accepted)
            p[k] = np.nan  # the target being the locked option is not this stage
            rows.append(p)
    if not rows:
        raise ValueError("no admissible lock choice for stage two")
    return _reduce(np.array(rows))


def stage_three(chart: Chart, locked: list[int], line: int = FIRST_LINE) -> np.ndarray:
    """p₃ per option: the one rerolled line draws the target, given `K` is locked."""
    return draw_matrix(chart, locked) @ chart.line_grade[line]


def stage_three_range(chart: Chart) -> tuple[np.ndarray, np.ndarray]:
    """p₃ over every admissible set of locked options, one per non-first line.

    The player picks what sits on the locked lines, and that choice moves p₃, so the
    honest answer is the range it can take. Lock sets are enumerated per line, so lines
    with different grade distributions get different candidate pools.
    """
    q = chart.option
    pools = [chart.lockable(line).tolist() for line in chart.other_lines]
    locks = np.array([c for c in product(*pools) if len(set(c)) == len(c)], dtype=int)
    if locks.size == 0:
        raise ValueError("no admissible lock combination for stage three")

    denom = 1.0 - q[locks, :].sum(axis=1)  # (combos, |G|)
    p = _safe_div(chart.line_grade[FIRST_LINE][None, :], denom) @ q.T  # (combos, |O|)

    locked_target = np.zeros(p.shape, dtype=bool)
    np.put_along_axis(locked_target, locks, True, axis=1)  # target already locked: not a case
    return _reduce(np.where(locked_target, np.nan, p))


# --- Rendering --------------------------------------------------------------------------


def expected_fame(cost: float, p: np.ndarray) -> list[str]:
    return [f"{round(cost / x):,}" if x > 0 else "—" for x in p]


def render(chart: Chart, columns: list[tuple[str, int, np.ndarray]]) -> str:
    lockable = {line: len(chart.lockable(line)) for line in chart.other_lines}
    head = [
        "# 어빌리티 옵션별 기대 명성치",
        "",
        f"- 어빌리티 등급: `{ABILITY_GRADE}`",
        f"- {'·'.join(map(str, chart.other_lines))}번 줄 인정 등급: "
        f"`{', '.join(ACCEPTED_GRADES)}`",
        "- 잠글 수 있는 옵션 수: "
        + ", ".join(f"{line}번 줄 {n}개" for line, n in lockable.items()),
        "",
        "굴리는 순서대로 **1단계 → 2단계 → 3단계**입니다. 1단계는 아무것도 안 잠그고 "
        f"{'·'.join(map(str, chart.other_lines))}번 줄 중 아무 데나 인정 등급을 띄우는 단계, "
        "2단계는 그 줄을 잠그고 남은 한 줄을 채우는 단계, 3단계는 두 줄 다 잠그고 "
        f"{FIRST_LINE}번 줄에 레전드리를 띄우는 단계입니다.",
        "",
        "**2·3단계는 범위입니다.** 어떤 옵션을 잠그느냐에 따라 확률이 달라지므로, 잠금 "
        "조합을 전수 탐색해 최선(가장 싼)과 최악(가장 비싼)을 적었습니다. 양 끝값은 실제 "
        "잠금 조합으로 도달 가능하지만 **그 사이가 연속은 아닙니다** — 자세한 건 "
        "[docs/lock-range.md](docs/lock-range.md)를 보세요. 1단계는 잠그는 줄이 없어 "
        "단일값입니다.",
        "",
    ]

    header = ["옵션"] + [title for title, _, _ in columns]
    body: list[str] = []
    for mode, multiplier in COST_MODES:
        cells = [expected_fame(chart.cost[locks] * multiplier, p) for _, locks, p in columns]
        body += [
            f"## {mode}",
            "",
            "| " + " | ".join(header) + " |",
            "| --- |" + " ---: |" * len(columns),
            *(
                "| " + " | ".join([name, *row]) + " |"
                for name, *row in zip(chart.names, *cells)
            ),
            "",
        ]
    return "\n".join(head + body)


def main() -> None:
    chart = load_chart(ABILITY_GRADE)
    accepted = chart.grade_mask(ACCEPTED_GRADES)
    locks_three = len(chart.other_lines)

    three_min, three_max = stage_three_range(chart)
    two_min, two_max = stage_two_range(chart, accepted)
    others = "·".join(map(str, chart.other_lines))

    columns = [
        (f"1단계<br>({others}번 줄 중 하나)", 0, stage_one(chart, accepted)),
        (f"2단계 최선<br>({others}번 줄 완성)", 1, two_max),
        ("2단계 최악", 1, two_min),
        (f"3단계 최선<br>({FIRST_LINE}번 줄 레전드리)", locks_three, three_max),
        ("3단계 최악", locks_three, three_min),
    ]

    OUT.write_text(render(chart, columns), encoding="utf-8")
    print(f"wrote {OUT.name}")


if __name__ == "__main__":
    main()
