"""Interactive front end (the default command of main.py).

List questions: j/k move, l or Enter answers, h goes back. Number questions (free item
counts) are typed: Enter answers, Esc goes back. Lists the player usually picks from the top
end (level, scroll kind, bonus) are shown highest first.
"""

import sys
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

import questionary
from prompt_toolkit.key_binding import KeyBindings, merge_key_bindings
from questionary.prompts.common import InquirerControl
from rich.cells import cell_len
from rich.console import Console

from scroll import data
from scroll.config import ItemConfig, kind_labels
from scroll.display import print_policy_grid, print_report
from scroll.report import build_report
from scroll.theme import MOCHA

BACK = object()
DONE = object()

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


def _on_off(_answers: dict[str, Any]) -> Options:
    # O first: upgrading is usually done only during fever and half-price events.
    return [("O", True), ("X", False)]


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
        Step("fever", "피버 타임", _on_off),
        Step("half", "반값 이벤트", _on_off),
        Step(
            "ark",
            "초기화 주문서",
            lambda _a: [("이노센트", False), ("아크 이노센트", True)],
        ),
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


def _bind(
    question: questionary.Question, bindings: dict[str, Callable], erase: bool = False
) -> Any:
    """Add eager key handlers to a questionary prompt and run it.

    questionary has no hook for extra keys, so this reaches into its application.
    Re-check h/l/Esc after upgrading questionary.
    """
    app = question.application
    app.erase_when_done = erase  # True: leave no answered line behind
    extra = KeyBindings()
    for key, handler in bindings.items():
        extra.add(key, eager=True)(handler)
    app.key_bindings = merge_key_bindings([app.key_bindings, extra])
    app.ttimeoutlen = 0.05  # a lone Esc otherwise waits 0.5 s for a possible sequence
    return question.unsafe_ask()


def _back(event: Any) -> None:
    event.app.erase_when_done = True
    event.app.exit(result=BACK)


def _ask(
    message: str,
    options: Options,
    default: Any,
    erase: bool = False,
    back: bool = True,
) -> Any:
    """One list question; returns the chosen value, or BACK when h is pressed.

    `back=False` is for a question with nothing to go back to: h does nothing there.
    l also answers (the forward twin of h) but only Enter is advertised.
    """
    question = questionary.select(
        message,
        choices=[
            questionary.Choice(title=label, value=value) for label, value in options
        ],
        default=default,
        qmark="›",
        instruction="(j/k 이동 · Enter 선택" + (" · h 이전)" if back else ")"),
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

    bindings = {"l": answer, "h": _back} if back else {"l": answer}
    return _bind(question, bindings, erase)


def _ask_number(message: str, default: int, erase: bool = False) -> Any:
    """One typed non-negative integer; returns it, or BACK when Esc is pressed."""
    question = questionary.text(
        message,
        default=str(default),
        qmark="›",
        validate=lambda text: text.strip().isdigit() or "0 이상의 정수를 입력",
        style=STYLE,
    )
    result = _bind(question, {"escape": _back}, erase)
    return result if result is BACK else int(result.strip())


def _erase_previous_line() -> None:
    sys.stdout.write("\x1b[1A\x1b[2K")
    sys.stdout.flush()


def _ask_step(
    step: Step, answers: dict[str, Any], erase: bool = False, back: bool = True
) -> Any:
    """Ask one step with its current answer preselected; BACK on h/Esc."""
    default = answers.get(step.key)
    if step.options is None:
        return _ask_number(step.message, default or 0, erase)
    options = step.options(answers)
    if default not in [value for _, value in options]:
        default = None
    return _ask(step.message, options, default, erase, back)


def run_form(steps: list[Step], answers: dict[str, Any]) -> None:
    """Ask `steps` in order, filling `answers`. Earlier answers become the defaults."""
    index = 0
    while index < len(steps):
        result = _ask_step(steps[index], answers, back=index > 0)
        if result is BACK:
            _erase_previous_line()
            index -= 1
            continue
        answers[steps[index].key] = result
        index += 1


def _answer_label(step: Step, answers: dict[str, Any]) -> str:
    value = answers[step.key]
    if step.options is None:
        return f"{value}장"
    return next(label for label, v in step.options(answers) if v == value)


def edit_form(steps: list[Step], answers: dict[str, Any]) -> bool:
    """Show every answer (item and state); pick one to change, then 계산.

    Returns True on 계산. h on the list cancels: every change made here is undone.
    Prompts erase themselves, so the result above stays clean.
    """
    original = dict(answers)
    width = max(cell_len(step.message) for step in steps)
    last: Any = "succ"  # the state is what changes most often
    while True:
        rows = [
            (
                step.message
                + " " * (width - cell_len(step.message))
                + f"  {_answer_label(step, answers)}",
                step.key,
            )
            for step in steps
        ]
        picked = _ask(
            "입력값 수정 (h: 취소)", [*rows, ("계산", DONE)], last, erase=True
        )
        if picked is DONE:
            return True
        if picked is BACK:
            answers.clear()
            answers.update(original)
            return False
        last = picked
        step = next(s for s in steps if s.key == picked)
        result = _ask_step(step, answers, erase=True)
        if result is BACK:
            continue
        answers[picked] = result
        for later in steps:  # e.g. 6 failures, then successes raised to 4 on 8 slots
            values = [v for _, v in later.options(answers)] if later.options else None
            while values is not None and answers[later.key] not in values:
                result = _ask_step(later, answers, erase=True)
                if result is not BACK:
                    answers[later.key] = result


def _clear_screen() -> None:
    # Clear the screen and the scrollback, so earlier results do not linger above.
    sys.stdout.write("\x1b[H\x1b[2J\x1b[3J")
    sys.stdout.flush()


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


def main() -> None:
    console = Console()
    answers: dict[str, Any] = {}  # h/Esc reuses answers; a new item starts empty
    steps = _item_steps() + _state_steps()
    try:
        run_form(steps, answers)
        while True:
            report = build_report(_config(answers), (answers["succ"], answers["fail"]))
            _clear_screen()  # only the latest result stays on screen
            print_report(console, report)
            print_policy_grid(console, report)
            console.print()
            while True:
                choice = _ask(
                    "다음",
                    [
                        ("입력값 수정", "edit"),
                        ("처음부터 다시 입력", "restart"),
                        ("종료", "quit"),
                    ],
                    "edit",
                    erase=True,
                    back=False,
                )
                if choice == "quit":
                    return
                if choice == "restart":
                    _clear_screen()
                    answers = {}
                    run_form(steps, answers)
                    break
                if choice == "edit" and edit_form(steps, answers):
                    break
                # a cancelled edit: keep the current result and ask again
    except KeyboardInterrupt:
        console.print("종료", style=MOCHA["overlay1"])
