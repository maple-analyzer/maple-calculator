//! The Rust port must reproduce the Python model it came from (`verify/`).
//!
//! `parity/cases.rs` is written by `uv run python -m verify.golden`: expectations in exact
//! fractions with the expected-cost policy, and lattice CDFs (length, sampled `F`, means).

use starforce::budget::{Rounding, STOP, Until, cdf, choose_unit, compile_chain, lattice_mean, mean_from, roundings};
use starforce::data::Tables;
use starforce::expect::{evaluate, optimal};
use starforce::game::{Case, Model, Mvp, build};

struct Spec {
    level: u32,
    start: usize,
    target: usize,
    spare: i64,
    destroyed: bool,
    sunday: bool,
    discount: bool,
    mvp: &'static str,
    pc_room: bool,
    recovery_discount: bool,
    plus_one: bool,
    sure_success: bool,
    protect: &'static [(usize, bool)],
    recover: &'static [(usize, bool)],
}

struct Ev {
    case: Spec,
    protect: u64,
    recover: u64,
    cost: f64,
    meso: f64,
    spare_items: f64,
    destroyed: f64,
    attempts: f64,
    sd: f64,
}

struct Lattice {
    rounding: &'static str,
    samples: &'static [(usize, f64)],
    mean_from: f64,
    lattice_mean: f64,
}

struct Dist {
    case: Spec,
    unit: i64,
    chosen_unit: i64,
    rounded: f64,
    compress: bool,
    steps: usize,
    curves: [Lattice; 3],
}

include!("parity/cases.rs");

fn model(spec: &Spec) -> Model {
    let mut case = Case::new(spec.level, spec.start, spec.target, spec.spare);
    case.destroyed = spec.destroyed;
    case.sunday = spec.sunday;
    case.discount = spec.discount;
    case.mvp = match spec.mvp {
        "none" => Mvp::None,
        "silver" => Mvp::Silver,
        "gold" => Mvp::Gold,
        "diamond" => Mvp::Diamond,
        other => panic!("mvp {other}"),
    };
    case.pc_room = spec.pc_room;
    case.recovery_discount = spec.recovery_discount;
    case.plus_one = spec.plus_one;
    case.sure_success = spec.sure_success;
    case.protect = spec.protect.to_vec();
    case.recover = spec.recover.to_vec();
    build(&Tables::load(), &case).expect("case builds")
}

fn rel(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs().max(1e-300)
}

fn name(spec: &Spec) -> String {
    format!(
        "{}제 {}{}→{} spare {} events {}{}{}{}{}{}{}{} fixes {:?} {:?}",
        spec.level,
        spec.start,
        if spec.destroyed { "d" } else { "" },
        spec.target,
        spec.spare,
        u8::from(spec.sunday),
        u8::from(spec.discount),
        spec.mvp,
        u8::from(spec.pc_room),
        u8::from(spec.recovery_discount),
        u8::from(spec.plus_one),
        u8::from(spec.sure_success),
        "",
        spec.protect,
        spec.recover
    )
}

#[test]
fn expectations_match_python() {
    let mut worst = (0.0f64, String::new());
    for ev in EVS {
        let m = model(&ev.case);
        let p = optimal(&m);
        let label = name(&ev.case);
        assert_eq!((p.protect, p.recover), (ev.protect, ev.recover), "policy of {label}");
        let (s, _) = evaluate(&m, p);
        for (what, got, want) in [
            ("cost", s.cost, ev.cost),
            ("meso", s.meso, ev.meso),
            ("spare_items", s.spare_items, ev.spare_items),
            ("destroyed", s.destroyed, ev.destroyed),
            ("attempts", s.attempts, ev.attempts),
            ("sd", s.sd(), ev.sd),
        ] {
            if want == 0.0 {
                assert!(got.abs() < 1e-9, "{what} of {label}: {got} vs 0");
                continue;
            }
            let r = rel(got, want);
            assert!(r < 1e-9, "{what} of {label}: {got} vs {want} (rel {r:e})");
            if r > worst.0 {
                worst = (r, format!("{what} of {label}"));
            }
        }
    }
    println!("worst relative difference {:e}: {}", worst.0, worst.1);
}

fn rounding(text: &str) -> Rounding {
    match text {
        "up" => Rounding::Up,
        "down" => Rounding::Down,
        "split" => Rounding::Split,
        other => panic!("rounding {other}"),
    }
}

#[test]
fn distributions_match_python() {
    let mut worst = 0.0f64;
    for d in DISTS {
        let m = model(&d.case);
        let p = optimal(&m);
        let label = name(&d.case);
        let (s, _) = evaluate(&m, p);
        let rounded = roundings(&m, p);
        assert!(rel(rounded, d.rounded) < 1e-9, "roundings of {label}: {rounded} vs {}", d.rounded);
        assert_eq!(choose_unit(&s, rounded, m.states.len(), 0), d.chosen_unit, "unit of {label}");
        for (k, want) in d.curves.iter().enumerate() {
            let r = rounding(want.rounding);
            // "up" runs to the 99% point; the others take its length, as in Python
            let until = if k == 0 {
                Until::Reach { stop: STOP, budget: 0, max_steps: usize::MAX }
            } else {
                Until::Steps(d.steps)
            };
            let curve = cdf(&m, p, d.unit, r, until, d.compress);
            assert_eq!(curve.start.len(), d.steps, "length of {} {label}", want.rounding);
            for &(b, f) in want.samples {
                let diff = (curve.start[b] - f).abs();
                worst = worst.max(diff);
                assert!(diff < 1e-12, "F({b}) {} {label}: {} vs {f}", want.rounding, curve.start[b]);
            }
            let got = mean_from(&curve);
            assert!(
                rel(got, want.mean_from) < 1e-9,
                "mean_from {} {label}: {got} vs {}",
                want.rounding,
                want.mean_from
            );
            let exact = lattice_mean(&compile_chain(&m, p, d.unit, r, d.compress));
            assert!(rel(exact, want.lattice_mean) < 1e-9, "lattice_mean {} {label}", want.rounding);
        }
    }
    println!("worst |F| difference {worst:e}");
}
