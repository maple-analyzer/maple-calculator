// 추가옵션: the goal form on the left, the result on the right. Every word and number of the
// result comes from wasm (crates/maple-wasm/src/chuop_page.rs).

import { chuop_fields, chuop_report } from "../wasm/maple_wasm.js";
import {
  type Answers,
  allAnswerLines,
  answerLines,
  ask,
  calculator,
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
      // The questions depend on the answers (the item decides which are asked), and the
      // answers sent are those of the questions asked.
      const shown = ask(form, () => chuop_fields(allAnswerLines(answers)), answers, draw);
      showResult(result, (hold) => {
        const report = hold(chuop_report(answerLines(shown, answers)));
        const header = report.header.map((row) => {
          const { label, value, dim } = hold(row);
          return { label, value, className: dim ? "dim" : undefined };
        });
        result.replaceChildren(panel("", [pairs(header)]), textTable(report.sources, 1, report.sources_notes));
        const nearby = report.nearby;
        if (nearby) result.append(textTable(nearby, 0, report.nearby_notes));
        result.append(...report.charts.map((chart) => figure(hold(chart).title, chart.svg)));
      });
    });

  draw();
}
