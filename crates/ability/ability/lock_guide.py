"""The numbers behind `tools/guide.py`, and the whole strategy written out as Markdown.

A `Session` is one solved (goal, price mode, targets) problem with the spread of every
state (docs/strategy.md#spread). From it this module lists, per state, every outcome of the
next reset with every lock set the player could keep, cheapest first; and renders the
policy as `guides/*.md`. No terminal code lives here.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from ability import strategy as st
from ability.chart import Chart, table_chart
from ability.config import CURRENCY_NAMES, GUIDES, MESO_VALUE, RESET_TYPE_NAMES
from ability.pricing import price_table
from ability.render import exchange_note, format_spend, lock_text
from ability.selection import labels

NOTHING = "하나도 안 잠금"  # the empty lock set
NO_HIT = "유효 옵션 없음"  # an outcome that shows no new target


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
    def chart(self) -> Chart:
        return self.problem.chart


def make_session(goal: str, event: bool, targets: tuple[int, ...]) -> Session | None:
    """Solve the optimal policy for one choice of targets; `None` if they cannot fit."""
    chart = table_chart(goal)
    prices = price_table(chart, event)
    problem = st.build(
        chart, st.positional(chart.goal_masks(goal), len(targets)), targets
    )
    sol = st.solve(problem, prices, MESO_VALUE)
    if sol is None:
        return None
    value = st.evaluate_everywhere(problem, sol.policy, prices, MESO_VALUE)
    by_index = labels(chart)
    return Session(
        goal,
        event,
        targets,
        problem,
        sol.policy,
        st.spread(problem, sol.policy, prices),
        value,
        [by_index[o] for o in targets],
    )


# --- Outcomes and choices ----------------------------------------------------------------


def rank(session: Session, s: st.State) -> tuple[float, list]:
    """Sort key: cheapest first; exact ties (mirror-image lines) in line order, not noise."""
    return float(f"{session.value[s]:.9e}"), sorted(s)


@dataclass(frozen=True)
class LockChoice:
    lock: st.State
    best: bool  # the optimal policy's pick


@dataclass(frozen=True)
class Outcome:
    shown: st.State
    p: float
    choices: list[LockChoice]  # cheapest first


def outcomes(session: Session, s: st.State) -> list[Outcome]:
    """Non-complete outcomes of one reset from `s`, likeliest first."""
    problem = session.problem
    out = []
    for shown, p in sorted(problem.shown[s], key=lambda x: -x[1]):
        if problem.terminal(shown):
            continue
        ranked = sorted(problem.options(shown), key=lambda o: rank(session, o))
        best = session.policy[s][shown]
        out.append(Outcome(shown, p, [LockChoice(o, o == best) for o in ranked]))
    return out


def completion(session: Session, s: st.State) -> float:
    """P(the next reset from `s` completes the board)."""
    problem = session.problem
    return sum(p for sh, p in problem.shown[s] if problem.terminal(sh))


def live_states(session: Session) -> list[st.State]:
    problem = session.problem
    return sorted(
        (s for s in problem.states if not problem.terminal(s)),
        key=lambda s: (len(s), *rank(session, s)),
    )


# --- Text --------------------------------------------------------------------------------


def money(spend: dict[str, float], sign: str = "") -> str:
    """The currencies of a `Spread` row, without its reset count."""
    return format_spend({c: v for c, v in spend.items() if c != st.RESETS}, sign=sign)


def reset_columns(session: Session, s: st.State) -> tuple[str, str]:
    """Remaining resets from `s`: mean and standard deviation."""
    mean, std = session.spread.mean[s][st.RESETS], session.spread.std[s][st.RESETS]
    return f"{mean:,.0f}회", f"±{std:,.0f}회"


def resets(session: Session, s: st.State) -> str:
    return " ".join(reset_columns(session, s))


def locks(session: Session, state: st.State) -> str:
    return lock_text(state, session.names, NOTHING)


def outcome_label(session: Session, s: st.State, shown: st.State) -> str:
    new = shown - s
    return f"{locks(session, new)} 뜸" if new else NO_HIT


# --- Markdown ----------------------------------------------------------------------------


def exceptions(session: Session, s: st.State, outs: list[Outcome]) -> list[str]:
    """Where the optimal policy departs from "lock every target that shows", compressed.

    A hit passed on in every outcome that shows it is listed once (a whole line when every
    target on it is passed on); a hit passed on only sometimes, and a lock released, are
    listed with the outcomes where that happens.
    """
    best = {o.shown: next(c.lock for c in o.choices if c.best) for o in outs}

    def where(item: tuple[int, int], present) -> list[str]:
        return [
            f"{outcome_label(session, s, o.shown)} → {locks(session, best[o.shown])}"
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
            parts += [locks(session, frozenset([h])) for h in skip]
    if parts:
        out.append("넘김: " + ", ".join(parts))
    for h in hits:
        if h not in passed:
            cases = where(h, lambda o, h=h: h in o.shown)
            if cases:
                out.append(
                    f"{locks(session, frozenset([h]))} → 이때만 넘김: "
                    + "; ".join(cases)
                )
    for lock in sorted(s):
        cases = where(lock, lambda o: True)
        if len(cases) == len(outs):
            out.append(f"{locks(session, frozenset([lock]))} 잠금은 항상 해제")
        elif cases:
            out.append(
                f"{locks(session, frozenset([lock]))} 잠금 해제: " + "; ".join(cases)
            )
    return out


def markdown(session: Session) -> str:
    sp, names = session.spread, session.names
    states = live_states(session)
    outs = {s: outcomes(session, s) for s in states}
    currencies = "/".join(CURRENCY_NAMES[c] for c in session.chart.cost)
    lines = [
        f"# 잠금 전략 — {session.goal} · {', '.join(names)}",
        "",
        f"- 등급: {session.goal}",
        f"- 재설정 종류: {RESET_TYPE_NAMES[session.chart.reset_type]}",
        f"- 반값 이벤트: {'O' if session.event else 'X'}",
        "- 목표:",
        *(f"  - {n}" for n in names),
        "",
        (
            f"처음부터 최적 전략 기대 비용: **{money(sp.mean[st.EMPTY])}** "
            f"(표준편차 {money(sp.std[st.EMPTY], '±')}, 재설정 {resets(session, st.EMPTY)})"
        ),
        "",
        (
            f"비용은 {currencies}. 선택지는 {exchange_note()}로 환산한 합이 낮은 순. "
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
    for s in states:
        lines.append(
            f"| {locks(session, s)} | {money(sp.mean[s])} | {resets(session, s)} "
            f"| {'<br>'.join(exceptions(session, s, outs[s])) or '—'} |"
        )
    lines += ["", "## 상태별 전체 선택지"]
    for s in states:
        lines += [
            "",
            f"### {locks(session, s)}",
            "",
            (
                f"남은 기대 비용 {money(sp.mean[s])} (표준편차 {money(sp.std[s], '±')}) · "
                f"재설정 {resets(session, s)} · 이번 1회로 완성될 확률 "
                f"{completion(session, s):.4%}"
            ),
            "",
            "| 결과 | 확률 | 선택 | 남은 기대 비용 | 표준편차 | 남은 재설정 |",
            "| --- | ---: | --- | ---: | ---: | ---: |",
        ]
        for o in outs[s]:
            for i, c in enumerate(o.choices):
                label, p = (
                    (outcome_label(session, s, o.shown), f"{o.p:.4%}")
                    if i == 0
                    else ("", "")
                )
                lock = locks(session, c.lock)
                lines.append(
                    f"| {label} | {p} | {'★ ' + lock if c.best else lock} "
                    f"| {money(sp.mean[c.lock])} | {money(sp.std[c.lock], '±')} "
                    f"| {resets(session, c.lock)} |"
                )
    return "\n".join(lines) + "\n"


def save_markdown(session: Session) -> Path:
    keys = [session.chart.keys[o] for o in session.targets]
    name = (
        f"{session.goal.replace('/', '')}-{'반값' if session.event else '정가'}"
        f"-{'+'.join(keys)}.md"
    )
    GUIDES.mkdir(exist_ok=True)
    path = GUIDES / name
    path.write_text(markdown(session), encoding="utf-8")
    return path
