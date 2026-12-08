// What every calculator page is built from: elements, the form, and the result pieces.
// The words and numbers come from wasm; this file only lays them out.

import type { Field, Pair, TextTable } from "./wasm/maple_wasm.js";

type Child = Node | string;
type Attributes = Record<string, string>;

/** An element with a class, attributes and children. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className = "",
  children: Child[] = [],
  attributes: Attributes = {},
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children);
  return node;
}

/** A titled box. */
export function panel(title: string, children: Child[]): HTMLElement {
  return el("section", "panel", [...(title ? [el("h2", "", [title])] : []), ...children]);
}

/** (label, value) rows. */
export function pairs(rows: Pair[]): HTMLElement {
  return el(
    "dl",
    "pairs",
    rows.flatMap((row) => [el("dt", "", [row.label]), el("dd", "", [row.value])]),
  );
}

export type Cell = { text: string; className?: string };

/** A table; `headers` may be empty. A row's class marks the whole row. */
export function table(headers: Cell[], rows: { cells: Cell[]; className?: string }[]): HTMLElement {
  const line = (tag: "th" | "td", cells: Cell[], className = "") =>
    el(
      "tr",
      className,
      cells.map((cell) => el(tag, cell.className ?? "", [cell.text])),
    );
  const body = el(
    "tbody",
    "",
    rows.map((row) => line("td", row.cells, row.className)),
  );
  const head = headers.length ? [el("thead", "", [line("th", headers)])] : [];
  return el("div", "scroll", [el("table", "", [...head, body])]);
}

/** A table whose words and cell roles come from wasm, in a titled box. Columns after the
 * first `leftColumns` are right-aligned. */
export function textTable(source: TextTable, leftColumns: number): HTMLElement {
  const width = source.headers.length;
  const side = (column: number) => (column < leftColumns ? "" : "right");
  const cells = source.cells;
  const rows = Array.from({ length: cells.length / width }, (_, row) => ({
    cells: cells.slice(row * width, (row + 1) * width).map((cell, column) => ({
      text: cell.text,
      className: `${cell.role} ${side(column)}`,
    })),
  }));
  const headers = source.headers.map((text, column) => ({ text, className: side(column) }));
  return panel(source.title, [table(headers, rows)]);
}

// --- The form --------------------------------------------------------------------------------

/** Every answer as text, by field key. */
export type Answers = Record<string, string>;

/** A list this short, with labels this short in total, is shown as buttons side by side
 * rather than a drop-down. */
const MAX_SEGMENTS = 3;
const MAX_SEGMENT_TEXT = 24;

const asSegments = (field: Field) =>
  field.choices.length <= MAX_SEGMENTS &&
  field.choices.reduce((length, choice) => length + choice.label.length, 0) <= MAX_SEGMENT_TEXT;

/**
 * Keep each answer that still fits its field; otherwise fall back to the field's default.
 * Returns true when something changed, since a later field may depend on it.
 */
export function settle(fields: Field[], answers: Answers): boolean {
  let changed = false;
  for (const field of fields) {
    const current = answers[field.key];
    let next: string;
    if (field.kind === "pick") {
      const fits = field.choices.some((choice) => choice.value === current);
      next = fits ? current : field.initial || field.choices[0].value;
    } else if (field.kind === "count") {
      const number = Math.trunc(Number(current ?? field.initial));
      next = String(Number.isFinite(number) ? Math.min(Math.max(number, 0), field.max) : field.initial);
    } else {
      next = current === undefined ? field.initial : current.trim();
    }
    if (next !== current) {
      answers[field.key] = next;
      changed = true;
    }
  }
  return changed;
}

/** The answers to the questions shown, as the `key=value` lines the wasm side reads. */
export function answerLines(fields: Field[], answers: Answers): string {
  return fields.map((field) => `${field.key}=${answers[field.key]}`).join("\n");
}

/** Run `draw`, then give focus back to the control that had it if drawing moved that control
 * (moving an element in the page takes its focus away). */
export function keepFocus(draw: () => void): void {
  const active = document.activeElement;
  draw();
  if (active instanceof HTMLElement && active.isConnected && document.activeElement !== active) {
    active.focus({ preventScroll: true });
  }
}

// A typed answer is taken when its box loses focus. When a press on something else caused
// that, drawing at once would replace what is being pressed and the click would be lost, so
// the answer waits until the press is over.
let pressing = false;
const released = () => {
  pressing = false;
};
window.addEventListener("pointerdown", () => (pressing = true), true);
window.addEventListener("pointerup", released, true);
window.addEventListener("pointercancel", released, true);

function afterPress(act: () => void): void {
  if (!pressing) return act();
  const later = () => {
    window.removeEventListener("pointerup", later);
    window.removeEventListener("pointercancel", later);
    setTimeout(act); // after the click that follows the release
  };
  window.addEventListener("pointerup", later);
  window.addEventListener("pointercancel", later);
}

/** One question on the page: its row, and how to show another answer in it. */
type Row = { node: HTMLElement; show: (value: string) => void };
/** A drawn form: its rows by field key, and who to tell about an answer. */
type Form = { rows: Map<string, Row & { shape: string }>; change: (key: string, value: string) => void };
const forms = new WeakMap<HTMLElement, Form>();

/** What a row is built from, apart from the answer; a row is kept while this stays the same. */
const shapeOf = (field: Field) =>
  JSON.stringify([field.kind, field.label, field.unit, field.choices.map((choice) => [choice.label, choice.value])]);

function row(field: Field, set: (value: string) => void): Row {
  const id = `field-${field.key}`;
  const framed = (tag: "span" | "label", control: HTMLElement) =>
    el("div", "field", [el(tag, "field-label", [field.label], tag === "label" ? { for: id } : {}), control]);

  if (field.kind !== "pick") {
    const count = field.kind === "count";
    const input = el("input", "", [], {
      id,
      type: "text",
      inputmode: count ? "numeric" : "decimal",
      autocomplete: "off",
    });
    input.addEventListener("change", () => {
      const typed = input.value; // a drawing before the press is over would put the old answer back
      afterPress(() => set(typed));
    });
    input.addEventListener("focus", () => input.select());
    return {
      node: framed("label", count ? el("div", "with-unit", [input, field.unit]) : input),
      show: (value) => {
        if (input.value !== value) input.value = value; // setting it would drop the selection
      },
    };
  }
  if (asSegments(field)) {
    const buttons = field.choices.map((choice) => {
      const button = el("button", "", [choice.label], { type: "button" });
      button.addEventListener("click", () => set(choice.value));
      return button;
    });
    return {
      node: framed("span", el("div", "segments", buttons, { id, role: "group" })),
      show: (value) =>
        buttons.forEach((button, index) =>
          button.setAttribute("aria-pressed", String(field.choices[index].value === value)),
        ),
    };
  }
  const select = el(
    "select",
    "",
    field.choices.map((choice) => el("option", "", [choice.label], { value: choice.value })),
    { id },
  );
  select.addEventListener("change", () => set(select.value));
  return { node: framed("label", select), show: (value) => (select.value = value) };
}

/**
 * Draw `fields` into `host` with `answers` filled in. `change` is called with the key and new
 * value when the player answers; the caller settles the answers and draws again. A question
 * that is still asked keeps its control, so focus and a click in progress stay where they are.
 */
export function drawForm(
  host: HTMLElement,
  fields: Field[],
  answers: Answers,
  change: (key: string, value: string) => void,
): void {
  const form = forms.get(host) ?? { rows: new Map(), change };
  forms.set(host, form);
  form.change = change;

  const focusedId = host.contains(document.activeElement) ? document.activeElement?.closest("[id]")?.id : undefined;
  const rows: Form["rows"] = new Map();
  for (const field of fields) {
    const shape = shapeOf(field);
    const kept = form.rows.get(field.key);
    const current =
      kept?.shape === shape ? kept : { shape, ...row(field, (value) => form.change(field.key, value)) };
    current.show(answers[field.key]);
    rows.set(field.key, current);
  }
  form.rows = rows;

  // Put the rows in order, moving only those out of place.
  let next = host.firstElementChild;
  for (const { node } of rows.values()) {
    if (node === next) next = next.nextElementSibling;
    else host.insertBefore(node, next);
  }
  while (next) {
    const extra = next;
    next = next.nextElementSibling;
    extra.remove();
  }

  // The focused control was rebuilt (its choices changed): focus what took its place.
  if (focusedId && !host.contains(document.activeElement)) {
    const control = host.querySelector<HTMLElement>(`#${CSS.escape(focusedId)}`);
    (control?.querySelector<HTMLElement>(`[aria-pressed="true"]`) ?? control)?.focus({ preventScroll: true });
  }
}
