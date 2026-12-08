//! One question of a calculator's form, as the website's shared form code draws it.

use wasm_bindgen::prelude::wasm_bindgen;

/// One answer the player can pick: the text shown and the value handed back.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Choice {
    pub label: String,
    pub value: String,
}

/// A question. With `choices` it is picked from a list (the first choice is the default);
/// without, it is a whole number typed in, from 0 to `max`.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub choices: Vec<Choice>,
    pub max: u32,
    pub unit: String,
}

impl Field {
    pub fn pick(key: &str, label: &str, choices: impl IntoIterator<Item = (String, String)>) -> Self {
        let choices = choices.into_iter().map(|(label, value)| Choice { label, value }).collect();
        Self { key: key.into(), label: label.into(), choices, max: 0, unit: String::new() }
    }

    pub fn count(key: &str, label: &str, max: usize, unit: &str) -> Self {
        Self { key: key.into(), label: label.into(), choices: Vec::new(), max: max as u32, unit: unit.into() }
    }
}

/// A (label, value) row of a result header.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Pair {
    pub label: String,
    pub value: String,
}
