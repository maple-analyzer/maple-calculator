"""Terminal widgets for `tools/guide.py`: the Catppuccin Mocha style and arrow-key prompts.

Every prompt answers `BACK` on ←/h; with an earlier answer on offer, →/l takes it again
(`FORWARD`) so the player can walk through answered questions without retyping.
"""

from __future__ import annotations

import unicodedata

import questionary as q
from prompt_toolkit import print_formatted_text
from prompt_toolkit.formatted_text import FormattedText
from prompt_toolkit.styles import Style

MOCHA = {
    "text": "#cdd6f4",
    "subtext": "#a6adc8",
    "overlay": "#6c7086",
    "mauve": "#cba6f7",
    "pink": "#f5c2e7",
    "red": "#f38ba8",
    "peach": "#fab387",
    "green": "#a6e3a1",
    "sky": "#89dceb",
    "blue": "#89b4fa",
    "lavender": "#b4befe",
}
STYLE = Style(
    [
        ("qmark", f"fg:{MOCHA['mauve']} bold"),
        ("question", f"fg:{MOCHA['text']} bold"),
        ("answer", f"fg:{MOCHA['lavender']} bold"),
        ("pointer", f"fg:{MOCHA['pink']} bold"),
        ("highlighted", f"fg:{MOCHA['pink']} bold"),
        ("selected", f"fg:{MOCHA['green']} bg:default noreverse"),
        ("instruction", f"fg:{MOCHA['overlay']}"),
        ("text", f"fg:{MOCHA['text']}"),
        ("validation-toolbar", f"fg:{MOCHA['red']} bg:default noreverse"),
        ("key", f"fg:{MOCHA['subtext']}"),
        ("value", f"fg:{MOCHA['text']}"),
        ("title", f"fg:{MOCHA['mauve']} bold"),
        ("head", f"fg:{MOCHA['blue']} bold"),
        ("prob", f"fg:{MOCHA['peach']}"),
        ("star", f"fg:{MOCHA['pink']} bold"),
        ("best", f"fg:{MOCHA['text']} bold"),
        ("dim", f"fg:{MOCHA['overlay']}"),
        ("count", f"fg:{MOCHA['sky']}"),
        ("warn", f"fg:{MOCHA['red']}"),
        ("done", f"fg:{MOCHA['green']} bold"),
        # option names, by the grade the goal asks of their line (best grade first)
        ("grade0", f"fg:{MOCHA['green']} bold"),
        ("grade1", f"fg:{MOCHA['peach']} bold"),
        ("grade2", f"fg:{MOCHA['text']} bold"),
    ]
)
GRADE_STYLES = ("grade0", "grade1", "grade2")

BACK, FORWARD = "__back__", "__forward__"
UNSET = object()  # no default pick; None is a real value (e.g. "완성됐어요!")

Parts = list[tuple[str, str]]  # (style class, text) pairs for `say`


def say(*parts: tuple[str, str]) -> None:
    print_formatted_text(
        FormattedText([(f"class:{c}" if c else "", t) for c, t in parts]), style=STYLE
    )


def clear() -> None:
    # 3J also drops the scrollback, so stale screens do not pile up above
    print("\033[H\033[2J\033[3J", end="", flush=True)


def answered(question: str, answer: Parts) -> Parts:
    """An answered question as questionary leaves it on screen."""
    return [("qmark", "? "), ("question", f"{question} "), *answer, ("", "\n")]


def width(text: str) -> int:
    return sum(2 if unicodedata.east_asian_width(ch) in "WF" else 1 for ch in text)


def pad(text: str, size: int) -> str:
    return text + " " * max(size - width(text), 0)


def rpad(text: str, size: int) -> str:
    return " " * max(size - width(text), 0) + text


def _instruction(*hints: str) -> str:
    return f"({' · '.join(hints)})"


def _move_hints(back: bool, forward: bool) -> list[str]:
    return (["←/h 이전 질문"] if back else []) + (["→/l 다음 질문"] if forward else [])


def _bind_moves(question, *, back: bool, forward: bool) -> None:
    """←/h leaves with `BACK`, →/l with `FORWARD` (keep the earlier answer)."""
    keys = question.application.key_bindings
    for allowed, result, names in (
        (back, BACK, ("left", "h")),
        (forward, FORWARD, ("right", "l")),
    ):
        if allowed:
            for key in names:
                keys.add(key)(lambda e, r=result: e.app.exit(result=r))


def choose(
    message: str,
    items: list[tuple[str, object]],
    *,
    back: bool = True,
    default: object = UNSET,
):
    """One arrow-key pick from `(title, value)` items; `BACK` on ←/h.

    With a `default` among the items, →/l picks it again without moving the cursor.
    """
    choices = [q.Choice(t, value=i) for i, (t, _) in enumerate(items)]
    start = next(
        (
            c
            for c, (_, v) in zip(choices, items)
            if default is not UNSET and v == default
        ),
        None,
    )
    forward = start is not None
    question = q.select(
        message,
        choices=choices,
        default=start,
        style=STYLE,
        instruction=_instruction(
            "↑↓/jk 이동", "엔터 선택", *_move_hints(back, forward)
        ),
    )
    _bind_moves(question, back=back, forward=forward)
    picked = question.unsafe_ask()
    if picked == BACK:
        return BACK
    if picked == FORWARD:
        return default
    return items[picked][1]


def choose_many(
    message: str, items: list[tuple[str, object]], count: int, checked: list
) -> list | str:
    """Exactly `count` picks from one checkbox list; `BACK` on ←/h.

    When `checked` is already a full answer, →/l keeps it.
    """
    choices = [
        q.Choice(t, value=i, checked=v in checked) for i, (t, v) in enumerate(items)
    ]
    kept = [v for _, v in items if v in checked]
    forward = len(kept) == count
    question = q.checkbox(
        message,
        choices=choices,
        style=STYLE,
        validate=lambda picked: (
            len(picked) == count or f"정확히 {count}개를 골라 주세요"
        ),
        instruction=_instruction(
            "↑↓/jk 이동", "스페이스 선택", "엔터 확정", *_move_hints(True, forward)
        ),
    )
    _bind_moves(question, back=True, forward=forward)
    picked = question.unsafe_ask()
    if picked == BACK:
        return BACK
    if picked == FORWARD:
        return kept
    return [items[i][1] for i in picked]
