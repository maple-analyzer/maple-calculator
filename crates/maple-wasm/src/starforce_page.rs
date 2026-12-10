//! 스타포스 for the website: the questions, and the result screen as text from
//! `starforce::view`. The page lays it out; every word and number is written on the Rust side.
//!
//! The form always has the same questions, so it keeps its shape: those that do not apply
//! (protection at a star the item never attempts, a destroyed start where nothing breaks) are
//! shown disabled, and the star lists keep every star, the ones the item cannot have disabled.

use std::sync::OnceLock;

use wasm_bindgen::prelude::wasm_bindgen;

use starforce::data::Tables;
use starforce::format::parse_meso;
use starforce::game::{self, BuildError, Case, Mvp};
use starforce::report::{Range, Solved};
use starforce::view;

use crate::field::{Choice, Field, Pair, TextCell, TextTable, answer, answer_lines, is_on, parsed};

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(Tables::load)
}

/// The highest star any item reaches: the star lists run up to it.
fn highest(tables: &Tables) -> usize {
    tables.max_star.iter().map(|&(_, top)| top).max().expect("a level")
}

/// The first star an attempt can destroy at.
fn first_destroyable(tables: &Tables) -> usize {
    tables.attempts.iter().position(|row| !row.destroy_ratio.is_zero()).expect("a destroyable star")
}

fn protect_stars(tables: &Tables) -> std::ops::RangeInclusive<usize> {
    tables.rule_star("protect_min_star")..=tables.rule_star("protect_max_star")
}

fn protect_key(star: usize) -> String {
    format!("protect{star}")
}

fn flags() -> Vec<(String, String)> {
    view::FLAG_CHOICES.iter().map(|(label, on)| (label.to_string(), on.to_string())).collect()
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

/// The questions in order, given the answers so far as `key=value` lines.
#[wasm_bindgen]
pub fn starforce_fields(answers: &str) -> Vec<Field> {
    let tables = tables();
    let pairs = answer_lines(answers);
    let (level, start, target) = stars(&pairs);
    let top = tables.max_star(level).unwrap_or_else(|| highest(tables));
    let sure = is_on(&pairs, "sure_success");
    let hint = |key: &str| view::amount_hint(answer(&pairs, key).unwrap_or_default());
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
        star_list("start", view::START, 0..highest(tables), &|s| s < top)
            .starting_at(view::START_DEFAULT.to_string())
            .half(),
        // the default target must be one the list offers, or a fallback would land on a closed one
        star_list("target", view::TARGET, 1..highest(tables) + 1, &|s| s > start && s <= top)
            .starting_at(view::TARGET_DEFAULT.clamp((start + 1).min(top), top).to_string())
            .half(),
        Field::decimal("spare", view::SPARE, String::new()).half().hinted(hint("spare")),
        Field::decimal("budget", view::BUDGET, String::new()).half().hinted(hint("budget")),
        Field::pick("destroyed", view::DESTROYED, flags()).asked_when(destroyed_asked),
        Field::heading("events", view::EVENTS).spaced_when(true),
    ];
    for (key, label) in view::event_labels(tables) {
        fields.push(Field::pick(key, &label, flags()).half());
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
    fields.push(Field::pick("pc_room", &view::pc_room_label(tables), flags()).half());
    fields.push(Field::note("discounts_note", &view::discounts_note(tables)));
    fields.push(Field::heading("choices", view::CHOICES).spaced_when(true));
    let protect_choices = || view::PROTECT_CHOICES.iter().map(|(label, key)| (label.to_string(), key.to_string()));
    for star in protect_stars(tables) {
        let sure_here = sure && tables.attempts[star].sure_event;
        let asked = star < target && star < top && !sure_here;
        fields.push(Field::pick(&protect_key(star), &view::protect_label(star), protect_choices()).asked_when(asked));
    }
    let recover_choices = view::RECOVER_CHOICES.iter().map(|(label, key)| (label.to_string(), key.to_string()));
    // something can break on the way (with the events on; by the tables alone while another
    // answer is not readable), or already has (read only while that is asked)
    let breaks = case(&pairs).map_or(target > first_destroyable(tables), |case| {
        (start..target.min(top)).any(|star| !game::destroy_chance(tables, &case, star).is_zero())
    });
    let destroyable = breaks || (destroyed_asked && is_on(&pairs, "destroyed"));
    fields.push(Field::pick("recover", view::RECOVER, recover_choices).asked_when(destroyable));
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
    case.discount = is_on(pairs, "discount");
    case.sunday = is_on(pairs, "sunday");
    case.plus_one = is_on(pairs, "plus_one");
    case.sure_success = is_on(pairs, "sure_success");
    case.recovery_discount = is_on(pairs, "recovery_discount");
    case.pc_room = is_on(pairs, "pc_room");
    case.mvp = view::mvp_choices(tables)
        .into_iter()
        .map(|(_, mvp)| mvp)
        .find(|mvp| answer(pairs, "mvp") == Some(mvp_key(*mvp)))
        .unwrap_or(Mvp::None);
    let fixed = |key: &str| match answer(pairs, key) {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    };
    case.protect = protect_stars(tables).filter_map(|star| fixed(&protect_key(star)).map(|on| (star, on))).collect();
    if let Some(on) = fixed("recover") {
        case.recover = (first_destroyable(tables)..highest(tables)).map(|star| (star, on)).collect();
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
    /// The events row's value has one event to a line.
    pub header: Vec<Pair>,
    /// The most lines the events row can have: the page keeps that much room for it, so the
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
        let budget = budget.trim();
        let parsed = (!budget.is_empty()).then(|| parse_meso(budget));
        let chance = parsed.flatten().map(|b| (b, self.solved.success(b)));
        let (success_value, success_detail) = match (parsed, chance) {
            (_, Some((_, range))) => view::success_text(&range),
            (Some(None), _) => (view::bad_amount(view::BUDGET, budget), String::new()),
            _ => (view::NO_BUDGET.to_string(), String::new()),
        };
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
        let ninety_nine = self.rows.last().map_or(0.0, |(_, r)| if r.estimate.is_finite() { r.estimate } else { r.lo });
        StarforceReport {
            header: view::header(tables, &self.case).into_iter().map(Pair::from).collect(),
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
            chart: starforce::chart::success_chart(&self.solved, ninety_nine, chance),
        }
    }
}
