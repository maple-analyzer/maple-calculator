"""The game rules read straight from `data/*.csv`, independently of the Rust code.

A case is the `key=value` argument string the Rust `export` takes (docs/tui.md § Export).
"""

from __future__ import annotations

import csv
from dataclasses import dataclass
from fractions import Fraction
from pathlib import Path

DATA = Path(__file__).resolve().parent.parent / "data"
SCALE = 1000  # scores are integers in thousandths, as in the Rust side
PERCENT = 100
# Decisions that are the user's, not the game's (docs/model.md § Goal).
WEAPON_REQUIRED = "attack"
DEFAULT_ATTACK_TIER = 6
DEMON_AVENGER_REQUIRED = "max_hp"
DEFAULT_WEIGHTS = {"all_stat": "10"}  # used when the arguments give none
MAX_EXPECTED_USES = (
    10_000  # targets needing more are not exported (docs/model.md § Cutoff)
)


def read_csv(name: str) -> list[dict[str, str]]:
    with (DATA / name).open(encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


@dataclass(frozen=True)
class Source:
    key: str
    name: str
    tiers: tuple[int, ...]  # tiers with a non-zero chance
    percents: tuple[int, ...]  # their chances, summing to 100


@dataclass(frozen=True)
class Case:
    args: str
    target: int  # scaled by SCALE
    per_tier_score: tuple[int, ...]  # one per option of the item, scaled; 0 for junk
    min_tier: tuple[
        int | None, ...
    ]  # one per option; a tier where the option is required
    n_slots: int


def sources() -> list[Source]:
    found = []
    for row in read_csv("tiers.csv"):
        chances = {
            int(key[1:]): int(value)
            for key, value in row.items()
            if key[0] == "t" and key[1:].isdigit()
        }
        assert sum(chances.values()) == PERCENT, row["source_key"]
        kept = {tier: percent for tier, percent in chances.items() if percent > 0}
        found.append(
            Source(
                row["source_key"], row["source_ko"], tuple(kept), tuple(kept.values())
            )
        )
    return found


def parse_case(args: str) -> Case:
    pairs = [pair.split("=", 1) for pair in args.split()]
    given = dict(pairs)
    assert len(given) == len(pairs), f"{args}: a key is given twice"
    kind, level = given["kind"], given["level"]
    level_row = next(row for row in read_csv("values.csv") if row["level"] == level)

    required: dict[str, int] = {}
    if kind == "weapon":
        required[WEAPON_REQUIRED] = int(given.get("attack_tier", DEFAULT_ATTACK_TIER))
    if given.get("demon_avenger") == "1" and "hp_tier" in given:
        required[DEMON_AVENGER_REQUIRED] = int(given["hp_tier"])

    scores: list[int] = []
    min_tiers: list[int | None] = []
    seen: set[str] = set()
    for row in read_csv("options.csv"):
        cell = row[kind]
        if not cell:
            continue  # the option is not on this kind of item
        key = row["option_key"]
        seen.add(key)
        score = Fraction(0)
        if key not in required and cell not in ("junk", "tier_only"):
            per_tier = int(level_row[cell]) if cell in level_row else int(cell)
            weight = sum(
                Fraction(given.get(component, DEFAULT_WEIGHTS.get(component, "0")))
                for component in row["components"].split("|")
            )
            score = weight * per_tier * SCALE
        assert score.denominator == 1, f"{key}: more decimals than SCALE keeps"
        scores.append(int(score))
        min_tiers.append(required.get(key))
    assert set(required) <= seen, f"{args}: a required option is not on this item"

    rules = {row["key"]: row["value"] for row in read_csv("rules.csv")}
    target = Fraction(given.get("target", "0")) * SCALE
    assert target.denominator == 1
    return Case(
        args,
        int(target),
        tuple(scores),
        tuple(min_tiers),
        int(rules["options_per_use"]),
    )
