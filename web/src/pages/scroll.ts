// 주문서 (주흔작 and 놀긍작): the item form on the left, the result on the right. Every word and
// number of the result comes from wasm (crates/maple-wasm/src/scroll_page.rs).
//
// A 놀긍작 item can take a while to solve, so, as on the star force page, an item is solved
// only when the button under the form is pressed; a result whose item answers have changed
// since is dimmed, with a note. Where the item stands is read off the item already solved, so
// the state's answers and a click on the policy table show at once.

import { ScrollItem, type ScrollReport, scroll_busy, scroll_fields, scroll_words } from "../wasm/maple_wasm.js";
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
  type Question,
  showResult,
  type Solver,
  solveOnPress,
  table,
} from "../ui.ts";

/** The answers that say where the item stands, not what it is: changing them does not solve
 * the item again. */
const STATE_KEYS = ["succ", "fail", "score"];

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
      const { action, text, marked, label, dim } = cell;
      cell.free();
      if (!action) return el("td");
      const current = succ === atSucc && fail === atFail;
      // Under the text sits the cell as it reads when current, unseen: it gives every cell the
      // width of its widest form, so the columns stay put as the current state moves.
      const widest = el("span", "widest", [marked], { "aria-hidden": "true" });
      const button = el("button", [current ? "" : action, dim ? "dim" : ""].join(" ").trim(), [text, widest], {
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
              ? [row.action, "right", `right ${row.best ? "good" : "bad"}`]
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
      el("dt", row.action, [row.mark]),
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
      ...report.notes.map(note),
    ]),
  );
}

export function scrollPage(host: HTMLElement, answers: Answers): () => void {
  const { form, result } = calculator(host);
  const words = scroll_words();
  const { calculate, waiting, stale } = words;
  words.free();

  let asked: Question[] = [];
  let shownState = ""; // the state answers the result was last laid out at

  /** The answers that make the item (all but the state's), and those of the state. */
  const itemAnswers = (): string =>
    answerLines(
      asked.filter((field) => !STATE_KEYS.includes(field.key)),
      answers,
    );
  const stateAnswers = (): string => STATE_KEYS.map((key) => answers[key] ?? "").join("\n");

  const solver: Solver<ScrollItem> = solveOnPress(
    form,
    result,
    { calculate, waiting, stale, busy: scroll_busy() },
    // only the item's answers dim the result: a new state is shown at once
    () => {
      const item = itemAnswers();
      return { item, shown: item };
    },
    (key) => new ScrollItem(key),
    (item) => {
      shownState = stateAnswers();
      showResult(result, (hold) => {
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
    },
  );

  const draw = (): void =>
    keepFocus(host, () => {
      asked = ask(form, () => scroll_fields(allAnswerLines(answers)), answers, draw);
      // A new state is read off the item shown, without solving again; not while the item's
      // own answers have changed since, for the state may not fit the item shown.
      if (solver.fresh() && stateAnswers() !== shownState) solver.report();
      solver.markStale();
    });

  draw();
  return solver.dispose;
}
