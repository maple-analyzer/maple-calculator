//! Time the 놀긍작 solve on goals up to the limits the page allows:
//! `cargo run --release -p scroll --example chaos_bench`. Every number comes from the data.

use std::time::Instant;

use scroll::chaos::solve_chaos;
use scroll::config::{ChaosConfig, MAX_CHAOS_FREE_ITEMS, build_chaos, default_chaos_scroll};

fn main() {
    let most = MAX_CHAOS_FREE_ITEMS;
    let (rate, price) = default_chaos_scroll();
    // (part, weights in thousandths in CHAOS_STATS order, target in thousandths, free items)
    let goals: [(&'static str, [i64; 6], i64, usize); 7] = [
        ("방어구", [1000, 0, 0, 0, 3000, 0], 80_000, 0),
        ("방어구", [1000, 0, 0, 0, 3000, 0], 80_000, most),
        ("모자", [1000, 0, 0, 0, 3000, 0], 150_000, most),
        ("모자", [1000, 0, 0, 0, 3500, 0], 150_000, most),
        ("모자", [1000, 100, 0, 0, 3000, 0], 120_000, 0),
        ("모자", [1000, 100, 0, 0, 3000, 0], 120_000, most),
        ("모자", [1000, 100, 0, 0, 3000, 0], 150_000, most),
    ];
    for (part, weights, target, free) in goals {
        let config = ChaosConfig {
            part,
            half: false,
            ark: false,
            rate,
            price,
            trace_price: 500,
            free_whites: free,
            free_innocents: free,
            weights,
            target,
        };
        let goal = match build_chaos(&config) {
            Ok(goal) => goal,
            Err(error) => {
                println!("{part} {weights:?} {target} free {free}: refused, {error:?}");
                continue;
            }
        };
        let begun = Instant::now();
        let solution = solve_chaos(&goal.params);
        println!(
            "{part} {weights:?} {target} free {free}: {} units, {:.0} meso, {:?}",
            goal.params.target,
            solution.total((0, 0, 0)),
            begun.elapsed()
        );
    }
}
