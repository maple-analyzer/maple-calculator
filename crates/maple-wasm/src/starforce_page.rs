//! 스타포스 for the website: the questions, and the result screen as text from
//! `starforce::view`. The page lays it out; every word and number is written on the Rust side.
//!
//! The form always has the same questions, so it keeps its shape: those that do not apply
//! (protection at a star the item never attempts, a destroyed start where nothing breaks) are
//! shown disabled, and the star lists keep every star, the ones the item cannot have disabled.

use std::sync::OnceLock;

use wasm_bindgen::prelude::wasm_bindgen;

use starforce::data::Tables;
use starforce::format::{self, num, parse_meso};
use starforce::game::{self, BuildError, Case, Mvp};
use starforce::report::{Range, Solved};
use starforce::view;

use crate::field::{Choice, Field, TextCell, TextTable, answer, answer_lines, flags, is_on, parsed};

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(Tables::load)
}

fn protect_key(star: usize) -> String {
    format!("protect{star}")
}

fn mvp_key(mvp: Mvp) -> &'static str {
    match mvp {
        Mvp::None => "none",
        Mvp::Silver => "silver",
        Mvp::Gold => "gold",
        Mvp::Diamond => "diamond",
    }
}

/// The item's level, start and target as answered; an unknown level is the highest-listed
/// one, a missing star the lists' defaults.
fn stars(pairs: &[(&str, &str)]) -> (u32, usize, usize) {
    let tables = tables();
    let levels: Vec<u32> = tables.max_star.iter().map(|&(level, _)| level).collect();
    let level = parsed(pairs, "level").filter(|level| levels.contains(level)).unwrap_or(view::LEVEL_DEFAULT);
    (
        level,
        parsed(pairs, "start").unwrap_or(view::START_DEFAULT),
        parsed(pairs, "target").unwrap_or(view::TARGET_DEFAULT),
    )
}

/// Shown while a case is being solved.
#[wasm_bindgen]
pub fn starforce_busy() -> String {
    view::BUSY.into()
}

/// The words around the result: the button, before the first calculation, and over a result
/// whose answers have changed.
#[wasm_bindgen(getter_with_clone)]
pub struct StarforceWords {
    pub calculate: String,
    pub waiting: String,
    pub stale: String,
}

#[wasm_bindgen]
pub fn starforce_words() -> StarforceWords {
    StarforceWords { calculate: view::CALCULATE.into(), waiting: view::WAITING.into(), stale: view::STALE.into() }
}

/// An amount being typed, grouped in threes; None leaves it as typed.
#[wasm_bindgen]
pub fn grouped_typing(text: &str) -> Option<String> {
    format::typing(text)
}

/// The questions in order, given the answers so far as `key=value` lines.
#[wasm_bindgen]
pub fn starforce_fields(answers: &str) -> Vec<Field> {
    let tables = tables();
    let pairs = answer_lines(answers);
    let (level, start, target) = stars(&pairs);
    let top = tables.max_star(level).unwrap_or_else(|| tables.highest_star());
    let sure = is_on(&pairs, "sure_success");
    let hint = |key: &str| view::amount_hint(answer(&pairs, key).unwrap_or_default());
    // an amount that reads is shown with separators, as the result writes amounts
    let written = |key: &str| parse_meso(answer(&pairs, key).unwrap_or_default()).map(|m| num(m as u64));
    let destroyed_asked = !tables.attempts[start.min(tables.attempts.len() - 1)].destroy_ratio.is_zero();
    let star_list = |key: &str, label: &str, range: std::ops::Range<usize>, open: &dyn Fn(usize) -> bool| {
        let choices = range.map(|s| Choice::new(view::star_label(s), s.to_string()).open_when(open(s)));
        Field::list(key, label, choices)
    };
    let mut fields = vec![
        Field::pick(
            "level",
            view::LEVEL,
            view::level_choices(tables).into_iter().map(|(label, level)| (label, level.to_string())),
        )
        .starting_at(view::LEVEL_DEFAULT.to_string()),
        star_list("start", view::START, 0..tables.highest_star(), &|s| s < top)
            .starting_at(view::START_DEFAULT.to_string())
            .half(),
        // the default target must be one the list offers, or a fallback would land on a closed one
        star_list("target", view::TARGET, 1..tables.highest_star() + 1, &|s| s > start && s <= top)
            .starting_at(view::TARGET_DEFAULT.clamp((start + 1).min(top), top).to_string())
            .half(),
        Field::decimal("spare", view::SPARE, String::new())
            .half()
            .grouped()
            .hinted(hint("spare"))
            .written_as(written("spare")),
        Field::decimal("budget", view::BUDGET, String::new())
            .half()
            .grouped()
            .hinted(hint("budget"))
            .written_as(written("budget")),
        Field::pick("destroyed", view::DESTROYED, flags(&view::FLAG_CHOICES)).asked_when(destroyed_asked),
        Field::heading("events", view::EVENTS).spaced_when(true),
    ];
    for (key, label) in view::event_labels(tables) {
        fields.push(Field::pick(key, &label, flags(&view::FLAG_CHOICES)).half());
    }
    fields.push(Field::heading("discounts", view::DISCOUNTS).spaced_when(true));
    fields.push(
        Field::pick(
            "mvp",
            view::MVP,
            view::mvp_choices(tables).into_iter().map(|(label, mvp)| (label, mvp_key(mvp).into())),
        )
        .half(),
    );
    fields.push(Field::pick("pc_room", &view::pc_room_label(tables), flags(&view::FLAG_CHOICES)).half());
    fields.push(Field::note("discounts_note", &view::discounts_note(tables)));
    fields.push(Field::heading("choices", view::CHOICES).spaced_when(true));
    let fixed_choices = || view::FIXED_CHOICES.iter().map(|(label, key, _)| (label.to_string(), key.to_string()));
    for star in tables.protect_stars() {
        let sure_here = sure && tables.attempts[star].sure_event;
        let asked = star < target && star < top && !sure_here;
        fields.push(Field::pick(&protect_key(star), &view::protect_label(star), fixed_choices()).asked_when(asked));
    }
    // something can break on the way (with the events on; by the tables alone while another
    // answer is not readable), or already has (read only while that is asked)
    let breaks = case(&pairs).map_or(target > tables.first_destroyable(), |case| {
        game::can_destroy(tables, &Case { target: target.min(top), ..case })
    });
    let destroyable = breaks || (destroyed_asked && is_on(&pairs, "destroyed"));
    fields.push(Field::pick("recover", view::RECOVER, fixed_choices()).asked_when(destroyable));
    fields.push(Field::note("choices_note", view::CHOICES_NOTE));
    fields
}

/// The case the answers describe, or the message to show instead.
fn case(pairs: &[(&str, &str)]) -> Result<Case, String> {
    let tables = tables();
    let (level, start, target) = stars(pairs);
    // an empty price is no price: the player may not count spare items at all
    let spare_text = answer(pairs, "spare").unwrap_or_default().trim();
    let spare = if spare_text.is_empty() { Some(0) } else { parse_meso(spare_text) };
    let spare = spare.ok_or_else(|| view::bad_amount(view::SPARE, spare_text))?;
    let mut case = Case::new(level, start, target, spare);
    case.destroyed = is_on(pairs, "destroyed");
    for (key, on) in case.events_mut() {
        *on = is_on(pairs, key);
    }
    case.pc_room = is_on(pairs, "pc_room");
    case.mvp = view::mvp_choices(tables)
        .into_iter()
        .map(|(_, mvp)| mvp)
        .find(|mvp| answer(pairs, "mvp") == Some(mvp_key(*mvp)))
        .unwrap_or(Mvp::None);
    let fixed = |key: &str| view::FIXED_CHOICES.iter().find(|(_, k, _)| answer(pairs, key) == Some(*k))?.2;
    case.protect = tables.protect_stars().filter_map(|star| fixed(&protect_key(star)).map(|on| (star, on))).collect();
    if let Some(on) = fixed("recover") {
        case.recover = (tables.first_destroyable()..tables.highest_star()).map(|star| (star, on)).collect();
    }
    Ok(case)
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct StarforceRow {
    pub label: String,
    pub value: String,
    pub emphasis: bool,
}

/// The result screen, top to bottom.
#[wasm_bindgen(getter_with_clone)]
pub struct StarforceReport {
    pub goal_label: String,
    /// The goal in pieces: role "star" for a star count, empty for the rest.
    pub goal: Vec<TextCell>,
    pub events_label: String,
    /// The events on, one line each.
    pub events: Vec<String>,
    /// The most lines the events can take: the page keeps that much room for them, so the
    /// panels below stay put as events are switched on and off.
    pub event_lines: u32,
    pub summary_title: String,
    pub summary: Vec<StarforceRow>,
    /// Under the expectations; empty when there is nothing to add.
    pub summary_note: String,
    pub success_title: String,
    /// "약 87.3%", or what to do to see it.
    pub success_value: String,
    /// "정확하게는 86.9–87.6%"; empty without a budget.
    pub success_detail: String,
    /// True when there is no chance to show (no budget, or one that is not a number).
    pub success_dim: bool,
    pub quantiles: TextTable,
    pub range_note: String,
    pub choices: TextTable,
    pub choices_note: String,
    pub chart_title: String,
    pub chart: String,
}

/// One solved case. The page keeps it while only the budget changes, so that does not
/// re-solve.
#[wasm_bindgen]
pub struct StarforceItem {
    case: Case,
    solved: Solved,
    /// The quantile table, computed with the case.
    rows: Vec<(f64, Range)>,
}

fn build_error(case: &Case, error: BuildError) -> String {
    match error {
        BuildError::UnknownLevel(level) => view::bad_level(level),
        BuildError::BadRange => view::bad_range(case),
        BuildError::CannotDestroy(star) => view::cannot_destroy(star),
    }
}

fn cell(text: String, role: &str) -> TextCell {
    TextCell { text, role: role.into() }
}

#[wasm_bindgen]
impl StarforceItem {
    /// Solve the case the page's answers describe (`key=value` lines, the keys of
    /// `starforce_fields`; the budget is read by `report`).
    #[wasm_bindgen(constructor)]
    pub fn new(answers: &str) -> Result<StarforceItem, String> {
        let pairs = answer_lines(answers);
        let case = case(&pairs)?;
        let solved = Solved::new(tables(), &case).map_err(|error| build_error(&case, error))?;
        let rows = solved.quantiles();
        Ok(StarforceItem { case, solved, rows })
    }

    /// The result for a budget typed in meso (empty for none).
    pub fn report(&self, budget: &str) -> StarforceReport {
        let tables = tables();
        let chance = parse_meso(budget).map(|b| (b, self.solved.success(b)));
        let (success_value, success_detail) = view::success_lines(budget, chance.as_ref().map(|(_, c)| c));
        let header = view::header(tables, &self.case);
        let top = tables.max_star(self.case.level).expect("a solved level");
        // a choice taken is emphasised, one not taken (or none to take) shown as switched off
        let choice_cells = view::choice_rows(&self.solved.choices(tables), top)
            .into_iter()
            .flat_map(|row| {
                let [star, protect, recover] = row.cells;
                let role = |on: Option<bool>| if !row.dim && on == Some(true) { "emphasis" } else { "off" };
                let star_role = if row.dim { "off" } else { "star" };
                [cell(star, star_role), cell(protect, role(row.on[0])), cell(recover, role(row.on[1]))]
            })
            .collect();
        let quantile_cells = view::quantile_rows(&self.rows)
            .into_iter()
            .flat_map(|[q, about, exact]| [cell(q, "label"), cell(about, "emphasis"), cell(exact, "number")])
            .collect();
        StarforceReport {
            goal_label: view::GOAL.into(),
            goal: header.goal.into_iter().map(|(text, star)| cell(text, if star { "star" } else { "" })).collect(),
            events_label: view::EVENTS.into(),
            events: header.events,
            event_lines: view::event_labels(tables).len() as u32,
            summary_title: view::SUMMARY_TITLE.into(),
            summary: view::summary(&self.solved)
                .into_iter()
                .map(|(label, value, emphasis)| StarforceRow { label, value, emphasis })
                .collect(),
            summary_note: view::shape_note(&self.solved),
            success_title: view::SUCCESS_TITLE.into(),
            success_value,
            success_detail,
            success_dim: chance.is_none(),
            quantiles: TextTable {
                title: view::QUANTILE_TITLE.into(),
                headers: view::QUANTILE_HEADERS.map(String::from).to_vec(),
                cells: quantile_cells,
            },
            range_note: view::RANGE_NOTE.into(),
            choices: TextTable {
                title: view::CHOICE_TITLE.into(),
                headers: view::CHOICE_HEADERS.map(String::from).to_vec(),
                cells: choice_cells,
            },
            choices_note: view::CHOICES_NOTE.into(),
            chart_title: view::CHART_TITLE.into(),
            chart: starforce::chart::success_chart(&self.solved, &self.rows, chance),
        }
    }
}
