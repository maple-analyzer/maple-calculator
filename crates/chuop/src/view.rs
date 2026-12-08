//! What the screens say, as plain text: every label, title and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::config::{Goal, Kind, MAX_EXPECTED_USES};
use crate::data;
use crate::fixed::{MAX_WHOLE, Milli};
use crate::format::{meso, meso_eok, num, percent};
use crate::report::{Line, Report, SourceReport};

// The questions.
pub const KIND: &str = "장비 종류";

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Weapon => "무기",
        Kind::Armor => "그 외 장비",
    }
}

pub const LEVEL: &str = "아이템 레벨";
pub const DEMON_AVENGER: &str = "데몬 어벤져";
pub const DEMON_AVENGER_CHOICES: [(&str, bool); 2] = [("X", false), ("O", true)];
/// The score to reach: the weighted sum of the option values.
pub const TARGET: &str = "목표 추가옵션 값";
const ANY_TIER: &str = "상관없음";

/// What the required options (`config::WEAPON_REQUIRED`, `DEMON_AVENGER_REQUIRED`) are called.
const WEAPON_REQUIRED_LABEL: &str = "공격력/마력";
const DEMON_AVENGER_REQUIRED_LABEL: &str = "최대 HP";

pub fn attack_tier_label() -> String {
    format!("{WEAPON_REQUIRED_LABEL} 단계")
}

/// The HP question: its answers are tiers too, but read as the HP they give.
pub const HP_TIER: &str = DEMON_AVENGER_REQUIRED_LABEL;

/// A lowest accepted tier in words: the attack tier as a tier (its value depends on the
/// weapon), an HP tier as the HP it gives at `level`.
fn attack_at_least(tier: i64) -> String {
    format!("{tier}단계 이상")
}

fn hp_at_least(level: u32, tier: i64) -> String {
    format!("{} 이상", num((tier * data::max_hp_per_tier(level)) as u128))
}

/// The answers to the attack tier question, highest first, as (label, tier).
pub fn attack_tier_choices() -> Vec<(String, i64)> {
    data::tier_range().into_iter().rev().map(|tier| (attack_at_least(tier), tier)).collect()
}

/// The answers to the HP question on an item of `level`, highest first, as (label, tier);
/// the last one, without a tier, is that HP need not appear.
pub fn hp_tier_choices(level: u32) -> Vec<(String, Option<i64>)> {
    let tiers = data::tier_range().into_iter().rev().map(|tier| (hp_at_least(level, tier), Some(tier)));
    tiers.chain([(ANY_TIER.to_string(), None)]).collect()
}

/// The answers to the level question, highest first: players mostly ask about the top end.
pub fn level_choices() -> Vec<(String, u32)> {
    data::levels().into_iter().rev().map(|level| (level.to_string(), level)).collect()
}

/// What the weights are called: how much one unit of a component is worth, in main stat.
const WEIGHTS_LABEL: &str = "스탯 효율";

/// What one unit of a `config::COMPONENTS` component is called.
pub fn component_unit(component: &str) -> &'static str {
    match component {
        "str" => "STR 1",
        "dex" => "DEX 1",
        "int" => "INT 1",
        "luk" => "LUK 1",
        "attack" => "공격력 1",
        "magic" => "마력 1",
        "all_stat" => "올스탯 1%",
        "damage" => "보총뎀 1%",
        other => panic!("no component {other:?}"),
    }
}

/// Written above the weight questions where they are shown together (the website).
pub fn weights_heading() -> String {
    format!("{WEIGHTS_LABEL} 입력")
}

/// The question for one weight asked on its own; `unit` is a `component_unit` such as
/// "STR 1". Under `weights_heading` the unit alone is the question.
pub fn weight_label(unit: &str) -> String {
    format!("{unit} {WEIGHTS_LABEL}")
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

/// A row of the result header. `missing` rows say `NONE`, dimmed: the header keeps its rows
/// whatever the goal, so the screen does not jump between goals.
pub struct HeaderRow {
    pub label: String,
    pub value: String,
    pub missing: bool,
}

/// What a header row says when the goal has no such thing.
const NONE: &str = "없음";

/// The goal without its target, in words, as (label, value) rows; always the same rows, a
/// value being None when the goal has no such thing.
fn summary(goal: &Goal) -> Vec<(String, Option<String>)> {
    let job = if goal.demon_avenger { " · 데몬 어벤져" } else { "" };
    let attack = goal.attack_tier.map(|tier| format!("{WEAPON_REQUIRED_LABEL} {}", attack_at_least(tier)));
    let hp = goal.hp_tier.map(|tier| format!("{DEMON_AVENGER_REQUIRED_LABEL} {}", hp_at_least(goal.level, tier)));
    let conditions: Vec<String> = attack.into_iter().chain(hp).collect();
    let weights: Vec<String> = goal
        .weights
        .iter()
        .filter(|(_, weight)| !weight.is_zero())
        .map(|(key, weight)| format!("{} = {weight}", component_unit(key)))
        .collect();
    let joined = |parts: Vec<String>| (!parts.is_empty()).then(|| parts.join(" · "));
    vec![
        ("아이템".to_string(), Some(format!("{}레벨 {}{job}", goal.level, kind_label(goal.kind)))),
        ("필수 옵션".to_string(), joined(conditions)),
        (WEIGHTS_LABEL.to_string(), joined(weights)),
    ]
}

/// The goal, row by row.
pub fn header(report: &Report) -> Vec<HeaderRow> {
    let goal = &report.goal;
    let mut rows = summary(goal);
    rows.push((TARGET.to_string(), goal.has_weights().then(|| format!("{} 이상", goal.target))));
    rows.into_iter()
        .map(|(label, value)| HeaderRow {
            label,
            missing: value.is_none(),
            value: value.unwrap_or_else(|| NONE.to_string()),
        })
        .collect()
}

/// The source without a price that rolls the same tiers as the priced `entry`: both take the
/// same number of uses, so only the cost of `entry` is shown.
fn twin<'a>(report: &'a Report, entry: &SourceReport) -> Option<&'a SourceReport> {
    report.sources.iter().find(|other| other.source.meso_per_use.is_none() && other.source.tiers == entry.source.tiers)
}

/// In a cell past the cutoff.
const PAST_CUTOFF: &str = "—";

/// Per source: the chance of one use and the expected uses, or what those cost for a source
/// that is bought (user decision 2026-12-08: its uses are those of its twin's row).
pub fn sources(report: &Report) -> Table {
    let rows = report
        .sources
        .iter()
        .map(|entry| {
            let chance = entry.chance(report.goal.target);
            let uses = match chance.expected_uses() {
                None => Cell::new("불가능", Role::Note),
                Some(uses) => Cell::new(
                    match entry.cost(uses) {
                        Some(cost) => format!("{} 메소", meso(cost)),
                        None => format!("{}{}", num(uses as u128), entry.source.unit),
                    },
                    Role::Emphasis,
                ),
            };
            vec![Cell::new(entry.source.name, Role::Label), Cell::new(percent(chance), Role::Number), uses]
        })
        .collect();
    Table {
        title: "목표 달성까지 평균 사용 횟수".to_string(),
        headers: ["종류", "1회 성공 확률", "평균 사용"].map(String::from).to_vec(),
        rows,
    }
}

/// The footnotes under `sources`: one per source whose cost is shown instead of its uses.
pub fn sources_notes(report: &Report) -> Vec<String> {
    let priced = report.sources.iter().filter(|entry| {
        entry.source.meso_per_use.is_some() && entry.chance(report.goal.target).expected_uses().is_some()
    });
    priced.map(|entry| cost_note(entry.source.name, twin(report, entry).map(|twin| twin.source.name), "줄")).collect()
}

/// Says whose uses a shown cost is for. `own` and `twin` are the sources as the table names
/// them, `place` its word for where the twin's uses stand.
fn cost_note(own: &str, twin: Option<&str>, place: &str) -> String {
    match twin {
        Some(twin) => format!("{own}: {twin} {place}과 같은 횟수의 메소예요."),
        None => format!("{own}: 평균 횟수의 메소예요."),
    }
}

/// Expected uses for targets around the goal's (the cost, for a source that is bought);
/// `None` when no weight is set.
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
                cells.push(match chance.shown_uses() {
                    None => Cell::new(PAST_CUTOFF, Role::Note),
                    Some(uses) => Cell::new(
                        match entry.cost(uses) {
                            Some(cost) => meso_eok(cost),
                            None => num(uses as u128),
                        },
                        role,
                    ),
                });
            }
            cells
        })
        .collect();
    let mut headers = vec![TARGET.to_string()];
    headers.extend(report.sources.iter().map(|entry| entry.source.short.to_string()));
    Some(Table { title: format!("{TARGET}별 평균 사용 횟수"), headers, rows })
}

/// The footnotes under `nearby`: what the cutoff mark means, then one per source with a cost
/// in some row.
pub fn nearby_notes(report: &Report) -> Vec<String> {
    let mut notes = vec![format!("{PAST_CUTOFF}: 평균 {}회를 넘는 목표", num(MAX_EXPECTED_USES as u128))];
    let costed = |entry: &&SourceReport| {
        entry.source.meso_per_use.is_some() && report.nearby.iter().any(|&target| entry.chance(target).shown())
    };
    for entry in report.sources.iter().filter(costed) {
        notes.push(cost_note(entry.source.short, twin(report, entry).map(|twin| twin.source.short), "칸"));
    }
    notes
}

// The figures (`chart`).
pub const CURVE_TITLE: &str = "목표 추가옵션 값에 따른 평균 사용 횟수";
pub const CURVE_X: &str = "목표 추가옵션 값 (이상)";
pub const CURVE_Y: &str = "평균 사용 횟수";
pub const USES_TITLE: &str = "사용 횟수에 따른 목표 달성 확률";
pub const USES_X: &str = "사용 횟수";
pub const USES_Y: &str = "그 안에 목표를 달성할 확률";

/// The goal without its target on one line, written above a figure.
pub fn goal_line(goal: &Goal) -> String {
    summary(goal).into_iter().filter_map(|(_, value)| value).collect::<Vec<_>>().join(" | ")
}

/// The goal on one line, with its target when one is set.
pub fn goal_line_with_target(goal: &Goal) -> String {
    let target = if goal.target.is_zero() { String::new() } else { format!(" | {TARGET} {} 이상", goal.target) };
    format!("{}{target}", goal_line(goal))
}

/// The name of a line: that of its first source. The others that share it are left out of the
/// figures (user decision 2026-12-08: naming them all was cluttered).
pub fn line_name(line: &Line) -> String {
    line.names[0].to_string()
}

/// Written beside a line's dot at its expected uses in the uses figure.
pub fn mean_mark(uses: u64) -> String {
    format!("평균 {}", num(uses as u128))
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
