"""Interactive lock guide. Run with `just guide`.

Pick a goal, the price mode, the targets (one checkbox list) and the current locks with the
arrow keys (j/k too; ←/h goes back one question, →/l keeps an earlier answer). Answered
questions stay on screen. For every outcome the next reset can show (complete boards left
out), every lock set the player could keep is listed with its remaining expected spend,
cheapest first (ranked by meso-equivalent, shown per currency), with standard deviations
and the expected number of resets left. Option names are coloured by the grade the goal
asks of their line. The whole strategy can also be written to a Markdown file under
`guides/`. The optimal policy is solved on the spot (docs/strategy.md).

This file is the screen flow; the numbers and the Markdown export are in
`ability/lock_guide.py`, the prompt widgets in `ability/prompts.py`.
"""

from __future__ import annotations

from ability import strategy as st
from ability.chart import Chart, table_chart
from ability.config import GOALS, ROOT, TABLES
from ability.lock_guide import (
    NO_HIT,
    Session,
    completion,
    locks,
    make_session,
    money,
    outcome_label,
    outcomes,
    reset_columns,
    resets,
    save_markdown,
)
from ability.prompts import (
    BACK,
    GRADE_STYLES,
    UNSET,
    Parts,
    answered,
    choose,
    choose_many,
    clear,
    pad,
    rpad,
    say,
    width,
)
from ability.render import section_title

NO_LOCK = -1  # a choice's value must not be None: questionary then returns its title
LINE_EMPTY = "없음"  # one unlocked line, in the current-lock board
LINE_UNSET = "-"  # one unlocked line, in a lock choice

Q_GOAL = "목표 등급을 고르세요"
Q_EVENT = "반값 이벤트 기간인가요?"
Q_TARGETS = "목표 옵션 {n}개를 고르세요"
Q_LINE = "{line}번 줄에 잠근 옵션은?"
Q_NEXT = "다음에 무엇을 할까요?"
Q_OUTCOME = "재설정 결과로 무엇이 떴나요?"
Q_LOCK = "무엇을 잠글까요?"

# setup's questions, in order
GOAL_STEP, EVENT_STEP, TARGETS_STEP = range(3)


# --- Setup -------------------------------------------------------------------------------


def goal_title(goal: str) -> str:
    return section_title(goal, TABLES[goal])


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


def session_transcript(session: Session) -> Parts:
    return transcript(session.goal, session.event, session.names)


def setup(prev: Session | None = None, step: int = GOAL_STEP) -> Session:
    """Goal, price mode and targets, one question at a time from `step`.

    ←/h returns to the previous question, →/l keeps an earlier answer and moves on.
    """
    goal: str | None = prev.goal if prev else None
    event: bool | None = prev.event if prev else None
    keep: list[int] = list(prev.targets) if prev else []
    notice = None
    while True:
        clear()
        say(
            *transcript(
                goal if step > GOAL_STEP else None,
                event if step > EVENT_STEP else None,
                [],
            )
        )
        if notice:
            say(("warn", notice))
            notice = None
        if step == GOAL_STEP:
            items = [(goal_title(g), g) for g in GOALS]
            picked = choose(Q_GOAL, items, back=False, default=goal or UNSET)
        elif step == EVENT_STEP:
            items = [(event_title(e), e) for e in (True, False)]
            picked = choose(Q_EVENT, items, default=UNSET if event is None else event)
        else:
            chart = table_chart(goal)
            masks = chart.goal_masks(goal)
            items = [
                (chart.names[o], o)
                for o in range(len(chart.keys))
                if any(st.placeable(chart, masks, ln, o) for ln in chart.lines)
            ]
            count = len(chart.lines)
            picked = choose_many(Q_TARGETS.format(n=count), items, count, keep)
            if picked != BACK:
                session = make_session(goal, event, tuple(picked))
                if session is not None:
                    return session
                keep, notice = picked, "이 목표로는 옵션을 모두 배치할 수 없어요."
                continue
        if picked == BACK:
            step -= 1
            continue
        if step == GOAL_STEP:
            if picked != goal:
                keep = []
            goal = picked
        else:
            event = picked
        step += 1


# --- Report ------------------------------------------------------------------------------


def grade_styles(chart: Chart, masks) -> dict[int, str]:
    """Per line, the style of the best grade the goal accepts there (grades rank low→high)."""
    out = {}
    for line, mask in masks.items():
        best = max(i for i, accepted in enumerate(mask) if accepted)
        rank = len(chart.grades) - 1 - best
        out[line] = GRADE_STYLES[min(rank, len(GRADE_STYLES) - 1)]
    return out


def name_style(session: Session, line: int) -> str:
    return grade_styles(session.chart, session.problem.masks)[line]


def line_rows(session: Session, s: st.State, empty: str) -> Parts:
    """One `(style, text)` per line in line order: the locked option, or `empty`."""
    locked = dict(s)
    styles = grade_styles(session.chart, session.problem.masks)
    return [
        ("dim", empty)
        if locked.get(line) is None
        else (styles[line], session.names[locked[line]])
        for line in session.chart.lines
    ]


def report(session: Session, s: st.State) -> None:
    sp = session.spread
    clear()
    say(*session_transcript(session))
    say(("title", "현재 잠금"))
    for row in line_rows(session, s, LINE_EMPTY):
        say(("", "  "), row)
    say(
        ("key", "\n  남은 기대 비용  "),
        ("value", money(sp.mean[s])),
        ("dim", f"  (표준편차 {money(sp.std[s], '±')})"),
    )
    say(("key", "  남은 재설정     "), ("count", resets(session, s)))
    say(
        ("key", "  이번 1회로 완성될 확률  "),
        ("prob", f"{completion(session, s):.4%}"),
    )
    say(("dim", "\n결과별 선택지 · 환산 합이 낮은 순 · ★ = 최적"))
    outs = outcomes(session, s)

    # one column layout for the whole list, so choices line up across outcomes
    every = {c.lock for o in outs for c in o.choices}
    rows = {lock: line_rows(session, lock, LINE_UNSET) for lock in every}
    cells = {
        lock: (
            money(sp.mean[lock]),
            money(sp.std[lock], "±"),
            *reset_columns(session, lock),
        )
        for lock in every
    }
    name_size = max(
        width(NO_HIT), *(width(text) for block in rows.values() for _, text in block)
    )
    sizes = [max(width(cell[k]) for cell in cells.values()) for k in range(4)]
    gutter = max(5, len(f"[{len(outs)}] "))  # outcome number, or the ★ column
    row_size = gutter + name_size + sum(sizes) + 3 * 3 + 1  # a choice's first row
    for i, outcome in enumerate(outs, 1):
        new = outcome.shown - s
        hit = line_rows(session, new, LINE_UNSET) if new else [("head", NO_HIT)]
        prob = rpad(f"{outcome.p:.4%}", row_size - gutter - name_size)
        say(("", ""))
        for r, (style, text) in enumerate(hit):
            label = ("head", pad(f"[{i}]" if r == 0 else "", gutter))
            if r:
                say(label, (style, text))
            else:
                say(label, (style, pad(text, name_size)), ("prob", prob))
        for c in outcome.choices:
            mean, std, count, count_std = (
                rpad(x, n) for x, n in zip(cells[c.lock], sizes)
            )
            say(("", ""))
            for r, (style, text) in enumerate(rows[c.lock]):
                mark = "★" if c.best and r == 0 else " "
                star = ("star", f"{' ' * (gutter - 2)}{mark} ")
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


# --- Questions about the board -----------------------------------------------------------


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
                else (name_style(session, ln), names[t])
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
    while True:
        items: list[tuple[str, object]] = [
            (f"{outcome_label(session, s, o.shown)} · {o.p:.4%}", o)
            for o in outcomes(session, s)
        ]
        items.append(("완성됐어요!", None))
        outcome = choose(Q_OUTCOME, items)
        if outcome == BACK or outcome is None:
            return outcome
        items = [
            (
                (
                    f"{'★ ' if c.best else '  '}{locks(session, c.lock)}"
                    f" · {money(session.spread.mean[c.lock])}"
                ),
                c.lock,
            )
            for c in outcome.choices
        ]
        lock = choose(Q_LOCK, items)
        if lock != BACK:
            return lock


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
            keep[:] = [locked.get(ln, NO_LOCK) for ln in session.chart.lines]
            s = ask_state(session, keep)
        elif action == "setup":
            session = resetup(GOAL_STEP)
            s = ask_state(session, keep)
        elif action == "save":
            path = save_markdown(session)
            say(("done", f"저장했어요: {path.relative_to(ROOT)}"))
            redraw = False  # the report above is unchanged
        else:
            return


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print()
