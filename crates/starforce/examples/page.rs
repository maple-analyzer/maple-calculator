//! The page's text for a few cases, as `report` and `view` write it, with the time it takes.
//!
//! `cargo run --release -p starforce --example page`

use std::time::Instant;

use starforce::data::Tables;
use starforce::format::EOK;
use starforce::game::Case;
use starforce::report::Solved;
use starforce::view;

fn main() {
    let tables = Tables::load();
    let mut cases = vec![
        (Case::new(200, 12, 22, 3 * EOK), Some(150 * EOK)),
        (Case::new(160, 22, 23, 2 * EOK), Some(EOK)),
        (Case::new(200, 12, 30, 3 * EOK), Some(1_000_000 * EOK)),
        (Case::new(200, 17, 22, 3 * EOK), Some(1_000_000 * EOK)),
    ];
    let mut destroyed = Case::new(200, 21, 22, 3 * EOK);
    destroyed.destroyed = true;
    cases.push((destroyed, Some(50 * EOK)));
    let mut sure = Case::new(200, 5, 7, 3 * EOK);
    sure.plus_one = true;
    sure.sure_success = true;
    cases.push((sure, Some(EOK)));

    for (case, budget) in cases {
        let tic = Instant::now();
        let solved = Solved::new(&tables, &case).expect("case");
        let rows = solved.quantiles();
        let t_solve = tic.elapsed();
        let header = view::header(&tables, &case);
        let goal: String = header.goal.into_iter().map(|(text, _)| text).collect();
        println!("{}: {goal}\n{}: {}", view::GOAL, view::EVENTS, header.events.join(", "));
        for (label, value, _) in view::summary(&solved) {
            println!("  {label}: {value}");
        }
        let note = view::shape_note(&solved);
        if !note.is_empty() {
            println!("  {note}");
        }
        for [q, about, exact] in view::quantile_rows(&rows) {
            println!("  {q}: {about} ({exact})");
        }
        if let Some(b) = budget {
            let tic = Instant::now();
            let range = solved.success(b);
            let (about, exact) = view::success_text(&range);
            println!("  {} {}: {about} ({exact}), {:.2?}", view::SUCCESS_TITLE, b / EOK, tic.elapsed());
        }
        let top = tables.max_star(case.level).expect("level");
        for row in view::choice_rows(&solved.choices(&tables), top) {
            let [star, protect, recover] = row.cells;
            println!("  {star} {protect} {recover}{}", if row.dim { " (dim)" } else { "" });
        }
        let tic = Instant::now();
        let svg = starforce::chart::success_chart(&solved, &rows, budget.map(|b| (b, solved.success(b))));
        println!("  solve {t_solve:.2?}, chart {} bytes {:.2?}\n", svg.len(), tic.elapsed());
    }
}
