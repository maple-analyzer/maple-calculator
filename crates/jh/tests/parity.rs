//! The Rust port must reproduce the Python solver it replaced.
//!
//! `parity/cases.rs` was generated from the Python implementation (scroll/solver.py, at the
//! time of the port): optimal totals, the per-component expectation at one state, the totals of
//! each legal option there, and the whole policy grid as one letter per state.

use jh::config::ItemConfig;
use jh::report::{SolvedItem, build_report};
use jh::solver::Action;

struct Golden {
    part: &'static str,
    level: u32,
    kind: &'static str,
    fever: bool,
    half: bool,
    ark: bool,
    bonus: u32,
    free_whites: usize,
    free_innocents: usize,
    state: (usize, usize),
    start_total: f64,
    components: [f64; 5],
    options: &'static [(&'static str, f64)],
    /// Rows by failures ascending, successes ascending within a row; A/W/I/D.
    policy: &'static str,
}

include!("parity/cases.rs");

fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-9 * want.abs().max(1.0)
}

fn action_name(action: Action) -> &'static str {
    match action {
        Action::Attempt => "attempt",
        Action::White => "white",
        Action::Innocent => "innocent",
        Action::Done => "done",
    }
}

fn action_letter(action: Action) -> char {
    match action {
        Action::Attempt => 'A',
        Action::White => 'W',
        Action::Innocent => 'I',
        Action::Done => 'D',
    }
}

#[test]
fn matches_python() {
    for case in CASES {
        let config = ItemConfig {
            part: jh::data::load_part(case.part).name,
            level: case.level,
            kind: jh::config::kind_labels().into_iter().find(|label| *label == case.kind).expect("kind"),
            fever: case.fever,
            half: case.half,
            ark: case.ark,
            bonus: case.bonus,
            free_whites: case.free_whites,
            free_innocents: case.free_innocents,
        };
        let label = format!("{} Lv.{} {}", case.part, case.level, case.kind);
        let report = build_report(&SolvedItem::new(config), case.state);

        assert!(close(report.start_total, case.start_total), "{label}: start total");
        for (i, want) in case.components.iter().enumerate() {
            let got = report.current_components[i];
            assert!(close(got, *want), "{label}: component {i}: {got} vs {want}");
        }

        let mut options: Vec<(&str, f64)> =
            report.options.iter().map(|(action, total)| (action_name(*action), *total)).collect();
        options.sort_by(|a, b| a.0.cmp(b.0));
        assert_eq!(options.len(), case.options.len(), "{label}: option count");
        for ((name, got), (want_name, want)) in options.iter().zip(case.options) {
            assert_eq!(name, want_name, "{label}");
            assert!(close(*got, *want), "{label}: {name}: {got} vs {want}");
        }

        let n_slots = report.params.n_slots;
        let policy: String = (0..=n_slots)
            .flat_map(|fail| (0..=n_slots - fail).map(move |succ| (succ, fail)))
            .map(|state| action_letter(report.policy[&state]))
            .collect();
        assert_eq!(policy, case.policy, "{label}: policy grid");
    }
}
