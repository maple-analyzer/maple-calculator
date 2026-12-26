//! What the screens say, as plain text: every label, question and formatted number, once.
//! The TUI and the website both lay these out and colour them; neither writes its own words.

use crate::chart::Chart;
use crate::config::{self, CURRENCY_NAMES, GRADE_NAMES, RESET_TYPE_NAMES};
use crate::format::{amount, money, percent, resets, worth_releasing};
use crate::guide::{self, Session, SingleHit};
use crate::strategy::State;

// --- The goal --------------------------------------------------------------------------------

pub const GOAL_TITLE: &str = "목표";
/// Between the two halves of one answer: "보공 · 레전드리", "예 · 반값 가격".
pub const DOT: &str = " · ";
/// Between the amounts of a cost in several currencies.
pub const COST_JOIN: &str = " / ";
pub const TARGETS: &str = "목표 옵션";
pub const GRADE: &str = "등급";
/// The question beside a target: the lowest value of it that counts.
pub const FLOOR: &str = "최저 수치";
/// Under the goal's options: a target counts at its grade or any higher one.
pub const GOAL_NOTE: &str =
    "목표 옵션은 고른 등급 이상으로 나오면 달성으로 쳐요. 유니크를 골랐다면 레전드리로 나와도 달성이에요.";
pub const RESET_TYPE: &str = "재설정 종류";
pub const EVENT: &str = "반값 이벤트";
pub const RATES: &str = "추천 기준 환산";
/// In the goal box when the reset type charges one currency: there is nothing to convert.
pub const NO_RATES: &str = "없음";
pub const EVENT_QUESTION: &str = "반값 이벤트 기간인가요?";
/// (answer, what it means, the event flag), the default first.
pub const EVENT_CHOICES: [(&str, &str, bool); 2] = [("예", "반값 가격", true), ("아니요", "정가", false)];
pub const UNSOLVABLE: &str =
    "이 등급 조합은 계산하지 않아요. 1번 줄은 항상 레전드리라서 레전드리 옵션이 하나는 있어야 해요. 다시 골라 주세요.";

pub fn targets_question(count: usize) -> String {
    format!("목표 옵션 {count}개를 고르세요")
}

pub fn grade_question(option_name: &str) -> String {
    format!("{option_name}: 등급은?")
}

/// The unit an exchange rate is typed in: "만 메소".
pub fn rate_unit() -> String {
    format!("만 {}", config::lookup(&CURRENCY_NAMES, Chart::base_currency()))
}

/// The heading of one target's question: "목표 옵션 2".
pub fn target_slot(slot: usize) -> String {
    format!("{TARGETS} {slot}")
}

/// What a target is asked for, cell by cell, so a list of targets lines up: the name, the
/// grade and the lowest value, with `DOT`s between. `floor` is `None` for any value of the
/// grade, written as its lowest.
pub fn target_cells(chart: &Chart, option: usize, grade: &str, floor: Option<i64>) -> [String; 5] {
    let lowest = guide::floor_choices(chart, option, grade).first().copied();
    let value = floor.or(lowest).map(floor_text).unwrap_or_default();
    let dot = || DOT.trim().to_string();
    [chart.names[option].clone(), dot(), grade_text(grade), dot(), value]
}

/// A lowest wanted value: "8 이상".
pub fn floor_text(value: i64) -> String {
    format!("{value} 이상")
}

/// Said when a target's lowest value is not one its grade shows.
pub fn bad_floor(slot: usize) -> String {
    format!("{}: {FLOOR}는 고른 등급에서 나오는 수치여야 해요.", target_slot(slot))
}

/// A target with its grade: "보공 · 레전드리".
pub fn target_label(name: &str, grade: &str) -> String {
    format!("{name}{DOT}{}", grade_text(grade))
}

/// An answer to the event question with what it means: "예 · 반값 가격".
pub fn event_choice(answer: &str, meaning: &str) -> String {
    format!("{answer}{DOT}{meaning}")
}

/// An amount with its currency: "444만 명성치".
pub fn cost_text(amount: &str, currency: &str) -> String {
    format!("{amount} {currency}")
}

/// Said when a target slot has no option or grade yet.
pub fn target_missing(slot: usize) -> String {
    format!("{}: 옵션과 등급을 골라 주세요.", target_slot(slot))
}

/// Said when a typed exchange rate is not a whole number up to `max`.
pub fn bad_rate(currency: &str, max: usize) -> String {
    format!("{}: 0~{max} 사이의 정수를 넣어 주세요.", rate_question(currency))
}

/// Said when a lock state cannot be read or cannot be on the board.
pub fn bad_state(text: &str) -> String {
    format!("잠금 상태 {text:?}를 읽을 수 없어요.")
}

/// Said when `shown` cannot follow a reset from the locks `state`.
pub fn impossible_outcome(shown: &str, state: &str) -> String {
    format!("{shown:?}는 {state:?}에서 나올 수 없는 결과예요.")
}

/// The exchange-rate question for `currency`, answered in 만 of the base currency.
pub fn rate_question(currency: &str) -> String {
    format!(
        "추천을 고를 때 {} 1만을 몇 만 {}로 칠까요?",
        config::lookup(&CURRENCY_NAMES, currency),
        config::lookup(&CURRENCY_NAMES, Chart::base_currency())
    )
}

/// "레전드리", "유니크".
pub fn grade_text(grade: &str) -> String {
    config::lookup(&GRADE_NAMES, grade).to_string()
}

pub fn reset_type_text(reset_type: &str) -> &'static str {
    config::lookup(&RESET_TYPE_NAMES, reset_type)
}

pub fn on_off(flag: bool) -> &'static str {
    if flag { "O" } else { "X" }
}

// --- The board -------------------------------------------------------------------------------

pub const LOCKS_TITLE: &str = "현재 잠금";
pub const OUTCOME_TITLE: &str = "이번 결과";
/// An unlocked line on a board.
pub const EMPTY_LINE: &str = "·";
pub const NOT_LOCKED: &str = "잠그지 않음";
pub const NOT_SHOWN: &str = "목표 옵션이 아님";

/// The answer for a line that shows no target. It says why a look-alike does not count:
/// its grade is too low, or its value is, where the goal asks more than the lowest value.
pub fn not_shown_choice(session: &Session) -> String {
    let goal = &session.goal;
    let lowest =
        |t: usize| guide::floor_choices(&session.problem.chart, goal.targets[t], goal.grades[t]).first().copied();
    let floored = (0..goal.targets.len()).any(|t| goal.floors[t] > lowest(t));
    let reason = if floored { "등급이나 수치가 낮음" } else { "등급이 낮음" };
    format!("{NOT_SHOWN} ({reason})")
}
pub const ALREADY_COMPLETE: &str = "이미 완성된 상태예요.";
pub const COMPLETED: &str = "완성! 축하해요. 새 어빌리티의 잠금을 입력해요.";
pub const LOCK_QUESTION: &str = "무엇을 잠글까요?";

pub fn locked_question(line: usize) -> String {
    format!("{line}번 줄에 잠근 옵션은?")
}

pub fn shown_question(line: usize) -> String {
    format!("{line}번 줄에 뜬 옵션은?")
}

// --- The menu --------------------------------------------------------------------------------

pub const MENU: &str = "다음";
pub const MENU_RELEASE: &str = "추천대로 잠금 풀기";
pub const MENU_OUTCOME: &str = "결과 입력";
pub const MENU_LOCKS: &str = "현재 잠금 다시 입력";
pub const MENU_GOAL: &str = "목표 다시 설정";
pub const MENU_QUIT: &str = "종료";

// --- The summary -----------------------------------------------------------------------------

pub const COST_LEFT: &str = "남은 기대 비용";
pub const RESETS_LEFT: &str = "남은 재설정";
pub const COMPLETION: &str = "이번 1회로 완성될 확률";

/// A remaining-spend row as (amount, currency name) per currency: ("444만", "명성치").
pub fn costs(session: &Session, mean: &[f64]) -> Vec<(String, &'static str)> {
    session
        .chart()
        .currencies()
        .iter()
        .zip(mean)
        .map(|(currency, value)| (amount(*value, currency), config::lookup(&CURRENCY_NAMES, currency)))
        .collect()
}

pub fn completion(session: &Session, s: &State) -> String {
    percent(session.completion(s))
}

/// The lines `kept` locks, out of the `offered` lines that could stay locked: every one
/// ("2·3번 잠금"), some ("3번만 잠금"), or none ("모두 풀기" when locks were held, else
/// "잠그지 않음").
fn lock_text(offered: &[usize], kept: &State, had_locks: bool) -> String {
    let mut lines: Vec<usize> = kept.hits().iter().map(|(line, _)| *line).collect();
    lines.sort_unstable();
    let joined = lines.iter().map(usize::to_string).collect::<Vec<_>>().join("·");
    if lines.is_empty() {
        (if had_locks { "모두 풀기" } else { NOT_LOCKED }).to_string()
    } else if lines.len() == offered.len() {
        format!("{joined}번 잠금")
    } else {
        format!("{joined}번만 잠금")
    }
}

/// "2번 줄 해제" for the locks `s` holds that `best` drops, or `None`.
fn released(s: &State, best: &State) -> Option<String> {
    let lines: Vec<String> = s.minus(best).hits().iter().map(|(line, _)| format!("{line}번")).collect();
    (!lines.is_empty()).then(|| format!("{} 줄 해제", lines.join(", ")))
}

/// The release advice as three lines: the notice, the advice, and how the remaining spend
/// and resets change (kept -> released).
pub fn release_notice(session: &Session, s: &State) -> Option<[String; 3]> {
    let best = worth_releasing(session, s)?;
    let what = released(s, &best)?;
    let (kept, freed) = (session.mean(s), session.mean(&best));
    let spend = session
        .chart()
        .currencies()
        .iter()
        .zip(kept.iter().zip(freed))
        .map(|(c, (k, f))| format!("{} → {} {}", amount(*k, c), amount(*f, c), config::lookup(&CURRENCY_NAMES, c)))
        .collect::<Vec<_>>()
        .join(COST_JOIN);
    Some([
        "지금 잠금은 그대로 두는 것보다 풀어 두는 게 나아요.".into(),
        format!("추천: {what}"),
        format!("풀면 남은 비용 {spend}, 남은 재설정 {} → {}", resets(kept), resets(freed)),
    ])
}

// --- 이번에 뜨면 -----------------------------------------------------------------------------

pub const HITS_TITLE: &str = "이번에 뜨면";
pub const HIT_HEADERS: [&str; 5] = ["줄", "뜬 옵션", "확률", "추천", "추천대로 할 때 남은 비용"];

/// What the advice for a new hit amounts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    /// The board is complete.
    Complete,
    /// Lock the new hit.
    Take,
    /// Do not lock it.
    Skip,
}

/// One row of outcomes that show exactly one new useful target, and what the optimal policy does with it.
pub struct HitRow {
    pub line: String,
    /// Target position, for its name and grade colour.
    pub target: usize,
    /// The grade the name is coloured by (`Session::grade_on`).
    pub grade: &'static str,
    pub chance: String,
    /// "2·3번 잠금", "3번만 잠금", "모두 풀기", "완성".
    pub advice: String,
    pub kind: Advice,
    /// What is left to pay after following the advice; "—" when complete.
    pub cost: String,
    /// The lock set the advice leads to.
    pub best: State,
}

fn hit_row(session: &Session, s: &State, hit: SingleHit) -> HitRow {
    let (line, target) = hit.hit;
    let (advice, kind) = if hit.completes {
        ("완성".to_string(), Advice::Complete)
    } else {
        let mut offered: Vec<usize> = s.hits().iter().map(|(line, _)| *line).collect();
        offered.push(line);
        let takes = hit.best.hits().contains(&hit.hit);
        (lock_text(&offered, &hit.best, !s.is_empty()), if takes { Advice::Take } else { Advice::Skip })
    };
    HitRow {
        line: format!("{line}번 줄"),
        target,
        grade: session.grade_on(line, target),
        chance: percent(hit.p),
        advice,
        kind,
        cost: if hit.completes { "—".to_string() } else { money(session, session.mean(&hit.best)) },
        best: hit.best,
    }
}

/// Every row of `Session::single_hits`, likeliest first.
pub fn single_hits(session: &Session, s: &State) -> Vec<HitRow> {
    session.single_hits(s).into_iter().map(|hit| hit_row(session, s, hit)).collect()
}

/// The note about outcomes the table leaves out, when they can happen. `where_to` names the
/// place that handles them ("'결과 입력'").
pub fn multi_hit_note(session: &Session, s: &State, where_to: &str) -> Option<String> {
    let multi = session.multi_hit_mass(s);
    (multi > 0.0).then(|| {
        format!(
            "두 개 이상이 한 번에 뜰 확률은 {}예요. 그때는 {where_to}에서 무엇을 잠글지 볼 수 있어요.",
            percent(multi)
        )
    })
}

// --- The lock choices ------------------------------------------------------------------------

pub const RECOMMENDED: &str = "★ 추천";
pub const CHOICE_COST: &str = "남은 비용";
pub const CHOICE_RESETS: &str = "남은 재설정";

/// The reset count of a remaining-spend row: "769회".
pub use crate::format::resets as reset_count;
