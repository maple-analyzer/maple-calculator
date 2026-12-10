//! What the page says, as plain text: every label, title and formatted number, once. The
//! website lays these out and colours them; it writes no words of its own.
//!
//! Numbers of the game in a label (attempts, the event) are read from `data/*.csv`.

use crate::data::Tables;
use crate::format::{BadAmount, amount_or, count, full_meso, level, meso, percent, whole_percent};
use crate::game::{Case, CaseError, Goal};
use crate::report::Solved;
use crate::strategy::{KINDS, Kind};

// The questions.
pub const GOAL_MAIN: &str = "목표 메인 레벨";
pub const GOAL_SUB: &str = "목표 서브 레벨";
/// The goal the page opens with.
pub const GOAL_MAIN_DEFAULT: usize = 10;
pub const GOAL_SUB_DEFAULT: usize = 7;
pub const FRAGMENT: &str = "조각 1개 가격 (메소)";
/// A fragment's price the page opens with: a market price, not a game number.
pub const FRAGMENT_DEFAULT: i64 = 7_000_000;

/// The case at the default prices (the fragment's above, the reset's from `rules.csv`).
pub fn default_case(tables: &Tables, goal: Goal, event: bool) -> Case {
    Case { goal, fragment_meso: FRAGMENT_DEFAULT as f64, reset_meso: tables.reset_meso as f64, event }
}
pub const RESET: &str = "초기화 비용 (메소)";
pub const SUB_NOTE: &str = "서브 옵션은 둘 중 높은 쪽만 봐요. 옵션 종류는 언제든 바꿀 수 있어서 순서는 상관없어요.";
pub const EVENTS: &str = "이벤트";
/// The answers to an on/off question: (label, on).
pub const FLAG_CHOICES: [(&str, bool); 2] = [("X", false), ("O", true)];

/// A goal level's choice: "7레벨 이상", or "상관없음" for 0.
pub fn goal_choice(level: usize) -> String {
    if level == 0 { "상관없음".to_string() } else { format!("{level}레벨 이상") }
}

/// The event's name: "메인 5레벨부터 메인 확률 20% 증가".
pub fn event_label(tables: &Tables) -> String {
    format!("메인 {}레벨부터 메인 확률 {} 증가", tables.event_min_level, whole_percent(tables.event_factor - 1.0))
}

// Errors.
fn unreachable(tables: &Tables, case: &Case) -> String {
    format!("메인 {}레벨, 서브 {}레벨은 한 판({}번)에 이룰 수 없어요", case.goal.main, case.goal.sub, tables.attempts)
}

pub fn case_error(tables: &Tables, case: &Case, error: CaseError) -> String {
    match error {
        CaseError::Unreachable => unreachable(tables, case),
    }
}

/// Why an amount does not read, as its hint says it.
fn amount_problem(error: BadAmount) -> &'static str {
    match error {
        BadAmount::NotNumber => "숫자만 쓸 수 있어요",
        BadAmount::TooLarge => "너무 큰 금액이에요",
    }
}

pub fn bad_amount(what: &str, error: BadAmount) -> String {
    format!("{what}: {}", amount_problem(error))
}

/// Under an amount of meso: the amount written out ("700만 메소"), the default's while the
/// box is empty, or why it does not read.
pub fn amount_hint(text: &str, default: i64) -> String {
    amount_or(text, default).map_or_else(|e| amount_problem(e).to_string(), full_meso)
}

/// The button under the form: the result is worked out only when it is pressed.
pub const CALCULATE: &str = "계산하기";

// The result.
/// Shown before the first calculation.
pub const WAITING: &str = "값을 고르고 계산하기를 눌러 주세요.";
/// Shown over a result whose answers have changed since.
pub const STALE: &str = "값이 바뀌었어요. 계산하기를 누르면 다시 계산해요.";
pub const GOAL: &str = "목표";
pub const PRICES: &str = "가격";
const NO_EVENTS: &str = "없음";

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Naive => "무지성",
        Kind::Doomed => "불가능하면 초기화",
        Kind::Optimal => "최적",
    }
}

/// What each strategy does, one line each.
pub fn kind_notes(tables: &Tables) -> Vec<String> {
    let after = tables.reset_after;
    KINDS
        .iter()
        .map(|&kind| {
            let does = match kind {
                Kind::Naive => {
                    format!("목표를 이루거나 {}번을 다 쓸 때까지 강화하고, 못 이루면 초기화해요.", tables.attempts)
                }
                Kind::Doomed => format!("{after}번 이후, 남은 횟수로 목표를 이룰 수 없게 되면 바로 초기화해요."),
                Kind::Optimal => format!("{after}번 이후, 초기화하는 쪽이 기대 비용이 적으면 초기화해요."),
            };
            format!("{}: {does}", kind_name(kind))
        })
        .collect()
}

/// The header's lines: (label, value).
pub fn header(tables: &Tables, case: &Case) -> Vec<(String, String)> {
    let goal = case.goal;
    let mut parts = Vec::new();
    if goal.main > 0 {
        parts.push(format!("메인 {}", goal_choice(goal.main)));
    }
    if goal.sub > 0 {
        parts.push(format!("서브 {}", goal_choice(goal.sub)));
    }
    let goal_text = if parts.is_empty() { goal_choice(0) } else { parts.join(" · ") };
    let prices =
        format!("조각 {} · 초기화 {}", full_meso(case.fragment_meso as i64), full_meso(case.reset_meso as i64));
    let events = if case.event { event_label(tables) } else { NO_EVENTS.to_string() };
    vec![(GOAL.into(), goal_text), (PRICES.into(), prices), (EVENTS.into(), events)]
}

/// A row of a strategy table: its label, one value per strategy (in `KINDS` order), and
/// whether it is the row to read first.
pub struct Row {
    pub label: String,
    pub values: [String; 3],
    pub emphasis: bool,
}

fn row(label: &str, emphasis: bool, value: impl Fn(Kind) -> String) -> Row {
    Row { label: label.into(), values: KINDS.map(value), emphasis }
}

/// The column headers: none over the row labels, then the strategies.
pub fn headers() -> Vec<String> {
    std::iter::once(String::new()).chain(KINDS.iter().map(|&k| kind_name(k).to_string())).collect()
}

pub const COST_TITLE: &str = "목표까지 드는 비용 (기대값)";
pub const COST_NOTE: &str =
    "목표를 이루면 바로 멈출 때의 기대값이에요. 총 비용은 조각을 메소로 바꾼 값에 초기화 비용을 더한 거예요.";

pub fn cost_rows(solved: &Solved) -> Vec<Row> {
    let out = |k: Kind| *solved.outcome(k);
    let naive = out(Kind::Naive).meso;
    vec![
        row("총 비용", true, |k| meso(out(k).meso)),
        row("조각", false, |k| count(out(k).fragments, "개")),
        row("초기화", false, |k| count(out(k).resets, "번")),
        row("강화 시도", false, |k| count(out(k).attempts, "번")),
        row("무지성 대비 비용", false, |k| if naive > 0.0 { percent(out(k).meso / naive) } else { "-".into() }),
        row("한 판 성공 확률", false, |k| percent(out(k).round_success)),
    ]
}

pub fn finish_title(tables: &Tables) -> String {
    format!("목표를 이룬 뒤 {}번까지 마저 강화하면", tables.attempts)
}

pub const FINISH_NOTE: &str =
    "목표를 이룬 판에서 남은 강화를 다 할 때의 기대값이에요. 서브 레벨은 높은 쪽과 낮은 쪽으로 나눠 보여줘요.";

pub fn finish_rows(solved: &Solved) -> Vec<Row> {
    let out = |k: Kind| *solved.outcome(k);
    let price = solved.model.case.fragment_meso;
    vec![
        row("추가 조각", true, |k| count(out(k).finish_fragments, "개")),
        row("추가 비용", false, |k| meso(out(k).finish_fragments * price)),
        row("최종 메인 레벨", false, |k| level(out(k).final_levels[0])),
        row("최종 서브 레벨 (높은 쪽)", false, |k| level(out(k).final_levels[1])),
        row("최종 서브 레벨 (낮은 쪽)", false, |k| level(out(k).final_levels[2])),
    ]
}

/// Everything a result screen shows, as text: the check `just wasm-check` compares.
pub fn dump(tables: &Tables, solved: &Solved) -> String {
    let mut text = String::new();
    for (label, value) in header(tables, &solved.model.case) {
        text += &format!("{label}: {value}\n");
    }
    for (title, rows) in [(COST_TITLE.to_string(), cost_rows(solved)), (finish_title(tables), finish_rows(solved))] {
        text += &format!("{title}\n{}\n", headers().join(" | "));
        for r in rows {
            text += &format!("{} | {}\n", r.label, r.values.join(" | "));
        }
    }
    text
}
