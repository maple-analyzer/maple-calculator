"""Paths and the parameters of the generated tables. Not game data: see docs/output.md.

Game numbers (probabilities, grade splits, prices) live only in `data/*.csv`; what is
here is what the user chose to look at (goals, tables, event multipliers, the exchange
rate) and display text.
"""

from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
OUT = ROOT / "table.md"
README = ROOT / "README.md"
SELECTION = ROOT / "docs" / "option-selection.md"

ABILITY_GRADE = "legendary"
# A goal names the accepted grades of every line, in line order (line 1 first).
GOALS = {
    "레/유/유": (("legendary",), ("unique",), ("unique",)),
    "레/레/레": (("legendary",), ("legendary",), ("legendary",)),
}
# The reset type each goal is rolled with. A display decision, not a derivation.
TABLES = {"레/유/유": "normal", "레/레/레": "advanced"}
FIRST_LINE = 1  # the line the stage tables reroll and never lock
# The identical-result reroll is modelled only where a reset rerolls this many lines; with
# more, a repeat is too rare to matter (user decision, 2026-12-08; docs/domain.md §3.3).
# A name for that decision, not a dial: `roll_repeats` is written for one free line.
# Mirrored in src/config.rs.
REROLL_FREE_LINES = 1
# Options players actually aim for; the rest are 꽝 nobody keeps. The lock guide offers
# these as targets (user decision, 2026-12-02), and the stage tables' lock choices range
# over them only (user decision, 2026-12-04: nobody locks a 꽝). Keyed by `option_key`;
# mirrored in src/config.rs.
TARGET_OPTIONS = (
    "boss_damage",
    "abnormal_status_damage",
    "passive_skill_level",
    "cooldown_skip",
    "buff_duration",
    "crit_rate",
    "attack",
    "magic_attack",
    "item_drop_rate",
    "meso_rate",
    "normal_damage",
)

# Per-target goals (the lock guide, docs/strategy.md#inputs): the grades a player can ask of
# one target, top grade first. A target counts at its grade or any higher one.
TARGET_GRADES = ("legendary", "unique")
# The reset type a per-target goal is rolled with. A deliberate hardcoded exception to
# "never branch on a reset type" (user decision, 2026-12-02): with at most this many targets
# wanting the top grade, `normal` (레/유/유 and 유/유/유 are never cheaper with `advanced`); otherwise
# `advanced`. Mirrored in src/config.rs.
NORMAL_MAX_TOP_TARGETS = 1


def per_target_reset_type(top_targets: int) -> str:
    """Reset type for a per-target goal with `top_targets` targets at the top grade."""
    return "normal" if top_targets <= NORMAL_MAX_TOP_TARGETS else "advanced"


# Cost multiplier per (reset type, currency) during the 반값 이벤트.
LIST_PRICE = "정가"
EVENT = "반값 이벤트"
EVENT_MULTIPLIER = {
    ("normal", "fame"): 0.5,
    ("advanced", "fame"): 0.5,
    ("advanced", "meso"): 1.0,
}
# Meso value of one unit of each currency, used only to rank strategies that charge both.
# User's valuation (2026-11-16): 5,000 fame traded for 2.5M meso during the last event.
MESO_VALUE = {"meso": 1.0, "fame": 400.0}

# Display text only.
GRADE_NAMES = {
    "rare": "레어",
    "epic": "에픽",
    "unique": "유니크",
    "legendary": "레전드리",
}
RESET_TYPE_NAMES = {"normal": "재설정", "advanced": "고급 재설정"}
CURRENCY_NAMES = {"fame": "명성치", "meso": "메소"}
README_UNITS = {
    "fame": ("만", 4, 0),
    "meso": ("억", 8, 0),
}  # unit, power of ten, decimals
