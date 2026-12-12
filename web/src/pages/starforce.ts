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
  calculator,
  el,
  figure,
  keepFocus,
  note,
  pairs,
  panel,
  type Question,
  showResult,
  solveOnPress,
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
  const { calculate, waiting, stale } = words;
  words.free();

  let asked: Question[] = [];
  const solver = solveOnPress(
    form,
    result,
    { calculate, waiting, stale, busy: starforce_busy() },
    // the case is every answer but the budget, which is read per report; any answer dims
    () => ({
      item: answerLines(
        asked.filter((field) => field.key !== BUDGET_KEY),
        answers,
      ),
      shown: answerLines(asked, answers),
    }),
    (key) => new StarforceItem(key),
    (item) => showResult(result, (hold) => layOut(result, hold(item.report(answers[BUDGET_KEY] ?? "")))),
  );

  const draw = (): void =>
    keepFocus(host, () => {
      asked = ask(form, () => starforce_fields(allAnswerLines(answers)), answers, draw);
      solver.markStale();
    });

  draw();
  return solver.dispose;
}
