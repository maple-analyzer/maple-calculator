//! Rendering of a Report: lays out and colours the text `chuop::view` writes. Computes nothing.

use chuop::report::Report;
use chuop::view::{self, Role};
use maple_tui::table::{Cell, Justify, Table, grid};
use maple_tui::theme::{EMPHASIS, LABEL, NOTE, Style, TEXT, VALUE, paint};

fn style(role: Role) -> Style {
    match role {
        Role::Label => LABEL,
        Role::Number => Style::plain(TEXT),
        Role::Emphasis => EMPHASIS,
        Role::Note => NOTE,
    }
}

fn header(report: &Report) -> Vec<String> {
    let cells: Vec<(Cell, Cell)> = view::header(report)
        .into_iter()
        .map(|row| (Cell::new(row.label, LABEL), Cell::new(row.value, if row.missing { NOTE } else { VALUE })))
        .collect();
    grid(&cells)
}

fn table(source: view::Table, justify: Vec<Justify>) -> Table {
    let rows = source
        .rows
        .into_iter()
        // An empty cell is left bare so it draws no colour codes.
        .map(|row| {
            row.into_iter()
                .map(|cell| if cell.text.is_empty() { Cell::bare("") } else { Cell::new(cell.text, style(cell.role)) })
                .collect()
        })
        .collect();
    Table { title: source.title, headers: Some(source.headers), justify, rows }
}

fn print_lines(lines: impl IntoIterator<Item = String>) {
    for line in lines {
        println!("{line}");
    }
}

pub fn print_report(report: &Report) {
    print_lines(header(report));
    println!();
    let sources = view::sources(report);
    let mut justify = vec![Justify::Right; sources.headers.len()];
    justify[0] = Justify::Left;
    print_lines(table(sources, justify).render());
    print_lines(view::sources_notes(report).iter().map(|note| paint(note, NOTE)));
    println!();
    if let Some(nearby) = view::nearby(report) {
        let justify = vec![Justify::Right; nearby.headers.len()];
        print_lines(table(nearby, justify).render());
        print_lines(view::nearby_notes(report).iter().map(|note| paint(note, NOTE)));
    }
}
