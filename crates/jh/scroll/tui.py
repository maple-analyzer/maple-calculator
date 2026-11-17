"""Interactive front end (the default command of main.py).

List questions: j/k move, l or Enter answers, h goes back. Number questions (free item
counts) are typed: Enter answers, Esc goes back. Lists the player usually picks from the top
end (level, scroll kind, bonus) are shown highest first.
"""

import datetime
import sys
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

import questionary
from prompt_toolkit.key_binding import KeyBindings, merge_key_bindings
from questionary.prompts.common import InquirerControl
from rich.console import Console

from scroll import data
from scroll.config import ItemConfig, kind_labels
from scroll.display import print_policy_grid, print_report
from scroll.report import build_report
from scroll.theme import MOCHA

FEVER_WEEKDAYS = {4, 5, 6}  # Friday to Sunday, per info.md
BACK = object()

STYLE = questionary.Style(
    [
        ("qmark", f"fg:{MOCHA['mauve']} bold"),
        ("question", f"fg:{MOCHA['text']} bold"),
        ("answer", f"fg:{MOCHA['peach']} bold"),
        ("pointer", f"fg:{MOCHA['mauve']} bold"),
        ("highlighted", f"fg:{MOCHA['mauve']} bold noreverse"),
        ("selected", f"fg:{MOCHA['green']} noreverse"),
        ("instruction", f"fg:{MOCHA['overlay1']}"),
        ("text", f"fg:{MOCHA['subtext0']}"),
        ("disabled", f"fg:{MOCHA['overlay0']}"),
    ]
)

Options = list[tuple[str, Any]]  # (label shown, value stored)


@dataclass(frozen=True)
class Step:
    key: str
    message: str
    options: Callable[[dict[str, Any]], Options] | None = None  # None: typed number


def _yes_no(yes: str = "O", no: str = "X") -> Callable[[dict[str, Any]], Options]:
    return lambda _answers: [(yes, True), (no, False)]


def _numbers(top: int, suffix: str = "", descending: bool = False) -> Options:
    values = range(top, -1, -1) if descending else range(top + 1)
    return [(f"{value}{suffix}", value) for value in values]


def _item_steps() -> list[Step]:
    caps = data.bonus_caps()
    return [
        Step("part", "부위", lambda _a: [(name, name) for name in data.part_names()]),
        Step(
            "level",
            "아이템 레벨",
            lambda a: [
                (str(lv), lv) for lv in reversed(data.levels(data.load_part(a["part"])))
            ],
        ),
        Step(
            "kind",
            "주문서",
            lambda _a: [(f"{label}작", label) for label in reversed(kind_labels())],
        ),
        Step("fever", "피버 타임", _yes_no()),
        Step("half", "반값 이벤트", _yes_no()),
        Step("ark", "초기화 주문서", _yes_no("아크 이노센트", "이노센트")),
        Step(
            "dexterity",
            "성향 손재주 보너스",
            lambda _a: _numbers(caps["dexterity"], "%p", descending=True),
        ),
        Step(
            "guild",
            "강화의 달인 보너스",
            lambda _a: _numbers(caps["guild"], "%p", descending=True),
        ),
        Step("free_whites", "무료 순백 몇 장"),
        Step("free_innocents", "무료 이노 몇 장"),
    ]


def _n_slots(answers: dict[str, Any]) -> int:
    return data.load_part(answers["part"]).n_slots


def _state_steps() -> list[Step]:
    def successes(a: dict[str, Any]) -> Options:
        return _numbers(_n_slots(a), "성공")

    def failures(a: dict[str, Any]) -> Options:
        n_slots = _n_slots(a)
        if a["succ"] == n_slots:
            return [("0실패 (남은 강화 횟수 0)", 0)]
        top = n_slots - a["succ"]
        return [(f"{f}실패 (남은 강화 횟수 {top - f})", f) for f in range(top + 1)]

    return [
        Step("succ", "현재 성공 횟수", successes),
        Step("fail", "현재 실패 횟수", failures),
    ]


def _bind(question: questionary.Question, bindings: dict[str, Callable]) -> Any:
    """Add eager key handlers to a questionary prompt and run it.

    questionary has no hook for extra keys, so this reaches into its application.
    Re-check h/l/Esc after upgrading questionary.
    """
    app = question.application
    extra = KeyBindings()
    for key, handler in bindings.items():
        extra.add(key, eager=True)(handler)
    app.key_bindings = merge_key_bindings([app.key_bindings, extra])
    app.ttimeoutlen = 0.05  # a lone Esc otherwise waits 0.5 s for a possible sequence
    return question.unsafe_ask()


def _back(event: Any) -> None:
    event.app.erase_when_done = True
    event.app.exit(result=BACK)


def _ask(message: str, options: Options, default: Any) -> Any:
    """One list question; returns the chosen value, or BACK when h is pressed."""
    question = questionary.select(
        message,
        choices=[
            questionary.Choice(title=label, value=value) for label, value in options
        ],
        default=default,
        qmark="›",
        instruction="(j/k 이동 · l/Enter 선택 · h 이전)",
        use_jk_keys=True,
        style=STYLE,
    )
    # InquirerControl and is_answered are questionary internals; see _bind.
    control = next(
        c
        for c in question.application.layout.find_all_controls()
        if isinstance(c, InquirerControl)
    )

    def answer(event: Any) -> None:
        control.is_answered = True
        event.app.exit(result=control.get_pointed_at().value)

    return _bind(question, {"l": answer, "h": _back})


def _ask_number(message: str, default: int) -> Any:
    """One typed non-negative integer; returns it, or BACK when Esc is pressed."""
    question = questionary.text(
        message,
        default=str(default),
        qmark="›",
        validate=lambda text: text.strip().isdigit() or "0 이상의 정수를 입력",
        style=STYLE,
    )
    result = _bind(question, {"escape": _back})
    return result if result is BACK else int(result.strip())


def _erase_previous_line() -> None:
    sys.stdout.write("\x1b[1A\x1b[2K")
    sys.stdout.flush()


def run_form(steps: list[Step], answers: dict[str, Any]) -> None:
    """Ask `steps` in order, filling `answers`. Earlier answers become the defaults."""
    index = 0
    while index < len(steps):
        step = steps[index]
        default = answers.get(step.key)
        if step.options is None:
            result = _ask_number(step.message, default or 0)
        else:
            options = step.options(answers)
            if default not in [value for _, value in options]:
                default = None
            result = _ask(step.message, options, default)
        if result is BACK:
            if index > 0:
                _erase_previous_line()
                index -= 1
            continue
        answers[step.key] = result
        index += 1


def _config(answers: dict[str, Any]) -> ItemConfig:
    return ItemConfig(
        part=answers["part"],
        level=answers["level"],
        kind=answers["kind"],
        fever=answers["fever"],
        half=answers["half"],
        ark=answers["ark"],
        bonus=answers["dexterity"] + answers["guild"],
        free_whites=answers["free_whites"],
        free_innocents=answers["free_innocents"],
    )


def _fresh_answers() -> dict[str, Any]:
    """Defaults for a new item. Within one pass, h/Esc keeps what was just answered."""
    return {"fever": datetime.date.today().weekday() in FEVER_WEEKDAYS, "half": False, "ark": False}


def main() -> None:
    console = Console()
    answers = _fresh_answers()
    item_steps, state_steps = _item_steps(), _state_steps()
    steps = item_steps + state_steps
    try:
        while True:
            run_form(steps, answers)
            report = build_report(_config(answers), (answers["succ"], answers["fail"]))
            console.print()
            print_report(console, report)
            print_policy_grid(console, report)
            console.print()
            choice = _ask(
                "다음",
                [
                    ("다른 상태 보기", "state"),
                    ("아이템 정보 다시 입력", "item"),
                    ("종료", "quit"),
                ],
                "state",
            )
            if choice == "quit":
                return
            if choice == "item":
                console.clear()
                answers = _fresh_answers()
                steps = item_steps + state_steps
            else:
                steps = state_steps
    except KeyboardInterrupt:
        console.print("종료", style=MOCHA["overlay1"])
