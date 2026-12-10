// 스타포스: the item form on the left, the result on the right. Every word and number of the
// result comes from wasm (crates/maple-wasm/src/starforce_page.rs).
//
// The result always has the same panels in the same order, whatever is answered: a missing
// budget dims its panel instead of removing it, so nothing below moves.

import { StarforceItem, type StarforceReport, starforce_busy, starforce_fields } from "../wasm/maple_wasm.js";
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
  showResult,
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
  let item: StarforceItem | undefined;
  let itemKey = "";
  let pending = 0; // the timer of work waiting for the page to show that it is busy

  /** Say the page is busy, then do `work` once the page has shown it. */
  const later = (work: () => void): void => {
    clearTimeout(pending);
    result.classList.add("busy");
    if (!result.querySelector(".busy-note")) result.prepend(el("p", "busy-note", [starforce_busy()]));
    pending = window.setTimeout(work, 30);
  };

  const report = (): void => {
    const budget = answers[BUDGET_KEY] ?? "";
    const show = () =>
      showResult(result, (hold) => {
        result.classList.remove("busy");
        layOut(result, hold(item!.report(budget)));
      });
    // a budget past the first curve takes as long as a solve the first time
    if (item!.slow(budget)) later(show);
    else show();
  };

  const draw = (): void =>
    keepFocus(host, () => {
      const asked = ask(form, () => starforce_fields(allAnswerLines(answers)), answers, draw);
      const key = answerLines(
        asked.filter((field) => field.key !== BUDGET_KEY),
        answers,
      );
      if (item && key === itemKey) {
        // back to the case already solved: a solve still waiting is for answers since undone
        clearTimeout(pending);
        result.querySelector(".busy-note")?.remove();
        report();
        return;
      }
      // A large case takes a moment: say so first, then solve once the page has shown it.
      later(() => {
        item?.free();
        item = undefined; // a failed solve must not leave the freed one in use
        showResult(result, () => {
          item = new StarforceItem(key);
          itemKey = key;
        });
        if (item) report();
        else result.classList.remove("busy");
      });
    });

  draw();
  return () => {
    clearTimeout(pending);
    item?.free();
    item = undefined;
  };
}
