//! Rendering of a Report. Formats numbers; computes nothing.

use crate::report::Report;
use crate::solver::{Action, INNOCENT_FREE, INNOCENT_PAID, SCROLL, WHITE_FREE, WHITE_PAID};
use crate::table::{Cell, Justify, Table, grid};
use crate::theme::{GREEN, OVERLAY0, OVERLAY1, PEACH, RED, ROSEWATER, SKY, SUBTEXT0, Style, TEXT, paint};

const LABEL: Style = Style::plain(SUBTEXT0);
const NUMBER: Style = Style::plain(TEXT);
const EMPHASIS: Style = Style::bold(PEACH);
const NOTE: Style = Style::plain(OVERLAY1);

fn action_short(action: Action) -> &'static str {
    match action {
        Action::Attempt => "강화",
        Action::White => "순백",
        Action::Innocent => "이노",
        Action::Done => "완료",
    }
}

fn action_long(action: Action) -> &'static str {
    match action {
        Action::Attempt => "한 번 더 강화",
        Action::White => "순백 1장 쓰고 이어서 강화",
        Action::Innocent => "이노로 초기화",
        Action::Done => "완성",
    }
}

fn action_style(action: Action) -> Style {
    match action {
        Action::Attempt => Style::plain(GREEN),
        Action::White => Style::plain(SKY),
        Action::Innocent => Style::bold(RED),
        Action::Done => Style::plain(OVERLAY0),
    }
}

/// Whole number with thousands separators, e.g. 216810.97 -> "216,811".
fn num(value: f64) -> String {
    let digits = format!("{:.0}", value.abs());
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if value < 0.0 && digits != "0" {
        grouped.insert(0, '-');
    }
    grouped
}

fn on_off(flag: bool) -> &'static str {
    if flag { "O" } else { "X" }
}

fn state_text(report: &Report) -> String {
    let (succ, fail) = report.state;
    format!("{succ}/{fail}/{}", report.params.n_slots - succ - fail)
}

fn header(report: &Report) -> Vec<String> {
    let (cfg, params) = (&report.config, &report.params);
    let ark = if cfg.ark { "아크 이노" } else { "이노" };
    let rows = [
        ("아이템".to_string(), format!("{} Lv.{} (강화 {}회)", cfg.part, cfg.level, params.n_slots)),
        ("주문서".to_string(), format!("{}작 (성공 확률 {:.0}%)", cfg.kind, params.success_rate * 100.0)),
        ("추가 확률".to_string(), format!("+{}%p", cfg.bonus)),
        ("이벤트".to_string(), format!("피버 {} · 반값 {}", on_off(cfg.fever), on_off(cfg.half))),
        ("1회 강화 비용".to_string(), num(params.scroll_cost)),
        ("순백 비용".to_string(), num(params.white_cost)),
        (format!("{ark} 비용"), num(params.innocent_cost)),
        ("무료 아이템".to_string(), format!("순백 {}장 · {ark} {}장", params.free_whites, params.free_innocents)),
    ];
    let cells: Vec<(Cell, Cell)> = rows
        .into_iter()
        .map(|(label, value)| (Cell::new(label, LABEL), Cell::new(value, Style::bold(ROSEWATER))))
        .collect();
    grid(&cells)
}

fn summary_table(report: &Report) -> Table {
    let comp = &report.current_components;
    let counts = [comp[WHITE_FREE], comp[WHITE_PAID], comp[INNOCENT_FREE], comp[INNOCENT_PAID]];
    let width = counts.iter().map(|c| format!("{c:.2}").len()).max().unwrap_or(0);
    let pair = |free: f64, paid: f64| format!("{free:>width$.2} / {paid:>width$.2}");
    let row = |label: String, value: String| vec![Cell::new(label, LABEL), Cell::new(value, NUMBER)];

    Table {
        title: "기대 소모량 (주문의 흔적, 최적 전략)".to_string(),
        headers: None,
        justify: vec![Justify::Left, Justify::Right],
        rows: vec![
            row(format!("처음(0/0/{})부터 완성까지", report.params.n_slots), num(report.start_total)),
            vec![
                Cell::new(format!("현재({})부터 완성까지", state_text(report)), EMPHASIS),
                Cell::new(num(report.current_total()), EMPHASIS),
            ],
            row("  └ 기본 주문의 흔적".to_string(), num(comp[SCROLL])),
            row("  └ 순백 (무료 / 유료 장수)".to_string(), pair(counts[0], counts[1])),
            row("  └ 이노 (무료 / 유료 장수)".to_string(), pair(counts[2], counts[3])),
        ],
    }
}

fn options_table(report: &Report) -> Table {
    let mut options = report.options.clone();
    options.sort_by(|a, b| a.1.total_cmp(&b.1));
    let rows = options
        .into_iter()
        .map(|(action, total)| {
            let is_best = action == report.best_action();
            let mark = if is_best { " ✔" } else { "" };
            let versus = if is_best {
                Cell::new("최선", Style::plain(GREEN))
            } else {
                Cell::new(format!("+{}", num(total - report.current_total())), Style::plain(RED))
            };
            vec![
                Cell::new(format!("{}{mark}", action_long(action)), action_style(action)),
                Cell::new(num(total), NUMBER),
                versus,
            ]
        })
        .collect();
    Table {
        title: format!("지금 {} 에서의 선택지", state_text(report)),
        headers: Some(vec!["선택".into(), "선택 후 기대 소모량".into(), "최선 대비".into()]),
        justify: vec![Justify::Left, Justify::Right, Justify::Right],
        rows,
    }
}

pub fn print_report(report: &Report) {
    for line in header(report) {
        println!("{line}");
    }
    println!();
    for line in summary_table(report).render() {
        println!("{line}");
    }
    if report.options.is_empty() {
        println!("{}", paint("이미 완성된 상태.", Style::bold(GREEN)));
    } else {
        for line in options_table(report).render() {
            println!("{line}");
        }
    }
}

/// Best action for every (successes, failures) at the current free-item level.
pub fn print_policy_grid(report: &Report) {
    let n_slots = report.params.n_slots;
    let marked_succ = report.state.0;
    let rows = (0..=n_slots)
        .map(|fail| {
            let mut cells = vec![Cell::new(fail.to_string(), LABEL)];
            for succ in 0..=n_slots {
                let cell = match report.policy.get(&(succ, fail)) {
                    None => Cell::bare(""),
                    Some(&action) if (succ, fail) == report.state => {
                        Cell::new(format!("▶{}", action_short(action)), Style::bold(PEACH))
                    }
                    Some(&action) => {
                        // In the marked column a space keeps the words aligned under "▶".
                        let pad = if succ == marked_succ { " " } else { "" };
                        Cell::new(format!("{pad}{}", action_short(action)), action_style(action))
                    }
                };
                cells.push(cell);
            }
            cells
        })
        .collect();
    let mut headers = vec!["실패".to_string()];
    headers.extend((0..=n_slots).map(|succ| succ.to_string()));
    let mut justify = vec![Justify::Right];
    justify.extend(std::iter::repeat_n(Justify::Center, n_slots + 1));
    let table = Table {
        title: format!("{}작 최적 행동표 (행: 실패, 열: 성공)", report.config.kind),
        headers: Some(headers),
        justify,
        rows,
    };
    for line in table.render() {
        println!("{line}");
    }

    let legend: Vec<(Cell, Cell)> = [
        (Action::Attempt, "계속 강화"),
        (Action::White, "남은 강화 횟수가 0일 때 순백 1장 쓰고 강화"),
        (Action::Innocent, "이노로 초기화"),
    ]
    .into_iter()
    .map(|(action, meaning)| (Cell::new(action_short(action), action_style(action)), Cell::new(meaning, NOTE)))
    .chain([(Cell::new("▶", Style::bold(PEACH)), Cell::new("현재 상태", NOTE))])
    .collect();
    for line in grid(&legend) {
        println!("{line}");
    }
    if report.params.free_whites > 0 || report.params.free_innocents > 0 {
        println!("{}", paint("무료 아이템이 남아 있을 때의 표. 다 쓰고 나면 유료 기준 표로 바뀜.", NOTE));
    }
}
