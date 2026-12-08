// 추가옵션: the goal form on the left, the result on the right. Every word and number of the
// result comes from wasm (crates/maple-wasm/src/chuop_page.rs).

import { chuop_fields, chuop_report } from "../wasm/maple_wasm.js";
import { type Answers, answerLines, drawForm, el, pairs, panel, settle, textTable } from "../ui.ts";

export function chuopPage(host: HTMLElement): void {
  const form = el("div", "form");
  const result = el("div", "result");
  host.append(el("div", "calculator", [panel("", [form]), result]));

  const answers: Answers = {};
  // The questions depend on the answers (the item decides which weights exist), and the
  // answers sent are those of the questions currently shown.
  const fields = () => chuop_fields(Object.entries(answers).map(([key, value]) => `${key}=${value}`).join("\n"));

  const draw = () => {
    let current = fields();
    while (settle(current, answers)) current = fields();
    drawForm(form, current, answers, (key, value) => {
      answers[key] = value;
      draw();
    });

    try {
      const report = chuop_report(answerLines(current, answers));
      const nearby = report.nearby;
      result.replaceChildren(
        panel("", [pairs(report.header)]),
        textTable(report.sources, 1),
        ...(nearby ? [textTable(nearby, 0)] : []),
      );
      if (nearby) result.lastElementChild!.append(el("p", "note", [report.nearby_note]));
      report.free();
    } catch (error) {
      result.replaceChildren(el("p", "error", [String(error)]));
    }
  };

  draw();
}
