//! Rendering of a Report. Formats numbers; computes nothing.

use chuop::config::MAX_EXPECTED_USES;
use chuop::format::{meso, meso_eok, num, percent};
use chuop::report::Report;
use maple_tui::table::{Cell, Justify, Table, grid};
use maple_tui::theme::{EMPHASIS, LABEL, NOTE, Style, TEXT, VALUE, paint};

const NUMBER: Style = Style::plain(TEXT);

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
