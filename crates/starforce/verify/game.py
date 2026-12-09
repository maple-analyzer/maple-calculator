"""The star force game, read from `data/*.csv`, as a Markov chain over stars.

A state is the star an item sits at. An attempt at star `s` costs meso and ends in success
(`s + 1`, or `s + 2` under the 1+1 event), failure (stay at `s`) or destruction. A destroyed item takes one of two exits:

- restart: pay `restart_spare_items` spare items (노작, 1), go to `destroy_star` (12);
- recover: pay the recovery meso and `spare_items` spare items, go back to
  `min(s, recovery_max_star)`.

Every amount is an exact integer meso; probabilities are exact fractions.
"""

from __future__ import annotations

import csv
import math
from collections.abc import Mapping
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path

DATA = Path(__file__).resolve().parent.parent / "data"
MVP_GRADES = ("none", "silver", "gold", "diamond")


def _rows(name: str) -> list[dict[str, str]]:
    with (DATA / name).open(newline="") as f:
        return list(csv.DictReader(f))


@dataclass(frozen=True)
class AttemptRow:
    star: int
    success: Fraction
    destroy_ratio: Fraction  # destroy chance = (1 - success) * ratio
    sure_event: bool  # the 100% success event covers this star
    exponent: str  # "1" (exact formula) or "2.7"
    divisor: int


@dataclass(frozen=True)
class Tables:
    rules: dict[str, Fraction]
    attempts: list[AttemptRow]
    max_star: dict[int, int]
    recovery: dict[tuple[int, int], int]  # (star, level) -> meso
    recovery_items: dict[int, int]  # star -> spare items

    def rule_int(self, key: str) -> int:
        value = self.rules[key]
        if value.denominator != 1:
            raise ValueError(f"rule {key} is not an integer: {value}")
        return int(value)


def load() -> Tables:
    rules = {r["key"]: Fraction(r["value"]) for r in _rows("rules.csv")}
    attempts = [
        AttemptRow(
            star=int(r["star"]),
            success=Fraction(r["success_pct"]) / 100,
            destroy_ratio=Fraction(r["destroy_ratio"]),
            sure_event=r["sure_event"] == "1",
            exponent=r["cost_exponent"],
            divisor=int(r["cost_divisor"]),
        )
        for r in _rows("attempt.csv")
    ]
    if [a.star for a in attempts] != list(range(len(attempts))):
        raise ValueError("attempt.csv must list stars 0, 1, 2, ... in order")
    max_star = {int(r["level"]): int(r["max_star"]) for r in _rows("max_star.csv")}
    recovery, recovery_items = {}, {}
    for r in _rows("recovery.csv"):
        star = int(r["star"])
        recovery_items[star] = int(r["spare_items"])
        for level in max_star:
            if r[str(level)]:
                recovery[(star, level)] = int(r[str(level)])
    return Tables(rules, attempts, max_star, recovery, recovery_items)


def raw_cost(tables: Tables, level: int, star: int) -> Fraction | float:
    """The attempt cost before flooring: exact for the linear rows, float for `^2.7`."""
    row = tables.attempts[star]
    base = tables.rules["cost_base"]
    if row.exponent == "1":
        return base + Fraction(level**3 * (star + 1), row.divisor)
    return float(base) + level**3 * math.pow(star + 1, float(row.exponent)) / row.divisor


def base_cost(tables: Tables, level: int, star: int) -> int:
    """Undiscounted attempt cost: the formula floored to a multiple of `cost_floor`."""
    unit = tables.rule_int("cost_floor")
    return math.floor(raw_cost(tables, level, star) / unit) * unit


@dataclass(frozen=True)
class Case:
    level: int
    start: int  # current star; with `destroyed`, the star the item was destroyed at
    target: int
    spare: int  # meso value of one spare item (노작)
    destroyed: bool = False
    sunday: bool = False  # destroy chance -30% at or below `sunday_max_star`
    discount: bool = False  # 30% attempt cost event
    mvp: str = "none"
    pc_room: bool = False
    recovery_discount: bool = False  # 20% recovery meso event
    plus_one: bool = False  # 1+1: a success at or below `plus_one_max_star` gains `plus_one_gain` stars
    sure_success: bool = False  # 100% success at the stars marked in attempt.csv
    # User fixes, star -> on/off; a star left out is chosen by the policy.
    protect: Mapping[int, bool] = field(default_factory=dict)  # attempts at 15/16/17
    recover: Mapping[int, bool] = field(default_factory=dict)  # destroyed-at stars


@dataclass(frozen=True)
class Action:
    """One way to attempt at a star: its meso cost and outcome chances."""

    cost: int
    up: int  # the star a success reaches (capped at the target)
    success: Fraction
    fail: Fraction
    destroy: Fraction
    protect: bool


@dataclass(frozen=True)
class Exit:
    """One way out of a destroyed state."""

    to: int
    meso: int
    spare_items: int
    recover: bool


@dataclass(frozen=True)
class Model:
    case: Case
    states: list[int]  # transient stars, ascending; `case.target` absorbs
    actions: dict[int, list[Action]]  # the allowed ways to attempt (1 or 2)
    exits: dict[int, list[Exit]]  # destroyed-at star -> the allowed exits (1 or 2)

    def total(self, meso: int, spare_items: int) -> int:
        return meso + spare_items * self.case.spare


def _cost_factor(tables: Tables, case: Case, star: int) -> Fraction:
    """Discount factor of an attempt: (1 - event) * (1 - MVP - PC room), the latter capped."""
    if case.mvp not in MVP_GRADES:
        raise ValueError(f"mvp must be one of {MVP_GRADES}")
    r = tables.rules
    flat = Fraction(0)
    if star <= tables.rule_int("flat_discount_max_star"):
        flat = (r[f"mvp_{case.mvp}"] if case.mvp != "none" else 0) + (r["pc_room"] if case.pc_room else 0)
    return Fraction(1 - (r["discount_event"] if case.discount else 0)) * (1 - flat)


def destroy_chance(tables: Tables, case: Case, star: int) -> Fraction:
    row = tables.attempts[star]
    if case.sure_success and row.sure_event:
        return Fraction(0)
    destroy = (1 - row.success) * row.destroy_ratio
    if case.sunday and star <= tables.rule_int("sunday_max_star"):
        destroy *= tables.rules["sunday_destroy_factor"]
    return destroy


def _pick(options: list, key: int, fixes: Mapping[int, bool]) -> list:
    """Keep [off, on] options as they are, or only the one the user fixed."""
    if len(options) < 2 or key not in fixes:
        return options
    return [options[1] if fixes[key] else options[0]]


def build(tables: Tables, case: Case) -> Model:
    r = tables.rules
    if case.level not in tables.max_star:
        raise ValueError(f"level {case.level} is not in max_star.csv")
    if not 0 <= case.start < case.target <= tables.max_star[case.level]:
        raise ValueError("need 0 <= start < target <= max star of the level")
    restart_star = tables.rule_int("destroy_star")
    can_destroy = any(destroy_chance(tables, case, s) > 0 for s in range(case.start, case.target))
    if case.destroyed and tables.attempts[case.start].destroy_ratio == 0:
        raise ValueError(f"an item cannot be destroyed at {case.start} stars")
    low = min(case.start, restart_star) if can_destroy or case.destroyed else case.start
    states = list(range(low, case.target))

    plus_one = tables.rule_int("plus_one_max_star")
    protect_stars = range(tables.rule_int("protect_min_star"), tables.rule_int("protect_max_star") + 1)
    actions: dict[int, list[Action]] = {}
    for s in states:
        row = tables.attempts[s]
        base = base_cost(tables, case.level, s)
        cost = math.ceil(base * _cost_factor(tables, case, s))  # discounts round against the player
        gain = tables.rule_int("plus_one_gain") if case.plus_one and s <= plus_one else 1
        up = min(s + gain, case.target)
        success = Fraction(1) if case.sure_success and row.sure_event else row.success
        destroy = destroy_chance(tables, case, s)
        options = [Action(cost, up, success, 1 - success - destroy, destroy, False)]
        if s in protect_stars and destroy > 0:
            surcharge = tables.rule_int("protect_surcharge") * base  # never discounted
            options.append(Action(cost + surcharge, up, success, 1 - success, Fraction(0), True))
        actions[s] = _pick(options, s, case.protect)

    recovery_factor = 1 - (r["recovery_discount_event"] if case.recovery_discount else 0)
    exits: dict[int, list[Exit]] = {}
    reachable = [s for s in states if any(x.destroy for x in actions[s])]
    for s in reachable + ([case.start] if case.destroyed and case.start not in reachable else []):
        options = [Exit(restart_star, 0, tables.rule_int("restart_spare_items"), False)]
        back = min(s, tables.rule_int("recovery_max_star"))
        if (back, case.level) in tables.recovery:
            meso = math.ceil(tables.recovery[(back, case.level)] * recovery_factor)
            options.append(Exit(back, meso, tables.recovery_items[back], True))
        exits[s] = _pick(options, s, case.recover)
    return Model(case, states, actions, exits)
