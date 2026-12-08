//! The native side of the wasm check: writes each part of `maple_wasm::sweep` to
//! `<dir>/native-<part>.txt` and prints how long the slowest 어빌리티 goal takes to solve.
//! `check.mjs` writes the wasm side and compares.

use std::time::Instant;

/// The targets timed on both sides, with every grade combination; `check.mjs` uses the same.
const TIMED_TARGETS: &str = "boss_damage,abnormal_status_damage,crit_rate";
const GRADES: [&str; 2] = ["legendary", "unique"];

fn main() {
    let dir = std::env::args().nth(1).expect("usage: sweep <output dir>");
    for part in 0..maple_wasm::sweep_parts() {
        let started = Instant::now();
        let text = maple_wasm::sweep(part);
        let path = format!("{dir}/native-{part}.txt");
        std::fs::write(&path, &text).expect("write the sweep");
        println!("native part {part}: {} lines, {:.0} ms", text.lines().count(), started.elapsed().as_secs_f64() * 1e3);
    }
    for first in GRADES {
        for second in GRADES {
            for third in GRADES {
                let grades = [first, second, third].join(",");
                let mut best = f64::INFINITY;
                for _ in 0..5 {
                    let started = Instant::now();
                    maple_wasm::ability_solve(TIMED_TARGETS, &grades, false).expect("a valid goal");
                    best = best.min(started.elapsed().as_secs_f64() * 1e3);
                }
                println!("native ability solve {grades}: {best:.1} ms");
            }
        }
    }
}
