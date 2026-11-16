"""Expected cost of rolling a target ability option.

Reads the disclosure data in `data/`, evaluates the three stages specified in
`docs/model.md` for every reset type and currency, and writes `table.md` plus the README
results block. See `docs/output.md` and `docs/readme-results.md` for the output contract.

Nothing about the game is hardcoded: option weights, per-line grade distributions, the
grade set, the reset types and the reset costs all come from CSV at runtime.
"""

from __future__ import annotations

from dataclasses import dataclass
from decimal import ROUND_HALF_UP, Decimal
from itertools import permutations, product
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
OUT = ROOT / "table.md"
README = ROOT / "README.md"
SELECTION = ROOT / "docs" / "option-selection.md"

# --- Parameters for the generated table (not game data; see docs/output.md) ---------------

ABILITY_GRADE = "legendary"
# Target goal for the non-first lines: display name -> accepted grades. One table set per goal.
ACCEPTED_GRADES = {"유니크 이상": ("unique", "legendary"), "레전드리": ("legendary",)}
FIRST_LINE = 1  # the line every stage rerolls and never locks

# Cost multiplier per (reset type, currency); None = the event's coverage is unannounced.
LIST_PRICE = "정가"
EVENT = "반값 이벤트"
EVENT_MULTIPLIER = {
    ("normal", "fame"): 0.5,
    ("advanced", "fame"): None,
    ("advanced", "meso"): None,
}

# Display text only.
RESET_TYPE_NAMES = {"normal": "재설정", "advanced": "고급 재설정"}
CURRENCY_NAMES = {"fame": "명성치", "meso": "메소"}
README_UNITS = {
    "fame": ("만", 4, 0),
    "meso": ("억", 8, 1),
}  # unit, power of ten, decimals

ID_COLUMNS = ("option_key", "option_ko")
COST_SUFFIX = "_cost"
PUBLISHED_HALF_WIDTH = 5e-5  # option_probability.csv is percent rounded to 4 decimals


# --- Data -------------------------------------------------------------------------------


@dataclass(frozen=True)
class Chart:
    """Everything loaded from `data/*.csv` for one reset type, as probabilities."""

    reset_type: str
    grades: tuple[str, ...]
    keys: tuple[str, ...]
    names: tuple[str, ...]
    option: np.ndarray  # (|O|, |G|), each column sums to exactly 1
    line_grade: dict[int, np.ndarray]  # line -> (|G|,)
    cost: dict[str, dict[int, int]]  # currency -> locked line count -> price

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
        nonzero probability at some grade that line can roll.
        """
        rollable = self.line_grade[line] > 0
        return np.flatnonzero((self.option[:, rollable] > 0).any(axis=1))


def reset_types(data: Path = DATA) -> tuple[str, ...]:
    """Reset types in order of first appearance; both keyed CSVs must agree on the set."""
    lines = pd.read_csv(data / "line_grade_probability.csv")["reset_type"]
    costs = pd.read_csv(data / "reset_cost.csv")["reset_type"]
    if set(lines) != set(costs):
        raise ValueError(f"reset types differ between CSVs: {set(lines) ^ set(costs)}")
    return tuple(dict.fromkeys(lines))


def _require_unique(frame: pd.DataFrame, key: list[str], name: str) -> None:
    dup = frame.duplicated(key, keep=False)
    if dup.any():
        raise ValueError(
            f"{name}: duplicate {key} rows {frame.loc[dup, key].values.tolist()}"
        )


def load_chart(ability_grade: str, reset_type: str, data: Path = DATA) -> Chart:
    options = pd.read_csv(data / "option_probability.csv")
    grades = tuple(c for c in options.columns if c not in ID_COLUMNS)
    q = _exact_option_probabilities(options, grades, data)

    line_key = ["reset_type", "ability_grade", "line"]
    lines = pd.read_csv(data / "line_grade_probability.csv")
    _require_unique(lines, line_key, "line_grade_probability.csv")
    if tuple(c for c in lines.columns if c not in line_key) != grades:
        raise ValueError(
            "grade columns differ between the option and line-grade charts"
        )
    lines = lines[
        (lines["reset_type"] == reset_type) & (lines["ability_grade"] == ability_grade)
    ]
    if lines.empty:
        raise ValueError(
            f"no line_grade_probability rows for {reset_type!r}, {ability_grade!r}"
        )
    line_grade = {
        int(row.line): np.array([_blank_as_zero(getattr(row, g)) for g in grades])
        / 100.0
        for row in lines.itertuples()
    }
    for line, w in line_grade.items():
        if abs(w.sum() - 1.0) > 1e-9:
            raise ValueError(f"line {line} grade probabilities sum to {w.sum()}, not 1")

    cost_key = ["reset_type", "ability_grade", "locked_count"]
    costs = pd.read_csv(data / "reset_cost.csv")
    _require_unique(costs, cost_key, "reset_cost.csv")
    currencies = [c for c in costs.columns if c.endswith(COST_SUFFIX)]
    if [c for c in costs.columns if c not in currencies] != cost_key:
        raise ValueError(f"unexpected reset_cost.csv columns: {list(costs.columns)}")
    costs = costs[
        (costs["reset_type"] == reset_type) & (costs["ability_grade"] == ability_grade)
    ]
    if costs.empty:
        raise ValueError(f"no reset_cost rows for {reset_type!r}, {ability_grade!r}")
    cost = {}
    for column in currencies:
        values = costs[column]
        if values.isna().all():
            continue  # blank = this reset type cannot be paid in this currency
        if values.isna().any():
            raise ValueError(
                f"{column} is priced for only some lock counts of {reset_type!r}"
            )
        cost[column.removesuffix(COST_SUFFIX)] = dict(
            zip(costs["locked_count"].astype(int), values.astype(int))
        )

    return Chart(
        reset_type=reset_type,
        grades=grades,
        keys=tuple(options["option_key"]),
        names=tuple(options["option_ko"]),
        option=q,
        line_grade=line_grade,
        cost=cost,
    )


def _exact_option_probabilities(
    options: pd.DataFrame, grades: tuple[str, ...], data: Path = DATA
) -> np.ndarray:
    """Integer weights over their column total — exact, so no renormalization is needed.

    `option_weight.csv` is the recovered ground truth (see docs/rationalization.md);
    `option_probability.csv` stays the audit copy of what was actually disclosed, and
    every cell is checked to round back to it.
    """
    weights = pd.read_csv(data / "option_weight.csv")
    if list(weights["option_key"]) != list(options["option_key"]):
        raise ValueError(
            "option_weight.csv and option_probability.csv disagree on rows"
        )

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
    third = (
        _safe_div((w3 * accepted)[None, None, :], after_two) @ q.T
    )  # (o1, o2, target)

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


def stage_two_range(
    chart: Chart, accepted: np.ndarray
) -> tuple[np.ndarray, np.ndarray]:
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
    np.put_along_axis(
        locked_target, locks, True, axis=1
    )  # target already locked: not a case
    return _reduce(np.where(locked_target, np.nan, p))


# --- Rendering --------------------------------------------------------------------------


@dataclass(frozen=True)
class Stage:
    """One stage's success probability at the cheapest and dearest lock choice."""

    label: str
    note: str
    locks: int
    best: np.ndarray  # largest p, i.e. lowest expected cost
    worst: np.ndarray

    @property
    def ranged(self) -> bool:
        return self.best is not self.worst


def evaluate(chart: Chart, accepted_grades: tuple[str, ...]) -> list[Stage]:
    accepted = chart.grade_mask(accepted_grades)
    others = "·".join(map(str, chart.other_lines))
    one = stage_one(chart, accepted)
    two_min, two_max = stage_two_range(chart, accepted)
    three_min, three_max = stage_three_range(chart)
    return [
        Stage("1단계", f"{others}번 줄 중 하나", 0, one, one),
        Stage("2단계", f"{others}번 줄 완성", 1, two_max, two_min),
        Stage(
            "3단계",
            f"{FIRST_LINE}번 줄 레전드리",
            len(chart.other_lines),
            three_max,
            three_min,
        ),
    ]


def load_selection(path: Path = SELECTION) -> list[tuple[str, tuple[str, ...]]]:
    """The curated rows from docs/option-selection.md: (label, option_keys)."""
    parts = path.read_text(encoding="utf-8").split("\n## Rows\n", 1)
    if len(parts) != 2:
        raise ValueError(f"{path.name} has no '## Rows' section")
    table = [
        ln for ln in parts[1].split("\n## ", 1)[0].splitlines() if ln.startswith("|")
    ]
    header, _, *entries = table
    if [c.strip() for c in header.strip("|").split("|")] != ["label", "option_key"]:
        raise ValueError(f"{path.name} rows table must have columns label, option_key")
    rows = []
    for entry in entries:
        label, keys = (c.strip() for c in entry.strip().strip("|").split("|"))
        rows.append((label, tuple(k.strip().strip("`") for k in keys.split(","))))
    if not rows:
        raise ValueError(f"{path.name} selects no options")
    return rows


def select(chart: Chart, stages: list[Stage], selection) -> list[tuple[str, int]]:
    """(label, option index) per selected row; merged keys must be indistinguishable."""
    rows = []
    for label, keys in selection:
        idx = chart.index_of(keys)
        for stage in stages:
            for p in (stage.best, stage.worst):
                if not np.allclose(p[idx], p[idx[0]], rtol=1e-12, atol=0):
                    raise ValueError(
                        f"merged row {label!r} has differing values: {keys}"
                    )
        rows.append((label, idx[0]))
    return rows


def format_value(cost: float, p: float, currency: str, compact: bool) -> str:
    """Expected cost as a full integer, or in the README's 만 / 억 units when `compact`."""
    if p <= 0:
        return "—"
    if not compact:
        return f"{round(cost / p):,}"
    unit, power, decimals = README_UNITS[currency]
    scaled = Decimal(cost / p).scaleb(-power)
    return f"{scaled.quantize(Decimal(1).scaleb(-decimals), rounding=ROUND_HALF_UP):,}{unit}"


def section_title(goal: str, chart: Chart, currency: str) -> str:
    return f"{goal} · {RESET_TYPE_NAMES[chart.reset_type]} · {CURRENCY_NAMES[currency]}"


def stage_table(
    chart, stages, rows, currency: str, multiplier: float, compact: bool
) -> list[str]:
    """One Markdown table; a range is two columns in table.md and one `최선~최악` cell in README."""
    header = ["옵션"]
    for s in stages:
        if s.ranged and not compact:
            header += [f"{s.label} 최선<br>({s.note})", f"{s.label} 최악"]
        else:
            header.append(f"{s.label}<br>({s.note})")
    lines = [
        "| " + " | ".join(header) + " |",
        "| --- |" + " ---: |" * (len(header) - 1),
    ]
    for label, i in rows:
        cells = [label]
        for s in stages:
            price = chart.cost[currency][s.locks] * multiplier
            best, worst = (
                format_value(price, p[i], currency, compact) for p in (s.best, s.worst)
            )
            if compact:
                cells.append(best if best == worst else f"{best}~{worst}")
            else:
                cells += [best, worst] if s.ranged else [best]
        lines.append("| " + " | ".join(cells) + " |")
    return lines


def render_table_md(sections) -> str:
    out = [
        "# 어빌리티 옵션별 기대 비용",
        "",
        f"- 어빌리티 등급: `{ABILITY_GRADE}` (1번 줄 레전드리)",
        "- 2·3번 줄 목표: "
        + ", ".join(
            f"{goal} (`{', '.join(grades)}`)"
            for goal, grades in ACCEPTED_GRADES.items()
        ),
        "",
        "**2·3단계는 범위입니다.** 어떤 옵션을 잠그느냐에 따라 확률이 달라지므로, 잠금 "
        "조합을 전수 탐색해 최선(가장 싼)과 최악(가장 비싼)을 적었습니다 — "
        "[docs/model.md](docs/model.md#the-locked-types-are-a-range-not-a-constant). 옵션 목록은 "
        "[docs/option-selection.md](docs/option-selection.md)를 따릅니다.",
        "",
    ]
    for goal, chart, stages, rows, currency in sections:
        lockable = ", ".join(
            f"{ln}번 줄 {len(chart.lockable(ln))}개" for ln in chart.other_lines
        )
        out += [
            f"## {section_title(goal, chart, currency)}",
            "",
            f"잠글 수 있는 옵션 수: {lockable}",
            "",
        ]
        out += [
            f"### {LIST_PRICE}",
            "",
            *stage_table(chart, stages, rows, currency, 1.0, compact=False),
            "",
        ]
        multiplier = EVENT_MULTIPLIER[(chart.reset_type, currency)]
        out += [f"### {EVENT}", ""]
        if multiplier is None:
            out += [f"{EVENT} 적용 여부가 아직 공지되지 않았습니다.", ""]
        else:
            out += [
                *stage_table(chart, stages, rows, currency, multiplier, compact=False),
                "",
            ]
    return "\n".join(out)


def render_readme_block(sections) -> str:
    out = []
    for goal, chart, stages, rows, currency in sections:
        multiplier = EVENT_MULTIPLIER[(chart.reset_type, currency)]
        if multiplier is None:
            mode, multiplier = f"{LIST_PRICE} — {EVENT} 적용 여부 미공지", 1.0
        else:
            mode = EVENT
        out += [f"### {section_title(goal, chart, currency)} ({mode})", ""]
        out += [
            *stage_table(chart, stages, rows, currency, multiplier, compact=True),
            "",
        ]
    return "\n".join(out)


def replace_block(text: str, block: str) -> str:
    start, end = "<!-- results:start -->", "<!-- results:end -->"
    i, j = text.find(start), text.find(end)
    if i < 0 or j < i:
        raise ValueError(
            "README.md needs <!-- results:start --> before <!-- results:end -->"
        )
    return text[: i + len(start)] + "\n\n" + block + "\n" + text[j:]


def main() -> None:
    selection = load_selection()
    charts = [load_chart(ABILITY_GRADE, reset_type) for reset_type in reset_types()]
    sections = []
    for goal, accepted_grades in ACCEPTED_GRADES.items():
        for chart in charts:
            stages = evaluate(chart, accepted_grades)
            rows = select(chart, stages, selection)
            for currency in chart.cost:
                if (chart.reset_type, currency) not in EVENT_MULTIPLIER:
                    raise ValueError(
                        f"no {EVENT} multiplier entry for {(chart.reset_type, currency)}"
                    )
                sections.append((goal, chart, stages, rows, currency))

    OUT.write_text(render_table_md(sections), encoding="utf-8")
    README.write_text(
        replace_block(
            README.read_text(encoding="utf-8"), render_readme_block(sections)
        ),
        encoding="utf-8",
    )
    print(f"wrote {OUT.name}, {README.name}")


if __name__ == "__main__":
    main()
