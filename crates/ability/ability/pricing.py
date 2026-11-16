"""What one reset charges, per currency, at list price or during the 반값 이벤트."""

from __future__ import annotations

from ability.chart import Chart
from ability.config import EVENT, EVENT_MULTIPLIER, MESO_VALUE

Prices = dict[int, dict[str, float]]  # locked line count -> currency -> price per reset


def multiplier(chart: Chart, event: bool) -> dict[str, float]:
    """Per currency, the factor on the list price: 1, or the 반값 이벤트 multiplier."""
    if not event:
        return {c: 1.0 for c in chart.cost}
    missing = [c for c in chart.cost if (chart.reset_type, c) not in EVENT_MULTIPLIER]
    if missing:
        raise ValueError(f"no {EVENT} multiplier for {chart.reset_type!r}: {missing}")
    return {c: EVENT_MULTIPLIER[(chart.reset_type, c)] for c in chart.cost}


def reset_price(chart: Chart, locks: int, factor: dict[str, float]) -> dict[str, float]:
    """What one reset with `locks` locked lines charges, per currency."""
    return {cur: chart.cost[cur][locks] * factor[cur] for cur in chart.cost}


def price_table(chart: Chart, event: bool) -> Prices:
    """Locked line count -> currency -> price per reset, for every count the CSV prices."""
    factor = multiplier(chart, event)
    counts = next(iter(chart.cost.values()))
    return {k: reset_price(chart, k, factor) for k in counts}


def to_meso(
    spend: dict[str, float], meso_value: dict[str, float] = MESO_VALUE
) -> float:
    """Meso-equivalent of a per-currency amount, the scalar strategies are ranked by."""
    return sum(meso_value[c] * v for c, v in spend.items())
