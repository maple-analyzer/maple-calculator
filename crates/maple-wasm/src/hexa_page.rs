//! 헥사스탯 for the website: the questions, and the result screen as text from
//! `hexa_stats::view`. The page lays it out; every word and number is written on the Rust side.
//!
//! A case solves in well under a millisecond, but the page still works it out only when its
//! button is pressed, as the star force page does, so a result never changes under the
//! player while they type.

use std::sync::OnceLock;

use wasm_bindgen::prelude::wasm_bindgen;

use hexa_stats::data::Tables;
use hexa_stats::format::{amount_or, num, parse_meso};
use hexa_stats::game::{Case, Goal};
use hexa_stats::report::Solved;
use hexa_stats::view::{self, Row};

use crate::field::{
    CalculateWords, Choice, Field, Pair, TextCell, TextTable, answer, answer_lines, flags, is_on, parsed,
};

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(Tables::load)
}

#[wasm_bindgen]
pub fn hexa_words() -> CalculateWords {
    CalculateWords::new(view::CALCULATE, view::WAITING, view::STALE)
}

/// The goal levels as answered, the defaults where missing.
fn goal(pairs: &[(&str, &str)]) -> Goal {
    Goal {
        main: parsed(pairs, "main").unwrap_or(view::GOAL_MAIN_DEFAULT),
        sub: parsed(pairs, "sub").unwrap_or(view::GOAL_SUB_DEFAULT),
    }
}

/// The questions in order, given the answers so far as `key=value` lines.
#[wasm_bindgen]
pub fn hexa_fields(answers: &str) -> Vec<Field> {
    let tables = tables();
    let pairs = answer_lines(answers);
    let goal = goal(&pairs);
    // a goal one round cannot meet cannot be picked
    let levels = |key: &str, label: &str, initial: usize, goal_at: &dyn Fn(usize) -> Goal| {
        let choices = (0..=tables.max_level).map(|level| {
            Choice::new(view::goal_choice(level), level.to_string()).open_when(goal_at(level).fits(tables))
        });
        Field::list(key, label, choices).starting_at(initial.to_string()).half()
    };
    let amount = |key: &str, label: &str, default: i64| {
        let text = answer(&pairs, key).unwrap_or_default();
        // an amount that reads is shown with separators, as the result writes amounts
        let written = parse_meso(text).ok().map(|m| num(m as u64));
        Field::decimal(key, label, num(default as u64))
            .half()
            .grouped()
            .hinted(view::amount_hint(text, default))
            .written_as(written)
    };
    vec![
        levels("main", view::GOAL_MAIN, view::GOAL_MAIN_DEFAULT, &|main| Goal { main, ..goal }),
        levels("sub", view::GOAL_SUB, view::GOAL_SUB_DEFAULT, &|sub| Goal { sub, ..goal }),
        Field::note("sub_note", view::SUB_NOTE),
        amount("fragment", view::FRAGMENT, view::FRAGMENT_DEFAULT),
        amount("reset", view::RESET, tables.reset_meso as i64),
        Field::heading("events", view::EVENTS).spaced_when(true),
        Field::pick("event", &view::event_label(tables), flags(&view::FLAG_CHOICES)),
    ]
}

/// A typed amount, its default while it is empty.
fn amount(pairs: &[(&str, &str)], key: &str, label: &str, default: i64) -> Result<f64, String> {
    let text = answer(pairs, key).unwrap_or_default();
    amount_or(text, default).map(|m| m as f64).map_err(|e| view::bad_amount(label, e))
}

/// The case the answers describe, or the message to show instead.
fn case(pairs: &[(&str, &str)]) -> Result<Case, String> {
    let tables = tables();
    Ok(Case {
        goal: goal(pairs),
        fragment_meso: amount(pairs, "fragment", view::FRAGMENT, view::FRAGMENT_DEFAULT)?,
        reset_meso: amount(pairs, "reset", view::RESET, tables.reset_meso as i64)?,
        event: is_on(pairs, "event"),
    })
}

/// The result screen, top to bottom.
#[wasm_bindgen(getter_with_clone)]
pub struct HexaReport {
    pub header: Vec<Pair>,
    pub costs: TextTable,
    pub cost_note: String,
    /// What each strategy does, one line each.
    pub kind_notes: Vec<String>,
    pub finish: TextTable,
    pub finish_note: String,
}

fn text_table(title: String, rows: Vec<Row>) -> TextTable {
    let cells = rows
        .into_iter()
        .flat_map(|row| {
            let role = if row.emphasis { "emphasis" } else { "number" };
            std::iter::once(TextCell::new(row.label, "label")).chain(row.values.map(|value| TextCell::new(value, role)))
        })
        .collect();
    TextTable { title, headers: view::headers(), cells }
}

/// The result for the page's answers (`key=value` lines, the keys of `hexa_fields`).
#[wasm_bindgen]
pub fn hexa_report(answers: &str) -> Result<HexaReport, String> {
    let tables = tables();
    let pairs = answer_lines(answers);
    let case = case(&pairs)?;
    let solved = Solved::new(tables, case).map_err(|error| view::case_error(tables, &case, error))?;
    Ok(HexaReport {
        header: view::header(tables, &case).into_iter().map(Pair::from).collect(),
        costs: text_table(view::COST_TITLE.into(), view::cost_rows(&solved)),
        cost_note: view::COST_NOTE.into(),
        kind_notes: view::kind_notes(tables),
        finish: text_table(view::finish_title(tables), view::finish_rows(&solved)),
        finish_note: view::FINISH_NOTE.into(),
    })
}

/// Every goal, the event off and on, at the default prices: the sweep's 헥사스탯 part.
pub fn sweep() -> String {
    let tables = tables();
    let mut out = String::new();
    for event in [false, true] {
        for main in 0..=tables.max_level {
            for sub in 0..=tables.max_level {
                let case = view::default_case(tables, Goal { main, sub }, event);
                match Solved::new(tables, case) {
                    Ok(solved) => out += &view::dump(tables, &solved),
                    Err(error) => out += &format!("{}\n", view::case_error(tables, &case, error)),
                }
            }
        }
    }
    out
}
