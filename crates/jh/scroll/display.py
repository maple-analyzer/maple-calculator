"""rich rendering of a Report. Formats numbers; computes nothing.

Colour is foreground only (Catppuccin Mocha); nothing sets a background or reverse video.
"""

from rich.console import Console
from rich.table import Table
from rich.text import Text

from scroll.report import Report
from scroll.solver import INNOCENT_FREE, INNOCENT_PAID, SCROLL, WHITE_FREE, WHITE_PAID
from scroll.theme import MOCHA

ACTION_KO = {"attempt": "강화", "white": "순백", "innocent": "이노", "done": "완료"}
ACTION_LONG = {
    "attempt": "한 번 더 강화",
    "white": "순백 1장 쓰고 이어서 강화",
    "innocent": "이노로 초기화",
    "done": "완성",
}
ACTION_STYLE = {
    "attempt": MOCHA["green"],
    "white": MOCHA["sky"],
    "innocent": f"bold {MOCHA['red']}",
    "done": MOCHA["overlay0"],
}
TABLE_STYLE = {
    "border_style": MOCHA["overlay0"],
    "header_style": f"bold {MOCHA['lavender']}",
    "title_style": f"bold {MOCHA['mauve']}",
}
LABEL = MOCHA["subtext0"]
NUMBER = MOCHA["text"]
EMPHASIS = f"bold {MOCHA['peach']}"
NOTE = MOCHA["overlay1"]


def _num(value: float) -> str:
    return f"{value:,.0f}"


def _state_text(report: Report) -> str:
    succ, fail = report.state
    return f"{succ}/{fail}/{report.params.n_slots - succ - fail}"


def _header(report: Report) -> Table:
    cfg, params = report.config, report.params
    ark = "아크 이노" if cfg.ark else "이노"
    rows = [
        ("아이템", f"{cfg.part} Lv.{cfg.level} (강화 {params.n_slots}회)"),
        ("주문서", f"{cfg.kind}작 (성공 확률 {params.success_rate:.0%})"),
        ("추가 확률", f"+{cfg.bonus:g}%p"),
        ("이벤트", f"피버 {'O' if cfg.fever else 'X'} · 반값 {'O' if cfg.half else 'X'}"),
        ("1회 강화 비용", _num(params.scroll_cost)),
        ("순백 비용", _num(params.white_cost)),
        (f"{ark} 비용", _num(params.innocent_cost)),
        ("무료 아이템", f"순백 {params.free_whites}장 · {ark} {params.free_innocents}장"),
    ]
    grid = Table.grid(padding=(0, 2))
    grid.add_column(style=LABEL)
    grid.add_column(style=f"bold {MOCHA['rosewater']}")
    for label, value in rows:
        grid.add_row(label, value)
    return grid


def _summary_table(report: Report) -> Table:
    comp = report.current_components
    summary = Table(
        title="기대 소모량 (주문의 흔적, 최적 전략)", show_header=False, **TABLE_STYLE
    )
    summary.add_column(style=LABEL)
    summary.add_column(justify="right", style=NUMBER)
    summary.add_row(
        f"0/0/{report.params.n_slots} 부터 완성까지", _num(report.start_total)
    )
    summary.add_row(
        Text(f"현재 {_state_text(report)} 부터 완성까지", style=EMPHASIS),
        Text(_num(report.current_total), style=EMPHASIS),
    )
    summary.add_row("  └ 일반 주문서 흔적", _num(comp[SCROLL]))
    summary.add_row(
        "  └ 순백 (무료 / 유료 장수)",
        f"{comp[WHITE_FREE]:.2f} / {comp[WHITE_PAID]:.2f}",
    )
    summary.add_row(
        "  └ 이노 (무료 / 유료 장수)",
        f"{comp[INNOCENT_FREE]:.2f} / {comp[INNOCENT_PAID]:.2f}",
    )
    return summary


def _rules_table(report: Report) -> Table:
    rules = Table(title="참고: 단순 규칙으로 했다면", show_header=False, **TABLE_STYLE)
    rules.add_column(style=LABEL)
    rules.add_column(justify="right", style=NUMBER)
    rules.add_row(
        f"실패 {report.rule_failures}회를 넘으면 초기화 (흔한 규칙)", _num(report.rule_total)
    )
    rules.add_row(
        f"실패 {report.best_rule_failures}회를 넘으면 초기화 (이런 규칙 중 최선)",
        _num(report.best_rule_total),
    )
    rules.add_row(
        Text("최적 전략", style=EMPHASIS), Text(_num(report.current_total), style=EMPHASIS)
    )
    return rules


def _options_table(report: Report) -> Table:
    options = Table(title=f"지금 {_state_text(report)} 에서의 선택지", **TABLE_STYLE)
    options.add_column("선택")
    options.add_column("선택 후 기대 소모량", justify="right", style=NUMBER)
    options.add_column("최선 대비", justify="right")
    for action, total in sorted(report.options.items(), key=lambda kv: kv[1]):
        is_best = action == report.best_action
        options.add_row(
            Text(
                ACTION_LONG[action] + (" ✔" if is_best else ""),
                style=ACTION_STYLE[action],
            ),
            _num(total),
            Text("최선", style=MOCHA["green"])
            if is_best
            else Text(f"+{_num(total - report.current_total)}", style=MOCHA["red"]),
        )
    return options


def print_report(console: Console, report: Report) -> None:
    console.print(_header(report))
    console.print()
    console.print(_summary_table(report))
    console.print(_rules_table(report))
    if report.options:
        console.print(_options_table(report))
    else:
        console.print("이미 완성된 상태.", style=f"bold {MOCHA['green']}")


def print_policy_grid(console: Console, report: Report) -> None:
    """Best action for every (successes, failures) at the current free-item level."""
    n_slots = report.params.n_slots
    table = Table(
        title=f"{report.config.kind}작 최적 행동표 (행: 실패, 열: 성공)", **TABLE_STYLE
    )
    table.add_column("실패\\성공", justify="right", style=LABEL)
    for succ in range(n_slots + 1):
        table.add_column(str(succ), justify="center")
    for fail in range(n_slots + 1):
        cells: list[Text | str] = [str(fail)]
        for succ in range(n_slots + 1):
            action = report.policy.get((succ, fail))
            if action is None:
                cells.append("")
                continue
            if (succ, fail) == report.state:
                cells.append(
                    Text(
                        f"▶{ACTION_KO[action]}",
                        style=f"bold underline {MOCHA['peach']}",
                    )
                )
            else:
                cells.append(Text(ACTION_KO[action], style=ACTION_STYLE[action]))
        table.add_row(*cells)
    console.print(table)
    legend = Table.grid(padding=(0, 2))
    legend.add_column()
    legend.add_column(style=NOTE)
    for action, meaning in [
        ("attempt", "계속 강화"),
        ("white", "남은 강화 횟수가 0일 때 순백 1장 쓰고 강화"),
        ("innocent", "이노로 초기화"),
    ]:
        legend.add_row(Text(ACTION_KO[action], style=ACTION_STYLE[action]), meaning)
    legend.add_row(Text("▶", style=f"bold {MOCHA['peach']}"), "현재 상태")
    console.print(legend)
    console.print("무료 아이템을 다 쓰고 나면 표가 바뀔 수 있음.", style=NOTE)
