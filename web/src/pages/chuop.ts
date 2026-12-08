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
  // A weapon and other equipment are aimed at different targets, so each kind keeps its own;
  // the weights are shared.
  const targets: Record<string, string> = {};
  let kind: string | undefined;

  const draw = (): void =>
    keepFocus(host, () => {
      if (kind !== undefined && answers.kind !== kind) {
        targets[kind] = answers.target;
        if (answers.kind in targets) answers.target = targets[answers.kind];
        else delete answers.target; // the form fills in the default
      }
      // The questions depend on the answers (the item decides which are asked), and the
      // answers sent are those of the questions asked.
      const shown = ask(form, () => chuop_fields(allAnswerLines(answers)), answers, draw);
      kind = answers.kind;
      showResult(result, (hold) => {
        const report = hold(chuop_report(answerLines(shown, answers)));
        const notes = (lines: string[]) => lines.map((line) => el("p", "note", [line]));
        const header = report.header.map((row) => {
          const { label, value, dim } = hold(row);
          return { label, value, className: dim ? "dim" : undefined };
        });
        const sources = textTable(report.sources, 1);
        sources.append(...notes(report.sources_notes));
        result.replaceChildren(panel("", [pairs(header)]), sources);
        const nearby = report.nearby;
        if (nearby) {
          const table = textTable(nearby, 0);
          table.append(...notes(report.nearby_notes));
          result.append(table);
        }
        result.append(...report.charts.map((chart) => figure(hold(chart).title, chart.svg)));
      });
    });

  draw();
}
