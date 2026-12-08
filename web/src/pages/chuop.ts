// 추가옵션: the goal form on the left, the result on the right. Every word and number of the
// result comes from wasm (crates/maple-wasm/src/chuop_page.rs).

import { chuop_fields, chuop_report } from "../wasm/maple_wasm.js";
import {
  type Answers,
  allAnswerLines,
  answerLines,
  ask,
  calculator,
  el,
  figure,
  keepFocus,
  pairs,
  panel,
  showResult,
  textTable,
} from "../ui.ts";

export function chuopPage(host: HTMLElement): void {
  const { form, result } = calculator(host);
  const answers: Answers = {};

  const draw = (): void =>
    keepFocus(host, () => {
      // The questions depend on the answers (the item decides which weights exist), and the
      // answers sent are those of the questions currently shown.
      const shown = ask(form, () => chuop_fields(allAnswerLines(answers)), answers, draw);
      showResult(result, (hold) => {
        const report = hold(chuop_report(answerLines(shown, answers)));
        const nearby = report.nearby;
        result.replaceChildren(
          panel("", [pairs(report.header)]),
          textTable(report.sources, 1),
          ...(nearby ? [textTable(nearby, 0)] : []),
        );
        if (nearby) result.lastElementChild!.append(el("p", "note", [report.nearby_note]));
        result.append(...report.charts.map((chart) => figure(hold(chart).title, chart.svg)));
      });
    });

  draw();
}
