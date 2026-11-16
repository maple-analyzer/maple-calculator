"""Interactive lock guide. Run with `just guide`.

Pick a goal, the targets and the current locks with the arrow keys (j/k too; `/` searches,
←/h goes back one question). For every outcome the next reset can show (complete boards
left out), every lock set the player could keep is listed with its remaining expected
spend, cheapest first (ranked by meso-equivalent, shown per currency), with standard
deviations and the expected number of resets left. The whole strategy can also be written
to a Markdown file under `guides/`. The optimal policy is solved on the spot
(docs/strategy.md); nothing is cached.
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
from combo import describe, labels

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
        ("answer", f"fg:{MOCHA['green']} bold"),
        ("pointer", f"fg:{MOCHA['pink']} bold"),
        ("highlighted", f"fg:{MOCHA['pink']} bold"),
        ("selected", f"fg:{MOCHA['green']}"),
        ("instruction", f"fg:{MOCHA['overlay']}"),
        ("text", f"fg:{MOCHA['text']}"),
        ("validation-toolbar", f"fg:{MOCHA['red']} bg:default noreverse"),
        ("key", f"fg:{MOCHA['subtext']}"),
        ("value", f"fg:{MOCHA['text']}"),
        ("title", f"fg:{MOCHA['mauve']} bold"),
        ("head", f"fg:{MOCHA['blue']} bold"),
        ("prob", f"fg:{MOCHA['peach']}"),
        ("best", f"fg:{MOCHA['green']} bold"),
        ("dim", f"fg:{MOCHA['overlay']}"),
        ("count", f"fg:{MOCHA['sky']}"),
        ("warn", f"fg:{MOCHA['red']}"),
        ("pending", f"fg:{MOCHA['lavender']} italic"),
    ]
)

BACK, SEARCH = "__back__", "__search__"
UNSET = object()  # no default pick; None is a real value (e.g. "완성됐어요!")
NO_LOCK = -1  # a choice's value must not be None: questionary then returns its title


def say(*parts: tuple[str, str]) -> None:
    print_formatted_text(
        FormattedText([(f"class:{c}" if c else "", t) for c, t in parts]), style=STYLE
    )


def clear() -> None:
    print("\033[2J\033[H", end="")


def choose(
    message: str,
    items: list[tuple[str, object]],
    *,
    back: bool = True,
    search: bool = False,
    default: object = UNSET,
):
    """One arrow-key pick from `(title, value)` items; `BACK` on ←/h."""
    query = ""
    while True:
        visible = [(t, v) for t, v in items if query.lower() in t.lower()]
        if not visible:
            say(("warn", f"'{query}' 검색 결과가 없어요."))
            query, visible = "", items
        choices = [q.Choice(t, value=i) for i, (t, _) in enumerate(visible)]
        hints = ["↑↓/jk 이동", "엔터 선택"]
        if search:
            hints.append(f"/ 검색{f' (현재: {query})' if query else ''}")
        if back:
            hints.append("←/h 이전 질문")
        start = next(
            (
                c
                for c, (_, v) in zip(choices, visible)
                if default is not UNSET and v == default
            ),
            None,
        )
        question = q.select(
            message,
            choices=choices,
            default=start,
            style=STYLE,
            instruction=f"({' · '.join(hints)})",
        )
        keys = question.application.key_bindings
        if search:
            keys.add("/")(lambda e: e.app.exit(result=SEARCH))
        if back:
            for key in ("left", "h"):
                keys.add(key)(lambda e: e.app.exit(result=BACK))
        picked = question.unsafe_ask()
        if picked == SEARCH:
            query = q.text("검색어 (빈칸 = 전체)", style=STYLE).unsafe_ask().strip()
            continue
        if picked == BACK:
            return BACK
        return visible[picked][1]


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

    @property
    def reset(self) -> str:
        return self.problem.chart.reset_type


def summary(
    goal: str | None,
    event: bool | None,
    targets: list[str],
    count: int,
    asking: str | None = None,
) -> list[tuple[str, str]]:
    """The choices so far, one per line; `asking` marks the one being asked."""
    reset = m.RESET_TYPE_NAMES[dict(m.TABLES)[goal]] if goal else None

    def field(key: str, value: str | None) -> list[tuple[str, str]]:
        if value is None:
            shown = ("pending", "(선택 중)") if asking == key else ("dim", "—")
        else:
            shown = ("value", value)
        return [("key", f"{key}: "), shown, ("", "\n")]

    out = field("등급", goal) + field("재설정 종류", reset)
    out += field("반값 이벤트", None if event is None else ("O" if event else "X"))
    out += [("key", "목표:\n")]
    for i in range(count):
        if i < len(targets):
            item = ("value", targets[i])
        elif asking == "목표" and i == len(targets):
            item = ("pending", "(선택 중)")
        else:
            item = ("dim", "—")
        out += [("key", "  • "), item, ("", "\n")]
    return out


def setup(prev: Session | None = None) -> Session:
    """Goal, price mode and targets, one question at a time; ← returns to the previous one."""
    goal: str | None = prev.goal if prev else None
    event: bool | None = prev.event if prev else None
    targets: list[int] = []
    keep = list(prev.targets) if prev else []  # defaults when stepping forward again
    step = 0
    while True:
        chart = m.load_chart(m.ABILITY_GRADE, dict(m.TABLES)[goal]) if goal else None
        count = len(chart.lines) if chart else len(next(iter(m.GOALS.values())))
        if chart and step >= 2 + count:
            session = solve(goal, event, tuple(targets))
            if session is not None:
                return session
            say(("warn", "이 목표로는 옵션을 모두 배치할 수 없어요."))
            targets.pop()
            step -= 1
            continue
        clear()
        names = [chart.names[o] for o in targets] if chart else []
        asking = ["등급", "반값 이벤트"][step] if step < 2 else "목표"
        say(
            *summary(
                goal if step > 0 else None,
                event if step > 1 else None,
                names,
                count,
                asking,
            )
        )
        if step == 0:
            picked = choose(
                "목표 등급", [(g, g) for g in m.GOALS], back=False, default=goal
            )
        elif step == 1:
            picked = choose("반값 이벤트", [("O", True), ("X", False)], default=event)
        else:
            k = step - 2
            masks = chart.goal_masks(goal)
            items = [
                (chart.names[o], o)
                for o in range(len(chart.keys))
                if o not in targets
                and any(st.placeable(chart, masks, ln, o) for ln in chart.lines)
            ]
            default = keep[k] if k < len(keep) else None
            picked = choose(
                f"목표 옵션 {k + 1}/{count}", items, search=True, default=default
            )
        if picked == BACK:
            step -= 1
            if step >= 2:
                targets = targets[: step - 2]
            continue
        if step == 0:
            if picked != goal:
                keep = []
            goal = picked
        elif step == 1:
            event = picked
        else:
            targets.append(picked)
            keep = targets + keep[len(targets) :]
        step += 1


def solve(goal: str, event: bool, targets: tuple[int, ...]) -> Session | None:
    chart = m.load_chart(m.ABILITY_GRADE, dict(m.TABLES)[goal])
    multiplier = m.event_multiplier(chart) if event else {c: 1.0 for c in chart.cost}
    prices = {k: m.prices(chart, k, multiplier) for k in range(len(chart.lines))}
    problem = st.build(chart, chart.goal_masks(goal), targets)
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
    return Session(goal, event, targets, problem, sol.policy, sp, value, names)


def session_summary(session: Session) -> list[tuple[str, str]]:
    return summary(session.goal, session.event, session.names, len(session.targets))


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
    return f"{mean:,.0f}회 ±{std:,.0f}"


def outcome_label(s: st.State, shown: st.State, names: list[str]) -> str:
    new = shown - s
    return f"{describe(new, names)} 뜸" if new else "새 옵션 없음"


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


def report(session: Session, s: st.State) -> None:
    sp, names = session.spread, session.names
    clear()
    say(*session_summary(session))
    say(("title", "현재 잠금: "), ("value", describe(s, names)))
    say(
        ("key", "  남은 기대 비용  "),
        ("value", cost(sp.mean[s])),
        ("dim", f"  (표준편차 {cost(sp.std[s], '±')})"),
    )
    say(("key", "  남은 재설정     "), ("count", resets(session, s)))
    say(
        ("key", "  이번 1회로 완성될 확률  "),
        ("prob", f"{completion(session, s):.4%}"),
    )
    say(("dim", "\n결과별 선택지 · 환산 합이 낮은 순 · ★ = 최적"))
    for i, outcome in enumerate(outcomes(session, s), 1):
        say(
            ("head", f"\n[{i}] {outcome_label(s, outcome.shown, names)}"),
            ("prob", f" · {outcome.p:.4%}"),
        )
        rows = [
            (describe(c.lock, names), cost(sp.mean[c.lock]), cost(sp.std[c.lock], "±"))
            for c in outcome.choices
        ]
        sizes = [max(width(r[k]) for r in rows) for k in range(3)]
        for c, row in zip(outcome.choices, rows):
            lock, mean, std = (pad(cell, size) for cell, size in zip(row, sizes))
            say(
                (
                    "best" if c.best else "value",
                    f"   {'★' if c.best else ' '} {lock}   {mean}   ",
                ),
                ("dim", f"{std}   "),
                ("count", resets(session, c.lock)),
            )


def ask_state(session: Session) -> st.State | str:
    """The current locks, one line at a time; `BACK` from the first line."""
    problem, names = session.problem, session.names
    lines = problem.chart.lines
    picks: list[int] = []
    while True:
        if len(picks) == len(lines):
            s = frozenset((ln, t) for ln, t in zip(lines, picks) if t != NO_LOCK)
            if not problem.terminal(s):
                return s
            say(("warn", "이미 완성된 상태예요."))
            picks.pop()
            continue
        line = lines[len(picks)]
        clear()
        say(*session_summary(session))
        say(("key", "현재 잠금:"))
        for i, ln in enumerate(lines):
            if i < len(picks):
                value = ("value", "없음" if picks[i] == NO_LOCK else names[picks[i]])
            elif ln == line:
                value = ("pending", "(선택 중)")
            else:
                value = ("dim", "—")
            say(("key", f"  • {ln}번 줄: "), value)
        items = [("없음", NO_LOCK)] + [
            (names[t], t)
            for t in range(len(problem.targets))
            if t not in picks
            and st.placeable(problem.chart, problem.masks, line, problem.targets[t])
        ]
        picked = choose(f"{line}번 줄 잠금", items)
        if picked == BACK:
            if not picks:
                return BACK
            picks.pop()
            continue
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
        outcome = choose("나온 결과", items)
        if outcome == BACK or outcome is None:
            return outcome
        items = [
            (
                (
                    f"{'★ ' if c.best else '  '}{describe(c.lock, names)}"
                    f" · {cost(session.spread.mean[c.lock])}"
                ),
                c.lock,
            )
            for c in outcome.choices
        ]
        lock = choose("잠글 옵션", items)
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
            f"{outcome_label(s, o.shown, names)} → {describe(best[o.shown], names)}"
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
            parts += [describe(frozenset([h]), names) for h in skip]
    if parts:
        out.append("넘김: " + ", ".join(parts))
    for h in hits:
        if h not in passed:
            cases = where(h, lambda o, h=h: h in o.shown)
            if cases:
                out.append(
                    f"{describe(frozenset([h]), names)} → 이때만 넘김: "
                    + "; ".join(cases)
                )
    for lock in sorted(s):
        cases = where(lock, lambda o: True)
        if len(cases) == len(outs):
            out.append(f"{describe(frozenset([lock]), names)} 잠금은 항상 해제")
        elif cases:
            out.append(
                f"{describe(frozenset([lock]), names)} 잠금 해제: " + "; ".join(cases)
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
            f"| {describe(s, names)} | {cost(sp.mean[s])} | {resets(session, s)} "
            f"| {'<br>'.join(exceptions(session, s)) or '—'} |"
        )
    lines += ["", "## 상태별 전체 선택지"]
    for s in live_states(session):
        lines += [
            "",
            f"### {describe(s, names)}",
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
                lock = describe(c.lock, names)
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
    s = ask_state(session)
    while True:
        if s == BACK:
            session = setup(session)
            s = ask_state(session)
            continue
        report(session, s)
        action = choose(
            "다음",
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
                say(("best", "\n축하해요! 🎉"))
                s = ask_state(session)
            elif nxt != BACK:
                s = nxt
        elif action == "state":
            s = ask_state(session)
        elif action == "setup":
            session = setup(session)
            s = ask_state(session)
        elif action == "save":
            path = save_markdown(session)
            say(("best", f"\n저장했어요: {path.relative_to(m.ROOT)}"))
            q.press_any_key_to_continue(
                "아무 키나 누르면 돌아가요", style=STYLE
            ).unsafe_ask()
        else:
            return


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print()
