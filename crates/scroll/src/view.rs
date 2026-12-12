//! What the result screen says, as plain text: every label, title and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::config::{CHAOS_STATS, ChaosError, MIN_ROUND_CHANCE, Method, kind_labels};
use crate::data;
use crate::format::{count, decimal, meso, num, percent};
use crate::report::{ChaosReport, ChaosStateError, Report, SolvedChaos};
use crate::solver::{Action, INNOCENT_FREE, INNOCENT_PAID, SCROLL, WHITE_FREE, WHITE_PAID};

// The questions, in the order they are asked.
pub const PART: &str = "부위";
pub const LEVEL: &str = "아이템 레벨";
pub const KIND: &str = "주문서";
pub const FEVER: &str = "피버 타임";
pub const HALF: &str = "반값 이벤트";
pub const RESET_SCROLL: &str = "초기화 주문서";
pub const RESET_SCROLLS: [(&str, bool); 2] = [("이노센트", false), ("아크 이노센트", true)];
pub const DEXTERITY: &str = "성향 손재주 보너스";
pub const GUILD: &str = "강화의 달인 보너스";
pub const FREE_WHITES: &str = "무료 순백 몇 장";
pub const FREE_INNOCENTS: &str = "무료 이노 몇 장";
pub const FREE_UNIT: &str = "장";
pub const SUCC: &str = "현재 성공 횟수";
pub const FAIL: &str = "현재 실패 횟수";

pub fn kind_label(kind: &str) -> String {
    format!("{kind}작")
}

fn bonus_label(points: usize) -> String {
    format!("{points}%p")
}

/// The answers to the level question for `part`, highest first: players mostly ask about the
/// top end. The scroll kinds below are listed the same way.
pub fn level_choices(part: &data::Part) -> Vec<(String, u32)> {
    data::levels(part).into_iter().rev().map(|level| (level.to_string(), level)).collect()
}

/// The answers to the scroll question, as (label, the kind's name in the data).
pub fn kind_choices() -> Vec<(String, &'static str)> {
    kind_labels().into_iter().rev().map(|kind| (kind_label(kind), kind)).collect()
}

/// The answers to an on/off question, on first: upgrading is usually done only during fever
/// and half-price events.
pub fn flag_choices() -> [(&'static str, bool); 2] {
    [true, false].map(|flag| (on_off(flag), flag))
}

/// The answers to a bonus question, highest first; `cap_key` names its row of bonuses.csv.
pub fn bonus_choices(cap_key: &str) -> Vec<(String, usize)> {
    (0..=data::bonus_cap(cap_key) as usize).rev().map(|points| (bonus_label(points), points)).collect()
}

pub fn succ_label(succ: usize) -> String {
    format!("{succ}성공")
}

/// `left`: upgrade slots still open after this many failures.
pub fn fail_label(fail: usize, left: usize) -> String {
    format!("{fail}실패 ({left}회 남음)")
}

pub const SUMMARY_TITLE: &str = "기대 소모량 (주문의 흔적, 최적 전략)";
pub const OPTION_HEADERS: [&str; 3] = ["선택", "선택 후 기대 소모량", "최선 대비"];
pub const CHAOS_OPTION_HEADERS: [&str; 3] = ["선택", "선택 후 기대 비용", "최선 대비"];
pub const BEST: &str = "최선";
/// In the cells of a choice that cannot be made now.
pub const NOT_NOW: &str = "-";
pub const COMPLETE: &str = "이미 완성된 상태예요.";
pub const POLICY_CORNER: &str = "실패";
pub const CURRENT_MARK: &str = "▶";
pub const CURRENT_MEANING: &str = "현재 상태";
pub const FREE_ITEMS_NOTE: &str = "무료 아이템이 남아 있을 때의 표예요. 다 쓰고 나면 유료 기준 표로 바뀌어요.";

/// The actions the policy table explains, in legend order.
pub const LEGEND: [(Action, &str); 3] = [
    (Action::Attempt, "계속 강화"),
    (Action::White, "남은 강화 횟수가 0일 때 순백 1장 쓰고 강화"),
    (Action::Innocent, "이노로 초기화"),
];

/// A policy table cell read aloud: its place in the table and what to do there.
pub fn policy_cell_label(succ: usize, fail: usize, action: Action) -> String {
    format!("{} {fail}실패: {}", succ_label(succ), action_short(action))
}

/// The text of a policy table cell; the cell of the current state carries the mark.
pub fn policy_cell(action: Action, current: bool) -> String {
    marked(action_short(action), current)
}

/// A policy table cell's text, with the current state's mark when `current`.
fn marked(word: &str, current: bool) -> String {
    if current { format!("{CURRENT_MARK} {word}") } else { word.to_string() }
}

/// Said for an answer that is not one of `known` (`what` names the question).
pub fn not_among(what: &str, text: &str, known: &[&str]) -> String {
    format!("{what} {text:?}: {known:?} 중 하나여야 해요.")
}

pub fn bad_level(level: u32, levels: &[u32]) -> String {
    format!("레벨 {level}: {levels:?} 중 하나여야 해요.")
}

pub fn bad_bonus(bonus: u32, cap: u32) -> String {
    format!("추가 확률 {bonus}%p: 0~{cap} 사이여야 해요.")
}

pub fn too_many_free_items(max: usize) -> String {
    format!("무료 아이템은 {max}장까지 넣을 수 있어요.")
}

/// Said for a state with more attempts than the item has slots.
pub fn bad_state(succ: usize, fail: usize, n_slots: usize) -> String {
    format!("{succ}성공 {fail}실패: 강화 횟수 {n_slots}회를 넘어요.")
}

/// The word in a policy table cell.
pub fn action_short(action: Action) -> &'static str {
    match action {
        Action::Attempt => "강화",
        Action::White => "순백",
        Action::Innocent => "이노",
        Action::Done => "완료",
    }
}

pub fn action_long(action: Action) -> &'static str {
    match action {
        Action::Attempt => "한 번 더 강화",
        Action::White => "순백 1장 쓰고 이어서 강화",
        Action::Innocent => "이노로 초기화",
        Action::Done => "완성",
    }
}

pub fn on_off(flag: bool) -> &'static str {
    if flag { "O" } else { "X" }
}

/// "successes/failures/slots left".
pub fn state_text(report: &Report) -> String {
    let (succ, fail) = report.state;
    format!("{succ}/{fail}/{}", report.params.n_slots - succ - fail)
}

/// The item and its prices, as (label, value) rows.
pub fn header(report: &Report) -> Vec<(String, String)> {
    let (cfg, params) = (&report.config, &report.params);
    let ark = innocent_name(cfg.ark);
    vec![
        ("아이템".to_string(), format!("{} Lv.{} (강화 {}회)", cfg.part, cfg.level, params.n_slots)),
        ("주문서".to_string(), format!("{}작 (성공 확률 {:.0}%)", cfg.kind, params.success_rate * 100.0)),
        ("추가 확률".to_string(), format!("+{}%p", cfg.bonus)),
        ("이벤트".to_string(), format!("피버 {} · 반값 {}", on_off(cfg.fever), on_off(cfg.half))),
        ("1회 강화 비용".to_string(), num(params.scroll_cost)),
        ("순백 비용".to_string(), num(params.white_cost)),
        (format!("{ark} 비용"), num(params.innocent_cost)),
        ("무료 아이템".to_string(), format!("순백 {}장 · {ark} {}장", params.free_whites, params.free_innocents)),
    ]
}

fn innocent_name(ark: bool) -> &'static str {
    if ark { "아크 이노" } else { "이노" }
}

pub struct SummaryRow {
    pub label: String,
    pub value: String,
    /// The row to look at: the expectation from the current state.
    pub emphasis: bool,
}

pub fn summary(report: &Report) -> Vec<SummaryRow> {
    let comp = &report.current_components;
    let counts = [comp[WHITE_FREE], comp[WHITE_PAID], comp[INNOCENT_FREE], comp[INNOCENT_PAID]];
    let width = counts.iter().map(|c| format!("{c:.2}").len()).max().unwrap_or(0);
    let pair = |free: f64, paid: f64| format!("{free:>width$.2} / {paid:>width$.2}");
    let row = |label: String, value: String| SummaryRow { label, value, emphasis: false };
    vec![
        row(format!("처음(0/0/{})부터 완성까지", report.params.n_slots), num(report.start_total)),
        SummaryRow {
            label: format!("현재({})부터 완성까지", state_text(report)),
            value: num(report.current_total),
            emphasis: true,
        },
        row("  └ 기본 주문의 흔적".to_string(), num(comp[SCROLL])),
        row("  └ 순백 (무료 / 유료 장수)".to_string(), pair(counts[0], counts[1])),
        row("  └ 이노 (무료 / 유료 장수)".to_string(), pair(counts[2], counts[3])),
    ]
}

pub fn options_title(report: &Report) -> String {
    format!("지금 {} 에서의 선택지", state_text(report))
}

pub struct OptionRow {
    pub action: Action,
    pub label: String,
    pub total: String,
    /// `BEST`, or how much more than the best this costs ("+1,234").
    pub versus: String,
    pub best: bool,
    /// False for an action that is not legal now: its row is there, dimmed, so the table
    /// keeps its shape from state to state.
    pub available: bool,
}

/// Every action of `LEGEND`: the legal ones cheapest first, then those that cannot be taken
/// now. Empty when the item is complete.
pub fn options(report: &Report) -> Vec<OptionRow> {
    option_rows(&report.options, report.best_action(), report.current_total, num)
}

/// `options` for any calculation: `written` writes an amount.
fn option_rows(
    found: &[(Action, f64)],
    best_action: Action,
    current: f64,
    written: fn(f64) -> String,
) -> Vec<OptionRow> {
    if found.is_empty() {
        return Vec::new();
    }
    let mut options = found.to_vec();
    // the best first even when another ties it, then the cheapest
    options.sort_by(|a, b| (a.0 != best_action).cmp(&(b.0 != best_action)).then(a.1.total_cmp(&b.1)));
    let legal = options.iter().map(|(action, total)| {
        let best = *action == best_action;
        OptionRow {
            action: *action,
            label: format!("{}{}", action_long(*action), if best { " ✔" } else { "" }),
            total: written(*total),
            versus: if best { BEST.to_string() } else { format!("+{}", written(total - current)) },
            best,
            available: true,
        }
    });
    let rest =
        LEGEND.into_iter().map(|(action, _)| action).filter(|action| options.iter().all(|(legal, _)| legal != action));
    let rest = rest.map(|action| OptionRow {
        action,
        label: action_long(action).to_string(),
        total: NOT_NOW.to_string(),
        versus: NOT_NOW.to_string(),
        best: false,
        available: false,
    });
    legal.chain(rest).collect()
}

pub fn policy_title(report: &Report) -> String {
    format!("{}작 최적 행동표 (행: 실패, 열: 성공)", report.config.kind)
}

/// The footnote under the policy table, for either method; empty without free items.
pub fn free_items_note(free_whites: usize, free_innocents: usize) -> &'static str {
    if free_whites > 0 || free_innocents > 0 { FREE_ITEMS_NOTE } else { "" }
}

// --- 강화 방식 -------------------------------------------------------------------------------

pub const METHOD: &str = "강화 방식";
pub const TRACE_PRICE: &str = "주흔 1개 가격 (메소)";
pub const CHAOS_RATE: &str = "놀긍 성공 확률 (%)";
pub const CHAOS_PRICE: &str = "놀긍 1장 가격 (메소)";

// The calculate button and what the result says around it.
pub const CALCULATE: &str = "계산하기";
/// Shown while an item is being solved.
pub const BUSY: &str = "계산 중이에요…";
/// The result before the first calculation.
pub const WAITING: &str = "값을 고르고 계산하기를 눌러 주세요.";
/// Over a result whose answers have changed since.
pub const STALE: &str = "값이 바뀌었어요. 계산하기를 누르면 다시 계산해요.";

pub fn method_label(method: Method) -> &'static str {
    match method {
        Method::Trace => "주흔작",
        Method::Chaos => "놀긍작",
    }
}

/// The answers to the method question, as (label, method).
pub fn method_choices() -> Vec<(&'static str, Method)> {
    Method::ALL.into_iter().map(|method| (method_label(method), method)).collect()
}

/// Said for a typed answer that is not a number.
pub fn bad_number(label: &str) -> String {
    format!("{label}: 숫자로 넣어 주세요.")
}

pub const NEED_TRACE_PRICE: &str = "주흔 1개 가격을 넣어 주세요. 놀긍작은 순백과 이노 값을 메소로 셈해요.";

// --- 놀긍작 ----------------------------------------------------------------------------------

pub const WEIGHTS: &str = "스탯 효율";
pub const TARGET: &str = "목표 점수";
pub const SCORE: &str = "현재 점수";

/// The name of a stat of `CHAOS_STATS`.
pub fn stat_label(key: &str) -> &'static str {
    match key {
        "str" => "STR",
        "dex" => "DEX",
        "int" => "INT",
        "luk" => "LUK",
        "attack" => "공격력",
        "magic" => "마력",
        _ => panic!("no stat {key:?}"),
    }
}

/// Said when 놀긍작 is asked for a part it is not worked out for.
pub fn not_for_chaos(part: &str) -> String {
    format!("놀긍작은 {part}를 계산하지 않아요.")
}

pub fn too_many_chaos_free_items(max: usize) -> String {
    format!("놀긍작은 무료 아이템을 {max}장까지 넣을 수 있어요.")
}

fn score_text(thousandths: i64) -> String {
    format!("{}점", decimal(thousandths))
}

/// Why the goal of `config` is not worked out.
pub fn chaos_error(error: &ChaosError, config_target: i64, n_slots: usize) -> String {
    match error {
        ChaosError::BadRate => "놀긍 성공 확률은 0%보다 크고 100% 이하로 넣어 주세요.".to_string(),
        ChaosError::NoWeight => "스탯 효율을 하나 이상 넣어 주세요.".to_string(),
        ChaosError::NoTarget => "목표 점수를 넣어 주세요.".to_string(),
        ChaosError::Unreachable { best } => format!(
            "목표 {}은 {n_slots}번을 다 성공하고 모두 최고 수치가 떠도 닿지 않아요. 최대 {}이에요.",
            score_text(config_target),
            score_text(*best)
        ),
        ChaosError::TooFine => {
            "스탯 효율의 소수 자리가 잘아서 계산이 너무 오래 걸려요. 소수 자리를 줄이거나 목표를 낮춰 주세요."
                .to_string()
        }
        ChaosError::TooUnlikely => format!(
            "목표 {}은 {n_slots}번을 다 성공해도 닿을 확률이 {}분의 1도 안 돼서 계산하지 않아요.",
            score_text(config_target),
            num(1.0 / MIN_ROUND_CHANCE)
        ),
    }
}

pub fn chaos_state_error(error: &ChaosStateError, succ: usize, fail: usize) -> String {
    match error {
        ChaosStateError::TooMany { n_slots } => bad_state(succ, fail, *n_slots),
        ChaosStateError::ScoreTooHigh { best } => {
            format!("{} 상태에서는 점수가 최대 {}까지만 올라요.", succ_label(succ), score_text(*best))
        }
    }
}

/// "successes/failures/slots left · score".
pub fn chaos_state_text(report: &ChaosReport) -> String {
    let (succ, fail, _) = report.state;
    let n_slots = report.item.goal.params.n_slots;
    format!("{succ}/{fail}/{} · {}", n_slots - succ - fail, score_text(report.score))
}

/// The weighted stats as "STR 1 · 공격력 3".
fn weights_text(item: &SolvedChaos) -> String {
    let named = CHAOS_STATS
        .iter()
        .zip(item.config.weights)
        .filter(|(_, weight)| *weight > 0)
        .map(|(key, weight)| format!("{} {}", stat_label(key), decimal(weight)));
    named.collect::<Vec<_>>().join(" · ")
}

/// The goal and its prices, as (label, value) rows.
pub fn chaos_header(item: &SolvedChaos) -> Vec<(String, String)> {
    let (cfg, goal) = (&item.config, &item.goal);
    let params = &goal.params;
    let ark = innocent_name(cfg.ark);
    let traces = |amount: f64, cost: f64| format!("흔적 {}개 · {}", num(amount), meso(cost));
    vec![
        ("아이템".to_string(), format!("{} (강화 {}회)", cfg.part, params.n_slots)),
        ("주문서".to_string(), format!("놀긍 (성공 확률 {}%, 1장 {})", decimal(cfg.rate), meso(params.scroll_cost))),
        ("스탯 효율".to_string(), weights_text(item)),
        (TARGET.to_string(), score_text(cfg.target)),
        ("주흔 가격".to_string(), format!("1개 {}메소 · 반값 {}", num(cfg.trace_price as f64), on_off(cfg.half))),
        ("순백 비용".to_string(), traces(goal.white_traces, params.white_cost)),
        (format!("{ark} 비용"), traces(goal.innocent_traces, params.innocent_cost)),
        ("무료 아이템".to_string(), format!("순백 {}장 · {ark} {}장", params.free_whites, params.free_innocents)),
    ]
}

pub const CHAOS_SUMMARY_TITLE: &str = "기대 비용 (메소, 최적 전략)";

pub fn chaos_summary(report: &ChaosReport) -> Vec<SummaryRow> {
    let params = &report.item.goal.params;
    let comp = &report.current_components;
    let counts = [comp[WHITE_FREE], comp[WHITE_PAID], comp[INNOCENT_FREE], comp[INNOCENT_PAID]];
    let pair = |free: f64, paid: f64| format!("{} / {}", count(free, ""), count(paid, ""));
    let row = |label: String, value: String| SummaryRow { label, value, emphasis: false };
    vec![
        row(format!("처음(0/0/{} · 0점)부터 목표까지", params.n_slots), meso(report.start_total)),
        SummaryRow {
            label: format!("현재({})부터 목표까지", chaos_state_text(report)),
            value: meso(report.current_total),
            emphasis: true,
        },
        row("  └ 놀긍 (장수)".to_string(), count(comp[SCROLL], "")),
        row("  └ 순백 (무료 / 유료 장수)".to_string(), pair(counts[0], counts[1])),
        row("  └ 이노 (무료 / 유료 장수)".to_string(), pair(counts[2], counts[3])),
        row(format!("{}번 다 성공했을 때 목표에 닿을 확률", params.n_slots), percent(report.item.goal.round_chance)),
    ]
}

pub const REACHED: &str = "이미 목표 점수에 닿았어요.";

pub fn chaos_options_title(report: &ChaosReport) -> String {
    format!("지금 {} 에서의 선택지", chaos_state_text(report))
}

/// As `options`, in meso.
pub fn chaos_options(report: &ChaosReport) -> Vec<OptionRow> {
    option_rows(&report.options, report.best_action(), report.current_total, meso)
}

pub const CHAOS_POLICY_TITLE: &str = "놀긍작 최적 행동표 (행: 실패, 열: 성공)";

/// A score threshold cell, "37↑": go on from that score, reset below it.
fn threshold_text(thousandths: i64) -> String {
    format!("{}↑", decimal(thousandths))
}

/// A threshold cell in the legend, for any score N.
const THRESHOLD_MARK: &str = "N↑";
const THRESHOLD_MEANING: &str = "현재 점수가 N 이상이면 강화(남은 횟수가 0이면 순백), 아래면 이노";

/// The note under the 놀긍작 table when a 놀긍 never fails, for its dim failure rows.
pub const NEVER_FAILS_NOTE: &str = "성공 확률이 100%라 실패가 나지 않아요. 실패가 있는 칸은 흐리게 보여요.";

/// One cell of the 놀긍작 policy table.
pub struct ChaosCell {
    /// The action taken from the threshold on (attempt or white), or innocent when the cell
    /// resets at every score it can have.
    pub action: Action,
    /// Whether the cell resets below a score and goes on from it.
    pub threshold: bool,
    pub text: String,
    /// The text as the current state's cell shows it.
    pub marked: String,
    /// What a screen reader says for the cell.
    pub label: String,
    /// Whether the state cannot happen: a failure with a 놀긍 that never fails.
    pub dim: bool,
}

pub fn chaos_policy_cell(item: &SolvedChaos, succ: usize, fail: usize, current: bool) -> ChaosCell {
    let solution = &item.solution;
    let n_slots = item.goal.params.n_slots;
    let from = solution.continue_from(succ, fail);
    let goes_on = if succ + fail < n_slots { Action::Attempt } else { Action::White };
    let (action, threshold, word) = if from > solution.reach(succ) {
        (Action::Innocent, false, action_short(Action::Innocent).to_string())
    } else if from == 0 {
        (goes_on, false, action_short(goes_on).to_string())
    } else {
        (goes_on, true, threshold_text(item.score_of(from)))
    };
    let label = if threshold {
        format!(
            "{} {fail}실패: {} 이상이면 {}, 아래면 {}",
            succ_label(succ),
            score_text(item.score_of(from)),
            action_short(goes_on),
            action_short(Action::Innocent)
        )
    } else {
        format!("{} {fail}실패: {}", succ_label(succ), action_short(action))
    };
    let dim = fail > 0 && !solution.can_fail();
    ChaosCell { action, threshold, text: marked(&word, current), marked: marked(&word, true), label, dim }
}

/// The 놀긍작 legend: (the action it is coloured as, None for a threshold; the mark; meaning).
pub fn chaos_legend() -> Vec<(Option<Action>, String, String)> {
    let mut rows: Vec<(Option<Action>, String, String)> = LEGEND
        .into_iter()
        .map(|(action, meaning)| (Some(action), action_short(action).to_string(), meaning.to_string()))
        .collect();
    rows.push((None, THRESHOLD_MARK.to_string(), THRESHOLD_MEANING.to_string()));
    rows
}

/// The notes under the 놀긍작 table, in order; empty when there is nothing to say.
pub fn chaos_policy_notes(item: &SolvedChaos) -> Vec<&'static str> {
    let params = &item.goal.params;
    [
        (!item.solution.can_fail()).then_some(NEVER_FAILS_NOTE),
        Some(free_items_note(params.free_whites, params.free_innocents)).filter(|note| !note.is_empty()),
    ]
    .into_iter()
    .flatten()
    .collect()
}
