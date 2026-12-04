"""The curated option rows and target sets in docs/option-selection.md."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from ability.chart import Chart
from ability.config import SELECTION, TABLES, TARGET_OPTIONS
from ability.stages import Stage

Selection = list[tuple[str, tuple[str, ...]]]  # (label or goal, option_keys)


def _doc_table(path: Path, section: str, columns: list[str]) -> list[list[str]]:
    """Cells of the one Markdown table under `## {section}` in `path`."""
    parts = path.read_text(encoding="utf-8").split(f"\n## {section}\n", 1)
    if len(parts) != 2:
        raise ValueError(f"{path.name} has no '## {section}' section")
    table = [
        ln for ln in parts[1].split("\n## ", 1)[0].splitlines() if ln.startswith("|")
    ]
    header, _, *entries = table
    if [c.strip() for c in header.strip("|").split("|")] != columns:
        raise ValueError(f"{path.name} {section} table must have columns {columns}")
    if not entries:
        raise ValueError(f"{path.name} {section} table is empty")
    return [[c.strip() for c in e.strip().strip("|").split("|")] for e in entries]


def _keys(cell: str) -> tuple[str, ...]:
    return tuple(k.strip().strip("`") for k in cell.split(","))


def load_selection(path: Path = SELECTION) -> Selection:
    """The curated rows: (label, option_keys); their keys are exactly `TARGET_OPTIONS`."""
    rows = [
        (label, _keys(keys))
        for label, keys in _doc_table(path, "Rows", ["label", "option_key"])
    ]
    keys = [k for _, ks in rows for k in ks]
    if sorted(keys) != sorted(TARGET_OPTIONS):
        diff = set(keys) ^ set(TARGET_OPTIONS)
        raise ValueError(f"option-selection rows differ from TARGET_OPTIONS: {diff}")
    return rows


def load_combinations(path: Path = SELECTION) -> Selection:
    """The curated target sets: (goal, option_keys)."""
    rows = [
        (goal, _keys(keys))
        for goal, keys in _doc_table(path, "Combinations", ["goal", "option_key"])
    ]
    unknown = [goal for goal, _ in rows if goal not in TABLES]
    if unknown:
        raise ValueError(f"combinations name goals without a table: {unknown}")
    return rows


def labels(chart: Chart, selection: Selection | None = None) -> dict[int, str]:
    """Display label per option index: the curated label if selected, else `option_ko`."""
    out = dict(enumerate(chart.names))
    for label, keys in load_selection() if selection is None else selection:
        for i in chart.index_of(keys):
            out[i] = label
    return out


def select(
    chart: Chart, stages: list[Stage], selection: Selection
) -> list[tuple[str, int]]:
    """(label, option index) per selected row; merged keys must be indistinguishable."""
    rows = []
    for label, keys in selection:
        idx = chart.index_of(keys)
        for stage in stages:
            for p in (stage.best, stage.worst):
                if not np.allclose(p[idx], p[idx[0]], rtol=1e-12, atol=0):
                    raise ValueError(
                        f"merged row {label!r} has differing values: {keys}"
                    )
        rows.append((label, idx[0]))
    return rows
