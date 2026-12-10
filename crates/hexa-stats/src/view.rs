//! What the page says, as plain text: every label, title and formatted number, once. The
//! website lays these out and colours them; it writes no words of its own.
//!
//! Numbers of the game in a label (attempts, the event) are read from `data/*.csv`.

use crate::chance::Within;
use crate::data::Tables;
use crate::format::{BadAmount, amount_or, chance, count, full_meso, level, num, parse_amount, percent, whole_percent};
use crate::game::{Case, CaseError, Goal};
use crate::report::Solved;
use crate::strategy::{KINDS, Kind, Step};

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
pub const HELD: &str = "가진 조각 (개)";
const HELD_EMPTY: &str = "넣으면 이 조각으로 목표를 이룰 확률도 보여줘요";

/// Under the fragments held: what an empty box does, the count as it reads, or why it does not.
pub fn held_hint(text: &str) -> String {
    if text.trim().is_empty() {
        return HELD_EMPTY.into();
    }
    parse_amount(text).map_or_else(|e| amount_problem(e, false).to_string(), |n| format!("{}개", num(n as u64)))
}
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

/// Why a typed number does not read, as its hint says it; `money` when it is meso.
fn amount_problem(error: BadAmount, money: bool) -> &'static str {
    match error {
        BadAmount::NotNumber => "숫자만 쓸 수 있어요",
        BadAmount::TooLarge if money => "너무 큰 금액이에요",
        BadAmount::TooLarge => "너무 큰 수예요",
    }
}

/// Said instead of a result for an amount of meso that does not read.
pub fn bad_amount(what: &str, error: BadAmount) -> String {
    format!("{what}: {}", amount_problem(error, true))
}

/// Said instead of a result for a count (fragments) that does not read.
pub fn bad_count(what: &str, error: BadAmount) -> String {
    format!("{what}: {}", amount_problem(error, false))
}

/// Under an amount of meso: the amount written out ("700만 메소"), the default's while the
/// box is empty, or why it does not read.
pub fn amount_hint(text: &str, default: i64) -> String {
    amount_or(text, default).map_or_else(|e| amount_problem(e, true).to_string(), full_meso)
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

/// A row of a strategy table: its label, one value per strategy (in `KINDS` order), whether
/// it is the row to read first, and whether it has nothing to say yet (drawn dim, so the
/// table keeps its rows whatever is answered).
pub struct Row {
    pub label: String,
    pub values: [String; 3],
    pub emphasis: bool,
    pub dim: bool,
}

fn row(label: &str, emphasis: bool, value: impl Fn(Kind) -> String) -> Row {
    Row { label: label.into(), values: KINDS.map(value), emphasis, dim: false }
}

/// The column headers: none over the row labels, then the strategies.
pub fn headers() -> Vec<String> {
    std::iter::once(String::new()).chain(KINDS.iter().map(|&k| kind_name(k).to_string())).collect()
}

pub const COST_TITLE: &str = "목표까지 드는 비용";
pub const COST_NOTE: &str = "목표를 이루면 바로 멈출 때의 기대값이에요. 무지성 대비 비용은 조각을 메소로 바꾼 값에 \
     초기화 비용을 더해서 비교해요. 확률은 기대값이 아니라, 가진 조각을 다 쓰기 전에 목표를 이룰 확률이에요.";

/// In a cell that has nothing to say: the naive strategy against itself.
const NOT_APPLICABLE: &str = "—";

/// The chance row's label while no fragments are entered.
const HELD_ROW_EMPTY: &str = "가진 조각으로 이룰 확률";

/// The fragments held, and each strategy's chances, for the cost table's last row.
pub struct Held<'a> {
    pub fragments: i64,
    pub within: &'a [Within; 3],
}

pub fn cost_rows(solved: &Solved, held: Option<Held>) -> Vec<Row> {
    let out = |k: Kind| *solved.outcome(k);
    let naive = out(Kind::Naive).meso;
    let mut rows = vec![
        row("조각", true, |k| count(out(k).fragments, "개")),
        row("초기화", false, |k| count(out(k).resets, "번")),
        row("강화 시도", false, |k| count(out(k).attempts, "번")),
        row("무지성 대비 비용", false, |k| {
            if k == Kind::Naive || naive <= 0.0 { NOT_APPLICABLE.into() } else { percent(out(k).meso / naive) }
        }),
    ];
    // always there, dim until fragments are entered, so nothing below moves
    rows.push(match held {
        Some(Held { fragments, within }) => {
            let label = format!("조각 {}개로 이룰 확률", num(fragments as u64));
            row(&label, false, |k| chance(within[k as usize].chance(fragments as f64)))
        }
        None => Row { dim: true, ..row(HELD_ROW_EMPTY, false, |_| NOT_APPLICABLE.into()) },
    });
    rows
}

pub const CHANCE_TITLE: &str = "가진 조각에 따른 목표 달성 확률";
pub const CHANCE_X: &str = "가진 조각 (개)";
pub const CHANCE_Y: &str = "목표를 이룰 확률";
/// Over the fragments held, where the figure marks them.
pub const HELD_MARK: &str = "가진 조각";
/// The same, at the figure's right edge, for fragments past its axis.
pub const HELD_BEYOND: &str = "가진 조각 (더 오른쪽)";

/// The mark at a strategy's expected fragments in the figure.
pub fn mean_mark(fragments: f64) -> String {
    format!("평균 {}", count(fragments, "개"))
}

/// Under the figure: the chance counts fragments only, and how much the resets left out weigh
/// (their share of the optimal strategy's total cost).
pub fn chance_note(solved: &Solved) -> String {
    const ONLY: &str = "조각만 센 확률이에요.";
    let out = solved.outcome(Kind::Optimal);
    if out.meso <= 0.0 {
        return ONLY.into();
    }
    let share = out.resets * solved.model.case.reset_meso / out.meso;
    if share < 0.05 {
        format!("{ONLY} 초기화 비용은 조각 값까지 메소로 합친 비용의 {}뿐이라 거의 영향이 없어요.", percent(share))
    } else {
        format!("{ONLY} 초기화 비용(조각 값까지 메소로 합친 비용의 {})은 빠져 있어요.", percent(share))
    }
}

/// Chances the figure marks on each curve, with the fragments they take.
pub const CHANCE_MARKS: [f64; 2] = [0.9, 0.99];

/// The figure's marks as text, a line per strategy: what `just wasm-check` compares of it.
pub fn chance_marks(solved: &Solved, within: &[Within; 3]) -> Vec<String> {
    KINDS
        .iter()
        .map(|&k| {
            let w = &within[k as usize];
            let marks = CHANCE_MARKS.map(|c| format!("{} {}", whole_percent(c), count(w.fragments_for(c), "개")));
            format!("{}: {} · {}", kind_name(k), mean_mark(solved.outcome(k).fragments), marks.join(" · "))
        })
        .collect()
}

pub fn finish_title(tables: &Tables) -> String {
    format!("목표를 이룬 뒤 {}번까지 마저 강화하면", tables.attempts)
}

pub const FINISH_NOTE: &str =
    "목표를 이룬 판에서 남은 강화를 다 할 때의 기대값이에요. 서브 레벨은 높은 쪽과 낮은 쪽으로 나눠 보여줘요.";

pub fn finish_rows(solved: &Solved) -> Vec<Row> {
    let out = |k: Kind| *solved.outcome(k);
    vec![
        row("추가 조각", true, |k| count(out(k).finish_fragments, "개")),
        row("최종 메인 레벨", false, |k| level(out(k).final_levels[0])),
        row("최종 서브 레벨 (높은 쪽)", false, |k| level(out(k).final_levels[1])),
        row("최종 서브 레벨 (낮은 쪽)", false, |k| level(out(k).final_levels[2])),
    ]
}

pub const PLAN_TITLE: &str = "최적 전략표 (행: 강화 횟수, 열: 메인 레벨)";
const PLAN_CORNER: &str = "강화";

/// The plan's column headers: the corner over the row labels, then the main levels.
pub fn plan_headers(solved: &Solved) -> Vec<String> {
    std::iter::once(PLAN_CORNER.to_string()).chain((0..=solved.model.max_level).map(|l| l.to_string())).collect()
}

/// A plan row's label: the attempts used.
pub fn plan_row(attempts: usize) -> String {
    format!("{attempts}번")
}

/// The word in a plan cell; empty where no state is.
pub fn plan_cell(step: &Step) -> String {
    match step {
        Step::None => String::new(),
        Step::Done => "완료".into(),
        Step::Press => "계속".into(),
        Step::Reset => "초기화".into(),
        Step::PressFrom(level) => format!("{level}↑"),
    }
}

/// The legend under the plan, for each kind of cell it has in a fixed order: a cell of that
/// kind (for its colour), its mark and its meaning.
pub fn plan_legend(plan: &[(usize, Vec<Step>)]) -> Vec<(Step, &'static str, &'static str)> {
    let first = |want: fn(&Step) -> bool| plan.iter().flat_map(|(_, row)| row).find(|s| want(s)).cloned();
    let entries: [(Option<Step>, &str, &str); 4] = [
        (first(|s| *s == Step::Press), "계속", "계속 강화"),
        (first(|s| matches!(s, Step::PressFrom(_))), "N↑", "높은 서브가 N레벨 이상이면 계속, 아니면 초기화"),
        (first(|s| *s == Step::Reset), "초기화", "바로 초기화"),
        (first(|s| *s == Step::Done), "완료", "이미 목표를 이룬 상태"),
    ];
    entries.into_iter().filter_map(|(step, mark, meaning)| step.map(|s| (s, mark, meaning))).collect()
}

pub fn plan_note(tables: &Tables) -> String {
    format!(
        "{}번 전에는 초기화할 수 없어서 늘 계속해요. 낮은 서브 레벨은 강화 횟수에서 메인과 높은 서브 레벨을 뺀 값이에요.",
        tables.reset_after
    )
}

/// Everything a result screen shows, as text: the check `just wasm-check` compares.
pub fn dump(tables: &Tables, solved: &Solved) -> String {
    let mut text = String::new();
    for (label, value) in header(tables, &solved.model.case) {
        text += &format!("{label}: {value}\n");
    }
    for (title, rows) in
        [(COST_TITLE.to_string(), cost_rows(solved, None)), (finish_title(tables), finish_rows(solved))]
    {
        text += &format!("{title}\n{}\n", headers().join(" | "));
        for r in rows {
            text += &format!("{} | {}\n", r.label, r.values.join(" | "));
        }
    }
    let plan = solved.plan();
    text += &format!("{PLAN_TITLE}\n{}\n", plan_headers(solved).join(" | "));
    for (n, row) in &plan {
        text += &format!("{} | {}\n", plan_row(*n), row.iter().map(plan_cell).collect::<Vec<_>>().join(" | "));
    }
    for (_, mark, meaning) in plan_legend(&plan) {
        text += &format!("{mark}: {meaning}\n");
    }
    text += &format!("{CHANCE_TITLE}\n");
    for line in chance_marks(solved, &solved.within()) {
        text += &format!("{line}\n");
    }
    text
}
