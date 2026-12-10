//! 헥사스탯 for the website: the questions, and the result screen as text from
//! `hexa_stats::view`. The page lays it out; every word and number is written on the Rust side.
//!
//! A case solves in well under a millisecond, but the page still works it out only when its
//! button is pressed, as the star force page does, so a result never changes under the
//! player while they type.

use std::sync::OnceLock;

use wasm_bindgen::prelude::wasm_bindgen;

use hexa_stats::chart::chance_chart;
use hexa_stats::data::Tables;
use hexa_stats::format::{amount_or, num, parse_amount};
use hexa_stats::game::{Case, Goal};
use hexa_stats::report::Solved;
use hexa_stats::strategy::Step;
use hexa_stats::view::{self, Held, Row};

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

/// The goal levels as answered, the defaults where missing; a sub level the page does not
/// offer (at or below `Tables::sure_sub`) reads as none.
fn goal(pairs: &[(&str, &str)]) -> Goal {
    let sub = parsed(pairs, "sub").unwrap_or(view::GOAL_SUB_DEFAULT);
    Goal {
        main: parsed(pairs, "main").unwrap_or(view::GOAL_MAIN_DEFAULT),
        sub: if sub <= tables().sure_sub() { 0 } else { sub },
    }
}

/// The questions in order, given the answers so far as `key=value` lines.
#[wasm_bindgen]
pub fn hexa_fields(answers: &str) -> Vec<Field> {
    let tables = tables();
    let pairs = answer_lines(answers);
    let goal = goal(&pairs);
    // a goal one round cannot meet cannot be picked
    let levels = |key: &str, label: &str, offered: &[usize], initial: usize, goal_at: &dyn Fn(usize) -> Goal| {
        let choices = offered.iter().map(|&level| {
            Choice::new(view::goal_choice(level), level.to_string()).open_when(goal_at(level).fits(tables))
        });
        Field::list(key, label, choices).starting_at(initial.to_string()).half()
    };
    // a typed whole number, shown with separators once it reads; `hint` says what it reads as
    let amount = |key: &str, label: &str, initial: String, hint: &dyn Fn(&str) -> String| {
        let text = answer(&pairs, key).unwrap_or_default();
        let written = parse_amount(text).ok().map(|m| num(m as u64));
        Field::decimal(key, label, initial).grouped().hinted(hint(text)).written_as(written)
    };
    let meso = |key: &str, label: &str, default: i64| {
        amount(key, label, num(default as u64), &|text| view::amount_hint(text, default)).half()
    };
    let mains: Vec<usize> = (0..=tables.max_level).collect();
    // no sub level a round pressed to its end reaches anyway
    let subs: Vec<usize> = mains.iter().copied().filter(|&level| level == 0 || level > tables.sure_sub()).collect();
    vec![
        levels("main", view::GOAL_MAIN, &mains, view::GOAL_MAIN_DEFAULT, &|main| Goal { main, ..goal }),
        levels("sub", view::GOAL_SUB, &subs, view::GOAL_SUB_DEFAULT, &|sub| Goal { sub, ..goal }),
        Field::note("sub_note", view::SUB_NOTE),
        meso("fragment", view::FRAGMENT, view::FRAGMENT_DEFAULT),
        meso("reset", view::RESET, tables.reset_meso as i64),
        amount("held", view::HELD, String::new(), &view::held_hint),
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
    pub chart_title: String,
    /// The figure as SVG text; empty when there is nothing to draw.
    pub chart: String,
    pub chart_note: String,
    /// What each strategy does, one line each.
    pub kind_notes: Vec<String>,
    pub finish: TextTable,
    pub finish_note: String,
    /// The optimal strategy: each row's first cell is its label, the others carry their step's
    /// role (`step_role`).
    pub plan: TextTable,
    /// The legend's marks, coloured as the cells they explain, and their meanings.
    pub plan_marks: Vec<TextCell>,
    pub plan_meanings: Vec<String>,
    pub plan_note: String,
}

/// The colour a plan cell is drawn in: the 주문의 흔적 policy table's action classes
/// (`web/src/style.css`), pressing on green, a threshold sky, a reset red.
fn step_role(step: &Step) -> &'static str {
    match step {
        Step::None => "",
        Step::Done => "done-action",
        Step::Press => "attempt",
        Step::Reset => "innocent",
        Step::PressFrom(_) => "white",
    }
}

fn plan_table(solved: &Solved, plan: &[(usize, Vec<Step>)]) -> TextTable {
    let cells = plan
        .iter()
        .flat_map(|(n, row)| {
            let steps = row.iter().map(|step| TextCell::new(view::plan_cell(step), step_role(step)));
            std::iter::once(TextCell::new(view::plan_row(*n), "label")).chain(steps).collect::<Vec<_>>()
        })
        .collect();
    TextTable { title: view::PLAN_TITLE.into(), headers: view::plan_headers(solved), cells }
}

fn text_table(title: String, rows: Vec<Row>) -> TextTable {
    let cells = rows
        .into_iter()
        .flat_map(|row| {
            let role = if row.dim {
                "dim"
            } else if row.emphasis {
                "emphasis"
            } else {
                "number"
            };
            let label_role = if row.dim { "dim" } else { "label" };
            std::iter::once(TextCell::new(row.label, label_role))
                .chain(row.values.map(|value| TextCell::new(value, role)))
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
    // the fragments held, if any: an empty box leaves the chance out
    let held_text = answer(&pairs, "held").unwrap_or_default();
    let held = if held_text.trim().is_empty() {
        None
    } else {
        Some(parse_amount(held_text).map_err(|e| view::bad_count(view::HELD, e))?)
    };
    let solved = Solved::new(tables, case).map_err(|error| view::case_error(tables, &case, error))?;
    let within = solved.within();
    let plan = solved.plan();
    let legend = view::plan_legend(&plan);
    Ok(HexaReport {
        header: view::header(tables, &case).into_iter().map(Pair::from).collect(),
        costs: text_table(
            view::COST_TITLE.into(),
            view::cost_rows(&solved, held.map(|fragments| Held { fragments, within: &within })),
        ),
        cost_note: view::COST_NOTE.into(),
        chart_title: view::CHANCE_TITLE.into(),
        chart: chance_chart(&solved, &within, held).unwrap_or_default(),
        chart_note: view::chance_note(&solved),
        kind_notes: view::kind_notes(tables),
        finish: text_table(view::finish_title(tables), view::finish_rows(&solved)),
        finish_note: view::FINISH_NOTE.into(),
        plan: plan_table(&solved, &plan),
        plan_marks: legend.iter().map(|(step, mark, _)| TextCell::new(mark.to_string(), step_role(step))).collect(),
        plan_meanings: legend.iter().map(|(_, _, meaning)| meaning.to_string()).collect(),
        plan_note: view::plan_note(tables),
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
