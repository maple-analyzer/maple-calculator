// 주문서 (주흔작 and 놀긍작): the item form on the left, the result on the right. Every word and
// number of the result comes from wasm (crates/maple-wasm/src/scroll_page.rs).

import { ScrollItem, scroll_fields, type ScrollReport } from "../wasm/maple_wasm.js";
import {
  type Answers,
  allAnswerLines,
  answerLines,
  ask,
  calculator,
  el,
  headerRows,
  keepFocus,
  note,
  pairs,
  panel,
  showResult,
  table,
} from "../ui.ts";

/** The answers that say where the item stands, not what it is: changing them does not solve
 * the item again. */
const STATE_KEYS = ["succ", "fail", "score"];

/** The class an action is coloured by; "done" is also a page-wide class, hence the suffix. */
const actionClass = (action: string) => (action === "done" ? "done-action" : action);

function policyTable(report: ScrollReport, pick: (succ: number, fail: number) => void): HTMLElement {
  // Each read copies the value out of wasm, so what the loops need is read once.
  const { policy_size: size, policy, succ: atSucc, fail: atFail } = report;
  const head = el("tr", "", [
    el("th", "label", [report.policy_corner]),
    ...Array.from({ length: size }, (_, succ) => el("th", "label", [String(succ)])),
  ]);
  const rows = Array.from({ length: size }, (_, fail) => {
    const cells = Array.from({ length: size }, (_, succ) => {
      const cell = policy[fail * size + succ];
      const { action, text, marked, label } = cell;
      cell.free();
      if (!action) return el("td");
      const current = succ === atSucc && fail === atFail;
      // Under the text sits the cell as it reads when current, unseen: it gives every cell the
      // width of its widest form, so the columns stay put as the current state moves.
      const widest = el("span", "widest", [marked], { "aria-hidden": "true" });
      const button = el("button", current ? "" : actionClass(action), [text, widest], {
        type: "button",
        "aria-current": String(current),
        "aria-label": label,
      });
      button.addEventListener("click", () => pick(succ, fail));
      return el("td", "", [button]);
    });
    return el("tr", "", [el("th", "", [String(fail)]), ...cells]);
  });
  // By its id `keepFocus` finds the table drawn anew: a pressed cell hands focus to the current one.
  return el("div", "scroll", [el("table", "policy", [el("thead", "", [head]), el("tbody", "", rows)], { id: "policy" })]);
}

function layOut(host: HTMLElement, report: ScrollReport, pick: (succ: number, fail: number) => void): void {
  const summary = table(
    [],
    report.summary.map((row) => ({
      className: row.emphasis ? "emphasis" : "",
      cells: [
        { text: row.label, className: row.emphasis ? "pre" : "label pre" },
        { text: row.value, className: "right pre" },
      ],
    })),
  );
  const complete = report.complete;
  const options = complete
    ? [el("p", "done", [complete])]
    : [
        table(
          report.option_headers.map((text, index) => ({ text, className: index > 0 ? "right" : "" })),
          report.options.map((row) => {
            const [label, total, versus] = row.available
              ? [actionClass(row.action), "right", `right ${row.best ? "good" : "bad"}`]
              : ["dim", "right dim", "right dim"];
            return {
              cells: [
                { text: row.label, className: label },
                { text: row.total, className: total },
                { text: row.versus, className: versus },
              ],
            };
          }),
        ),
      ];
  const legend = el("dl", "legend", [
    ...report.legend.flatMap((row) => [
      el("dt", actionClass(row.action), [row.mark]),
      el("dd", "", [row.meaning]),
    ]),
    el("dt", "emphasis", [report.current_mark]),
    el("dd", "", [report.current_meaning]),
  ]);
  host.replaceChildren(
    panel("", [pairs(headerRows(report.header))]),
    panel(report.summary_title, [summary]),
    panel(complete ? "" : report.options_title, options),
    panel(report.policy_title, [
      policyTable(report, pick),
      legend,
      ...(report.note ? [note(report.note)] : []),
    ]),
  );
}

export function scrollPage(host: HTMLElement, answers: Answers): () => void {
  const { form, result } = calculator(host);
  let item: ScrollItem | undefined;
  let itemKey = "";

  const draw = (): void =>
    keepFocus(host, () => {
      const asked = ask(form, () => scroll_fields(allAnswerLines(answers)), answers, draw);
      showResult(result, (hold) => {
        // The answers that describe the item; while they stay the same it is not solved again.
        const key = answerLines(
          asked.filter((field) => !STATE_KEYS.includes(field.key)),
          answers,
        );
        if (!item || key !== itemKey) {
          item?.free();
          item = undefined; // a failed solve must not leave the freed one in use
          item = new ScrollItem(key);
          itemKey = key;
        }
        const report = hold(item.report(Number(answers.succ), Number(answers.fail), answers.score ?? ""));
        // Read now: the report is given back to wasm before a cell is picked.
        const pickScores = report.pick_scores;
        layOut(result, report, (succ, fail) => {
          answers.succ = String(succ);
          answers.fail = String(fail);
          if (pickScores.length) answers.score = pickScores[succ];
          draw();
        });
      });
    });

  draw();
  return () => {
    item?.free();
    item = undefined;
  };
}
