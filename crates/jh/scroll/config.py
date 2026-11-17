"""Item settings -> solver Params. Shared by the CLI and the TUI; no display code here."""

import math
from dataclasses import dataclass

from scroll import data
from scroll.solver import Params


@dataclass(frozen=True)
class ItemConfig:
    part: str  # a row of parts.csv
    level: int
    kind: str  # a scroll column label of prob.csv, e.g. "30%"
    fever: bool
    half: bool  # half-price event: every trace cost, regular and special, is halved
    ark: bool
    bonus: float = 0.0  # percentage points added to the success rate
    free_whites: int = 0
    free_innocents: int = 0


def kind_labels() -> list[str]:
    return list(data.success_rates(fever=False))


def normalize_kind(text: str) -> str:
    """Accept '30', '30%', '30%작' and return the CSV label '30%'."""
    label = text.strip().removesuffix("작").strip().rstrip("%") + "%"
    if label not in kind_labels():
        raise ValueError(f"unknown scroll kind {text!r}; choose from {kind_labels()}")
    return label


def levels_for(part_name: str) -> list[int]:
    return data.levels(data.load_part(part_name))


def build_params(config: ItemConfig) -> tuple[data.Part, Params]:
    part = data.load_part(config.part)
    costs = data.scroll_costs(part, config.level)
    rates = data.success_rates(config.fever)
    special = data.special_costs()

    def cost(full: float) -> float:
        # A halved cost is rounded against the player, i.e. up.
        return float(math.ceil(full / 2)) if config.half else full

    params = Params(
        n_slots=part.n_slots,
        success_rate=min(1.0, rates[config.kind] + config.bonus / 100),
        scroll_cost=cost(costs[config.kind]),
        white_cost=cost(special["white"]),
        innocent_cost=cost(special["ark_innocent" if config.ark else "innocent"]),
        free_whites=config.free_whites,
        free_innocents=config.free_innocents,
    )
    return part, params
