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

function control(field: Field, value: string, id: string, set: (value: string) => void): HTMLElement {
  if (field.kind !== "pick") {
    const count = field.kind === "count";
    const input = el("input", "", [], {
      id,
      type: "text",
      inputmode: count ? "numeric" : "decimal",
      autocomplete: "off",
      value,
    });
    input.addEventListener("change", () => set(input.value));
    input.addEventListener("focus", () => input.select());
    return count ? el("div", "with-unit", [input, field.unit]) : input;
  }
  if (asSegments(field)) {
    const buttons = field.choices.map((choice) => {
      const button = el("button", "", [choice.label], {
        type: "button",
        "aria-pressed": String(choice.value === value),
        "data-value": choice.value,
      });
      button.addEventListener("click", () => set(choice.value));
      return button;
    });
    return el("div", "segments", buttons, { id, role: "group" });
  }
  const select = el(
    "select",
    "",
    field.choices.map((choice) => el("option", "", [choice.label], { value: choice.value })),
    { id },
  );
  select.value = value;
  select.addEventListener("change", () => set(select.value));
  return select;
}

/**
 * Draw `fields` into `host` with `answers` filled in. `change` is called with the key and new
 * value when the player answers; the caller settles the answers and draws again. Focus stays
 * on the control that was used.
 */
export function drawForm(
  host: HTMLElement,
  fields: Field[],
  answers: Answers,
  change: (key: string, value: string) => void,
): void {
  const active = document.activeElement as HTMLElement | null;
  const focusedId = active?.closest("[id]")?.id;
  const focusedValue = active?.getAttribute("data-value");

  host.replaceChildren(
    ...fields.map((field) => {
      const id = `field-${field.key}`;
      const input = control(field, answers[field.key], id, (value) => change(field.key, value));
      const tag = input.classList.contains("segments") ? "span" : "label";
      const label = el(tag, "field-label", [field.label], tag === "label" ? { for: id } : {});
      return el("div", "field", [label, input]);
    }),
  );

  if (focusedId && host.querySelector(`#${CSS.escape(focusedId)}`)) {
    const target = host.querySelector<HTMLElement>(`#${CSS.escape(focusedId)}`)!;
    const pressed = focusedValue ? target.querySelector<HTMLElement>(`[aria-pressed="true"]`) : null;
    (pressed ?? target).focus({ preventScroll: true });
  }
}
