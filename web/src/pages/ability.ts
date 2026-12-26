// 어빌리티: the goal form on the left; on the right the current locks, what is left to pay,
// what to do when a target shows, and the lock choices for an outcome typed in. Every word and
// number comes from wasm (crates/maple-wasm/src/ability_page.rs).

import { AbilityGuide, ability_fields } from "../wasm/maple_wasm.js";
import {
  type Answers,
  type Hold,
  allAnswerLines,
  answerLines,
  ask,
  calculator,
  drawForm,
  el,
  headerRows,
  keepFocus,
  note,
  pairs,
  panel,
  questions,
  showResult,
} from "../ui.ts";

/** One target of the goal, as the page keeps it. */
type Target = { name: string; grade: string; cells: string[] };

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

/** Where the boards are kept among the page's answers; they are not questions of the form. */
const LOCKS = "locks";
const SHOWN = "shown";

export function abilityPage(host: HTMLElement, answers: Answers): () => void {
  const { form, result } = calculator(host);
  let guide: AbilityGuide | undefined;
  let goalKey = "";
  // Kept from the last visit; they belong to the goal the kept answers describe.
  let locks: Board = boardOf(answers[LOCKS] ?? "");
  /** What showed on the free lines this reset, as typed in so far. */
  let shown: Board = boardOf(answers[SHOWN] ?? "");
  /** Said once above the locks, after a board was completed. */
  let message = "";

  // These are kept across redraws; `keepFocus` gives a control in them its focus back after
  // they are put into the new result.
  const locksForm = el("div", "form");
  const shownForm = el("div", "form");

  const drawGoal = (): void =>
    keepFocus(host, () => {
      const asked = ask(form, () => ability_fields(allAnswerLines(answers)), answers, drawGoal);
      const key = answerLines(asked, answers);
      if (key !== goalKey) {
        guide?.free();
        guide = undefined;
        if (goalKey) {
          // Another goal; on the first draw the boards are those kept from the last visit.
          locks = new Map();
          shown = new Map();
        }
        goalKey = key;
        message = "";
        try {
          guide = new AbilityGuide(key);
        } catch (error) {
          result.replaceChildren(el("p", "error", [String(error)]));
          return;
        }
      }
      drawBoard();
    });

  /** Move to a lock state the page was handed, forgetting what was typed for this reset. */
  const moveTo = (state: string, said = "") => {
    locks = boardOf(state);
    shown = new Map();
    message = said;
    drawBoard();
  };

  const targetCell = (targets: Target[], target: number, grade: string) =>
    el("td", `${grade} wrap`, [targets[target].name]);

  const drawBoard = (): void => {
    answers[LOCKS] = boardText(locks);
    answers[SHOWN] = boardText(shown);
    const session = guide;
    if (session) keepFocus(host, () => showResult(result, (hold) => drawSession(session, hold)));
  };

  const drawSession = (session: AbilityGuide, hold: Hold) => {
    // Copied out once: each read of a wasm field copies it again.
    const targets: Target[] = session.targets().map((target) => {
      const { name, grade, cells } = target;
      target.free();
      return { name, grade, cells };
    });
    const lines = [...session.lines()];
    const state = boardText(locks);

    const targetsLabel = session.targets_label();
    // The targets are one grid, so their names, grades and values line up in columns.
    const cells = targets.flatMap((target) => target.cells.map((text) => el("span", target.grade, [text])));
    const goal = pairs([
      { label: targetsLabel, value: el("div", "target-cells", cells) },
      ...headerRows(session.info()),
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
      questions(lines.map((line) => session.lock_field(state, line))),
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
    const alreadyComplete = board.complete;
    if (alreadyComplete) {
      result.replaceChildren(
        panel(session.goal_title(), [goal]),
        panel(session.locks_title(), [el("div", "stack", [...said, locksForm, el("p", "done", [alreadyComplete])])]),
      );
      return;
    }
    const complete = () => moveTo("", session.completed());

    const summary = pairs(
      board.summary.map((row) => ({
        label: row.label,
        value: row.value,
        className: row.emphasis ? "emphasis" : "plain",
      })),
    );
    const release = board.release;
    const notice = release
      ? [
          el("div", "notice", [
            ...release.lines.map((line, index) => el("p", index < 2 ? "strong" : "", [line])),
            actionButton(release.button, "action primary", () => moveTo(release.state)),
          ]),
        ]
      : [];

    const hitRows = board.hits.map((hit) => {
      const apply = () => (hit.kind === "complete" ? complete() : moveTo(hit.state));
      return el("tr", "", [
        el("td", "label", [hit.line]),
        targetCell(targets, hit.target, hit.grade),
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
      questions(free.map((line) => session.shown_field(state, shownText, line))),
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
                const kept = choice.targets; // each read copies the list out of wasm
                const grades = choice.grades;
                const rows = lines.flatMap((line, index) => {
                  const target = kept[index];
                  return [
                    el("span", "", [String(line)]),
                    target < 0 ? el("span", "dim", [emptyLine]) : el("span", grades[index], [targets[target].name]),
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
      panel(board.hits_title, [hits, ...(board.note ? [note(board.note)] : [])]),
      panel(session.outcome_title(), [el("div", "stack", [shownForm, ...choices])]),
    );
  };

  drawGoal();
  return () => {
    guide?.free();
    guide = undefined;
  };
}

function actionButton(text: string, className: string, act: () => void): HTMLElement {
  const button = el("button", className, [text], { type: "button" });
  button.addEventListener("click", act);
  return button;
}
