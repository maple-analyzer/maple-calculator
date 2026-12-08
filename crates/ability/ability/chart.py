"""The disclosure data in `data/*.csv`, loaded and validated as one `Chart` per reset type.

Nothing about the game is hardcoded: option weights, per-line grade distributions, the
grade set, the reset types and the reset costs all come from CSV at runtime.
"""

from __future__ import annotations

from dataclasses import dataclass
from functools import cache, cached_property
from pathlib import Path

import numpy as np
import pandas as pd
from ability.config import ABILITY_GRADE, DATA, FIRST_LINE, GOALS, TABLES

ID_COLUMNS = ("option_key", "option_ko")
COST_SUFFIX = "_cost"
PUBLISHED_HALF_WIDTH = 5e-5  # option_probability.csv is percent rounded to 4 decimals


def safe_div(num: np.ndarray, den: np.ndarray) -> np.ndarray:
    """`num / den`, yielding 0 wherever the denominator leaves no probability mass."""
    return np.divide(num, den, out=np.zeros(np.broadcast_shapes(num.shape, den.shape)), where=den > 0)


@dataclass(frozen=True)
class Chart:
    """Everything loaded from `data/*.csv` for one reset type, as probabilities."""

    reset_type: str
    grades: tuple[str, ...]  # low to high, in CSV column order
    keys: tuple[str, ...]
    names: tuple[str, ...]
    option: np.ndarray  # (|O|, |G|), each column sums to exactly 1
    line_grade: dict[int, np.ndarray]  # line -> (|G|,)
    # (option_key, grade) -> ((value, probability), ...), low value first; absent = unavailable
    value: dict[tuple[str, str], tuple[tuple[int, float], ...]]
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

    def goal_masks(self, goal: str) -> dict[int, np.ndarray]:
        """Accepted-grade mask per line for a goal in `GOALS`."""
        grades = GOALS[goal]
        if len(grades) != len(self.lines):
            raise ValueError(f"goal {goal!r} names {len(grades)} lines, chart has {self.lines}")
        return {line: self.grade_mask(g) for line, g in zip(self.lines, grades)}

    def stage_grades(self, goal: str) -> tuple[str, ...]:
        """The one accepted grade set the stage tables apply to every non-first line."""
        sets = {g for line, g in zip(self.lines, GOALS[goal]) if line != FIRST_LINE}
        if len(sets) != 1:
            raise ValueError(f"goal {goal!r} differs between non-first lines: {sets}")
        return sets.pop()

    def index_of(self, keys: tuple[str, ...]) -> list[int]:
        lookup = {k: i for i, k in enumerate(self.keys)}
        missing = [k for k in keys if k not in lookup]
        if missing:
            raise ValueError(f"unknown option_key(s): {missing}")
        return [lookup[k] for k in keys]

    def _value_sums(self, option: int, floor: int | None, power: int) -> np.ndarray:
        rows = (self.value.get((self.keys[option], g), ()) for g in self.grades)
        return np.array([sum(p**power for v, p in row if floor is None or v >= floor) for row in rows])

    def share(self, option: int, floor: int | None) -> np.ndarray:
        """Per grade, P(the option's value is at least `floor`); `None` asks nothing."""
        return self._value_sums(option, floor, 1)

    def share_repeat(self, option: int, floor: int | None) -> np.ndarray:
        """Per grade, P(two draws of the option show the same value, at least `floor`)."""
        return self._value_sums(option, floor, 2)

    @cached_property
    def repeat(self) -> np.ndarray:
        """(|O|, |G|): P(two draws of an option at a grade show the same value)."""
        return np.array([self.share_repeat(o, None) for o in range(len(self.keys))])

    def lockable(self, line: int, accepted: np.ndarray) -> np.ndarray:
        """Options a player would lock on `line`: ones it shows at an accepted grade.

        A lock holds a hit, so an option the line only rolls at an unaccepted grade is
        never locked there. Derived from the chart, never listed: an option is lockable on
        a line iff it has nonzero probability at some accepted grade that line can roll.
        """
        keep = (self.line_grade[line] > 0) & (accepted > 0)
        return np.flatnonzero((self.option[:, keep] > 0).any(axis=1))

    def remaining(self, excluded: list[int]) -> np.ndarray:
        """Per grade, the option mass left once the `excluded` options cannot be drawn."""
        return 1.0 - self.option[excluded, :].sum(axis=0)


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
        raise ValueError(f"{name}: duplicate {key} rows {frame.loc[dup, key].values.tolist()}")


def load_chart(ability_grade: str, reset_type: str, data: Path = DATA) -> Chart:
    options = pd.read_csv(data / "option_probability.csv")
    grades = tuple(c for c in options.columns if c not in ID_COLUMNS)
    q = _exact_option_probabilities(options, grades, data)

    line_key = ["reset_type", "ability_grade", "line"]
    lines = pd.read_csv(data / "line_grade_probability.csv")
    _require_unique(lines, line_key, "line_grade_probability.csv")
    if tuple(c for c in lines.columns if c not in line_key) != grades:
        raise ValueError("grade columns differ between the option and line-grade charts")
    lines = lines[(lines["reset_type"] == reset_type) & (lines["ability_grade"] == ability_grade)]
    if lines.empty:
        raise ValueError(f"no line_grade_probability rows for {reset_type!r}, {ability_grade!r}")
    line_grade = {
        int(row.line): np.array([_blank_as_zero(getattr(row, g)) for g in grades]) / 100.0 for row in lines.itertuples()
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
    costs = costs[(costs["reset_type"] == reset_type) & (costs["ability_grade"] == ability_grade)]
    if costs.empty:
        raise ValueError(f"no reset_cost rows for {reset_type!r}, {ability_grade!r}")
    cost = {}
    for column in currencies:
        values = costs[column]
        if values.isna().all():
            continue  # blank = this reset type does not charge this currency
        if values.isna().any():
            raise ValueError(f"{column} is priced for only some lock counts of {reset_type!r}")
        cost[column.removesuffix(COST_SUFFIX)] = dict(zip(costs["locked_count"].astype(int), values.astype(int)))

    return Chart(
        reset_type=reset_type,
        grades=grades,
        keys=tuple(options["option_key"]),
        names=tuple(options["option_ko"]),
        option=q,
        line_grade=line_grade,
        value=_option_values(tuple(options["option_key"]), grades, q, data),
        cost=cost,
    )


def _option_values(
    keys: tuple[str, ...], grades: tuple[str, ...], q: np.ndarray, data: Path = DATA
) -> dict[tuple[str, str], tuple[tuple[int, float], ...]]:
    """`option_value.csv` as P(value | option, grade), equal values merged.

    Checked on load: one row per (option, tier), the same tiers for every option, tier
    probabilities summing to 100, a value exactly where the option chart has a weight, and
    an option's values at a higher grade all above its values at a lower one, so a value
    names its grade (docs/data.md).
    """
    key = ["option_key", "tier"]
    frame = pd.read_csv(data / "option_value.csv")
    _require_unique(frame, key, "option_value.csv")
    if list(frame.columns) != [*key, "probability", *grades]:
        raise ValueError(f"unexpected option_value.csv columns: {list(frame.columns)}")
    if set(frame["option_key"]) != set(keys):
        raise ValueError("option_value.csv and option_weight.csv disagree on options")
    values = {}
    for o, name in enumerate(keys):
        rows = frame[frame["option_key"] == name]
        if abs(rows["probability"].sum() - 100.0) > 1e-9:
            raise ValueError(f"option_value.csv: {name} tiers sum to {rows['probability'].sum()}, not 100")
        below = None
        for g, grade in enumerate(grades):
            cells = rows[["probability", grade]].dropna()
            if (len(cells) > 0) != (q[o, g] > 0) or len(cells) not in (0, len(rows)):
                raise ValueError(f"option_value.csv: {name} at {grade} does not match the option chart")
            if cells.empty:
                continue
            merged = cells.groupby(grade)["probability"].sum() / 100.0
            if below is not None and merged.index.min() <= below:
                raise ValueError(f"option_value.csv: {name} at {grade} overlaps a lower grade's values")
            below = merged.index.max()
            values[name, grade] = tuple((int(v), float(p)) for v, p in merged.items())
    return values


def _exact_option_probabilities(options: pd.DataFrame, grades: tuple[str, ...], data: Path = DATA) -> np.ndarray:
    """Integer weights over their column total — exact, so no renormalization is needed.

    `option_weight.csv` is the recovered ground truth (see docs/rationalization.md);
    `option_probability.csv` stays the audit copy of what was actually disclosed, and
    every cell is checked to round back to it.
    """
    weights = pd.read_csv(data / "option_weight.csv")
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


@cache  # keyed on the goal, not a data path, so check.py's temp-dir charts never hit it
def table_chart(goal: str) -> Chart:
    """The chart of the reset type `TABLES` pairs with `goal`; unknown types are an error."""
    reset_type = TABLES[goal]
    if reset_type not in reset_types():
        raise ValueError(f"TABLES names unknown reset type {reset_type!r}")
    return load_chart(ABILITY_GRADE, reset_type)
