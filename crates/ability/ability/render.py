"""Text shared by every output: cost formatting, titles, lock sets, and the Markdown tables.

Contracts: docs/output.md (`table.md`) and docs/readme-results.md (the README block).
"""

from __future__ import annotations

from dataclasses import dataclass
from decimal import ROUND_CEILING, Decimal

import numpy as np

from ability.chart import Chart
from ability.config import (
    ABILITY_GRADE,
    EVENT,
    FIRST_LINE,
    GOALS,
    GRADE_NAMES,
    LIST_PRICE,
    README_UNITS,
    RESET_TYPE_NAMES,
)
from ability.pricing import price_table
from ability.stages import Stage, lock_pool, target_candidates

# --- Pieces ------------------------------------------------------------------------------


def round_up(value: float, decimals: int) -> Decimal:
    """`value` rounded up at `decimals`, the side that costs the player more, except that a
    value within float noise of a shown step stays on it (5.0000000001 -> 5)."""
    steps = Decimal(value).scaleb(decimals)
    nearest = steps.to_integral_value()
    shown = (
        nearest
        if abs(steps - nearest) < Decimal("1e-6")
        else steps.to_integral_value(ROUND_CEILING)
    )
    return shown.scaleb(-decimals).quantize(Decimal(1).scaleb(-decimals))


def format_amount(amount: float, currency: str, compact: bool) -> str:
    """An amount as a full integer, or in the README's 만 / 억 units when `compact`; both
    rounded up."""
    if not compact:
        return f"{round_up(amount, 0):,}"
    unit, power, decimals = README_UNITS[currency]
    return f"{round_up(amount / 10**power, decimals):,}{unit}"


def format_spend(spend: dict[str, float], compact: bool = True, sign: str = "") -> str:
    """Every currency of one amount, joined as `fame/meso`."""
    return "/".join(sign + format_amount(v, cur, compact) for cur, v in spend.items())


def expected(prices: dict[str, float], rolls: float, compact: bool) -> str:
    """Expected spend over `rolls` expected resets; `—` when unreachable."""
    if not np.isfinite(rolls):
        return "—"
    return format_spend({cur: c * rolls for cur, c in prices.items()}, compact)


def goal_name(goal: str) -> str:
    """A goal spelled out line by line, e.g. `레전드리 / 유니크 / 유니크`."""
    return " / ".join(
        "·".join(GRADE_NAMES[g] for g in grades) for grades in GOALS[goal]
    )


def section_title(goal: str, reset_type: str) -> str:
    return f"{goal_name(goal)} · {RESET_TYPE_NAMES[reset_type]}"


def lock_text(state, names: list[str], empty: str) -> str:
    """A lock set as `2번 줄 보공, 3번 줄 …`, in line order."""
    if not state:
        return empty
    return ", ".join(f"{line}번 줄 {names[t]}" for line, t in sorted(state))


# --- table.md and the README block -------------------------------------------------------


@dataclass(frozen=True)
class Section:
    """One (goal, reset type) table: the chart, its stages and the rows shown."""

    goal: str
    chart: Chart
    stages: list[Stage]
    rows: list[tuple[str, int]]  # (label, option index)


@dataclass(frozen=True)
class ComboRow:
    """One README 옵션 조합 row: the optimum vs the cheapest fixed order, or `None`."""

    goal: str
    reset_type: str
    names: list[str]
    optimal: dict[str, float] | None
    fixed_order: dict[str, float] | None


def stage_heading(chart: Chart, index: int) -> tuple[str, str]:
    """(label, note) of a stage column, e.g. ("2단계", "2·3번 줄 완성")."""
    others = "·".join(map(str, chart.other_lines))
    notes = (
        f"{others}번 줄 중 하나",
        f"{others}번 줄 완성",
        f"{FIRST_LINE}번 줄 레전드리",
    )
    return f"{index + 1}단계", notes[index]


def stage_table(section: Section, event: bool, compact: bool) -> list[str]:
    """One Markdown table; a range is two columns in table.md, its dearest end in README."""
    chart, stages = section.chart, section.stages
    prices = price_table(chart, event)
    header = ["옵션"]
    for i, s in enumerate(stages):
        label, note = stage_heading(chart, i)
        if compact:  # README: the stages are explained above the table
            header.append(label)
        elif s.ranged:
            header += [f"{label} 최선<br>({note})", f"{label} 최악"]
        else:
            header.append(f"{label}<br>({note})")
    lines = [
        "| " + " | ".join(header) + " |",
        "| --- |" + " ---: |" * (len(header) - 1),
    ]
    for label, i in section.rows:
        cells = [label]
        for s in stages:
            best, worst = (
                expected(prices[s.locks], p[i], compact) for p in (s.best, s.worst)
            )
            if compact:
                cells.append(worst)
            else:
                cells += [best, worst] if s.ranged else [best]
        lines.append("| " + " | ".join(cells) + " |")
    return lines


def render_table_md(sections: list[Section]) -> str:
    out = [
        "# 어빌리티 옵션별 기대 비용",
        "",
        f"- 어빌리티 등급: `{ABILITY_GRADE}`",
        "- 목표(1번 / 2번 / 3번 줄 등급): " + ", ".join(map(goal_name, GOALS)),
        "- 값이 `a/b`이면 1회에 두 재화를 모두 내는 재설정입니다 (명성치/메소).",
        "",
        (
            "**2·3단계는 범위입니다.** 어떤 옵션을 잠그느냐에 따라 확률이 달라지므로, 잠금 "
            "조합을 전수 탐색해 최선(가장 싼)과 최악(가장 비싼)을 적었습니다. 잠금 후보는 "
            "잠금 도우미의 목표 옵션 11개뿐입니다(꽝은 잠그지 않음) — "
            "[docs/model.md](docs/model.md#the-locked-types-are-a-range-not-a-constant). 옵션 목록은 "
            "[docs/option-selection.md](docs/option-selection.md)를 따릅니다."
        ),
        "",
    ]
    for section in sections:
        chart = section.chart
        accepted = chart.grade_mask(chart.stage_grades(section.goal))
        lockable = ", ".join(
            f"{ln}번 줄 {len(lock_pool(chart, ln, accepted, target_candidates(chart)))}개"
            for ln in chart.other_lines
        )
        out += [
            f"## {section_title(section.goal, chart.reset_type)}",
            "",
            f"잠글 수 있는 옵션 수: {lockable}",
            "",
            f"### {LIST_PRICE}",
            "",
            *stage_table(section, event=False, compact=False),
            "",
            f"### {EVENT}",
            "",
            *stage_table(section, event=True, compact=False),
            "",
        ]
    return "\n".join(out)


def combination_table(rows: list[ComboRow]) -> list[str]:
    """Optimal strategy vs the cheapest fixed stage order, at 반값 이벤트 prices."""
    lines = [
        "| 목표 등급 | 옵션 | 최적 전략 | 고정 순서 |",
        "| --- | --- | ---: | ---: |",
    ]
    for row in rows:
        cells = [
            "—" if spend is None else format_spend(spend)
            for spend in (row.optimal, row.fixed_order)
        ]
        lines.append(
            f"| {goal_name(row.goal).replace(' / ', '<br>')} | {'<br>'.join(row.names)} "
            f"| {cells[0]} | {cells[1]} |"
        )
    return lines


def render_readme_block(sections: list[Section], combos: list[ComboRow]) -> str:
    out = []
    for section in sections:
        out += [f"### {goal_name(section.goal)}", ""]
        out += [*stage_table(section, event=True, compact=True), ""]
    out += ["### 옵션 조합", "", *combination_table(combos), ""]
    return "\n".join(out)


def replace_block(text: str, block: str) -> str:
    start, end = "<!-- results:start -->", "<!-- results:end -->"
    i, j = text.find(start), text.find(end)
    if i < 0 or j < i:
        raise ValueError(
            "README.md needs <!-- results:start --> before <!-- results:end -->"
        )
    return text[: i + len(start)] + "\n\n" + block + "\n" + text[j:]
