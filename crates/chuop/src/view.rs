//! What the screens say, as plain text: every label, title and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::config::{DEMON_AVENGER_REQUIRED_LABEL, MAX_EXPECTED_USES, WEAPON_REQUIRED_LABEL};
use crate::data;
use crate::fixed::MAX_WHOLE;
use crate::format::{meso, meso_eok, num, percent};
use crate::report::Report;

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
