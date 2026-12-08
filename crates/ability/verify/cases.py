"""The goals verified, and everything the checks need for one of them."""

from __future__ import annotations

from dataclasses import dataclass
from functools import cache, cached_property
from itertools import combinations, product

from ability import strategy as st
from ability.chart import Chart, load_chart
from ability.config import (
    ABILITY_GRADE,
    GRADE_NAMES,
    MESO_VALUE,
    TARGET_GRADES,
    TARGET_OPTIONS,
    per_target_reset_type,
)
from ability.pricing import Prices, price_table

# Targets that only matter while hunting. A goal is three of the other targets, or these
# three together: players do not mix the two (user decision, 2026-12-08).
HUNTING = ("item_drop_rate", "meso_rate", "normal_damage")
# How many targets a verified goal asks at the top grade.
TOP_COUNTS = (1, 2, 3)
# A goal is verified twice: asking no value, and asking each target the value this many
# places up its grade's range (user decision, 2026-12-08: one more goal per combination).
FLOOR_STEP = 1


@cache
def _chart(reset_type: str) -> Chart:
    return load_chart(ABILITY_GRADE, reset_type)


@dataclass(frozen=True)
class Case:
    """One lock-guide goal: three options, each at its grade or above, at 반값 이벤트 prices."""

    name: str
    keys: tuple[str, ...]
    grades: tuple[str, ...]
    floored: bool = False  # each target also asks a value: `floors`

    @cached_property
    def floors(self) -> st.Floors:
        """Per target, the second-lowest value of its grade when `floored` (the lowest asks
        nothing); `None` where the grade shows one value, and everywhere otherwise."""
        rows = (self.chart.value[key, grade] for key, grade in zip(self.keys, self.grades))
        return tuple(row[FLOOR_STEP][0] if self.floored and len(row) > FLOOR_STEP else None for row in rows)

    @cached_property
    def label(self) -> str:
        """`<option>(<grade>)` per target, e.g. `크리티컬 확률 % 증가(레전드리)`, with `≥value`
        after the grade where the target asks one."""
        names = self.chart.names
        asks = ("" if floor is None else f" ≥{floor}" for floor in self.floors)
        targets = zip(self.chart.index_of(self.keys), self.grades, asks)
        return ", ".join(f"{names[o]}({GRADE_NAMES[g]}{ask})" for o, g, ask in targets)

    @cached_property
    def feasible(self) -> bool:
        """Every target can roll at its grade (the lock guide offers no other)."""
        chart = self.chart
        return all(chart.option[o, chart.grades.index(g)] > 0 for o, g in zip(chart.index_of(self.keys), self.grades))

    @cached_property
    def chart(self) -> Chart:
        top = sum(g == TARGET_GRADES[0] for g in self.grades)
        return _chart(per_target_reset_type(top))

    @cached_property
    def problem(self) -> st.Problem:
        chart = self.chart
        targets = tuple(chart.index_of(self.keys))
        return st.build(chart, st.grade_or_above(chart, self.grades), targets, floors=self.floors)

    @cached_property
    def prices(self) -> Prices:
        return price_table(self.chart, event=True)

    @cached_property
    def price(self) -> dict[int, float]:
        """Meso-equivalent price per reset by locked line count."""
        return st.scalar_prices(self.prices, MESO_VALUE)

    @cached_property
    def solution(self) -> st.Solution:
        """The lock guide's policy (fresh-board model, docs/strategy.md)."""
        sol = st.solve(self.problem, self.prices, MESO_VALUE)
        if sol is None:
            raise ValueError(f"{self.name}: the goal cannot be completed")
        return sol


def all_cases() -> list[Case]:
    """The goals verified: three targets that are not `HUNTING`, or `HUNTING` itself, with
    `TOP_COUNTS` of them at the top grade (any of them), each able to roll at its grade;
    each once asking no value and once asking `floors`, where that is a different goal."""
    combat = [key for key in TARGET_OPTIONS if key not in HUNTING]
    cases = (
        Case("", keys, grades, floored)
        for keys in (*combinations(combat, len(HUNTING)), HUNTING)
        for grades in product(TARGET_GRADES, repeat=len(keys))
        if grades.count(TARGET_GRADES[0]) in TOP_COUNTS
        for floored in (False, True)
    )
    return [c for c in cases if c.feasible and (not c.floored or any(f is not None for f in c.floors))]


# a few named goals, for the simulation (verify.simulate)
CASES = (
    Case(
        "레/유/유 크리·보공·상추뎀",
        ("crit_rate", "boss_damage", "abnormal_status_damage"),
        ("legendary", "unique", "unique"),
    ),
    Case(
        "레/레/레 패시브·크리·상추뎀",
        ("passive_skill_level", "crit_rate", "abnormal_status_damage"),
        ("legendary", "legendary", "legendary"),
    ),
)
