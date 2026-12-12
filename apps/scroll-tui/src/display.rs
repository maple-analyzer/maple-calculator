//! Rendering of a Report: lays out and colours the text `scroll::view` writes. Computes nothing.

use maple_tui::table::{Cell, Justify, Table, grid};
use maple_tui::theme::{EMPHASIS, GREEN, LABEL, NOTE, OVERLAY0, RED, SKY, Style, TEXT, VALUE, paint};
use scroll::report::Report;
use scroll::solver::Action;
use scroll::view;

const NUMBER: Style = Style::plain(TEXT);

fn action_style(action: Action) -> Style {
    match action {
        Action::Attempt => Style::plain(GREEN),
        Action::White => Style::plain(SKY),
        Action::Innocent => Style::bold(RED),
        Action::Done => Style::plain(OVERLAY0),
    }
}

fn header(report: &Report) -> Vec<String> {
    let cells: Vec<(Cell, Cell)> = view::header(report)
        .into_iter()
        .map(|(label, value)| (Cell::new(label, LABEL), Cell::new(value, VALUE)))
        .collect();
    grid(&cells)
}

fn summary_table(report: &Report) -> Table {
    let rows = view::summary(report)
        .into_iter()
        .map(|row| {
            let (label, value) = if row.emphasis { (EMPHASIS, EMPHASIS) } else { (LABEL, NUMBER) };
            vec![Cell::new(row.label, label), Cell::new(row.value, value)]
        })
        .collect();
    Table { title: view::SUMMARY_TITLE.to_string(), headers: None, justify: vec![Justify::Left, Justify::Right], rows }
}

fn options_table(report: &Report) -> Table {
    let rows = view::options(report)
        .into_iter()
        .map(|row| {
            if !row.available {
                return [row.label, row.total, row.versus].map(|text| Cell::new(text, NOTE)).to_vec();
            }
            let versus = Style::plain(if row.best { GREEN } else { RED });
            vec![
                Cell::new(row.label, action_style(row.action)),
                Cell::new(row.total, NUMBER),
                Cell::new(row.versus, versus),
            ]
        })
        .collect();
    Table {
        title: view::options_title(report),
        headers: Some(view::OPTION_HEADERS.map(String::from).to_vec()),
        justify: vec![Justify::Left, Justify::Right, Justify::Right],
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
    print_lines(summary_table(report).render());
    if report.options.is_empty() {
        println!("{}", paint(view::COMPLETE, Style::bold(GREEN)));
    } else {
        print_lines(options_table(report).render());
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
                        Cell::new(view::policy_cell(action, true), EMPHASIS)
                    }
                    Some(&action) => {
                        // In the marked column spaces keep the words aligned under the mark.
                        let pad = if succ == marked_succ { "  " } else { "" };
                        Cell::new(format!("{pad}{}", view::policy_cell(action, false)), action_style(action))
                    }
                };
                cells.push(cell);
            }
            cells
        })
        .collect();
    let mut headers = vec![view::POLICY_CORNER.to_string()];
    headers.extend((0..=n_slots).map(|succ| succ.to_string()));
    let mut justify = vec![Justify::Right];
    justify.extend(std::iter::repeat_n(Justify::Center, n_slots + 1));
    let table = Table { title: view::policy_title(report), headers: Some(headers), justify, rows };
    print_lines(table.render());

    let legend: Vec<(Cell, Cell)> = view::LEGEND
        .into_iter()
        .map(|(action, meaning)| {
            (Cell::new(view::action_short(action), action_style(action)), Cell::new(meaning, NOTE))
        })
        .chain([(Cell::new(view::CURRENT_MARK, EMPHASIS), Cell::new(view::CURRENT_MEANING, NOTE))])
        .collect();
    print_lines(grid(&legend));
    let note = view::free_items_note(report.params.free_whites, report.params.free_innocents);
    if !note.is_empty() {
        println!("{}", paint(note, NOTE));
    }
}
