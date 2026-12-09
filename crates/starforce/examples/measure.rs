//! Time and bracket width of the lattice CDF across targets and units.
//!
//! `cargo run --release -p starforce --example measure -- [max_steps]`

use std::time::Instant;

use starforce::budget::{Rounding, STOP, Until, at_budget, cdf, choose_unit, estimate, roundings};
use starforce::data::Tables;
use starforce::expect::{evaluate, optimal};
use starforce::game::{Case, build};

const EOK: i64 = 100_000_000;
const UNITS: [i64; 5] = [1_000_000, 10_000_000, 100_000_000, 1_000_000_000, 10_000_000_000];

fn main() {
    let max_steps: usize = std::env::args().nth(1).map_or(50_000_000, |a| a.parse().expect("max_steps"));
    let tables = Tables::load();
    for target in [22, 23, 25, 27, 30] {
        let case = Case::new(200, 12, target, 3 * EOK);
        let m = build(&tables, &case).expect("case");
        let tic = Instant::now();
        let p = optimal(&m);
        let (s, _) = evaluate(&m, p);
        let rounded = roundings(&m, p);
        let chosen = choose_unit(&s, rounded, m.states.len(), 0);
        println!(
            "\n200제 12→{target}: mean {:.4e}, sd {:.4e}, attempts {:.0}, roundings {rounded:.1}, chosen unit {chosen}, EV+policy {:.2?}",
            s.cost,
            s.sd(),
            s.attempts,
            tic.elapsed()
        );
        let span = s.cost + 99f64.sqrt() * s.sd();
        for unit in UNITS {
            if span / unit as f64 > max_steps as f64 {
                println!("  unit {unit:>14}: skipped (~{:.1e} steps)", span / unit as f64);
                continue;
            }
            let tic = Instant::now();
            let up = cdf(&m, p, unit, Rounding::Up, Until::Reach { stop: STOP, budget: 0, max_steps }, true);
            let t_up = tic.elapsed();
            let steps = up.start.len();
            let down = cdf(&m, p, unit, Rounding::Down, Until::Steps(steps), true);
            let split = cdf(&m, p, unit, Rounding::Split, Until::Steps(steps), true);
            let total = tic.elapsed();
            let mut cells = Vec::new();
            for f in [0.5, 1.0, 2.0] {
                let b = (s.cost * f) as i64;
                let (lo, hi) = (at_budget(&up, b), at_budget(&down, b));
                let est = estimate(&split, b).clamp(lo, hi);
                cells.push(format!(
                    "{f}x: {:.2}% [{:.2}–{:.2}] w {:.2}%p",
                    est * 100.0,
                    lo * 100.0,
                    hi * 100.0,
                    (hi - lo) * 100.0
                ));
            }
            println!(
                "  unit {unit:>14}: {steps:>10} steps, up {t_up:>9.2?}, all three {total:>9.2?} | {}",
                cells.join(" | ")
            );
        }
    }
}
