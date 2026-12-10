//! What the page says, as plain text: every label, title and formatted number, once. The
//! website lays these out and colours them; it writes no words of its own.
//!
//! Numbers of the game in a label (a discount, a star) are read from `data/*.csv`.

use crate::data::Tables;
use crate::format::{Toward, chance, count, full_meso, meso, parse_eok, percent};
use crate::game::{Case, Mvp};
use crate::ratio::Ratio;
use crate::report::{Choice, Range, Shape, Solved};

// The questions.
pub const LEVEL: &str = "아이템 레벨";
pub const START: &str = "현재 스타포스";
pub const TARGET: &str = "목표 스타포스";
pub const DESTROYED: &str = "지금 파괴된 상태";
pub const SPARE: &str = "노작 가격 (억 메소)";
/// Under the spare price while it is empty.
pub const SPARE_EMPTY: &str = "비우면 0으로 계산해요";
/// The item the page opens with.
pub const LEVEL_DEFAULT: u32 = 200;
pub const START_DEFAULT: usize = 12;
pub const TARGET_DEFAULT: usize = 22;
pub const BUDGET: &str = "예산 (억 메소)";
/// Under the budget while it is empty.
pub const BUDGET_EMPTY: &str = "비우면 확률을 생략해요";
pub const EVENTS: &str = "이벤트";
pub const DISCOUNTS: &str = "할인";
pub const MVP: &str = "MVP 등급";
pub const PC_ROOM: &str = "PC방";
pub const CHOICES: &str = "선택 고정";
pub const RECOVER: &str = "흔적 복구";
/// The answers to an on/off question: (label, on).
pub const FLAG_CHOICES: [(&str, bool); 2] = [("X", false), ("O", true)];
/// A choice fixed by the player, or left to the policy: (label, key).
pub const PROTECT_CHOICES: [(&str, &str); 3] = [("자동", "auto"), ("항상", "on"), ("안 함", "off")];
pub const RECOVER_CHOICES: [(&str, &str); 3] = [("자동", "auto"), ("항상", "on"), ("안 함", "off")];
pub const CHOICES_NOTE: &str = "자동은 기대 비용이 가장 적은 쪽을 골라요.";

fn whole_percent(r: Ratio) -> String {
    format!("{}%", (r.to_f64() * 100.0).round())
}

pub fn level_choices(tables: &Tables) -> Vec<(String, u32)> {
    tables.max_star.iter().rev().map(|&(level, _)| (format!("{level}제"), level)).collect()
}

pub fn star_label(star: usize) -> String {
    format!("{star}성")
}

pub fn protect_label(star: usize) -> String {
    format!("{star}성 파괴 방지")
}

/// The event questions: (key, label).
pub fn event_labels(tables: &Tables) -> Vec<(&'static str, String)> {
    let sure: Vec<String> =
        tables.attempts.iter().enumerate().filter(|(_, row)| row.sure_event).map(|(s, _)| s.to_string()).collect();
    vec![
        ("discount", format!("강화 비용 {} 할인", whole_percent(tables.rule("discount_event")))),
        (
            "sunday",
            format!(
                "{}성 이하 파괴 {} 감소",
                tables.rule_star("sunday_max_star"),
                whole_percent(Ratio::ONE - tables.rule("sunday_destroy_factor"))
            ),
        ),
        ("plus_one", format!("{}성 이하 1+1", tables.rule_star("plus_one_max_star"))),
        ("sure_success", format!("{}성 100% 성공", sure.join("·"))),
        ("recovery_discount", format!("복구 비용 {} 할인", whole_percent(tables.rule("recovery_discount_event")))),
    ]
}

/// The MVP grades: (label, grade).
pub fn mvp_choices(tables: &Tables) -> Vec<(String, Mvp)> {
    let grade = |name: &str, key: &str| format!("{name} ({})", whole_percent(tables.rule(key)));
    vec![
        ("없음".to_string(), Mvp::None),
        (grade("실버", "mvp_silver"), Mvp::Silver),
        (grade("골드", "mvp_gold"), Mvp::Gold),
        (grade("다이아 이상", "mvp_diamond"), Mvp::Diamond),
    ]
}

pub fn pc_room_label(tables: &Tables) -> String {
    format!("{PC_ROOM} ({})", whole_percent(tables.rule("pc_room")))
}

pub fn discounts_note(tables: &Tables) -> String {
    format!("MVP와 PC방 할인은 {}성 이하 강화에만 붙어요.", tables.rule_star("flat_discount_max_star"))
}

// Errors.
pub fn bad_level(level: u32) -> String {
    format!("{level}제 아이템은 계산할 수 없어요")
}

pub fn bad_range(case: &Case) -> String {
    format!("{}성에서 {}성으로는 계산할 수 없어요", case.start, case.target)
}

pub fn cannot_destroy(star: usize) -> String {
    format!("{star}성에서는 파괴되지 않아요")
}

pub fn bad_amount(what: &str, text: &str) -> String {
    format!("{what}: {text:?}는 숫자가 아니에요")
}

const NOT_A_NUMBER: &str = "숫자가 아니에요";

/// Under an amount typed in 억: the meso it means, written out ("300억 1790만 3212메소"),
/// or `empty` while nothing is typed.
pub fn amount_hint(text: &str, empty: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return empty.to_string();
    }
    parse_eok(text).map_or_else(|| NOT_A_NUMBER.to_string(), full_meso)
}

// The result.
/// Shown while a case is being solved.
pub const BUSY: &str = "계산 중이에요…";
pub const SUMMARY_TITLE: &str = "기대값";
pub const SUCCESS_TITLE: &str = "예산 안에 성공할 확률";
pub const NO_BUDGET: &str = "예산을 넣으면 보여줘요";
pub const QUANTILE_TITLE: &str = "성공까지 드는 비용";
pub const QUANTILE_HEADERS: [&str; 3] = ["성공 확률", "비용", "정확하게는"];
pub const CHOICE_TITLE: &str = "최적 선택";
pub const CHOICE_HEADERS: [&str; 3] = ["별", "파괴 방지", RECOVER];
pub const CHART_TITLE: &str = "예산별 성공 확률";
pub const CHART_X: &str = "예산 (메소)";
pub const CHART_Y: &str = "성공 확률";
pub const CHART_BUDGET: &str = "예산";
pub const RANGE_NOTE: &str =
    "비용은 칸 단위로 반올림해 계산해요. \"정확하게는\"은 반올림 오차를 모두 감안해도 참값이 들어 있는 범위예요.";
const NONE: &str = "-";
/// In place of a range that is a single value.
const EXACT: &str = "정확한 값이에요";

/// The dot on the figure at the expected cost.
pub fn mean_mark(cost: f64) -> String {
    format!("평균 {}", meso(cost, Toward::Nearest))
}

/// The header: the item and the goal, then the events on, one to a line.
pub fn header(tables: &Tables, case: &Case) -> Vec<(String, String)> {
    let start = if case.destroyed { format!("{}성 (파괴됨)", case.start) } else { star_label(case.start) };
    let mut rows = vec![("목표".to_string(), format!("{}제 {start} → {}", case.level, star_label(case.target)))];
    let on: Vec<String> = event_labels(tables)
        .into_iter()
        .filter(|(key, _)| match *key {
            "discount" => case.discount,
            "sunday" => case.sunday,
            "plus_one" => case.plus_one,
            "sure_success" => case.sure_success,
            _ => case.recovery_discount,
        })
        .map(|(_, label)| label)
        .collect();
    rows.push((EVENTS.to_string(), if on.is_empty() { "없음".to_string() } else { on.join("\n") }));
    rows
}

/// The expectations: (label, value, emphasis).
pub fn summary(solved: &Solved) -> Vec<(String, String, bool)> {
    let s = &solved.summary;
    vec![
        ("총 비용 (노작 포함)".to_string(), meso(s.cost, Toward::Nearest), true),
        ("메소".to_string(), meso(s.meso, Toward::Nearest), false),
        ("노작".to_string(), count(s.spare_items, "개"), false),
        ("파괴".to_string(), count(s.destroyed, "번"), false),
        ("강화 시도".to_string(), count(s.attempts, "번"), false),
    ]
}

/// "약 87.3%" and "정확하게는 86.9–87.6%".
pub fn success_text(range: &Range) -> (String, String) {
    if range.lo == range.hi {
        return (percent(range.estimate, Toward::Nearest), EXACT.to_string());
    }
    let about = format!("약 {}", percent(range.estimate, Toward::Nearest));
    let exact = format!("정확하게는 {}–{}", percent(range.lo, Toward::Down), percent(range.hi, Toward::Up));
    (about, exact)
}

fn meso_range(range: &Range) -> (String, String) {
    let about = if range.estimate.is_finite() { meso(range.estimate, Toward::Nearest) } else { NONE.to_string() };
    if range.lo == range.hi {
        return (about, EXACT.to_string());
    }
    let hi = if range.hi.is_finite() { meso(range.hi, Toward::Up) } else { NONE.to_string() };
    (about, format!("{}–{hi}", meso(range.lo, Toward::Down)))
}

/// The quantile table, row by row: (chance, budget, range).
pub fn quantile_rows(rows: &[(f64, Range)]) -> Vec<[String; 3]> {
    rows.iter()
        .map(|(q, r)| {
            let (about, exact) = meso_range(r);
            [chance(*q), about, exact]
        })
        .collect()
}

/// A row of the choice table: its words, and for the two choices whether the policy takes
/// it (None where there is no choice). `dim` when there is nothing to choose there: the item
/// cannot be at that star, or never attempts it.
pub struct ChoiceRow {
    pub cells: [String; 3],
    pub on: [Option<bool>; 2],
    pub dim: bool,
}

/// The choice table, one row per star (the last for that star and every one above).
pub fn choice_rows(choices: &[Choice], top: usize) -> Vec<ChoiceRow> {
    let word = |on: Option<bool>| match on {
        Some(true) => "적용".to_string(),
        Some(false) => "미적용".to_string(),
        None => NONE.to_string(),
    };
    choices
        .iter()
        .map(|c| {
            let star = if c.and_above { format!("{} 이상", star_label(c.star)) } else { star_label(c.star) };
            ChoiceRow {
                cells: [star, word(c.protect), word(c.recover)],
                on: [c.protect, c.recover],
                dim: c.star >= top || (c.protect.is_none() && c.recover.is_none()),
            }
        })
        .collect()
}

/// A line under the expectations for a cost every path shares.
pub fn shape_note(solved: &Solved) -> String {
    match solved.shape {
        Shape::Fixed(cost) => {
            format!("모든 강화가 100% 성공해서 비용이 {}으로 정해져 있어요.", meso(cost as f64, Toward::Nearest))
        }
        Shape::Spread { .. } => String::new(),
    }
}
