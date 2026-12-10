//! Print the result screen for a goal as text, and how long the solve took:
//! `cargo run --release -p hexa-stats --example hexa_page -- 10 7 [event]`.

use std::time::Instant;

use hexa_stats::data::Tables;
use hexa_stats::game::Goal;
use hexa_stats::report::Solved;
use hexa_stats::view;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let level = |i: usize, default: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(default);
    let tables = Tables::load();
    let goal = Goal { main: level(0, view::GOAL_MAIN_DEFAULT), sub: level(1, view::GOAL_SUB_DEFAULT) };
    let case = view::default_case(&tables, goal, args.iter().any(|a| a == "event"));
    let start = Instant::now();
    let solved = Solved::new(&tables, case).unwrap_or_else(|e| panic!("{}", view::case_error(&tables, &case, e)));
    let took = start.elapsed();
    print!("{}", view::dump(&tables, &solved));
    for line in view::kind_notes(&tables) {
        println!("{line}");
    }
    println!("solved in {took:?}");
}
