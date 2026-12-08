//! What the result screen says, as plain text: every label, title and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::config::kind_labels;
use crate::data;
use crate::format::num;
use crate::report::Report;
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
    format!("{fail}실패 (남은 강화 횟수 {left})")
}

pub const SUMMARY_TITLE: &str = "기대 소모량 (주문의 흔적, 최적 전략)";
pub const OPTION_HEADERS: [&str; 3] = ["선택", "선택 후 기대 소모량", "최선 대비"];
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
    let mark = if current { format!("{CURRENT_MARK} ") } else { String::new() };
    format!("{mark}{}", action_short(action))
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
    let ark = if cfg.ark { "아크 이노" } else { "이노" };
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
    if report.options.is_empty() {
        return Vec::new();
    }
    let mut options = report.options.clone();
    options.sort_by(|a, b| a.1.total_cmp(&b.1));
    let legal = options.iter().map(|(action, total)| {
        let best = *action == report.best_action();
        OptionRow {
            action: *action,
            label: format!("{}{}", action_long(*action), if best { " ✔" } else { "" }),
            total: num(*total),
            versus: if best { BEST.to_string() } else { format!("+{}", num(total - report.current_total)) },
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

/// Whether the free-items footnote under the policy table applies.
pub fn has_free_items(report: &Report) -> bool {
    report.params.free_whites > 0 || report.params.free_innocents > 0
}
