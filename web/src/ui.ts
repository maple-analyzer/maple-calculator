// What every calculator page is built from: elements, the form, and the result pieces.
// The words and numbers come from wasm; this file only lays them out.

import { type Field, type Pair, type TextCell, type TextTable, grouped_typing } from "./wasm/maple_wasm.js";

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

/** The frame of a calculator page: the form's box on the left, the result on the right. */
export function calculator(host: HTMLElement): { form: HTMLElement; result: HTMLElement } {
  const form = el("div", "form");
  const result = el("div", "result");
  host.append(el("div", "calculator", [panel("", [form]), result]));
  return { form, result };
}

/** Takes something wasm handed over, to give it back when the drawing is done. */
export type Hold = <T extends { free(): void }>(value: T) => T;

/**
 * Run `draw`, which fills `host`. What it holds is given back to wasm afterwards; if it fails,
 * `host` shows the message instead.
 */
export function showResult(host: HTMLElement, draw: (hold: Hold) => void): void {
  const held: { free(): void }[] = [];
  try {
    draw((value) => {
      held.push(value);
      return value;
    });
  } catch (error) {
    host.replaceChildren(el("p", "error", [String(error)]));
  } finally {
    for (const value of held) value.free();
  }
}

/**
 * Run `draw`, which redraws inside `host`, and leave focus where it was: on the same control
 * if it is still there, else on what was drawn in its place (the control with the same id,
 * or the selected button of the group with that id).
 */
export function keepFocus(host: HTMLElement, draw: () => void): void {
  const active = document.activeElement;
  const named = active?.closest("[id]");
  const id = named && named !== host && host.contains(named) ? named.id : "";
  draw();
  if (!(active instanceof HTMLElement) || document.activeElement === active) return;
  const again = active.isConnected ? active : id ? host.querySelector<HTMLElement>(`#${CSS.escape(id)}`) : null;
  const selected = again?.querySelector<HTMLElement>(`[aria-pressed="true"], [aria-current="true"]`);
  (selected ?? again)?.focus({ preventScroll: true });
}

/** A titled box. */
export function panel(title: string, children: Child[]): HTMLElement {
  return el("section", "panel", [...(title ? [el("h2", "", [title])] : []), ...children]);
}

/** A titled figure. `svg` is a whole SVG document written by wasm, shown as it is. */
export function figure(title: string, svg: string): HTMLElement {
  const frame = el("div", "figure");
  frame.innerHTML = svg;
  return panel(title, [frame]);
}

/** (label, value) rows; a row's class is that of its value. */
export function pairs(rows: { label: string; value: Child; className?: string }[]): HTMLElement {
  return el(
    "dl",
    "pairs",
    rows.flatMap((row) => [el("dt", "", [row.label]), el("dd", row.className ?? "", [row.value])]),
  );
}

type Cell = { text: string; className?: string };

/** The rows of a result header (crates/maple-wasm/src/field.rs), copied out of wasm and given
 * back, as `pairs` takes them. */
export function headerRows(rows: Pair[]): { label: string; value: string; className?: string }[] {
  return rows.map((row) => {
    const { label, value, dim } = row;
    row.free();
    return { label, value, className: dim ? "dim" : undefined };
  });
}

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

/** A line of small print under a table. */
export function note(text: string): HTMLElement {
  return el("p", "note", [text]);
}

/** A table whose words and cell roles come from wasm, in a titled box with `notes` under it.
 * Columns after the first `leftColumns` are right-aligned. The table is copied out of wasm
 * and given back. */
/** Text cells copied out of wasm, each freed. */
export function plainCells(cells: TextCell[]): { text: string; role: string }[] {
  return cells.map((cell) => {
    const { text, role } = cell;
    cell.free();
    return { text, role };
  });
}

export function textTable(source: TextTable, leftColumns: number, notes: string[] = []): HTMLElement {
  const { title, headers: titles, cells } = source; // each read copies out of wasm
  source.free();
  const width = titles.length;
  const side = (column: number) => (column < leftColumns ? "" : "right");
  const plain = plainCells(cells).map(({ text, role }, index) => ({ text, className: `${role} ${side(index % width)}` }));
  const rows = Array.from({ length: plain.length / width }, (_, row) => ({
    cells: plain.slice(row * width, (row + 1) * width),
  }));
  const headers = titles.map((text, column) => ({ text, className: side(column) }));
  return panel(title, [table(headers, rows), ...notes.map(note)]);
}

// --- The form --------------------------------------------------------------------------------

/** Every answer as text, by field key. */
export type Answers = Record<string, string>;

/** A question of the form (crates/maple-wasm/src/field.rs), copied out of wasm. */
export type Question = {
  key: string;
  label: string;
  kind: string;
  /** A disabled choice is shown, so the list keeps its shape, but cannot be picked now. */
  choices: { label: string; value: string; disabled: boolean; tone: string }[];
  initial: string;
  max: number;
  unit: string;
  /** Shown, so the form keeps its shape, but not asked: its answer is not sent. */
  disabled: boolean;
  /** Not shown at all, and not asked; its answer is kept for when it comes back. */
  hidden: boolean;
  /** The layer it is drawn in, empty for none: the form's layers lie over the same place, as
   * tall as the tallest, so one mode's questions take the place of another's without moving
   * what is below. A hidden question in a layer still takes its room there. */
  layer: string;
  /** Two to a row. */
  half: boolean;
  /** At the end of the row of the question before it, which takes the rest. */
  narrow: boolean;
  /** Begins a group: stands apart from the question above. */
  spaced: boolean;
  /** A line under the control; its room is kept while it is empty. Absent for no line. */
  hint?: string;
  /** A typed answer as the calculator writes it; the answer is replaced by it. */
  written?: string;
  /** A typed amount grouped in threes while it is typed. */
  grouped: boolean;
};

/** One of `choices` is the answer. */
const isPick = (field: Question) => field.kind === "pick" || field.kind === "list";

/** A heading, a note or a divider is a line of the form, not a question. */
const isQuestion = (field: Question) => !["heading", "note", "divider"].includes(field.kind);

/** Copy the questions out of wasm and give the wasm side back: every read of a field there
 * copies it again. */
export function questions(fields: Field[]): Question[] {
  return fields.map((field) => {
    const choices = field.choices.map((choice) => {
      const plain = { label: choice.label, value: choice.value, disabled: choice.disabled, tone: choice.tone };
      choice.free();
      return plain;
    });
    const { key, label, kind, initial, max, unit, disabled, hidden, layer, half, narrow, spaced, hint, written, grouped } =
      field;
    field.free();
    return {
      key,
      label,
      kind,
      choices,
      initial,
      max,
      unit,
      disabled,
      hidden,
      layer,
      half,
      narrow,
      spaced,
      hint,
      written,
      grouped,
    };
  });
}

/** A "pick" with a list this short, with labels this short in total, is shown as buttons side
 * by side rather than a drop-down. A "list" question is always a drop-down: its choices may
 * change with other answers, and the control must not change with them. */
const MAX_SEGMENTS = 3;
const MAX_SEGMENT_TEXT = 24;

const asSegments = (field: Question) =>
  field.kind === "pick" &&
  field.choices.length <= MAX_SEGMENTS &&
  field.choices.reduce((length, choice) => length + choice.label.length, 0) <= MAX_SEGMENT_TEXT;

/**
 * Keep each answer that still fits its field; otherwise fall back to the field's default.
 * Returns true when something changed, since a later field may depend on it.
 */
function settle(fields: Question[], answers: Answers): boolean {
  let changed = false;
  for (const field of fields.filter(isQuestion)) {
    const current = answers[field.key];
    let next: string;
    if (isPick(field)) {
      const open = field.choices.filter((choice) => !choice.disabled);
      next = open.some((choice) => choice.value === current) ? current : field.initial || open[0].value;
    } else if (field.kind === "count") {
      const number = Math.trunc(Number((current ?? field.initial).replace(/,/g, "")));
      const kept = Number.isFinite(number) ? String(Math.min(Math.max(number, 0), field.max)) : field.initial;
      next = field.grouped ? (grouped_typing(kept) ?? kept) : kept;
    } else {
      next = current === undefined ? field.initial : (field.written ?? current.trim());
    }
    if (next !== current) {
      answers[field.key] = next;
      changed = true;
    }
  }
  return changed;
}

/** The answers to the questions asked, as the `key=value` lines the wasm side reads. */
export function answerLines(fields: Question[], answers: Answers): string {
  return fields
    .filter((field) => isQuestion(field) && !field.disabled)
    .map((field) => `${field.key}=${answers[field.key]}`)
    .join("\n");
}

/** Every answer so far as `key=value` lines: what the wasm side decides the questions from. */
export function allAnswerLines(answers: Answers): string {
  return Object.entries(answers)
    .map(([key, value]) => `${key}=${value}`)
    .join("\n");
}

/**
 * Ask a calculator's questions in `form`. `fields` gives the questions for the answers so
 * far; an answer can change a later question (the part decides the levels), so they are
 * settled until nothing moves. `redraw` is called after the player answers. Returns the
 * questions shown.
 */
export function ask(form: HTMLElement, fields: () => Field[], answers: Answers, redraw: () => void): Question[] {
  let current = questions(fields());
  while (settle(current, answers)) current = questions(fields());
  drawForm(form, current, answers, (key, value) => {
    answers[key] = value;
    redraw();
  });
  return current;
}

// A typed answer is taken when its box loses focus. When a press on something else caused
// that, drawing at once would replace what is being pressed and the click would be lost, so
// the answer waits until the press is over.
let pressing = false;
const waiting: (() => void)[] = [];
/** Take the typed answers that waited. Every answer does this first, so the one a click gives
 * comes after what was typed before it; so does a page's own button that reads the answers. */
export const takeWaiting = () => waiting.splice(0).forEach((act) => act());
const released = () => {
  pressing = false;
  if (waiting.length) setTimeout(takeWaiting); // after the click that follows
};
window.addEventListener("pointerdown", () => (pressing = true), true);
window.addEventListener("pointerup", released, true);
window.addEventListener("pointercancel", released, true);

const afterPress = (act: () => void) => (pressing ? waiting.push(act) : act());

/** Let a box take only what its number can be written with: digits, and for a decimal one
 * point. A key that types anything else does nothing. Pasted text with anything else in it
 * (a unit such as "700만", a point in a whole amount) is refused whole rather than joined into
 * another number. An input method (Hangul) cannot be stopped while it composes, so what it
 * composed is taken back out once it is done. A grouped amount keeps its separators, which grouping puts
 * back in place anyway. Registered before `groupWhileTyping`, so grouping sees the clean text. */
function numbersOnly(input: HTMLInputElement, decimal: boolean, grouped: boolean): void {
  const strange = decimal ? /[^\d.,]/g : /[^\d,]/g;
  const clean = (text: string): string => {
    let kept = text.replace(strange, "");
    if (!grouped) kept = kept.replace(/,/g, "");
    if (decimal) {
      const point = kept.indexOf(".");
      if (point >= 0) kept = kept.slice(0, point + 1) + kept.slice(point + 1).replace(/\./g, "");
    }
    return kept;
  };
  const tidy = (): void => {
    const { value, selectionStart: at } = input;
    const kept = clean(value);
    if (kept === value) return;
    input.value = kept;
    const caret = at === null ? kept.length : clean(value.slice(0, at)).length;
    input.setSelectionRange(caret, caret);
  };
  // what a pasted number may hold besides what `clean` keeps: spaces and separators
  const pastable = (text: string): boolean => clean(text.replace(/[\s,]/g, "")) === text.replace(/[\s,]/g, "");
  input.addEventListener("beforeinput", (event) => {
    const typed = event.inputType === "insertText" && event.data !== null && clean(event.data) !== event.data;
    const pasted = event.inputType === "insertFromPaste" || event.inputType === "insertFromDrop";
    const text = event.dataTransfer?.getData("text/plain") ?? event.data ?? "";
    if (typed || (pasted && !pastable(text))) event.preventDefault();
  });
  input.addEventListener("input", (event) => {
    if (!(event as InputEvent).isComposing) tidy();
  });
  let beforeComposing = { value: "", at: 0 };
  input.addEventListener("compositionstart", () => {
    beforeComposing = { value: input.value, at: input.selectionStart ?? input.value.length };
  });
  input.addEventListener("compositionend", () => {
    if (clean(input.value) !== input.value) {
      input.value = beforeComposing.value;
      input.setSelectionRange(beforeComposing.at, beforeComposing.at);
    }
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

/** Group a typed amount in threes as it is typed, the cursor staying after the same digit.
 * Deleting a separator deletes the digit next to it instead, as the separator would only
 * come back. */
function groupWhileTyping(input: HTMLInputElement): void {
  const digitsIn = (text: string) => text.replace(/\D/g, "").length;
  const put = (text: string, digitsBefore: number) => {
    const grouped = grouped_typing(text);
    if (grouped === undefined) return false;
    input.value = grouped;
    let at = 0;
    for (let seen = 0; at < grouped.length && seen < digitsBefore; at++) if (/\d/.test(grouped[at])) seen++;
    input.setSelectionRange(at, at);
    return true;
  };
  input.addEventListener("beforeinput", (event) => {
    const { value, selectionStart: at, selectionEnd: end } = input;
    if (at === null || at !== end) return;
    const back = event.inputType === "deleteContentBackward";
    const forward = event.inputType === "deleteContentForward";
    if (back && value[at - 1] === "," && at >= 2) {
      // "1,|234" -> "|234": the digit before the separator goes
      if (put(value.slice(0, at - 2) + value.slice(at - 1), digitsIn(value.slice(0, at)) - 1)) {
        event.preventDefault();
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
    } else if (forward && value[at] === ",") {
      // "1|,234" -> "1|,34" -> "1|34"
      if (put(value.slice(0, at + 1) + value.slice(at + 2), digitsIn(value.slice(0, at)))) {
        event.preventDefault();
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }
  });
  input.addEventListener("input", () => {
    const { value, selectionStart: at } = input;
    if (at === null || grouped_typing(value) === value) return;
    put(value, digitsIn(value.slice(0, at)));
  });
}

/** One question on the page: its row, its controls, and how to show another answer in it.
 * `show` is also given the question as it is now, for what may change while the row is kept
 * (which choices can be picked, how they are coloured). */
type Row = {
  node: HTMLElement;
  controls: (HTMLInputElement | HTMLButtonElement | HTMLSelectElement)[];
  show: (value: string, now: Question) => void;
};
/** A drawn form: its rows by field key, who to tell about an answer, and its layers by name
 * with the box they lie over each other in. */
type Form = {
  rows: Map<string, Row & { shape: string }>;
  change: (key: string, value: string) => void;
  layers: Map<string, HTMLElement>;
  stack: HTMLElement;
};

/** Put `nodes` in `parent` in order, moving only those out of place, and drop the rest. */
function arrange(parent: HTMLElement, nodes: HTMLElement[]): void {
  let next = parent.firstElementChild;
  for (const node of nodes) {
    if (node === next) next = next.nextElementSibling;
    else parent.insertBefore(node, next);
  }
  while (next) {
    const extra = next;
    next = next.nextElementSibling;
    extra.remove();
  }
}
const forms = new WeakMap<HTMLElement, Form>();

function row(field: Question, set: (value: string) => void): Row {
  if (!isQuestion(field)) {
    const node =
      field.kind === "note"
        ? note(field.label)
        : field.kind === "divider"
          ? el("hr", "divider")
          : el("h2", field.spaced ? "spaced" : "", [field.label]);
    return { node, controls: [], show: () => {} };
  }

  const id = `field-${field.key}`;
  const marks = ["field", field.half && "half", field.narrow && "narrow", field.spaced && "spaced"];
  const className = marks.filter(Boolean).join(" ");
  const framed = (tag: "span" | "label", control: HTMLElement) =>
    el("div", className, [el(tag, "field-label", [field.label], tag === "label" ? { for: id } : {}), control]);

  if (!isPick(field)) {
    const count = field.kind === "count";
    const input = el("input", "", [], {
      id,
      type: "text",
      inputmode: count || field.grouped ? "numeric" : "decimal",
      autocomplete: "off",
    });
    let shown = ""; // the answer the box shows, as `show` last put it
    input.addEventListener("change", () => {
      const typed = input.value; // a drawing before the press is over would put the old answer back
      if (typed !== shown) afterPress(() => set(typed));
    });
    // Tab takes the typed answer before it moves on, so it moves through the form as that answer
    // leaves it: a box the answer switches on is reached, one it switches off is passed over.
    // Moving on is what the key does after this, so the browser picks where to go from the form
    // drawn anew.
    input.addEventListener("keydown", (event) => {
      if (event.key === "Tab" && input.value !== shown) set(input.value);
    });
    input.addEventListener("focus", () => input.select());
    numbersOnly(input, !count && !field.grouped, field.grouped);
    if (field.grouped) groupWhileTyping(input);
    const node = framed("label", count ? el("div", "with-unit", [input, field.unit]) : input);
    const hint = field.hint === undefined ? undefined : el("p", "field-hint", []);
    if (hint) node.append(hint);
    return {
      node,
      controls: [input],
      show: (value, now) => {
        shown = value;
        if (input.value !== value) input.value = value; // setting it would drop the selection
        if (hint) hint.textContent = now.hint || "\u00a0";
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
      controls: buttons,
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
  return {
    node: framed("label", select),
    controls: [select],
    show: (value, now) => {
      select.value = value;
      // The closed drop-down is written in the colour of the answer picked.
      select.className = now.choices.find((choice) => choice.value === value)?.tone ?? "";
      [...select.options].forEach((option, index) => {
        option.disabled = now.choices[index].disabled;
        option.className = now.choices[index].tone;
      });
    },
  };
}

/**
 * Draw `fields` into `host` with `answers` filled in. `change` is called with the key and new
 * value when the player answers; the caller settles the answers and draws again. A question
 * that is still there keeps its control, asked, shown or not, so focus and a click in progress
 * stay where they are.
 */
export function drawForm(
  host: HTMLElement,
  fields: Question[],
  answers: Answers,
  change: (key: string, value: string) => void,
): void {
  const form = forms.get(host) ?? { rows: new Map(), change, layers: new Map(), stack: el("div", "layers") };
  forms.set(host, form);
  form.change = change;
  // Where each row goes: the form itself, or a layer, which is put in the stack of layers,
  // which is put in the form where the first question of a layer is.
  const placed = new Map<HTMLElement, HTMLElement[]>([[host, []]]);
  const place = (parent: HTMLElement, node: HTMLElement): void => {
    if (!placed.has(parent)) placed.set(parent, []);
    placed.get(parent)!.push(node);
  };

  const rows: Form["rows"] = new Map();
  for (const field of fields) {
    // What a row is built from, apart from the answer; a row is kept while this stays the same.
    const choices = field.choices.map((choice) => [choice.label, choice.value]);
    const shape = JSON.stringify([
      field.kind,
      field.label,
      field.unit,
      choices,
      field.half,
      field.narrow,
      field.spaced,
      field.hint !== undefined,
      field.grouped,
    ]);
    const kept = form.rows.get(field.key);
    const answer = (value: string) => {
      takeWaiting();
      form.change(field.key, value);
    };
    const current = kept?.shape === shape ? kept : { shape, ...row(field, answer) };
    current.node.classList.toggle("disabled", field.disabled);
    if (field.layer) {
      // hidden in a layer, it keeps its room, so the layer is as tall as it can be
      current.node.classList.toggle("unseen", field.hidden);
      let layer = form.layers.get(field.layer);
      if (!layer) form.layers.set(field.layer, (layer = el("div", "layer")));
      if (!placed.has(form.stack)) place(host, form.stack);
      if (!placed.has(layer)) place(form.stack, layer);
      place(layer, current.node);
    } else {
      place(host, current.node);
    }
    // A control that is not asked cannot be reached either, by Tab or a click.
    for (const control of current.controls) control.disabled = field.disabled;
    current.show(answers[field.key], field);
    rows.set(field.key, current);
  }
  form.rows = rows;
  for (const [parent, nodes] of placed) arrange(parent, nodes);
}

/**
 * The parts of a page worked out only when its button is pressed: the button under the form,
 * a waiting line in the result until the first press, and the stale note. `press` runs on a
 * click, and on Enter in a box once the box's change has been taken. The returned function
 * dims the result, with `stale` over it, while `changed`, and undims it otherwise.
 */
export function calculateButton(
  form: HTMLElement,
  result: HTMLElement,
  words: { calculate: string; waiting: string; stale: string },
  press: () => void,
): (changed: boolean) => void {
  // Under the form, in its box.
  const button = el("button", "calculate", [words.calculate], { type: "button" });
  form.after(button);
  result.replaceChildren(panel("", [el("p", "waiting", [words.waiting])]));
  button.addEventListener("click", press);
  form.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && event.target instanceof HTMLInputElement) setTimeout(press);
  });
  return (changed) => {
    result.classList.toggle("stale", changed);
    const shown = result.querySelector(".stale-note");
    if (changed && !shown) result.prepend(el("p", "stale-note", [words.stale]));
    if (!changed) shown?.remove();
  };
}

/** What `solveOnPress` keeps: the solved item, and its handles for the page. */
export type Solver<T> = {
  /** The item solved last, if the last solve worked. */
  item: () => T | undefined;
  /** Lay the item out again with the answers now; `fresh` says when that is right. */
  report: () => void;
  /** The result shown is the item's, up to date with the answers that make it, and not busy. */
  fresh: () => boolean;
  /** Dim the result, or undim it, after the answers have changed. */
  markStale: () => void;
  /** Cancel a waiting solve and free the item: the page is left. */
  dispose: () => void;
};

/**
 * A result worked out only when the button under the form is pressed (`calculateButton`),
 * solving again only when the answers that make the item have changed.
 *
 * keys().item: the answers that make the item; keys().shown: the answers the result shown
 * stands for, which dim it once they change. solve: the item for `keys().item` (a throw shows
 * as the error). show: lay the item out with the answers now.
 *
 * A solve can take a moment, so the result first shows `words.busy`, and the solve runs once
 * the page has shown it.
 */
export function solveOnPress<T extends { free(): void }>(
  form: HTMLElement,
  result: HTMLElement,
  words: { calculate: string; waiting: string; stale: string; busy: string },
  keys: () => { item: string; shown: string },
  solve: (key: string) => T,
  show: (item: T) => void,
): Solver<T> {
  let item: T | undefined;
  let itemKey = ""; // the answers `item` was solved for
  let shownKey: string | undefined; // the answers the result shown stands for, if any
  let pending = 0; // the timer of a solve waiting for the page to show that it is busy

  const busy = (): boolean => result.classList.contains("busy");
  const markStale = (): void => setStale(shownKey !== undefined && keys().shown !== shownKey && !busy());
  /** Show the result for `shown`: the item laid out, or what is there (an error) as it is. */
  const settle = (shown: string): void => {
    if (item) show(item);
    result.classList.remove("busy");
    shownKey = shown;
    markStale(); // drawing the result took the note away
  };

  const press = (): void => {
    takeWaiting(); // a typed answer whose box this press took focus from
    const { item: key, shown } = keys();
    clearTimeout(pending);
    if (item && key === itemKey) {
      settle(shown); // the same item: only the rest is read again
      return;
    }
    setStale(false);
    result.classList.add("busy");
    if (!result.querySelector(".busy-note")) result.prepend(el("p", "busy-note", [words.busy]));
    pending = window.setTimeout(() => {
      item?.free();
      item = undefined; // a failed solve must not leave the freed one in use
      showResult(result, () => {
        item = solve(key);
        itemKey = key;
      });
      settle(shown);
    }, 30);
  };

  const setStale = calculateButton(form, result, words, press);
  return {
    item: () => item,
    report: () => settle(keys().shown),
    fresh: () => item !== undefined && !busy() && keys().shown === shownKey,
    markStale,
    dispose: () => {
      clearTimeout(pending);
      item?.free();
      item = undefined;
    },
  };
}
