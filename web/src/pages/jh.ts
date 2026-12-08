// 주문의 흔적: the item form on the left, the result on the right. Every word and number of
// the result comes from wasm (crates/maple-wasm/src/jh_page.rs).

import { JhItem, jh_fields, type JhReport } from "../wasm/maple_wasm.js";
import { type Answers, drawForm, el, pairs, panel, settle, table } from "../ui.ts";

/** The answers that describe the item; while they stay the same the item is not solved again. */
const ITEM_KEYS = [
  "part",
  "level",
  "kind",
  "fever",
  "half",
  "ark",
  "dexterity",
  "guild",
  "free_whites",
  "free_innocents",
];

/** The class an action is coloured by; "done" is also a page-wide class, hence the suffix. */
const actionClass = (action: string) => (action === "done" ? "done-action" : action);

function policyTable(report: JhReport, pick: (succ: number, fail: number) => void): HTMLElement {
  const size = report.policy_size;
  const policy = report.policy; // each read copies the list out of wasm
  const head = el("tr", "", [
    el("th", "label", [report.policy_corner]),
    ...Array.from({ length: size }, (_, succ) => el("th", "label", [String(succ)])),
  ]);
  const rows = Array.from({ length: size }, (_, fail) => {
    const cells = Array.from({ length: size }, (_, succ) => {
      const cell = policy[fail * size + succ];
      if (!cell.action) return el("td");
      const current = succ === report.succ && fail === report.fail;
      const text = current ? `${report.current_mark}${cell.text}` : cell.text;
      const button = el("button", current ? "" : actionClass(cell.action), [text], {
        type: "button",
        "aria-current": String(current),
        "aria-label": cell.label,
      });
      button.addEventListener("click", () => pick(succ, fail));
      return el("td", "", [button]);
    });
    return el("tr", "", [el("th", "", [String(fail)]), ...cells]);
  });
  return el("div", "scroll", [el("table", "policy", [el("thead", "", [head]), el("tbody", "", rows)])]);
}

function drawResult(host: HTMLElement, report: JhReport, pick: (succ: number, fail: number) => void): void {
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
  const options = report.complete
    ? [el("p", "done", [report.complete])]
    : [
        table(
          report.option_headers.map((text, index) => ({ text, className: index > 0 ? "right" : "" })),
          report.options.map((row) => ({
            cells: [
              { text: row.label, className: actionClass(row.action) },
              { text: row.total, className: "right" },
              { text: row.versus, className: `right ${row.best ? "good" : "bad"}` },
            ],
          })),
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
    panel("", [pairs(report.header)]),
    panel(report.summary_title, [summary]),
    panel(report.complete ? "" : report.options_title, options),
    panel(report.policy_title, [
      policyTable(report, pick),
      legend,
      ...(report.note ? [el("p", "note", [report.note])] : []),
    ]),
  );
}

export function jhPage(host: HTMLElement): void {
  const form = el("div", "form");
  const result = el("div", "result");
  host.append(el("div", "calculator", [panel("", [form]), result]));

  const answers: Answers = {};
  let item: JhItem | undefined;
  let itemKey = "";

  const fields = () => jh_fields(answers.part ?? "", Number(answers.succ ?? 0));

  const draw = () => {
    // A changed answer can change a later list (part -> levels, succ -> failures), so settle
    // until nothing moves.
    let current = fields();
    while (settle(current, answers)) current = fields();
    drawForm(form, current, answers, (key, value) => {
      answers[key] = value;
      draw();
    });

    try {
      const key = ITEM_KEYS.map((name) => answers[name]).join("|");
      if (!item || key !== itemKey) {
        item?.free();
        item = undefined; // a failed solve must not leave the freed one in use
        item = new JhItem(
          answers.part,
          Number(answers.level),
          answers.kind,
          answers.fever === "true",
          answers.half === "true",
          answers.ark === "true",
          Number(answers.dexterity),
          Number(answers.guild),
          Number(answers.free_whites),
          Number(answers.free_innocents),
        );
        itemKey = key;
      }
      const report = item.report(Number(answers.succ), Number(answers.fail));
      // The table is drawn anew, so a cell that was pressed hands its focus to the current one.
      const inTable = result.querySelector(".policy")?.contains(document.activeElement);
      try {
        drawResult(result, report, (succ, fail) => {
          answers.succ = String(succ);
          answers.fail = String(fail);
          draw();
        });
      } finally {
        report.free();
      }
      if (inTable) result.querySelector<HTMLElement>(`.policy [aria-current="true"]`)?.focus({ preventScroll: true });
    } catch (error) {
      result.replaceChildren(el("p", "error", [String(error)]));
    }
  };

  draw();
}
