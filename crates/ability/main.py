"""Expected cost of rolling a target ability option. Run with `just main`.

Evaluates the three stages of docs/model.md for every (goal, reset type) in `TABLES`, solves
the curated target sets of docs/option-selection.md, and writes `table.md` plus the README
results block (docs/output.md, docs/readme-results.md). The work lives in `ability/`:

    chart      data/*.csv -> Chart            stages     the three stage probabilities
    pricing    price per reset                strategy   the optimal locking policy
    selection  docs/option-selection.md       render     Markdown text
"""

from __future__ import annotations

from ability import strategy as st
from ability.chart import table_chart
from ability.config import FIRST_LINE, MESO_VALUE, OUT, README, TABLES
from ability.pricing import price_table
from ability.render import (
    ComboRow,
    Section,
    render_readme_block,
    render_table_md,
    replace_block,
)
from ability.selection import labels, load_combinations, load_selection, select
from ability.stages import evaluate_stages


def stage_sections(selection) -> list[Section]:
    sections = []
    for goal in TABLES:
        chart = table_chart(goal)
        stages = evaluate_stages(chart, chart.stage_grades(goal))
        sections.append(Section(goal, chart, stages, select(chart, stages, selection)))
    return sections


def combo_rows(selection) -> list[ComboRow]:
    """The optimum and the cheapest fixed order per curated target set, at event prices."""
    rows = []
    for goal, keys in load_combinations():
        chart = table_chart(goal)
        targets = tuple(chart.index_of(keys))
        problem = st.build(
            chart, st.positional(chart.goal_masks(goal), len(targets)), targets
        )
        prices = price_table(chart, event=True)
        sol = st.solve(problem, prices, MESO_VALUE)
        plan = st.best_plan(problem, prices, MESO_VALUE, FIRST_LINE)
        names = labels(chart, selection)
        rows.append(
            ComboRow(
                goal,
                chart.reset_type,
                [names[o] for o in targets],
                None if sol is None else sol.spend[st.EMPTY],
                None if plan is None else plan[1].spend[st.EMPTY],
            )
        )
    return rows


def main() -> None:
    selection = load_selection()
    sections = stage_sections(selection)
    OUT.write_text(render_table_md(sections), encoding="utf-8")
    block = render_readme_block(sections, combo_rows(selection))
    README.write_text(
        replace_block(README.read_text(encoding="utf-8"), block), encoding="utf-8"
    )
    print(f"wrote {OUT.name}, {README.name}")


if __name__ == "__main__":
    main()
