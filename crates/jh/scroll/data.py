"""Load game numbers from data/*.csv. Nothing in the code restates them."""

import csv
import functools
from dataclasses import dataclass
from pathlib import Path

DATA_DIR = Path(__file__).resolve().parent.parent / "data"


@functools.cache  # the CSVs never change while the program runs
def _read_rows(name: str) -> list[dict[str, str]]:
    with (DATA_DIR / name).open(encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def _percent(text: str) -> float:
    return float(text.strip().rstrip("%")) / 100


@dataclass(frozen=True)
class Part:
    name: str
    n_slots: int
    cost_file: str


def part_names() -> list[str]:
    return [row["부위"] for row in _read_rows("parts.csv")]


def load_part(name: str) -> Part:
    for row in _read_rows("parts.csv"):
        if row["부위"] == name:
            return Part(
                name=name, n_slots=int(row["강화횟수"]), cost_file=row["비용표"]
            )
    raise ValueError(f"unknown part {name!r}; known: {part_names()}")


def success_rates(fever: bool) -> dict[str, float]:
    """Scroll label (e.g. '30%') -> base success probability, from prob.csv."""
    wanted = "O" if fever else "X"
    for row in _read_rows("prob.csv"):
        if row["이벤트"] == wanted:
            return {
                label: _percent(value)
                for label, value in row.items()
                if label != "이벤트"
            }
    raise ValueError(f"prob.csv has no row for 이벤트={wanted}")


def scroll_costs(part: Part, level: int) -> dict[str, float]:
    """Scroll label -> traces per attempt for this part at this item level."""
    for row in _read_rows(part.cost_file):
        if int(row["레벨"]) == level:
            return {
                label: float(value) for label, value in row.items() if label != "레벨"
            }
    raise ValueError(
        f"level {level} is not in {part.cost_file}; valid levels: {levels(part)}"
    )


def levels(part: Part) -> list[int]:
    return [int(row["레벨"]) for row in _read_rows(part.cost_file)]


def bonus_caps() -> dict[str, int]:
    """'dexterity' / 'guild' -> largest success-rate bonus in percentage points."""
    return {row["key"]: int(row["최대"]) for row in _read_rows("bonuses.csv")}


def special_costs() -> dict[str, float]:
    """'white' / 'innocent' / 'ark_innocent' -> traces per use."""
    return {row["key"]: float(row["흔적"]) for row in _read_rows("special_scrolls.csv")}
