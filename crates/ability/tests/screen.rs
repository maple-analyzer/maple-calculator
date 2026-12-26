//! What the lock guide shows for a hit: useless hits are dropped, and a target is written in
//! a grade its line can show.

use ability::config::TARGET_GRADES;
use ability::guide::{Goal, Session, option_chart, target_choices};
use ability::strategy::State;

fn session(keys: [&str; 3], grades: [&'static str; 3]) -> Session {
    let chart = option_chart();
    let targets = keys.iter().map(|k| chart.index_of(k)).collect();
    let goal = Goal { targets, grades: grades.to_vec(), floors: vec![None; 3], event: false, rates: Vec::new() };
    Session::new(goal.ordered(&chart)).expect("solvable")
}

#[test]
fn a_hit_that_rules_out_completion_is_not_listed() {
    let [top, low] = TARGET_GRADES;
    let s = session(["boss_damage", "abnormal_status_damage", "attack"], [top, low, low]);
    let lines = s.lines();
    let (first, second) = (lines[0], lines[1]);
    let at = |name: &str| s.goal.targets.iter().position(|&o| s.chart().keys[o] == name).expect("a target");
    let (boss, attack) = (at("boss_damage"), at("attack"));

    for state in [State::empty(), State::new([(second, attack)])] {
        let on_first: Vec<usize> = s.single_hits(&state).iter().filter(|h| h.hit.0 == first).map(|h| h.hit.1).collect();
        assert_eq!(on_first, [boss], "only the top-grade target can use line {first}");
    }
    assert_eq!(s.grade_on(first, at("abnormal_status_damage")), top);
    assert_eq!(s.grade_on(second, attack), low);
}

/// Hiding such hits hides no advice: the policy never takes one.
#[test]
fn the_policy_never_locks_a_useless_hit() {
    let chart = option_chart();
    let [top, low] = TARGET_GRADES;
    let choices = target_choices(&chart);
    for grades in [[top, low, low], [top, top, low], [top, top, top]] {
        for &a in &choices {
            for &b in choices.iter().filter(|&&b| b != a) {
                for &c in choices.iter().filter(|&&c| c > b && c != a) {
                    let goal = Goal {
                        targets: vec![a, b, c],
                        grades: grades.to_vec(),
                        floors: vec![None; 3],
                        event: false,
                        rates: Vec::new(),
                    };
                    let Some(s) = Session::new(goal) else { continue };
                    for (state, outcomes) in &s.problem.shown {
                        for (shown, _) in outcomes {
                            for &hit in s.solution.policy[state][shown].minus(state).hits() {
                                let alone = State::new([hit]);
                                assert!(s.problem.completable(&alone), "{a},{b},{c} {grades:?} {state:?} {shown:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A useless hit beside a useful one counts towards the useful one's row, and every outcome
/// merged into a row leads to a lock set of the same value.
#[test]
fn outcomes_differing_in_useless_hits_are_one_row() {
    let [top, low] = TARGET_GRADES;
    let s = session(["boss_damage", "abnormal_status_damage", "attack"], [top, low, low]);
    let lines = s.lines();
    let at = |name: &str| s.goal.targets.iter().position(|&o| s.chart().keys[o] == name).expect("a target");
    let hit = (lines[1], at("attack"));
    let with_useless = State::new([(lines[0], at("abnormal_status_damage")), hit]);

    let empty = State::empty();
    let p = |shown: &State| s.problem.shown[&empty].iter().find(|(x, _)| x == shown).expect("possible").1;
    let row = s.single_hits(&empty).into_iter().find(|h| h.hit == hit).expect("listed");
    assert!((row.p - p(&State::new([hit])) - p(&with_useless)).abs() < 1e-12);

    let value = |shown: &State| s.solution.value[&s.solution.policy[&empty][shown]];
    assert_eq!(value(&State::new([hit])), value(&with_useless));
    println!("row {:.4}% was {:.4}%", row.p * 100.0, p(&State::new([hit])) * 100.0);
    println!("multi {:.4}%", s.multi_hit_mass(&empty) * 100.0);
    let unfiltered: f64 =
        s.problem.shown[&empty].iter().filter(|(x, _)| x.len() >= 2 && !s.problem.terminal(x)).map(|(_, p)| p).sum();
    println!("multi was {:.4}%", unfiltered * 100.0);
}
