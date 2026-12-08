//! The TUI shows a goal top grade first, then by name; reordering must not move its value.

use ability::guide::{Goal, Session, option_chart};
use ability::strategy::State;

#[test]
fn ordered_goal_reads_top_grade_first_and_keeps_its_value() {
    let chart = option_chart();
    let keys = ["boss_damage", "passive_skill_level", "abnormal_status_damage"];
    let goal = Goal {
        targets: keys.iter().map(|k| chart.index_of(k)).collect(),
        grades: vec!["unique", "legendary", "unique"],
        floors: vec![None; keys.len()],
        event: false,
        rates: Vec::new(),
    };
    let ordered = goal.clone().ordered(&chart);

    assert_eq!(ordered.grades, ["legendary", "unique", "unique"]);
    assert_eq!(ordered.targets[0], chart.index_of("passive_skill_level"));
    let names: Vec<&str> = ordered.targets[1..].iter().map(|&o| chart.names[o].as_str()).collect();
    assert!(names.windows(2).all(|w| w[0] <= w[1]), "same grade sorts by name: {names:?}");

    let start = State::empty();
    let before = Session::new(goal).expect("solvable").solution.value[&start];
    let after = Session::new(ordered).expect("solvable").solution.value[&start];
    assert!((before - after).abs() <= 1e-9 * before, "{before} vs {after}");
}
