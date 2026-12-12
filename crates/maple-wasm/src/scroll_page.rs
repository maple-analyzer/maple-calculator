//! 주문서 for the website: 주흔작 and 놀긍작, the questions, and the result screen as text from
//! `scroll::view`. The page lays it out; every word and number is written on the Rust side.
//!
//! The form has four sections: what both methods ask, where the item stands now, then the
//! questions of the method picked. Those of the other method are hidden (a user decision,
//! 2026-12-12); the two methods' questions are layers over the same place, as tall as the
//! longer, so the button under the form stays put when the method changes. The state section
//! keeps its shape: the score is shown disabled for 주흔작.

use wasm_bindgen::prelude::wasm_bindgen;

use scroll::config::{
    CHAOS_STATS, ChaosConfig, MAX_CHAOS_FREE_ITEMS, MAX_FREE_ITEMS, Method, default_chaos_scroll, default_chaos_weight,
};
use scroll::format::{decimal, num, parse_decimal, parse_meso};
use scroll::report::{SolvedChaos, SolvedItem, build_chaos_report, build_report};
use scroll::solver::Action;
use scroll::view::{self, OptionRow, SummaryRow};

use crate::field::{CalculateWords, Choice, Field, Pair, answer, answer_lines, flags, is_on, parsed};
use crate::{known_text, scroll_config};

/// The name the page styles an action by ("done" is a page-wide class already).
fn action_key(action: Action) -> &'static str {
    match action {
        Action::Attempt => "attempt",
        Action::White => "white",
        Action::Innocent => "innocent",
        Action::Done => "done-action",
    }
}

/// What the page styles a 놀긍작 cell that resets below a score by.
const THRESHOLD: &str = "threshold";

fn bonus(cap_key: &str) -> Vec<(String, String)> {
    view::bonus_choices(cap_key).into_iter().map(|(label, points)| (label, points.to_string())).collect()
}

/// The number answered for `key`; 0 when it is missing or not a number.
fn number<T: std::str::FromStr + Default>(pairs: &[(&str, &str)], key: &str) -> T {
    parsed(pairs, key).unwrap_or_default()
}

fn method(pairs: &[(&str, &str)]) -> Method {
    answer(pairs, "method").and_then(Method::from_key).unwrap_or(Method::Trace)
}

/// Shown while an item is being solved.
#[wasm_bindgen]
pub fn scroll_busy() -> String {
    view::BUSY.into()
}

#[wasm_bindgen]
pub fn scroll_words() -> CalculateWords {
    CalculateWords::new(view::CALCULATE, view::WAITING, view::STALE)
}

/// A typed meso amount as the result writes it, when it reads.
fn written_meso(pairs: &[(&str, &str)], key: &str) -> Option<String> {
    parse_meso(answer(pairs, key).unwrap_or_default()).map(|price| num(price as f64))
}

/// The questions in order. Some lists depend on earlier answers: the parts open on the method,
/// the levels on the part, the failures on the part and the successes. `answers` are the
/// answers so far as `key=value` lines; an unknown or closed part, or successes over the
/// slots, fall back to the first choice, so the page can ask before anything is answered.
#[wasm_bindgen]
pub fn scroll_fields(answers: &str) -> Vec<Field> {
    let pairs = answer_lines(answers);
    let chaos = method(&pairs) == Method::Chaos;
    let parts = scroll::data::part_names();
    let open = |name: &str| !chaos || scroll::data::load_part(name).chaos;
    let part = answer(&pairs, "part")
        .and_then(|text| parts.iter().copied().find(|name| *name == text && open(name)))
        .or_else(|| parts.iter().copied().find(|name| open(name)))
        .expect("a part open to the method");
    let loaded = scroll::data::load_part(part);
    let n_slots = loaded.n_slots;
    let succ = parsed(&pairs, "succ").filter(|succ| *succ <= n_slots).unwrap_or(0);
    let top = n_slots - succ;
    let free_max = if chaos { MAX_CHAOS_FREE_ITEMS } else { MAX_FREE_ITEMS };
    let (rate, price) = default_chaos_scroll();
    let mut fields = vec![
        // what both methods ask
        Field::pick(
            "method",
            view::METHOD,
            view::method_choices().into_iter().map(|(label, method)| (label.to_string(), method.key().to_string())),
        ),
        Field::list(
            "part",
            view::PART,
            parts.iter().map(|name| Choice::new(name.to_string(), name.to_string()).open_when(open(name))),
        ),
        Field::pick("half", view::HALF, flags(&view::flag_choices())),
        Field::pick(
            "ark",
            view::RESET_SCROLL,
            view::RESET_SCROLLS.into_iter().map(|(label, ark)| (label.to_string(), ark.to_string())),
        ),
        Field::count("free_whites", view::FREE_WHITES, free_max, view::FREE_UNIT),
        Field::count("free_innocents", view::FREE_INNOCENTS, free_max, view::FREE_UNIT),
        // where the item stands
        Field::divider("state"),
        // How many slots and failures fit depends on the part and the successes, so these are
        // never laid out as buttons.
        Field::list("succ", view::SUCC, (0..=n_slots).map(|s| Choice::new(view::succ_label(s), s.to_string()))).half(),
        Field::list("fail", view::FAIL, (0..=top).map(|f| Choice::new(view::fail_label(f, top - f), f.to_string())))
            .half(),
        Field::decimal("score", view::SCORE, "0".to_string()).asked_when(chaos),
        // the method's own questions
        Field::divider("method_questions"),
        Field::pick(
            "level",
            view::LEVEL,
            view::level_choices(&loaded).into_iter().map(|(label, level)| (label, level.to_string())),
        )
        .in_layer("trace", !chaos),
        Field::pick(
            "kind",
            view::KIND,
            view::kind_choices().into_iter().map(|(label, kind)| (label, kind.to_string())),
        )
        .in_layer("trace", !chaos),
        Field::pick("fever", view::FEVER, flags(&view::flag_choices())).in_layer("trace", !chaos),
        Field::pick("dexterity", view::DEXTERITY, bonus("dexterity")).in_layer("trace", !chaos),
        Field::pick("guild", view::GUILD, bonus("guild")).in_layer("trace", !chaos),
        Field::decimal("chaos_rate", view::CHAOS_RATE, decimal(rate)).half().in_layer("chaos", chaos),
        Field::decimal("chaos_price", view::CHAOS_PRICE, num(price as f64))
            .grouped()
            .written_as(written_meso(&pairs, "chaos_price"))
            .half()
            .in_layer("chaos", chaos),
        Field::decimal("trace_price", view::TRACE_PRICE, String::new())
            .grouped()
            .written_as(written_meso(&pairs, "trace_price"))
            .in_layer("chaos", chaos),
        Field::heading("weights", view::WEIGHTS).in_layer("chaos", chaos),
    ];
    for stat in CHAOS_STATS {
        let initial = decimal(default_chaos_weight(stat));
        fields.push(Field::decimal(stat, view::stat_label(stat), initial).half().in_layer("chaos", chaos));
    }
    fields.push(Field::decimal("target", view::TARGET, String::new()).in_layer("chaos", chaos));
    fields
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct ScrollSummaryRow {
    pub label: String,
    pub value: String,
    pub emphasis: bool,
}

impl From<SummaryRow> for ScrollSummaryRow {
    fn from(row: SummaryRow) -> Self {
        Self { label: row.label, value: row.value, emphasis: row.emphasis }
    }
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct ScrollOptionRow {
    pub action: String,
    pub label: String,
    pub total: String,
    pub versus: String,
    pub best: bool,
    /// False for a choice that cannot be made now; its row is dimmed.
    pub available: bool,
}

impl From<OptionRow> for ScrollOptionRow {
    fn from(row: OptionRow) -> Self {
        Self {
            action: action_key(row.action).into(),
            label: row.label,
            total: row.total,
            versus: row.versus,
            best: row.best,
            available: row.available,
        }
    }
}

/// One cell of the policy table. `action` is empty where the state cannot happen.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, Default)]
pub struct ScrollPolicyCell {
    pub action: String,
    /// The word shown; the current state's cell carries the mark.
    pub text: String,
    /// The word as the current state's cell shows it: the widest the cell ever is.
    pub marked: String,
    /// What a screen reader says for the cell.
    pub label: String,
    /// Whether the state cannot happen, shown dim.
    pub dim: bool,
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct ScrollLegendRow {
    pub action: String,
    pub mark: String,
    pub meaning: String,
}

/// The result screen, top to bottom. Both methods fill the same fields.
#[wasm_bindgen(getter_with_clone)]
pub struct ScrollReport {
    pub succ: usize,
    pub fail: usize,
    pub header: Vec<Pair>,
    pub summary_title: String,
    pub summary: Vec<ScrollSummaryRow>,
    /// Shown instead of the options when the item is already done; empty otherwise.
    pub complete: String,
    pub options_title: String,
    pub option_headers: Vec<String>,
    pub options: Vec<ScrollOptionRow>,
    pub policy_title: String,
    pub policy_corner: String,
    /// Rows and columns of the policy table: failures down, successes across.
    pub policy_size: usize,
    /// Row by row, `policy_size` cells each.
    pub policy: Vec<ScrollPolicyCell>,
    pub current_mark: String,
    pub current_meaning: String,
    pub legend: Vec<ScrollLegendRow>,
    /// The footnotes under the policy table, one paragraph each.
    pub notes: Vec<String>,
    /// 놀긍작: the score to keep when a policy cell with this many successes is picked, the
    /// typed one lowered to what they can have reached. Empty for 주흔작, which has no score.
    pub pick_scores: Vec<String>,
}

/// The policy table row by row; `cell` gives each (succ, fail), None where it cannot happen.
fn policy_cells(size: usize, cell: impl Fn(usize, usize) -> Option<ScrollPolicyCell>) -> Vec<ScrollPolicyCell> {
    (0..size)
        .flat_map(|fail| (0..size).map(move |succ| (succ, fail)))
        .map(|(succ, fail)| cell(succ, fail).unwrap_or_default())
        .collect()
}

enum Solved {
    Trace(SolvedItem),
    Chaos(Box<SolvedChaos>),
}

/// One solved item. The page keeps it while only the state changes, so that does not
/// re-solve.
#[wasm_bindgen]
pub struct ScrollItem {
    solved: Solved,
}

/// A typed decimal (thousandths): `default` while empty, an error naming the question when it
/// cannot be read.
fn typed_decimal(pairs: &[(&str, &str)], key: &str, label: &str, default: i64) -> Result<i64, String> {
    match answer(pairs, key).map(str::trim) {
        None | Some("") => Ok(default),
        Some(text) => parse_decimal(text).ok_or_else(|| view::bad_number(label)),
    }
}

/// A typed meso amount: None while empty, an error naming the question when it cannot be read.
fn typed_meso(pairs: &[(&str, &str)], key: &str, label: &str) -> Result<Option<u64>, String> {
    match answer(pairs, key).map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) => parse_meso(text).map(Some).ok_or_else(|| view::bad_number(label)),
    }
}

fn chaos_config(pairs: &[(&str, &str)]) -> Result<ChaosConfig, String> {
    let parts = scroll::data::part_names();
    let part = known_text(&parts, answer(pairs, "part").unwrap_or_default(), view::PART)?;
    if !scroll::data::load_part(part).chaos {
        return Err(view::not_for_chaos(part));
    }
    let trace_price =
        typed_meso(pairs, "trace_price", view::TRACE_PRICE)?.ok_or_else(|| view::NEED_TRACE_PRICE.to_string())?;
    // A cleared rate or price is the 놀긍 of the data, as the form starts.
    let (rate, price) = default_chaos_scroll();
    let rate = typed_decimal(pairs, "chaos_rate", view::CHAOS_RATE, rate)?;
    let price = typed_meso(pairs, "chaos_price", view::CHAOS_PRICE)?.unwrap_or(price);
    let (free_whites, free_innocents) = (number(pairs, "free_whites"), number(pairs, "free_innocents"));
    if free_whites > MAX_CHAOS_FREE_ITEMS || free_innocents > MAX_CHAOS_FREE_ITEMS {
        return Err(view::too_many_chaos_free_items(MAX_CHAOS_FREE_ITEMS));
    }
    let mut weights = [0; CHAOS_STATS.len()];
    for (weight, stat) in weights.iter_mut().zip(CHAOS_STATS) {
        // An unanswered weight is 0: the page sends every weight it asks.
        *weight = typed_decimal(pairs, stat, view::stat_label(stat), 0)?;
    }
    Ok(ChaosConfig {
        part,
        half: is_on(pairs, "half"),
        ark: is_on(pairs, "ark"),
        rate,
        price,
        trace_price,
        free_whites,
        free_innocents,
        weights,
        target: typed_decimal(pairs, "target", view::TARGET, 0)?,
    })
}

#[wasm_bindgen]
impl ScrollItem {
    /// Solve the item the page's answers describe (`key=value` lines, the keys of
    /// `scroll_fields`, the state's left out).
    #[wasm_bindgen(constructor)]
    pub fn new(answers: &str) -> Result<ScrollItem, String> {
        let pairs = answer_lines(answers);
        let solved = match method(&pairs) {
            Method::Trace => {
                let flag = |key: &str| is_on(&pairs, key);
                let config = scroll_config(
                    answer(&pairs, "part").unwrap_or_default(),
                    number(&pairs, "level"),
                    answer(&pairs, "kind").unwrap_or_default(),
                    flag("fever"),
                    flag("half"),
                    flag("ark"),
                    number::<u32>(&pairs, "dexterity") + number::<u32>(&pairs, "guild"),
                    number(&pairs, "free_whites"),
                    number(&pairs, "free_innocents"),
                )?;
                Solved::Trace(SolvedItem::new(config))
            }
            Method::Chaos => {
                let config = chaos_config(&pairs)?;
                let (target, n_slots) = (config.target, scroll::data::load_part(config.part).n_slots);
                Solved::Chaos(Box::new(
                    SolvedChaos::new(config).map_err(|error| view::chaos_error(&error, target, n_slots))?,
                ))
            }
        };
        Ok(ScrollItem { solved })
    }

    /// The result at a state; `score` is the typed current score, read only for 놀긍작.
    pub fn report(&self, succ: usize, fail: usize, score: &str) -> Result<ScrollReport, String> {
        match &self.solved {
            Solved::Trace(item) => trace_report(item, succ, fail),
            Solved::Chaos(item) => {
                let score = match score.trim() {
                    "" => 0,
                    text => parse_decimal(text).ok_or_else(|| view::bad_number(view::SCORE))?,
                };
                chaos_report(item, succ, fail, score)
            }
        }
    }
}

fn trace_report(item: &SolvedItem, succ: usize, fail: usize) -> Result<ScrollReport, String> {
    let n_slots = item.solution.params.n_slots;
    if succ + fail > n_slots {
        return Err(view::bad_state(succ, fail, n_slots));
    }
    let report = build_report(item, (succ, fail));
    let size = n_slots + 1;
    let policy = policy_cells(size, |succ, fail| {
        report.policy.get(&(succ, fail)).map(|&action| ScrollPolicyCell {
            action: action_key(action).into(),
            text: view::policy_cell(action, (succ, fail) == report.state),
            marked: view::policy_cell(action, true),
            label: view::policy_cell_label(succ, fail, action),
            dim: false,
        })
    });
    Ok(ScrollReport {
        succ,
        fail,
        header: view::header(&report).into_iter().map(Pair::from).collect(),
        summary_title: view::SUMMARY_TITLE.into(),
        summary: view::summary(&report).into_iter().map(ScrollSummaryRow::from).collect(),
        complete: if report.options.is_empty() { view::COMPLETE.into() } else { String::new() },
        options_title: view::options_title(&report),
        option_headers: view::OPTION_HEADERS.map(String::from).to_vec(),
        options: view::options(&report).into_iter().map(ScrollOptionRow::from).collect(),
        policy_title: view::policy_title(&report),
        policy_corner: view::POLICY_CORNER.into(),
        policy_size: size,
        policy,
        current_mark: view::CURRENT_MARK.into(),
        current_meaning: view::CURRENT_MEANING.into(),
        legend: view::LEGEND
            .into_iter()
            .map(|(action, meaning)| ScrollLegendRow {
                action: action_key(action).into(),
                mark: view::action_short(action).into(),
                meaning: meaning.into(),
            })
            .collect(),
        notes: [view::free_items_note(report.params.free_whites, report.params.free_innocents)]
            .into_iter()
            .filter(|note| !note.is_empty())
            .map(String::from)
            .collect(),
        pick_scores: Vec::new(),
    })
}

fn chaos_report(item: &SolvedChaos, succ: usize, fail: usize, score: i64) -> Result<ScrollReport, String> {
    let report =
        build_chaos_report(item, succ, fail, score).map_err(|error| view::chaos_state_error(&error, succ, fail))?;
    let n_slots = item.goal.params.n_slots;
    let size = n_slots + 1;
    let policy = policy_cells(size, |s, f| {
        (s + f <= n_slots).then(|| {
            let cell = view::chaos_policy_cell(item, s, f, (s, f) == (succ, fail));
            ScrollPolicyCell {
                action: if cell.threshold { THRESHOLD.into() } else { action_key(cell.action).into() },
                text: cell.text,
                marked: cell.marked,
                label: cell.label,
                dim: cell.dim,
            }
        })
    });
    Ok(ScrollReport {
        succ,
        fail,
        header: view::chaos_header(item).into_iter().map(Pair::from).collect(),
        summary_title: view::CHAOS_SUMMARY_TITLE.into(),
        summary: view::chaos_summary(&report).into_iter().map(ScrollSummaryRow::from).collect(),
        complete: if report.reached() { view::REACHED.into() } else { String::new() },
        options_title: view::chaos_options_title(&report),
        option_headers: view::CHAOS_OPTION_HEADERS.map(String::from).to_vec(),
        options: view::chaos_options(&report).into_iter().map(ScrollOptionRow::from).collect(),
        policy_title: view::CHAOS_POLICY_TITLE.into(),
        policy_corner: view::POLICY_CORNER.into(),
        policy_size: size,
        policy,
        current_mark: view::CURRENT_MARK.into(),
        current_meaning: view::CURRENT_MEANING.into(),
        legend: view::chaos_legend()
            .into_iter()
            .map(|(action, mark, meaning)| ScrollLegendRow {
                action: action.map_or(THRESHOLD, action_key).into(),
                mark,
                meaning,
            })
            .collect(),
        notes: view::chaos_policy_notes(item).into_iter().map(String::from).collect(),
        // A score at the target stands with any successes that can have reached it: the item is done.
        pick_scores: (0..=n_slots)
            .map(|s| {
                let stands = report.reached() && item.solution.reaches_target(s);
                decimal(if stands { score } else { score.min(item.reach_score(s)) })
            })
            .collect(),
    })
}
