"""The goals verified, and everything the checks need for one of them."""

from __future__ import annotations

from dataclasses import dataclass
from functools import cached_property

from ability import strategy as st
from ability.chart import Chart, load_chart
from ability.config import (
    ABILITY_GRADE,
    MESO_VALUE,
    TARGET_GRADES,
    per_target_reset_type,
)
from ability.pricing import Prices, price_table


@dataclass(frozen=True)
class Case:
    """One lock-guide goal: three options, each at an exact grade, at 반값 이벤트 prices."""

    name: str
    keys: tuple[str, ...]
    grades: tuple[str, ...]

    @cached_property
    def chart(self) -> Chart:
        top = sum(g == TARGET_GRADES[0] for g in self.grades)
        return load_chart(ABILITY_GRADE, per_target_reset_type(top))

    @cached_property
    def problem(self) -> st.Problem:
        chart = self.chart
        targets = tuple(chart.index_of(self.keys))
        return st.build(chart, st.exact_grades(chart, self.grades), targets)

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
