// 헥사스탯: the goal and prices on the left, the three strategies side by side on the right.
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
  headerRows,
  keepFocus,
  pairs,
  panel,
  type Question,
  showResult,
  takeWaiting,
  textTable,
} from "../ui.ts";

function layOut(host: HTMLElement, report: HexaReport): void {
  host.replaceChildren(
    panel("", [pairs(headerRows(report.header))]),
    textTable(report.costs, 1, [report.cost_note, ...report.kind_notes]),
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
