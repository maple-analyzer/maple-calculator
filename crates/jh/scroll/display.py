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
    return f"{succ}/{fail}/{report.part.n_slots - succ - fail}"


def _header(report: Report) -> Text:
    cfg, params = report.config, report.params
    items = [
        f"{report.part.name} Lv.{cfg.level} ({report.part.n_slots}회)",
        f"{cfg.kind}작 (실제 {params.success_rate:.0%})",
        "피버 O" if cfg.fever else "피버 X",
        "반값 O" if cfg.half else "반값 X",
        f"보너스 +{cfg.bonus:g}%p",
        f"1회 {_num(params.scroll_cost)}",
        f"순백 {_num(params.white_cost)}",
        f"{'아크 ' if cfg.ark else ''}이노 {_num(params.innocent_cost)}",
        f"무료 순백 {params.free_whites} / 이노 {params.free_innocents}",
    ]
    text = Text()
    for index, item in enumerate(items):
        if index:
            text.append(" · ", style=MOCHA["overlay0"])
        text.append(item, style=f"bold {MOCHA['rosewater']}" if index < 2 else LABEL)
    return text


def print_report(console: Console, report: Report) -> None:
    console.print(_header(report))
    n_slots, comp = report.part.n_slots, report.current_components

    summary = Table(
        title="기대 소모량 (주문의 흔적, 최적 전략)", show_header=False, **TABLE_STYLE
    )
    summary.add_column(style=LABEL)
    summary.add_column(justify="right", style=NUMBER)
    summary.add_row(f"0/0/{n_slots} 부터 완성까지", _num(report.start_total))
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
    summary.add_row(
        Text(f"참고: {report.rule_failures}실패 넘으면 초기화 규칙", style=NOTE),
        Text(_num(report.rule_total), style=NOTE),
    )
    summary.add_row(
        Text(f"참고: 가장 나은 k실패 규칙 (k={report.best_rule_failures})", style=NOTE),
        Text(_num(report.best_rule_total), style=NOTE),
    )
    console.print(summary)

    if not report.options:
        console.print("이미 완성된 상태.", style=f"bold {MOCHA['green']}")
        return
    options = Table(title=f"지금 {_state_text(report)} 에서의 선택지", **TABLE_STYLE)
    options.add_column("선택")
    options.add_column("선택 후 기대 소모량", justify="right", style=NUMBER)
    options.add_column("최선 대비", justify="right")
    best = min(report.options.values())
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
            else Text(f"+{_num(total - best)}", style=MOCHA["red"]),
        )
    console.print(options)


def print_policy_grid(console: Console, report: Report) -> None:
    """Best action for every (successes, failures) at the current free-item level."""
    n_slots = report.part.n_slots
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
    console.print(
        "강화: 계속 강화 · 순백: 남은 횟수 0일 때 순백 1장 후 강화 · 이노: 초기화"
        " · ▶ 칸이 현재 상태. 무료 아이템을 쓰고 나면 표가 바뀔 수 있음.",
        style=NOTE,
    )
