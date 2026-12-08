//! 주문의 흔적 for the website: the questions, and the result screen as text from `jh::view`.
//! The page lays it out; every word and number is written on the Rust side.

use wasm_bindgen::prelude::wasm_bindgen;

use jh::config::{MAX_FREE_ITEMS, kind_labels};
use jh::report::{SolvedItem, build_report};
use jh::solver::Action;
use jh::view;

use crate::field::{Field, Pair, answer, answer_lines};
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

fn flags() -> Vec<(String, String)> {
    view::flag_choices().into_iter().map(|(label, flag)| (label.to_string(), flag.to_string())).collect()
}

fn bonus(cap_key: &str) -> Vec<(String, String)> {
    view::bonus_choices(cap_key).into_iter().map(|(label, points)| (label, points.to_string())).collect()
}

/// The number answered for `key`; 0 when it is missing or not a number.
fn number<T: std::str::FromStr + Default>(pairs: &[(&str, &str)], key: &str) -> T {
    answer(pairs, key).and_then(|text| text.parse().ok()).unwrap_or_default()
}

/// The questions in order. Two lists depend on earlier answers: the levels on `part`, the
/// failures on `part` and `succ`. `answers` are the answers so far as `key=value` lines; an
/// unknown `part` or a `succ` over the slots falls back to the first choice, so the page can
/// ask before anything is answered.
#[wasm_bindgen]
pub fn jh_fields(answers: &str) -> Vec<Field> {
    let pairs = answer_lines(answers);
    let parts = jh::data::part_names();
    let part = answer(&pairs, "part").and_then(|text| parts.iter().copied().find(|name| *name == text));
    let loaded = jh::data::load_part(part.unwrap_or(parts[0]));
    let n_slots = loaded.n_slots;
    let succ = Some(number::<usize>(&pairs, "succ")).filter(|succ| *succ <= n_slots).unwrap_or(0);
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
        Field::pick("fever", view::FEVER, flags()),
        Field::pick("half", view::HALF, flags()),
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
    /// False for a choice that cannot be made now; its row is dimmed.
    pub available: bool,
}

/// One cell of the policy table. `action` is empty where the state cannot happen.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, Default)]
pub struct JhPolicyCell {
    pub action: String,
    /// The word shown; the current state's cell carries the mark.
    pub text: String,
    /// The word as the current state's cell shows it: the widest the cell ever is.
    pub marked: String,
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
    /// Solve the item the page's answers describe (`key=value` lines, the keys of `jh_fields`).
    #[wasm_bindgen(constructor)]
    pub fn new(answers: &str) -> Result<JhItem, String> {
        let pairs = answer_lines(answers);
        let flag = |key: &str| answer(&pairs, key) == Some("true");
        let config = jh_config(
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
        Ok(JhItem { solved: SolvedItem::new(config) })
    }

    pub fn report(&self, succ: usize, fail: usize) -> Result<JhReport, String> {
        let n_slots = self.solved.solution.params.n_slots;
        if succ + fail > n_slots {
            return Err(view::bad_state(succ, fail, n_slots));
        }
        let report = build_report(&self.solved, (succ, fail));
        let size = n_slots + 1;
        let policy = (0..size)
            .flat_map(|fail| (0..size).map(move |succ| (succ, fail)))
            .map(|(succ, fail)| match report.policy.get(&(succ, fail)) {
                Some(&action) => JhPolicyCell {
                    action: action_key(action).into(),
                    text: view::policy_cell(action, (succ, fail) == report.state),
                    marked: view::policy_cell(action, true),
                    label: view::policy_cell_label(succ, fail, action),
                },
                None => JhPolicyCell::default(),
            })
            .collect();
        Ok(JhReport {
            succ,
            fail,
            header: view::header(&report).into_iter().map(Pair::from).collect(),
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
                    available: row.available,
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
