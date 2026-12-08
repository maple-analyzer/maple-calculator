// 어빌리티: the goal form on the left; on the right the current locks, what is left to pay,
// what to do when a target shows, and the lock choices for an outcome typed in. Every word and
// number comes from wasm (crates/maple-wasm/src/ability_page.rs).

import { AbilityGuide, ability_fields, type AbilityTarget } from "../wasm/maple_wasm.js";
import { type Answers, answerLines, drawForm, el, keepFocus, pairs, panel, settle } from "../ui.ts";

/** Locks or shown targets by line: line -> target position. */
type Board = Map<number, number>;

/** The text the wasm side reads a board from: `line:target` pairs joined by commas. */
const boardText = (board: Board) =>
  [...board]
    .sort(([a], [b]) => a - b)
    .map(([line, target]) => `${line}:${target}`)
    .join(",");

const boardOf = (text: string): Board =>
  new Map(text.split(",").filter(Boolean).map((pair) => pair.split(":").map(Number) as [number, number]));

export function abilityPage(host: HTMLElement): void {
  const form = el("div", "form");
  const result = el("div", "result");
  host.append(el("div", "calculator", [panel("", [form]), result]));

  const answers: Answers = {};
  let guide: AbilityGuide | undefined;
  let goalKey = "";
  let locks: Board = new Map();
  /** What showed on the free lines this reset, as typed in so far. */
  let shown: Board = new Map();
  /** Said once above the locks, after a board was completed. */
  let message = "";

  // These are kept across redraws, and `drawBoard` gives a control in them its focus back
  // after they are put into the new result.
  const locksForm = el("div", "form");
  const shownForm = el("div", "form");

  const fields = () => ability_fields(Object.entries(answers).map(([key, value]) => `${key}=${value}`).join("\n"));

  const drawGoal = () => {
    let current = fields();
    while (settle(current, answers)) current = fields();
    drawForm(form, current, answers, (key, value) => {
      answers[key] = value;
      drawGoal();
    });

    const key = answerLines(current, answers);
    if (key !== goalKey) {
      guide?.free();
      guide = undefined;
      goalKey = key;
      locks = new Map();
      shown = new Map();
      message = "";
      try {
        guide = new AbilityGuide(key);
      } catch (error) {
        result.replaceChildren(el("p", "error", [String(error)]));
        return;
      }
    }
    drawBoard();
  };

  /** Move to a lock state the page was handed, forgetting what was typed for this reset. */
  const moveTo = (state: string, said = "") => {
    locks = boardOf(state);
    shown = new Map();
    message = said;
    drawBoard();
  };

  const targetCell = (targets: AbilityTarget[], target: number) =>
    el("td", `${targets[target].grade} wrap`, [targets[target].name]);

  const drawBoard = () => {
    if (!guide) return;
    const session = guide;
    // What wasm hands over for this drawing is given back once it is drawn, also if that fails.
    const held: { free(): void }[] = [];
    const hold = <T extends { free(): void }>(value: T): T => {
      held.push(value);
      return value;
    };
    try {
      keepFocus(() => drawSession(session, hold));
    } catch (error) {
      result.replaceChildren(el("p", "error", [String(error)]));
    } finally {
      for (const value of held) value.free();
    }
  };

  const drawSession = (session: AbilityGuide, hold: <T extends { free(): void }>(value: T) => T) => {
    const targets = session.targets();
    const lines = [...session.lines()];
    const state = boardText(locks);

    const goal = el("dl", "pairs", [
      ...targets.flatMap((target, index) => [
        el("dt", "", [index === 0 ? session.targets_label() : ""]),
        el("dd", target.grade, [`${target.name} · ${target.grade_text}`]),
      ]),
      ...session.info().flatMap((row) => [el("dt", "", [row.label]), el("dd", "", [row.value])]),
    ]);

    // One answer per line; a board is read back from the answers of its form.
    const lineAnswers = (prefix: string, board: Board): Answers =>
      Object.fromEntries(lines.map((line) => [`${prefix}${line}`, String(board.get(line) ?? "")]));
    const readBoard = (prefix: string, from: Answers, key: string, value: string): Board => {
      const board: Board = new Map();
      for (const line of lines) {
        const text = `${prefix}${line}` === key ? value : from[`${prefix}${line}`];
        if (text !== "") board.set(line, Number(text));
      }
      return board;
    };

    const lockAnswers = lineAnswers("lock", locks);
    drawForm(
      locksForm,
      lines.map((line) => session.lock_field(state, line)),
      lockAnswers,
      (key, value) => {
        locks = readBoard("lock", lockAnswers, key, value);
        shown = new Map();
        message = "";
        drawBoard();
      },
    );

    const board = hold(session.board(state));
    const said = message ? [el("p", "done", [message])] : [];
    if (board.complete) {
      result.replaceChildren(
        panel(session.goal_title(), [goal]),
        panel(session.locks_title(), [el("div", "stack", [...said, locksForm, el("p", "done", [board.complete])])]),
      );
      return;
    }
    const complete = () => moveTo("", session.completed());

    const summary = pairs(board.summary);
    summary.querySelectorAll("dd").forEach((value, index) => {
      // The remaining cost rows come first, one per currency; they are what to look at.
      value.className = index < board.summary.length - 2 ? "emphasis" : "plain";
    });
    const release = board.release;
    const notice = release
      ? [
          el("div", "notice", [
            el("p", "strong", [release.lines[0]]),
            el("p", "strong", [release.lines[1]]),
            el("p", "", [release.lines[2]]),
            actionButton(release.button, "action primary", () => moveTo(release.state)),
          ]),
        ]
      : [];

    const hitRows = board.hits.map((hit) => {
      const apply = () => (hit.kind === "complete" ? complete() : moveTo(hit.state));
      return el("tr", "", [
        el("td", "label", [hit.line]),
        targetCell(targets, hit.target),
        el("td", "right", [hit.chance]),
        el("td", "", [actionButton(hit.advice, `action ${hit.kind}`, apply)]),
        el("td", "right", [hit.cost]),
      ]);
    });
    const hitHead = board.hit_headers.map((text, column) => el("th", column === 2 || column === 4 ? "right" : "", [text]));
    const hits = el("div", "scroll", [
      el("table", "", [el("thead", "", [el("tr", "", hitHead)]), el("tbody", "", hitRows)]),
    ]);

    // What showed this reset: locked lines keep their lock, free lines are asked.
    const free = lines.filter((line) => !locks.has(line));
    const shownText = boardText(new Map([...locks, ...shown]));
    const shownAnswers = lineAnswers("shown", shown);
    drawForm(
      shownForm,
      free.map((line) => session.shown_field(state, shownText, line)),
      shownAnswers,
      (key, value) => {
        shown = readBoard("shown", shownAnswers, key, value);
        drawBoard();
      },
    );
    const outcome = hold(session.outcome(state, shownText));
    const emptyLine = session.empty_line();
    const choices =
      outcome.kind === "choose"
        ? [
            el("h2", "", [outcome.question]),
            el(
              "div",
              "choices",
              outcome.choices.map((choice) => {
                const rows = lines.flatMap((line, index) => {
                  const target = choice.targets[index];
                  return [
                    el("span", "", [String(line)]),
                    target < 0 ? el("span", "dim", [emptyLine]) : el("span", targets[target].grade, [targets[target].name]),
                  ];
                });
                const card = el("button", choice.badge ? "choice best" : "choice", [
                  el("span", "badge", [choice.badge]),
                  el("span", "lines", rows),
                  el("span", "costs", [
                    el("span", "", [choice.cost_label]),
                    el("span", "", [choice.cost]),
                    el("span", "", [choice.resets_label]),
                    el("span", "", [choice.resets]),
                  ]),
                ], { type: "button" });
                card.addEventListener("click", () => moveTo(choice.state));
                return card;
              }),
            ),
          ]
        : outcome.kind === "complete"
          ? [actionButton(outcome.message, "action primary", complete)]
          : [];

    result.replaceChildren(
      panel(session.goal_title(), [goal]),
      panel(session.locks_title(), [el("div", "stack", [...said, locksForm, summary, ...notice])]),
      panel(board.hits_title, [hits, ...(board.note ? [el("p", "note", [board.note])] : [])]),
      panel(session.outcome_title(), [el("div", "stack", [shownForm, ...choices])]),
    );
  };

  drawGoal();
}

function actionButton(text: string, className: string, act: () => void): HTMLElement {
  const button = el("button", className, [text], { type: "button" });
  button.addEventListener("click", act);
  return button;
}
