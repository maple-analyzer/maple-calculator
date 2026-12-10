// 스타포스: the item form on the left, the result on the right. Every word and number of the
// result comes from wasm (crates/maple-wasm/src/starforce_page.rs).
//
// The result always has the same panels in the same order, whatever is answered: a missing
// budget dims its panel instead of removing it, so nothing below moves. Solving a case can
// take a second, so nothing is worked out until the button under the form is pressed; a
// result whose answers have changed since is dimmed, with a note.

import {
  StarforceItem,
  type StarforceReport,
  starforce_busy,
  starforce_fields,
  starforce_words,
} from "../wasm/maple_wasm.js";
import {
  type Answers,
  allAnswerLines,
  answerLines,
  ask,
  calculateButton,
  calculator,
  el,
  figure,
  keepFocus,
  note,
  pairs,
  panel,
  type Question,
  showResult,
  takeWaiting,
  table,
  textTable,
} from "../ui.ts";

/** The answer read per report, not per solve: a new budget does not solve the case again. */
const BUDGET_KEY = "budget";

/** The result header: the goal with its star counts in the star colour, and the events one
 * to a line, with room kept for all of them, so the panels below do not move as events are
 * switched on and off. */
function header(report: StarforceReport): HTMLElement {
  const goal = report.goal.map((piece) => {
    const { text, role } = piece;
    piece.free();
    return el("span", role, [text]);
  });
  const events = report.events.map((line) => el("div", "", [line]));
  const lines = el("div", "event-lines", events, { style: `--lines: ${report.event_lines}` });
  return panel("", [
    pairs([
      { label: report.goal_label, value: el("span", "", goal) },
      { label: report.events_label, value: lines },
    ]),
  ]);
}

function layOut(host: HTMLElement, report: StarforceReport): void {
  const summary = table(
    [],
    report.summary.map((row) => {
      const { label, value, emphasis } = row;
      row.free();
      return {
        className: emphasis ? "emphasis" : "",
        cells: [
          { text: label, className: emphasis ? "" : "label" },
          { text: value, className: "right" },
        ],
      };
    }),
  );
  const summaryNote = report.summary_note;
  const dim = report.success_dim;
  const success = el("div", `chance${dim ? " dim" : ""}`, [
    el("div", "chance-value", [report.success_value]),
    el("div", "chance-detail", [report.success_detail || " "]),
  ]);
  const chance = panel(report.success_title, [success]);
  chance.classList.add("chance-panel");
  host.replaceChildren(
    header(report),
    el("div", "pair-panels", [
      // the note line is always there, so a fixed cost does not move what is below
      panel(report.summary_title, [summary, note(summaryNote || "\u00a0")]),
      chance,
    ]),
    textTable(report.quantiles, 1, [report.range_note]),
    textTable(report.choices, 1, [report.choices_note]),
    // last, as on the other calculators' pages
    figure(report.chart_title, report.chart),
  );
}

export function starforcePage(host: HTMLElement, answers: Answers): () => void {
  const { form, result } = calculator(host);
  const words = starforce_words();
  const { calculate: label, waiting, stale } = words;
  words.free();

  let asked: Question[] = [];
  let item: StarforceItem | undefined;
  let itemKey = "";
  let shownKey: string | undefined; // the answers of the result shown, if any
  let pending = 0; // the timer of a solve waiting for the page to show that it is busy

  /** The answers that make the case (all but the budget), and all of them. */
  const keys = () => ({
    item: answerLines(
      asked.filter((field) => field.key !== BUDGET_KEY),
      answers,
    ),
    all: answerLines(asked, answers),
  });

  /** Dim the result, with a note over it, while the answers differ from its own. */
  const markStale = (): void =>
    setStale(shownKey !== undefined && keys().all !== shownKey && !result.classList.contains("busy"));

  const report = (all: string): void => {
    showResult(result, (hold) => layOut(result, hold(item!.report(answers[BUDGET_KEY] ?? ""))));
    result.classList.remove("busy");
    shownKey = all;
    markStale();
  };

  const calculate = (): void => {
    takeWaiting(); // a typed answer whose box this press took focus from
    const { item: key, all } = keys();
    clearTimeout(pending);
    if (item && key === itemKey) {
      report(all); // the same case: only the budget's answer is read again
      return;
    }
    // A large case takes a moment: say so first, then solve once the page has shown it.
    result.classList.remove("stale");
    result.querySelector(".stale-note")?.remove();
    result.classList.add("busy");
    if (!result.querySelector(".busy-note")) result.prepend(el("p", "busy-note", [starforce_busy()]));
    pending = window.setTimeout(() => {
      item?.free();
      item = undefined; // a failed solve must not leave the freed one in use
      showResult(result, () => {
        item = new StarforceItem(key);
        itemKey = key;
      });
      if (item) report(all);
      else {
        result.classList.remove("busy");
        shownKey = all;
      }
    }, 30);
  };

  // the result is worked out only when the button under the form is pressed
  const setStale = calculateButton(form, result, { calculate: label, waiting, stale }, calculate);

  const draw = (): void =>
    keepFocus(host, () => {
      asked = ask(form, () => starforce_fields(allAnswerLines(answers)), answers, draw);
      markStale();
    });

  draw();
  return () => {
    clearTimeout(pending);
    item?.free();
    item = undefined;
  };
}
