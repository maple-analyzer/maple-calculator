//! One question of a calculator's form, as the website's shared form code draws it.

use wasm_bindgen::prelude::wasm_bindgen;

/// One answer the player can pick: the text shown and the value handed back. A `disabled`
/// answer is shown, so the list keeps its shape, but cannot be picked now. `tone` names how
/// the answer is coloured (a grade's key), empty for the usual colour.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Choice {
    pub label: String,
    pub value: String,
    pub disabled: bool,
    pub tone: String,
}

impl Choice {
    pub fn new(label: String, value: String) -> Self {
        Self { label, value, disabled: false, tone: String::new() }
    }

    /// The same answer, shown but not to be picked unless `open`.
    pub fn open_when(self, open: bool) -> Self {
        Self { disabled: !open, ..self }
    }

    /// The same answer coloured as `tone`.
    pub fn toned(self, tone: &str) -> Self {
        Self { tone: tone.into(), ..self }
    }
}

/// A question, by `kind`:
/// - "pick": one of `choices`; `initial` is the default, or the first choice when empty.
///   The page lays a short list out as buttons and a longer one as a drop-down, so a list
///   that changes with other answers must stay on one side of that line, or be a "list".
/// - "list": a pick that is always a drop-down, whatever its choices.
/// - "count": a whole number typed in, from 0 to `max`, starting at `initial`, followed by `unit`.
/// - "decimal": a decimal typed in, starting at `initial`; the calculator checks it.
/// - "heading": not a question: `label` is written above the questions that follow; a
///   `spaced` one is set apart from those above by a rule, as a new section.
/// - "note": not a question: `label` is a remark written between the questions.
/// - "divider": not a question: a rule across the form between two sections.
///
/// `disabled` questions are shown, so the form keeps its shape, but cannot be answered and
/// their answers are not sent. Questions with a `layer` are drawn in that layer, and every
/// layer of the form lies over the same place, as tall as the tallest: the questions of one
/// mode and of another take turns there, and what is below stays where it is. The questions
/// of a layer not shown are `hidden` (unseen, keeping their room) and disabled; their answers
/// are kept for when they come back. `half` questions sit two to a row. A `narrow` question sits at
/// the end of the row of the question before it, which takes the rest. `spaced` questions
/// begin a group: they stand apart from the question above. A question with a `hint` has a
/// line under its control for it, kept even while the hint is empty, so the form keeps its
/// shape as the hint comes and goes. A typed answer with `written` is replaced by it, the
/// answer as the calculator writes it ("350000000" becomes "350,000,000").
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub choices: Vec<Choice>,
    pub initial: String,
    pub max: u32,
    pub unit: String,
    pub disabled: bool,
    pub hidden: bool,
    pub layer: String,
    pub half: bool,
    pub narrow: bool,
    pub spaced: bool,
    pub hint: Option<String>,
    pub written: Option<String>,
    /// A typed amount grouped in threes while it is typed (`grouped_typing`).
    pub grouped: bool,
}

impl Field {
    fn new(key: &str, label: &str, kind: &str) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: kind.into(),
            choices: Vec::new(),
            initial: String::new(),
            max: 0,
            unit: String::new(),
            disabled: false,
            hidden: false,
            layer: String::new(),
            half: false,
            narrow: false,
            spaced: false,
            hint: None,
            written: None,
            grouped: false,
        }
    }

    pub fn pick(key: &str, label: &str, choices: impl IntoIterator<Item = (String, String)>) -> Self {
        let choices = choices.into_iter().map(|(label, value)| Choice::new(label, value)).collect();
        Self { choices, ..Self::new(key, label, "pick") }
    }

    pub fn list(key: &str, label: &str, choices: impl IntoIterator<Item = Choice>) -> Self {
        Self { choices: choices.into_iter().collect(), ..Self::new(key, label, "list") }
    }

    pub fn count(key: &str, label: &str, max: usize, unit: &str) -> Self {
        Self { max: max as u32, unit: unit.into(), initial: "0".into(), ..Self::new(key, label, "count") }
    }

    pub fn decimal(key: &str, label: &str, initial: String) -> Self {
        Self { initial, ..Self::new(key, label, "decimal") }
    }

    pub fn heading(key: &str, label: &str) -> Self {
        Self::new(key, label, "heading")
    }

    pub fn note(key: &str, label: &str) -> Self {
        Self::new(key, label, "note")
    }

    pub fn divider(key: &str) -> Self {
        Self::new(key, "", "divider")
    }

    /// The same question, shown but not asked unless `asked`.
    pub fn asked_when(self, asked: bool) -> Self {
        Self { disabled: !asked || self.hidden, ..self }
    }

    /// The same question, drawn in the layer `name`, which is `shown` or hidden whole: a hidden
    /// layer's questions are not asked either.
    pub fn in_layer(self, name: &str, shown: bool) -> Self {
        Self { layer: name.into(), hidden: !shown, disabled: self.disabled || !shown, ..self }
    }

    /// The same question, two to a row.
    pub fn half(self) -> Self {
        Self { half: true, ..self }
    }

    /// The same question, at the end of the row of the question before it.
    pub fn narrow(self) -> Self {
        Self { narrow: true, ..self }
    }

    /// The same question, standing apart from the one above when `spaced`.
    pub fn spaced_when(self, spaced: bool) -> Self {
        Self { spaced, ..self }
    }

    /// The same question with `text` on a line under it.
    pub fn hinted(self, text: String) -> Self {
        Self { hint: Some(text), ..self }
    }

    /// The same typed question, its answer to be shown as `text` (None leaves it as typed).
    pub fn written_as(self, text: Option<String>) -> Self {
        Self { written: text, ..self }
    }

    /// The same typed question, grouped in threes while it is typed.
    pub fn grouped(self) -> Self {
        Self { grouped: true, ..self }
    }

    /// The same question with `value` as its default.
    pub fn starting_at(self, value: String) -> Self {
        Self { initial: value, ..self }
    }
}

/// The answers of an on/off question as a pick takes them: (label, "true" or "false").
pub fn flags(choices: &[(&str, bool)]) -> Vec<(String, String)> {
    choices.iter().map(|(label, on)| (label.to_string(), on.to_string())).collect()
}

/// A (label, value) row of a result header. A `dim` value says that there is nothing to say.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Pair {
    pub label: String,
    pub value: String,
    pub dim: bool,
}

/// One cell of a `TextTable`. `role` names how it is read: "label", "number", "emphasis",
/// "note", "star" (a star count, in the game's star colour) or "off" (a choice not taken,
/// drawn like a control that is switched off).
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct TextCell {
    pub text: String,
    pub role: String,
}

impl TextCell {
    pub fn new(text: String, role: &str) -> TextCell {
        TextCell { text, role: role.into() }
    }
}

/// The words around a result worked out only when its button is pressed: the button, before
/// the first calculation, and over a result whose answers have changed (`calculateButton` in
/// `web/src/ui.ts`).
#[wasm_bindgen(getter_with_clone)]
pub struct CalculateWords {
    pub calculate: String,
    pub waiting: String,
    pub stale: String,
}

impl CalculateWords {
    pub fn new(calculate: &str, waiting: &str, stale: &str) -> CalculateWords {
        CalculateWords { calculate: calculate.into(), waiting: waiting.into(), stale: stale.into() }
    }
}

/// A titled table of text, row by row, `headers.len()` cells each.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct TextTable {
    pub title: String,
    pub headers: Vec<String>,
    pub cells: Vec<TextCell>,
}

impl From<(String, String)> for Pair {
    fn from((label, value): (String, String)) -> Self {
        Self { label, value, dim: false }
    }
}

/// `key=value` lines from the page, as (key, value) pairs; lines without `=` are dropped.
pub fn answer_lines(answers: &str) -> Vec<(&str, &str)> {
    answers.lines().filter_map(|line| line.split_once('=')).map(|(key, value)| (key.trim(), value.trim())).collect()
}

/// The answer to `key` among `pairs`, if the page sent one.
pub fn answer<'a>(pairs: &[(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(found, _)| *found == key).map(|(_, value)| *value)
}

/// The answer to `key` read as a `T`; None when it is missing or is not one.
pub fn parsed<T: std::str::FromStr>(pairs: &[(&str, &str)], key: &str) -> Option<T> {
    answer(pairs, key).and_then(|text| text.parse().ok())
}

/// Whether the on/off question `key` was answered with on.
pub fn is_on(pairs: &[(&str, &str)], key: &str) -> bool {
    answer(pairs, key) == Some("true")
}

/// An amount being typed, grouped in threes, for any page's `grouped` question; None leaves it
/// as typed. (The grouping rule is written once, in the star force crate's `format`.)
#[wasm_bindgen]
pub fn grouped_typing(text: &str) -> Option<String> {
    starforce::format::typing(text)
}
