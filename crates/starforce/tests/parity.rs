//! The Rust port must reproduce the Python model it came from (`verify/`).
//!
//! `parity/cases.rs` is written by `uv run python -m verify.golden`: expectations in exact
//! fractions with the expected-cost policy, lattice CDFs (length, sampled `F`, means), the
//! refined coupled ranges and the fixed costs.

use std::rc::Rc;

use starforce::budget::{
    Rounding, STOP, choose_unit, compile_chain, curves, first_curve, fixed_cost, lattice_mean, mean_from, roundings,
};
use starforce::data::Tables;
use starforce::expect::{evaluate, optimal};
use starforce::freedman::{Ladder, Refined, quantiles, radii, success};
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

/// (budget or quantile, lower, upper, halvings, stop reason)
type Answer = (f64, f64, f64, u32, &'static str);

struct Free {
    case: Spec,
    unit: i64,
    steps: usize,
    a: &'static [f64],
    tail: f64,
    success: &'static [Answer],
    quantiles: &'static [Answer],
}

struct Fixed {
    case: Spec,
    cost: Option<i64>,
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
        "{}제 {}{}→{} spare {} events {}{}{}{}{}{}{} fixes {:?} {:?}",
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
        assert_eq!(choose_unit(&s, rounded), d.chosen_unit, "unit of {label}");
        // "up" runs to the 99% point; the others take its length, as in Python
        let drawn = curves(&m, p, d.unit, STOP, Rounding::Up, d.compress);
        for (want, curve) in d.curves.iter().zip(&drawn) {
            let r = rounding(want.rounding);
            assert_eq!(curve.rounding, r, "order of the curves of {label}");
            assert_eq!(curve.start.len(), d.steps, "length of {} {label}", want.rounding);
            for &(b, f) in want.samples {
                let diff = (curve.start[b] - f).abs();
                worst = worst.max(diff);
                assert!(diff < 1e-12, "F({b}) {} {label}: {} vs {f}", want.rounding, curve.start[b]);
            }
            let got = mean_from(curve);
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

fn same_answers(what: &str, got: &[Refined], want: &[Answer], label: &str) -> f64 {
    let mut worst = 0.0f64;
    assert_eq!(got.len(), want.len());
    for (r, &(x, lo, hi, halvings, stop)) in got.iter().zip(want) {
        assert_eq!(
            (r.halvings, format!("{:?}", r.stop).to_lowercase()),
            (halvings, stop.to_string()),
            "{what} {x} of {label}"
        );
        for (side, g, w) in [("lower", r.lo, lo), ("upper", r.hi, hi)] {
            if w.is_infinite() {
                assert_eq!(g, w, "{what} {x} {side} of {label}");
                continue;
            }
            let diff = (g - w).abs() / w.abs().max(1.0);
            worst = worst.max(diff);
            assert!(diff < 1e-9, "{what} {x} {side} of {label}: {g} vs {w}");
        }
    }
    worst
}

#[test]
fn coupled_ranges_match_python() {
    let (mut worst_a, mut worst) = (0.0f64, 0.0f64);
    for f in FREE {
        let m = model(&f.case);
        let p = optimal(&m);
        let label = name(&f.case);
        let (s, _) = evaluate(&m, p);
        assert_eq!(choose_unit(&s, roundings(&m, p)), f.unit, "unit of {label}");
        let first = Rc::new(first_curve(&m, p, f.unit, &Default::default()));
        assert_eq!(first.start.len(), f.steps, "length of {label}");
        let rad = radii(&m, p, f.unit);
        assert_eq!(rad.a.len(), f.a.len(), "deltas of {label}");
        for (&(d, got), &want) in rad.a.iter().zip(f.a) {
            let r = rel(got, want);
            worst_a = worst_a.max(r);
            assert!(r < 1e-9, "a({d:e}) of {label}: {got} vs {want}");
        }
        assert!((rad.tail - f.tail).abs() < 1e-24, "tail of {label}");
        let budgets: Vec<i64> = f.success.iter().map(|a| a.0 as i64).collect();
        worst = worst.max(same_answers(
            "success",
            &success(&m, p, &first, &rad, &Ladder::default(), &budgets),
            f.success,
            &label,
        ));
        let qs: Vec<f64> = f.quantiles.iter().map(|a| a.0).collect();
        worst = worst.max(same_answers(
            "quantile",
            &quantiles(&m, p, &first, &rad, &Ladder::default(), &qs),
            f.quantiles,
            &label,
        ));
    }
    println!("worst relative difference: radius {worst_a:e}, range ends {worst:e}");
}

/// A `Ladder` kept across answers (as the page keeps one per case) gives exactly what fresh
/// ones give: the quantile table first, then each budget on its own, reading the kept curves.
#[test]
fn kept_curves_change_nothing() {
    for f in FREE {
        let m = model(&f.case);
        let p = optimal(&m);
        let label = name(&f.case);
        let kept = Ladder::default();
        let first = Rc::new(first_curve(&m, p, f.unit, &kept.paths));
        let rad = radii(&m, p, f.unit);
        let qs: Vec<f64> = f.quantiles.iter().map(|a| a.0).collect();
        let same = |a: &Refined, b: &Refined, what: &str| {
            assert!(a.lo == b.lo && a.hi == b.hi && a.halvings == b.halvings, "{what} of {label}");
        };
        let fresh = quantiles(&m, p, &first, &rad, &Ladder::default(), &qs);
        for (a, b) in quantiles(&m, p, &first, &rad, &kept, &qs).iter().zip(&fresh) {
            same(a, b, "quantile");
        }
        for &(budget, ..) in f.success {
            let budget = budget as i64;
            let fresh = success(&m, p, &first, &rad, &Ladder::default(), &[budget]);
            same(&success(&m, p, &first, &rad, &kept, &[budget])[0], &fresh[0], "success");
        }
    }
}

#[test]
fn fixed_costs_match_python() {
    for f in FIXED {
        let m = model(&f.case);
        assert_eq!(fixed_cost(&m, optimal(&m)), f.cost, "fixed cost of {}", name(&f.case));
    }
}
