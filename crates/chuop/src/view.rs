//! What the screens say, as plain text: every label, title and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::config::{DEMON_AVENGER_REQUIRED_LABEL, Goal, MAX_EXPECTED_USES, WEAPON_REQUIRED_LABEL};
use crate::data;
use crate::fixed::{MAX_WHOLE, Milli};
use crate::format::{chance, meso, meso_eok, num, percent};
use crate::report::{Line, Report};

// The questions.
pub const KIND: &str = "장비 종류";
pub const LEVEL: &str = "아이템 레벨";
pub const DEMON_AVENGER: &str = "데몬 어벤져";
pub const DEMON_AVENGER_CHOICES: [(&str, bool); 2] = [("X", false), ("O", true)];
pub const TARGET: &str = "목표 환산치";
pub const ANY_TIER: &str = "상관없음";

pub fn attack_tier_label() -> String {
    format!("{WEAPON_REQUIRED_LABEL} 단계")
}

pub fn hp_tier_label() -> String {
    format!("{DEMON_AVENGER_REQUIRED_LABEL} 단계")
}

/// The answers to a tier question, highest first.
pub fn tier_choices() -> Vec<(String, i64)> {
    data::tier_range().into_iter().rev().map(|tier| (tier_choice(tier), tier)).collect()
}

pub fn tier_choice(tier: i64) -> String {
    format!("{tier}단계 이상")
}

/// The question for one weight; `unit` is a `config::COMPONENTS` label such as "STR 1".
pub fn weight_label(unit: &str) -> String {
    format!("{unit} 환산치")
}

/// How a cell is meant to be read; the front end picks the colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Label,
    Number,
    /// The thing to look at.
    Emphasis,
    /// Dimmed: impossible, or not worth showing.
    Note,
}

pub struct Cell {
    pub text: String,
    pub role: Role,
}

impl Cell {
    fn new(text: impl Into<String>, role: Role) -> Self {
        Self { text: text.into(), role }
    }
}

/// A titled table. Every column but the first of `sources` is right-aligned; all of `nearby`.
pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

/// Said when a typed weight or target cannot be read; `question` is the field's label.
pub fn bad_number(question: &str) -> String {
    format!("{question}: 0 이상 {MAX_WHOLE} 이하, 소수 셋째 자리까지의 수를 넣어 주세요.")
}

/// The goal, as (label, value) rows.
pub fn header(report: &Report) -> Vec<(String, String)> {
    let goal = &report.goal;
    let mut rows = goal.summary();
    if goal.has_weights() {
        rows.push((TARGET.to_string(), format!("{} 이상", goal.target)));
    }
    rows
}

/// Per source: the chance of one use, the expected uses and their price.
pub fn sources(report: &Report) -> Table {
    let rows = report
        .sources
        .iter()
        .map(|entry| {
            let chance = entry.chance(report.goal.target);
            let (uses, cost) = match chance.expected_uses() {
                None => (Cell::new("불가능", Role::Note), Cell::new("", Role::Number)),
                Some(uses) => {
                    let cost = entry.cost(uses).map(|cost| format!("{} 메소", meso(cost)));
                    (
                        Cell::new(format!("{}{}", num(uses as u128), entry.source.unit), Role::Emphasis),
                        Cell::new(cost.unwrap_or_default(), Role::Number),
                    )
                }
            };
            vec![Cell::new(entry.source.name, Role::Label), Cell::new(percent(chance), Role::Number), uses, cost]
        })
        .collect();
    Table {
        title: "목표 달성까지 평균 사용 횟수".to_string(),
        headers: ["종류", "1회 성공 확률", "평균 사용", "메소"].map(String::from).to_vec(),
        rows,
    }
}

/// Expected uses for targets around the goal's; `None` when no weight is set.
pub fn nearby(report: &Report) -> Option<Table> {
    if report.nearby.is_empty() {
        return None;
    }
    let rows = report
        .nearby
        .iter()
        .map(|&target| {
            let is_goal = target == report.goal.target;
            let role = if is_goal { Role::Emphasis } else { Role::Number };
            let mark = if is_goal { "▶ " } else { "" };
            let mut cells = vec![Cell::new(format!("{mark}{target} 이상"), role)];
            for entry in &report.sources {
                let chance = entry.chance(target);
                let uses = chance.expected_uses().filter(|_| chance.shown());
                cells.push(match uses {
                    Some(uses) => Cell::new(num(uses as u128), role),
                    None => Cell::new("-", Role::Note),
                });
                // A priced source gets its cost in a column of its own, so both stay aligned.
                if entry.source.meso_per_use.is_some() {
                    cells.push(match uses.and_then(|uses| entry.cost(uses)) {
                        Some(cost) => Cell::new(meso_eok(cost), role),
                        None => Cell::new("-", Role::Note),
                    });
                }
            }
            cells
        })
        .collect();
    let mut headers = vec![TARGET.to_string()];
    for entry in &report.sources {
        headers.push(entry.source.short.to_string());
        if entry.source.meso_per_use.is_some() {
            headers.push("메소".to_string());
        }
    }
    Some(Table { title: "목표 환산치별 평균 사용 횟수".to_string(), headers, rows })
}

/// The footnote under `nearby`.
pub fn nearby_note() -> String {
    format!("-: 평균 {}회를 넘는 목표", num(MAX_EXPECTED_USES as u128))
}

// The figures (`chart`).
pub const CURVE_TITLE: &str = "목표 환산치에 따른 평균 사용 횟수";
pub const CURVE_X: &str = "목표 환산치 (이상)";
pub const CURVE_Y: &str = "평균 사용 횟수";
pub const USES_TITLE: &str = "목표 달성에 필요한 사용 횟수";
pub const USES_X: &str = "사용 횟수 (막대: 진한 칸부터 50% · 90% · 99% 확률로 달성하는 횟수, 세로선: 평균)";

/// The goal without its target on one line, written above a figure.
pub fn goal_line(goal: &Goal) -> String {
    goal.summary().into_iter().map(|(_, value)| value).collect::<Vec<_>>().join(" | ")
}

/// The goal on one line, with its target when one is set.
pub fn goal_line_with_target(goal: &Goal) -> String {
    let target = if goal.target.is_zero() { String::new() } else { format!(" | {TARGET} {} 이상", goal.target) };
    format!("{}{target}", goal_line(goal))
}

/// The name of a line: every source that shares it.
pub fn line_name(line: &Line) -> String {
    line.names.join(" / ")
}

/// A line in a figure's legend, with its expected uses for the entered target when it has any.
pub fn legend_label(line: &Line, uses: Option<u64>) -> String {
    match uses {
        Some(uses) => format!("{}: {}", line_name(line), num(uses as u128)),
        None => line_name(line),
    }
}

/// What is written above a line's bar in the uses figure: its expected uses, then the uses
/// that reach the target with each chance of `marks`.
pub fn uses_row(line: &Line, expected: u64, marks: &[(f64, u64)]) -> String {
    let mut parts = vec![line_name(line), format!("평균 {}회", num(expected as u128))];
    parts.extend(marks.iter().map(|(sure, uses)| format!("{} {}회", chance(*sure), num(*uses as u128))));
    parts.join(" · ")
}

pub fn curve_legend_title(target: Milli) -> String {
    format!("목표 {target} 이상의 평균 사용 횟수")
}

// Saving the figures (TUI).
pub const SAVE_CHARTS: &str = "그래프 저장";
pub const NO_CHARTS: &str = "이 목표는 그릴 그래프가 없어요.";

/// `paths` are the files written.
pub fn charts_saved(paths: &[String]) -> String {
    format!("{}에 저장했어요. 브라우저로 열면 볼 수 있어요.", paths.join(", "))
}

pub fn charts_not_saved(path: &str, error: &str) -> String {
    format!("{path}에 저장하지 못했어요: {error}")
}
