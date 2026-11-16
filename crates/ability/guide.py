"""Interactive lock guide. Run with `just guide`.

Pick a goal, the price mode, the targets (one checkbox list) and the current locks with the
arrow keys (j/k too; ←/h goes back one question). Answered questions stay on screen. For
every outcome the next reset can show (complete boards left out), every lock set the player
could keep is listed with its remaining expected spend, cheapest first (ranked by
meso-equivalent, shown per currency), with standard deviations and the expected number of
resets left. Option names are coloured by the grade the goal asks of their line. The whole
strategy can also be written to a Markdown file under `guides/`. The optimal policy is
solved on the spot (docs/strategy.md); nothing is cached.
"""

from __future__ import annotations

import unicodedata
from dataclasses import dataclass
from pathlib import Path

import questionary as q
from prompt_toolkit import print_formatted_text
from prompt_toolkit.formatted_text import FormattedText
from prompt_toolkit.styles import Style

import main as m
import strategy as st
from combo import labels

GUIDES = m.ROOT / "guides"

# Catppuccin Mocha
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
NO_LOCK = -1  # a choice's value must not be None: questionary then returns its title

NOTHING = "하나도 안 잠금"  # the empty lock set
LINE_EMPTY = "없음"  # one unlocked line, in the current-lock board
LINE_UNSET = "-"  # one unlocked line, in a lock choice
NO_HIT = "유효 옵션 없음"  # an outcome that shows no new target

Q_GOAL = "목표 등급을 고르세요"
Q_EVENT = "반값 이벤트 기간인가요?"
Q_TARGETS = "목표 옵션 {n}개를 고르세요"
Q_LINE = "{line}번 줄에 잠근 옵션은?"
Q_NEXT = "다음에 무엇을 할까요?"
Q_OUTCOME = "재설정 결과로 무엇이 떴나요?"
Q_LOCK = "무엇을 잠글까요?"

Parts = list[tuple[str, str]]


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


def instruction(*hints: str) -> str:
    return f"({' · '.join(hints)})"


def bind_moves(question, *, back: bool, forward: bool) -> None:
    """←/h leaves with `BACK`, →/l with `FORWARD` (keep the earlier answer)."""
    keys = question.application.key_bindings
    for allowed, result, names in (
        (back, BACK, ("left", "h")),
        (forward, FORWARD, ("right", "l")),
    ):
        if allowed:
            for key in names:
                keys.add(key)(lambda e, r=result: e.app.exit(result=r))


def move_hints(back: bool, forward: bool) -> list[str]:
    return (["←/h 이전 질문"] if back else []) + (["→/l 다음 질문"] if forward else [])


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
        instruction=instruction("↑↓/jk 이동", "엔터 선택", *move_hints(back, forward)),
    )
    bind_moves(question, back=back, forward=forward)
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
        instruction=instruction(
            "↑↓/jk 이동", "스페이스 선택", "엔터 확정", *move_hints(True, forward)
        ),
    )
    bind_moves(question, back=True, forward=forward)
    picked = question.unsafe_ask()
    if picked == BACK:
        return BACK
    if picked == FORWARD:
        return kept
    return [items[i][1] for i in picked]


# --- Setup -------------------------------------------------------------------------------


@dataclass(frozen=True)
class Session:
    goal: str
    event: bool
    targets: tuple[int, ...]  # option indices
    problem: st.Problem
    policy: st.Policy
    spread: st.Spread
    value: dict[st.State, float]  # meso-equivalent remaining spend, for ranking
    names: list[str]  # display label per target position
    grade_style: dict[int, str]  # line -> style of option names on it

    @property
    def reset(self) -> str:
        return self.problem.chart.reset_type


def goal_title(goal: str) -> str:
    return f"{goal} · {m.RESET_TYPE_NAMES[dict(m.TABLES)[goal]]}"


def event_title(event: bool) -> str:
    return "예 · 반값 가격" if event else "아니요 · 정가"


def transcript(goal: str | None, event: bool | None, names: list[str]) -> Parts:
    """The setup questions answered so far."""
    out: Parts = []
    if goal is not None:
        out += answered(Q_GOAL, [("answer", goal_title(goal))])
    if event is not None:
        out += answered(Q_EVENT, [("answer", event_title(event))])
    if names:
        out += answered(Q_TARGETS.format(n=len(names)), [])
        for name in names:
            out += [("dim", "  • "), ("answer", name), ("", "\n")]
    return out


TARGETS_STEP = 2  # setup's last question


def setup(prev: Session | None = None, step: int = 0) -> Session:
    """Goal, price mode and targets, one question at a time from `step`.

    ←/h returns to the previous question, →/l keeps an earlier answer and moves on.
    """
    goal: str | None = prev.goal if prev else None
    event: bool | None = prev.event if prev else None
    keep: list[int] = list(prev.targets) if prev else []
    notice = None
    while True:
        clear()
        say(*transcript(goal if step > 0 else None, event if step > 1 else None, []))
        if notice:
            say(("warn", notice))
            notice = None
        if step == 0:
            items = [(goal_title(g), g) for g in m.GOALS]
            picked = choose(Q_GOAL, items, back=False, default=goal or UNSET)
        elif step == 1:
            items = [(event_title(e), e) for e in (True, False)]
            picked = choose(Q_EVENT, items, default=UNSET if event is None else event)
        else:
            chart = m.load_chart(m.ABILITY_GRADE, dict(m.TABLES)[goal])
            masks = chart.goal_masks(goal)
            items = [
                (chart.names[o], o)
                for o in range(len(chart.keys))
                if any(st.placeable(chart, masks, ln, o) for ln in chart.lines)
            ]
            count = len(chart.lines)
            picked = choose_many(Q_TARGETS.format(n=count), items, count, keep)
            if picked != BACK:
                session = solve(goal, event, tuple(picked))
                if session is not None:
                    return session
                keep, notice = picked, "이 목표로는 옵션을 모두 배치할 수 없어요."
                continue
        if picked == BACK:
            step -= 1
            continue
        if step == 0:
            if picked != goal:
                keep = []
            goal = picked
        else:
            event = picked
        step += 1


def grade_styles(chart: m.Chart, masks: dict[int, object]) -> dict[int, str]:
    """Per line, the style of the best grade the goal accepts there (grades rank low→high)."""
    out = {}
    for line, mask in masks.items():
        best = max(i for i, accepted in enumerate(mask) if accepted)
        rank = len(chart.grades) - 1 - best
        out[line] = GRADE_STYLES[min(rank, len(GRADE_STYLES) - 1)]
    return out


def solve(goal: str, event: bool, targets: tuple[int, ...]) -> Session | None:
    chart = m.load_chart(m.ABILITY_GRADE, dict(m.TABLES)[goal])
    masks = chart.goal_masks(goal)
    multiplier = m.event_multiplier(chart) if event else {c: 1.0 for c in chart.cost}
    prices = {k: m.prices(chart, k, multiplier) for k in range(len(chart.lines))}
    problem = st.build(chart, masks, targets)
    sol = st.solve(problem, prices, m.MESO_VALUE)
    if sol is None:
        return None
    sp = st.spread(problem, sol.policy, prices)
    value = {
        s: sum(m.MESO_VALUE[c] * v for c, v in spend.items() if c != st.RESETS)
        for s, spend in sp.mean.items()
    }
    by_index = labels(chart)
    names = [by_index[o] for o in targets]
    styles = grade_styles(chart, masks)
    return Session(goal, event, targets, problem, sol.policy, sp, value, names, styles)


def session_transcript(session: Session) -> Parts:
    return transcript(session.goal, session.event, session.names)


# --- The numbers behind every screen -----------------------------------------------------


@dataclass(frozen=True)
class Choice:
    lock: st.State
    best: bool


@dataclass(frozen=True)
class Outcome:
    shown: st.State
    p: float
    choices: list[Choice]  # cheapest first


def cost(spend: dict[str, float], sign: str = "") -> str:
    return "/".join(
        sign + m.format_cost(spend[cur], 1.0, cur, compact=True)
        for cur in spend
        if cur != st.RESETS
    )


def resets(session: Session, s: st.State) -> str:
    mean, std = session.spread.mean[s][st.RESETS], session.spread.std[s][st.RESETS]
    return f"{mean:,.0f}회 ±{std:,.0f}회"


def reset_columns(session: Session, s: st.State) -> tuple[str, str]:
    mean, std = session.spread.mean[s][st.RESETS], session.spread.std[s][st.RESETS]
    return f"{mean:,.0f}회", f"±{std:,.0f}회"


def lock_text(state: st.State, names: list[str]) -> str:
    if not state:
        return NOTHING
    return ", ".join(f"{line}번 줄 {names[t]}" for line, t in sorted(state))


def outcome_label(s: st.State, shown: st.State, names: list[str]) -> str:
    new = shown - s
    return f"{lock_text(new, names)} 뜸" if new else NO_HIT


def completion(session: Session, s: st.State) -> float:
    problem = session.problem
    return sum(p for sh, p in problem.shown[s] if problem.terminal(sh))


def outcomes(session: Session, s: st.State) -> list[Outcome]:
    """Non-complete outcomes of one reset from `s`, likeliest first."""
    problem = session.problem
    out = []
    for shown, p in sorted(problem.shown[s], key=lambda x: -x[1]):
        if problem.terminal(shown):
            continue
        ranked = sorted(
            problem.options(shown), key=lambda o: (session.value[o], sorted(o))
        )
        best = session.policy[s][shown]
        out.append(Outcome(shown, p, [Choice(o, o == best) for o in ranked]))
    return out


def live_states(session: Session) -> list[st.State]:
    problem = session.problem
    return sorted(
        (s for s in problem.states if not problem.terminal(s)),
        key=lambda s: (len(s), session.value[s]),
    )


# --- Terminal ----------------------------------------------------------------------------


def width(text: str) -> int:
    return sum(2 if unicodedata.east_asian_width(ch) in "WF" else 1 for ch in text)


def pad(text: str, size: int) -> str:
    return text + " " * max(size - width(text), 0)


def rpad(text: str, size: int) -> str:
    return " " * max(size - width(text), 0) + text


def line_rows(session: Session, s: st.State, empty: str) -> Parts:
    """One `(style, text)` per line in line order: the locked option, or `empty`."""
    locked = dict(s)
    return [
        ("dim", empty)
        if locked.get(line) is None
        else (session.grade_style[line], session.names[locked[line]])
        for line in session.problem.chart.lines
    ]


def lock_parts(session: Session, state: st.State) -> Parts:
    """A lock set inline, each option name in its line's grade colour."""
    out: Parts = []
    for i, (line, t) in enumerate(sorted(state)):
        out += [("dim", ", " if i else ""), ("dim", f"{line}번 줄 ")]
        out.append((session.grade_style[line], session.names[t]))
    return out


def report(session: Session, s: st.State) -> None:
    sp = session.spread
    clear()
    say(*session_transcript(session))
    say(("title", "현재 잠금"))
    for row in line_rows(session, s, LINE_EMPTY):
        say(("", "  "), row)
    say(
        ("key", "\n  남은 기대 비용  "),
        ("value", cost(sp.mean[s])),
        ("dim", f"  (표준편차 {cost(sp.std[s], '±')})"),
    )
    say(("key", "  남은 재설정     "), ("count", resets(session, s)))
    say(
        ("key", "  이번 1회로 완성될 확률  "),
        ("prob", f"{completion(session, s):.4%}"),
    )
    say(("dim", "\n결과별 선택지 · 환산 합이 낮은 순 · ★ = 최적"))
    outs = outcomes(session, s)

    def cells(lock: st.State) -> tuple[str, str, str, str]:
        return (
            cost(sp.mean[lock]),
            cost(sp.std[lock], "±"),
            *reset_columns(session, lock),
        )

    # one column layout for the whole list, so choices line up across outcomes
    every = [c.lock for o in outs for c in o.choices]
    name_size = max(
        width(text)
        for lock in every
        for _, text in line_rows(session, lock, LINE_UNSET)
    )
    sizes = [max(width(cells(lock)[k]) for lock in every) for k in range(4)]
    for i, outcome in enumerate(outs, 1):
        new = outcome.shown - s
        hit = (
            [*lock_parts(session, new), ("head", " 뜸")] if new else [("head", NO_HIT)]
        )
        say(("head", f"\n[{i}] "), *hit, ("prob", f" · {outcome.p:.4%}"))
        rows = [line_rows(session, c.lock, LINE_UNSET) for c in outcome.choices]
        for c, block in zip(outcome.choices, rows):
            cell = cells(c.lock)
            mean, std, count, count_std = (rpad(x, n) for x, n in zip(cell, sizes))
            say(("", ""))
            for r, (style, text) in enumerate(block):
                star = ("star", f"   {'★' if c.best and r == 0 else ' '} ")
                if r:
                    say(star, (style, text))
                    continue
                say(
                    star,
                    (style, pad(text, name_size)),
                    ("best" if c.best else "key", f"   {mean}"),
                    ("dim", f"   {std}"),
                    ("count", f"   {count} {count_std}"),
                )


def ask_state(
    session: Session, keep: list[int], notice: str | None = None
) -> st.State | str:
    """The current locks, one line at a time; `BACK` from the first line.

    `keep` holds the per-line answers given so far (updated in place), so ←/h and →/l
    move between them without retyping.
    """
    problem, names = session.problem, session.names
    lines = problem.chart.lines
    picks: list[int] = []
    while True:
        if len(picks) == len(lines):
            s = frozenset((ln, t) for ln, t in zip(lines, picks) if t != NO_LOCK)
            if not problem.terminal(s):
                return s
            notice = "이미 완성된 상태예요."
            picks.pop()
        line = lines[len(picks)]
        clear()
        parts = session_transcript(session) + [("", "\n")]
        for ln, t in zip(lines, picks):
            answer = (
                ("answer", LINE_EMPTY)
                if t == NO_LOCK
                else (session.grade_style[ln], names[t])
            )
            parts += answered(Q_LINE.format(line=ln), [answer])
        say(*parts[:-1])
        if notice:
            say(("warn", notice))
            notice = None
        items = [(LINE_EMPTY, NO_LOCK)] + [
            (names[t], t)
            for t in range(len(problem.targets))
            if t not in picks
            and st.placeable(problem.chart, problem.masks, line, problem.targets[t])
        ]
        earlier = keep[len(picks)] if len(picks) < len(keep) else UNSET
        picked = choose(Q_LINE.format(line=line), items, default=earlier)
        if picked == BACK:
            if not picks:
                return BACK
            picks.pop()
            continue
        if picked != earlier:
            keep[:] = picks + [picked]  # later answers may no longer fit
        picks.append(picked)


def ask_step(session: Session, s: st.State) -> st.State | str | None:
    """The outcome that showed and the lock set kept; `None` if the board completed."""
    names = session.names
    while True:
        items: list[tuple[str, object]] = [
            (f"{outcome_label(s, o.shown, names)} · {o.p:.4%}", o)
            for o in outcomes(session, s)
        ]
        items.append(("완성됐어요!", None))
        outcome = choose(Q_OUTCOME, items)
        if outcome == BACK or outcome is None:
            return outcome
        items = [
            (
                (
                    f"{'★ ' if c.best else '  '}{lock_text(c.lock, names)}"
                    f" · {cost(session.spread.mean[c.lock])}"
                ),
                c.lock,
            )
            for c in outcome.choices
        ]
        lock = choose(Q_LOCK, items)
        if lock != BACK:
            return lock


# --- Markdown ----------------------------------------------------------------------------


def exceptions(session: Session, s: st.State) -> list[str]:
    """Where the optimal policy departs from "lock every target that shows", compressed.

    A hit passed on in every outcome that shows it is listed once (a whole line when every
    target on it is passed on); a hit passed on only sometimes, and a lock released, are
    listed with the outcomes where that happens.
    """
    names = session.names
    outs = outcomes(session, s)
    best = {o.shown: next(c.lock for c in o.choices if c.best) for o in outs}

    def where(item: tuple[int, int], present) -> list[str]:
        return [
            f"{outcome_label(s, o.shown, names)} → {lock_text(best[o.shown], names)}"
            for o in outs
            if present(o) and item not in best[o.shown]
        ]

    hits = sorted({h for o in outs for h in o.shown - s})
    seen = {h: [o for o in outs if h in o.shown] for h in hits}
    passed = [h for h in hits if all(h not in best[o.shown] for o in seen[h])]
    out = []
    parts = []
    for line in sorted({ln for ln, _ in hits}):
        on_line = [h for h in hits if h[0] == line]
        skip = [h for h in on_line if h in passed]
        if skip and skip == on_line:
            parts.append(f"{line}번 줄 전부")
        else:
            parts += [lock_text(frozenset([h]), names) for h in skip]
    if parts:
        out.append("넘김: " + ", ".join(parts))
    for h in hits:
        if h not in passed:
            cases = where(h, lambda o, h=h: h in o.shown)
            if cases:
                out.append(
                    f"{lock_text(frozenset([h]), names)} → 이때만 넘김: "
                    + "; ".join(cases)
                )
    for lock in sorted(s):
        cases = where(lock, lambda o: True)
        if len(cases) == len(outs):
            out.append(f"{lock_text(frozenset([lock]), names)} 잠금은 항상 해제")
        elif cases:
            out.append(
                f"{lock_text(frozenset([lock]), names)} 잠금 해제: " + "; ".join(cases)
            )
    return out


def markdown(session: Session) -> str:
    sp, names = session.spread, session.names
    lines = [
        f"# 잠금 전략 — {session.goal} · {', '.join(names)}",
        "",
        f"- 등급: {session.goal}",
        f"- 재설정 종류: {m.RESET_TYPE_NAMES[session.reset]}",
        f"- 반값 이벤트: {'O' if session.event else 'X'}",
        "- 목표:",
        *(f"  - {n}" for n in names),
        "",
        (
            f"처음부터 최적 전략 기대 비용: **{cost(sp.mean[st.EMPTY])}** "
            f"(표준편차 {cost(sp.std[st.EMPTY], '±')}, 재설정 {resets(session, st.EMPTY)})"
        ),
        "",
        (
            "비용은 명성치/메소. 선택지는 명성치 1만 = 500만 메소로 환산한 합이 낮은 순. "
            "★ = 최적. `just guide`로 생성."
        ),
        "",
        "## 한눈에 보기",
        "",
        "기본 규칙: **뜬 목표 옵션은 모두 잠근다.** 아래는 그 규칙에서 벗어나는 경우만.",
        "",
        "| 현재 잠금 | 남은 기대 비용 | 남은 재설정 | 예외 |",
        "| --- | ---: | ---: | --- |",
    ]
    for s in live_states(session):
        lines.append(
            f"| {lock_text(s, names)} | {cost(sp.mean[s])} | {resets(session, s)} "
            f"| {'<br>'.join(exceptions(session, s)) or '—'} |"
        )
    lines += ["", "## 상태별 전체 선택지"]
    for s in live_states(session):
        lines += [
            "",
            f"### {lock_text(s, names)}",
            "",
            (
                f"남은 기대 비용 {cost(sp.mean[s])} (표준편차 {cost(sp.std[s], '±')}) · "
                f"재설정 {resets(session, s)} · 이번 1회로 완성될 확률 "
                f"{completion(session, s):.4%}"
            ),
            "",
            "| 결과 | 확률 | 선택 | 남은 기대 비용 | 표준편차 | 남은 재설정 |",
            "| --- | ---: | --- | ---: | ---: | ---: |",
        ]
        for o in outcomes(session, s):
            for i, c in enumerate(o.choices):
                label, p = (
                    (outcome_label(s, o.shown, names), f"{o.p:.4%}")
                    if i == 0
                    else ("", "")
                )
                lock = lock_text(c.lock, names)
                lines.append(
                    f"| {label} | {p} | {'★ ' + lock if c.best else lock} "
                    f"| {cost(sp.mean[c.lock])} | {cost(sp.std[c.lock], '±')} "
                    f"| {resets(session, c.lock)} |"
                )
    return "\n".join(lines) + "\n"


def save_markdown(session: Session) -> Path:
    keys = [session.problem.chart.keys[o] for o in session.targets]
    name = (
        f"{session.goal.replace('/', '')}-{'반값' if session.event else '정가'}"
        f"-{'+'.join(keys)}.md"
    )
    GUIDES.mkdir(exist_ok=True)
    path = GUIDES / name
    path.write_text(markdown(session), encoding="utf-8")
    return path


# --- Main loop ---------------------------------------------------------------------------


def main() -> None:
    session = setup()
    keep: list[int] = []  # per-line answers of the lock questions, for ←/h and →/l

    def resetup(step: int) -> Session:
        new = setup(session, step)
        if (new.goal, new.targets) != (session.goal, session.targets):
            keep.clear()
        return new

    s = ask_state(session, keep)
    redraw = True
    while True:
        if s == BACK:  # ← from line 1 returns to the target question
            session = resetup(TARGETS_STEP)
            s = ask_state(session, keep)
            continue
        if redraw:
            report(session, s)
        redraw = True
        action = choose(
            Q_NEXT,
            [
                ("결과·선택 입력해서 이어가기", "step"),
                ("현재 상태 새로 입력", "state"),
                ("목표 다시 선택", "setup"),
                ("전략 전체를 md 파일로 저장", "save"),
                ("종료", "quit"),
            ],
            back=False,
        )
        if action == "step":
            nxt = ask_step(session, s)
            if nxt is None:
                keep.clear()
                s = ask_state(
                    session, keep, "축하해요! 🎉 새 어빌리티의 현재 잠금을 입력하세요."
                )
            elif nxt != BACK:
                s = nxt
        elif action == "state":
            locked = dict(s)
            keep[:] = [locked.get(ln, NO_LOCK) for ln in session.problem.chart.lines]
            s = ask_state(session, keep)
        elif action == "setup":
            session = resetup(0)
            s = ask_state(session, keep)
        elif action == "save":
            path = save_markdown(session)
            say(("done", f"저장했어요: {path.relative_to(m.ROOT)}"))
            redraw = False  # the report above is unchanged
        else:
            return


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print()
