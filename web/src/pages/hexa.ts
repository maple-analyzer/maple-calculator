// 헥사스탯: the goal and prices on the left, the three strategies side by side on the right:
// their costs, the chance against the fragments held, the optimal plan, and finishing a round.
// Every word and number of the result comes from wasm (crates/maple-wasm/src/hexa_page.rs).
//
// A case solves in well under a millisecond, but as on the star force page nothing is worked
// out until the button under the form is pressed; a result whose answers have changed since
// is dimmed, with a note.

import { type HexaReport, hexa_fields, hexa_report, hexa_words } from "../wasm/maple_wasm.js";
import {
  type Answers,
  allAnswerLines,
  answerLines,
  ask,
  calculateButton,
  calculator,
  el,
  figure,
  headerRows,
  keepFocus,
  note,
  pairs,
  panel,
  plainCells,
  type Question,
  showResult,
  takeWaiting,
  textTable,
} from "../ui.ts";

type Cell = { text: string; role: string };
/** The role of a cell whose goal is already met (`step_role` in hexa_page.rs). */
const DONE = "done-action";

/** The optimal strategy, laid out as the 주문의 흔적 page's policy table but read only: a
 * cell per number of attempts and main level, coloured by what to do there. */
function planPanel(report: HexaReport): HTMLElement {
  const source = report.plan;
  const { title, headers, cells } = source; // each read copies out of wasm
  source.free();
  const plain = plainCells(cells);
  const width = headers.length;
  const head = el("tr", "", headers.map((text) => el("th", "label", [text])));
  const lines = Array.from({ length: plain.length / width }, (_, row) => plain.slice(row * width, (row + 1) * width));
  const step = ({ text, role }: Cell) => (text ? [el("span", `step ${role}`, [text])] : []);
  // the last columns that are 완료 in every row become one cell, as the goal is met there whatever happens
  const isDone = (cell: Cell) => cell.role === DONE;
  let done = 0;
  while (done < width - 1 && lines.every((line) => isDone(line[width - 1 - done]))) done += 1;
  const rows = lines.map(([label, ...steps], row) => {
    const tds = steps.slice(0, steps.length - done).map((cell) => el("td", "", step(cell)));
    if (row === 0 && done > 0) {
      const merged = el("td", "done-block", step(steps[steps.length - 1]));
      merged.colSpan = done;
      merged.rowSpan = lines.length;
      tds.push(merged);
    }
    return el("tr", "", [el("th", "", [label.text]), ...tds]);
  });
  const marks = plainCells(report.plan_marks);
  const meanings = report.plan_meanings;
  const legend = el(
    "dl",
    "legend",
    marks.flatMap((mark, index) => [el("dt", mark.role, [mark.text]), el("dd", "", [meanings[index]])]),
  );
  const table = el("table", "policy plan", [el("thead", "", [head]), el("tbody", "", rows)]);
  table.style.setProperty("--levels", String(width - 1));
  return panel(title, [el("div", "scroll", [table]), legend, note(report.plan_note)]);
}

/** The chance against the fragments held, right under the costs it pictures; none for a goal
 * met from the start. */
function chancePanel(report: HexaReport): HTMLElement[] {
  const svg = report.chart;
  if (!svg) return [];
  const frame = figure(report.chart_title, svg);
  frame.append(note(report.chart_note));
  return [frame];
}

function layOut(host: HTMLElement, report: HexaReport): void {
  host.replaceChildren(
    panel("", [pairs(headerRows(report.header))]),
    textTable(report.costs, 1, [report.cost_note, ...report.kind_notes]),
    ...chancePanel(report),
    planPanel(report),
    textTable(report.finish, 1, [report.finish_note]),
  );
}

export function hexaPage(host: HTMLElement, answers: Answers): void {
  const { form, result } = calculator(host);
  const words = hexa_words();
  const { calculate: label, waiting, stale } = words;
  words.free();

  let asked: Question[] = [];
  let shownKey: string | undefined; // the answers of the result shown, if any

  const markStale = (): void => setStale(shownKey !== undefined && answerLines(asked, answers) !== shownKey);

  const calculate = (): void => {
    takeWaiting(); // a typed answer whose box this press took focus from
    const key = answerLines(asked, answers);
    showResult(result, (hold) => layOut(result, hold(hexa_report(key))));
    shownKey = key;
    markStale();
  };
  const setStale = calculateButton(form, result, { calculate: label, waiting, stale }, calculate);

  const draw = (): void =>
    keepFocus(host, () => {
      asked = ask(form, () => hexa_fields(allAnswerLines(answers)), answers, draw);
      markStale();
    });

  draw();
}
