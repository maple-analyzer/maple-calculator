//! Time and width of the refined coupled range, as the page would compute it.
//!
//! `cargo run --release -p starforce --example measure`
//!
//! Per case: the expected-cost policy, the first split curve to its 99% point, the radii, the
//! quantile table and the success chance at `BUDGETS` budgets spread between the 5% and 95%
//! points (a fixed pseudo-random sequence), with the widest range left after refinement.

use std::rc::Rc;
use std::time::Instant;

use starforce::budget::{choose_unit, first_curve, fixed_cost, quantile, roundings};
use starforce::data::Tables;
use starforce::expect::{evaluate, optimal};
use starforce::freedman::{Ladder, Stop, WIDTH, quantiles, radii, success};
use starforce::game::{Case, build};

const EOK: i64 = 100_000_000;
const BUDGETS: usize = 400;
const QUANTILES: [f64; 6] = [0.1, 0.25, 0.5, 0.75, 0.9, 0.99];

fn main() {
    let tables = Tables::load();
    let mut cases = Vec::new();
    for (start, target) in
        [(12, 22), (12, 23), (22, 23), (22, 25), (12, 25), (25, 27), (26, 27), (12, 27), (12, 30), (28, 30)]
    {
        cases.push(Case::new(200, start, target, 3 * EOK));
    }
    let mut destroyed = Case::new(200, 21, 22, 3 * EOK);
    destroyed.destroyed = true;
    cases.push(destroyed);
    let mut sure = Case::new(200, 5, 7, 3 * EOK);
    sure.plus_one = true;
    sure.sure_success = true;
    cases.push(sure);

    for case in cases {
        let m = build(&tables, &case).expect("case");
        let label = format!("200제 {}{}→{}", case.start, if case.destroyed { "(파괴)" } else { "" }, case.target);
        let tic = Instant::now();
        let p = optimal(&m);
        let (s, _) = evaluate(&m, p);
        if let Some(cost) = fixed_cost(&m, p) {
            println!("{label}: fixed cost {cost}, {:.2?}", tic.elapsed());
            continue;
        }
        let unit = choose_unit(&s, roundings(&m, p));
        let t_policy = tic.elapsed();

        let tic = Instant::now();
        let ladder = Ladder::default();
        let first = Rc::new(first_curve(&m, p, unit, &ladder.paths));
        let t_curve = tic.elapsed();
        let tic = Instant::now();
        let rad = radii(&m, p, unit);
        let t_radii = tic.elapsed();
        let tic = Instant::now();
        let rows = quantiles(&m, p, &first, &rad, &ladder, &QUANTILES);
        let t_rows = tic.elapsed();

        let (lo, hi) = (quantile(&first, 0.05).expect("5%"), quantile(&first, 0.95).expect("95%"));
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let budgets: Vec<i64> = (0..BUDGETS)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                lo + (seed % (hi - lo + 1) as u64) as i64
            })
            .collect();
        let tic = Instant::now();
        let answers = success(&m, p, &first, &rad, &ladder, &budgets);
        let t_success = tic.elapsed();
        let widest = answers.iter().map(|r| r.hi - r.lo).fold(0.0, f64::max);
        let over = answers.iter().filter(|r| r.hi - r.lo > WIDTH).count();
        let capped = answers.iter().filter(|r| r.stop != Stop::Narrow).count();
        let most = answers.iter().map(|r| r.halvings).max().unwrap_or(0);
        let row_halvings: Vec<String> = rows.iter().map(|r| r.halvings.to_string()).collect();
        println!(
            "{label}: unit {unit}, {} cells | policy {t_policy:.2?}, curve {t_curve:.2?}, radii {t_radii:.2?}, \
             quantile table {t_rows:.2?} (halvings {}), {BUDGETS} budgets {t_success:.2?} | widest {:.2}%p, \
             over 1%p {over}, capped {capped}, most halvings {most}",
            first.start.len(),
            row_halvings.join(" "),
            widest * 100.0,
        );
    }
}
