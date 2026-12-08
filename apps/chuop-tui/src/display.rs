//! Rendering of a Report. Formats numbers; computes nothing.

use chuop::config::MAX_EXPECTED_USES;
use chuop::report::{Chance, Report};
use maple_tui::table::{Cell, Justify, Table, grid};
use maple_tui::theme::{EMPHASIS, LABEL, NOTE, Style, TEXT, VALUE, paint};

const NUMBER: Style = Style::plain(TEXT);

/// Whole number with thousands separators, e.g. 216811 -> "216,811".
fn num(value: u128) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    grouped
}

/// Percent with three significant digits below 1% ("0.844%", "0.00211%"), two decimals above.
fn percent(chance: Chance) -> String {
    let value = chance.probability() * 100.0;
    if chance.numerator == 0 {
        return "0%".to_string();
    }
    let decimals = if value >= 1.0 { 2 } else { 2 + (-value.log10().floor()) as usize };
    format!("{value:.decimals$}%")
}

const MAN: u128 = 10_000;
const EOK: u128 = 100_000_000;
const JO: u128 = 1_000_000_000_000;

/// `amount` in `unit`s, rounded to one decimal: "10.2억".
fn one_decimal(amount: u128, unit: u128, name: &str) -> String {
    let tenths = (amount * 10 + unit / 2) / unit;
    format!("{}.{}{name}", num(tenths / 10), tenths % 10)
}

/// Meso in the largest of 조 / 억 with one decimal, or whole 만 below 1억.
fn meso(amount: u128) -> String {
    if amount >= JO {
        one_decimal(amount, JO, "조")
    } else if amount >= EOK {
        one_decimal(amount, EOK, "억")
    } else {
        format!("{}만", num((amount + MAN / 2) / MAN))
    }
}

/// Meso always in 억 with one decimal, so a column of them lines up on the decimal point.
fn meso_eok(amount: u128) -> String {
    one_decimal(amount, EOK, "억")
}

fn header(report: &Report) -> Vec<String> {
    let goal = &report.goal;
    let mut rows = goal.summary();
    if goal.has_weights() {
        rows.push(("목표 환산치".to_string(), format!("{} 이상", goal.target)));
    }
    let cells: Vec<(Cell, Cell)> =
        rows.into_iter().map(|(label, value)| (Cell::new(label, LABEL), Cell::new(value, VALUE))).collect();
    grid(&cells)
}

fn sources_table(report: &Report) -> Table {
    let rows = report
        .sources
        .iter()
        .map(|entry| {
            let chance = entry.chance(report.goal.target);
            let (uses, cost) = match chance.expected_uses() {
                None => (Cell::new("불가능", NOTE), Cell::bare("")),
                Some(uses) => {
                    let cost =
                        entry.source.meso_per_use.map(|price| format!("{} 메소", meso(uses as u128 * price as u128)));
                    (
                        Cell::new(format!("{}{}", num(uses as u128), entry.source.unit), EMPHASIS),
                        Cell::new(cost.unwrap_or_default(), NUMBER),
                    )
                }
            };
            vec![Cell::new(entry.source.name, LABEL), Cell::new(percent(chance), NUMBER), uses, cost]
        })
        .collect();
    Table {
        title: "목표 달성까지 평균 사용 횟수".to_string(),
        headers: Some(vec!["종류".into(), "1회 성공 확률".into(), "평균 사용".into(), "메소".into()]),
        justify: vec![Justify::Left, Justify::Right, Justify::Right, Justify::Right],
        rows,
    }
}

fn nearby_table(report: &Report) -> Table {
    let rows = report
        .nearby
        .iter()
        .map(|&target| {
            let is_goal = target == report.goal.target;
            let style = if is_goal { EMPHASIS } else { NUMBER };
            let mark = if is_goal { "▶ " } else { "" };
            let mut cells = vec![Cell::new(format!("{mark}{target} 이상"), style)];
            for entry in &report.sources {
                let chance = entry.chance(target);
                let uses = chance.expected_uses().filter(|_| chance.shown());
                cells.push(match uses {
                    Some(uses) => Cell::new(num(uses as u128), style),
                    None => Cell::new("-", NOTE),
                });
                // A priced source gets its cost in a column of its own, so both stay aligned.
                if let Some(price) = entry.source.meso_per_use {
                    cells.push(match uses {
                        Some(uses) => Cell::new(meso_eok(uses as u128 * price as u128), style),
                        None => Cell::new("-", NOTE),
                    });
                }
            }
            cells
        })
        .collect();
    let mut headers = vec!["목표 환산치".to_string()];
    for entry in &report.sources {
        headers.push(entry.source.short.to_string());
        if entry.source.meso_per_use.is_some() {
            headers.push("메소".to_string());
        }
    }
    Table {
        title: "목표 환산치별 평균 사용 횟수".to_string(),
        justify: vec![Justify::Right; headers.len()],
        headers: Some(headers),
        rows,
    }
}

fn print_lines(lines: impl IntoIterator<Item = String>) {
    for line in lines {
        println!("{line}");
    }
}

pub fn print_report(report: &Report) {
    print_lines(header(report));
    println!();
    print_lines(sources_table(report).render());
    if !report.nearby.is_empty() {
        print_lines(nearby_table(report).render());
        println!("{}", paint(&format!("-: 평균 {}회를 넘는 목표", num(MAX_EXPECTED_USES as u128)), NOTE));
    }
}
