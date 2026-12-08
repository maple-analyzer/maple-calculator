//! 주문의 흔적 for the website: the questions, and the result screen as text from `jh::view`.
//! The page lays it out; every word and number is written on the Rust side.

use wasm_bindgen::prelude::wasm_bindgen;

use jh::config::{MAX_FREE_ITEMS, kind_labels};
use jh::report::{SolvedItem, build_report};
use jh::solver::Action;
use jh::view;

use crate::field::{Field, Pair};
use crate::jh_config;

/// The name the page styles an action by.
fn action_key(action: Action) -> &'static str {
    match action {
        Action::Attempt => "attempt",
        Action::White => "white",
        Action::Innocent => "innocent",
        Action::Done => "done",
    }
}

fn flags(first: bool) -> Vec<(String, String)> {
    [first, !first].into_iter().map(|flag| (view::on_off(flag).to_string(), flag.to_string())).collect()
}

fn bonus(cap_key: &str) -> Vec<(String, String)> {
    (0..=jh::data::bonus_cap(cap_key) as usize)
        .rev()
        .map(|points| (view::bonus_label(points), points.to_string()))
        .collect()
}

/// The questions in order. Two lists depend on earlier answers: the levels on `part`, the
/// failures on `part` and `succ`. An unknown `part` or a `succ` over the slots falls back to
/// the first choice, so the page can ask before anything is answered.
#[wasm_bindgen]
pub fn jh_fields(part: &str, succ: usize) -> Vec<Field> {
    let parts = jh::data::part_names();
    let part = parts.iter().copied().find(|name| *name == part).unwrap_or(parts[0]);
    let loaded = jh::data::load_part(part);
    let n_slots = loaded.n_slots;
    let succ = if succ <= n_slots { succ } else { 0 };
    let top = n_slots - succ;
    vec![
        Field::pick("part", view::PART, parts.iter().map(|name| (name.to_string(), name.to_string()))),
        // Lists the player usually picks from the top end are shown highest first, as in the TUI.
        Field::pick(
            "level",
            view::LEVEL,
            jh::data::levels(&loaded).into_iter().rev().map(|level| (level.to_string(), level.to_string())),
        ),
        Field::pick(
            "kind",
            view::KIND,
            kind_labels().into_iter().rev().map(|kind| (view::kind_label(kind), kind.to_string())),
        ),
        Field::pick("fever", view::FEVER, flags(true)),
        Field::pick("half", view::HALF, flags(true)),
        Field::pick(
            "ark",
            view::RESET_SCROLL,
            view::RESET_SCROLLS.into_iter().map(|(label, ark)| (label.to_string(), ark.to_string())),
        ),
        Field::pick("dexterity", view::DEXTERITY, bonus("dexterity")),
        Field::pick("guild", view::GUILD, bonus("guild")),
        Field::count("free_whites", view::FREE_WHITES, MAX_FREE_ITEMS, view::FREE_UNIT),
        Field::count("free_innocents", view::FREE_INNOCENTS, MAX_FREE_ITEMS, view::FREE_UNIT),
        Field::pick("succ", view::SUCC, (0..=n_slots).map(|s| (view::succ_label(s), s.to_string()))),
        Field::pick("fail", view::FAIL, (0..=top).map(|f| (view::fail_label(f, top - f), f.to_string()))),
    ]
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct JhSummaryRow {
    pub label: String,
    pub value: String,
    pub emphasis: bool,
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct JhOptionRow {
    pub action: String,
    pub label: String,
    pub total: String,
    pub versus: String,
    pub best: bool,
}

/// One cell of the policy table. `action` is empty where the state cannot happen.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct JhPolicyCell {
    pub action: String,
    pub text: String,
    /// What a screen reader says for the cell.
    pub label: String,
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct JhLegendRow {
    pub action: String,
    pub mark: String,
    pub meaning: String,
}

/// The result screen, top to bottom.
#[wasm_bindgen(getter_with_clone)]
pub struct JhReport {
    pub succ: usize,
    pub fail: usize,
    pub header: Vec<Pair>,
    pub summary_title: String,
    pub summary: Vec<JhSummaryRow>,
    /// Shown instead of the options when the item is already complete; empty otherwise.
    pub complete: String,
    pub options_title: String,
    pub option_headers: Vec<String>,
    pub options: Vec<JhOptionRow>,
    pub policy_title: String,
    pub policy_corner: String,
    /// Rows and columns of the policy table: failures down, successes across.
    pub policy_size: usize,
    /// Row by row, `policy_size` cells each.
    pub policy: Vec<JhPolicyCell>,
    pub current_mark: String,
    pub current_meaning: String,
    pub legend: Vec<JhLegendRow>,
    /// The footnote under the policy table; empty when it does not apply.
    pub note: String,
}

/// One solved item. The page keeps it while only the state changes, so that does not
/// re-solve.
#[wasm_bindgen]
pub struct JhItem {
    solved: SolvedItem,
}

#[wasm_bindgen]
impl JhItem {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        part: &str,
        level: u32,
        kind: &str,
        fever: bool,
        half: bool,
        ark: bool,
        dexterity: u32,
        guild: u32,
        free_whites: usize,
        free_innocents: usize,
    ) -> Result<JhItem, String> {
        let config = jh_config(part, level, kind, fever, half, ark, dexterity + guild, free_whites, free_innocents)?;
        Ok(JhItem { solved: SolvedItem::new(config) })
    }

    pub fn report(&self, succ: usize, fail: usize) -> Result<JhReport, String> {
        let n_slots = self.solved.solution.params.n_slots;
        if succ + fail > n_slots {
            return Err(format!("{succ}성공 {fail}실패: 강화 횟수 {n_slots}회를 넘어요."));
        }
        let report = build_report(&self.solved, (succ, fail));
        let size = n_slots + 1;
        let policy = (0..size)
            .flat_map(|fail| (0..size).map(move |succ| (succ, fail)))
            .map(|(succ, fail)| match report.policy.get(&(succ, fail)) {
                Some(&action) => JhPolicyCell {
                    action: action_key(action).into(),
                    text: view::action_short(action).into(),
                    label: view::policy_cell_label(succ, fail, action),
                },
                None => JhPolicyCell { action: String::new(), text: String::new(), label: String::new() },
            })
            .collect();
        Ok(JhReport {
            succ,
            fail,
            header: view::header(&report).into_iter().map(|(label, value)| Pair { label, value }).collect(),
            summary_title: view::SUMMARY_TITLE.into(),
            summary: view::summary(&report)
                .into_iter()
                .map(|row| JhSummaryRow { label: row.label, value: row.value, emphasis: row.emphasis })
                .collect(),
            complete: if report.options.is_empty() { view::COMPLETE.into() } else { String::new() },
            options_title: view::options_title(&report),
            option_headers: view::OPTION_HEADERS.map(String::from).to_vec(),
            options: view::options(&report)
                .into_iter()
                .map(|row| JhOptionRow {
                    action: action_key(row.action).into(),
                    label: row.label,
                    total: row.total,
                    versus: row.versus,
                    best: row.best,
                })
                .collect(),
            policy_title: view::policy_title(&report),
            policy_corner: view::POLICY_CORNER.into(),
            policy_size: size,
            policy,
            current_mark: view::CURRENT_MARK.into(),
            current_meaning: view::CURRENT_MEANING.into(),
            legend: view::LEGEND
                .into_iter()
                .map(|(action, meaning)| JhLegendRow {
                    action: action_key(action).into(),
                    mark: view::action_short(action).into(),
                    meaning: meaning.into(),
                })
                .collect(),
            note: if view::has_free_items(&report) { view::FREE_ITEMS_NOTE.into() } else { String::new() },
        })
    }
}
