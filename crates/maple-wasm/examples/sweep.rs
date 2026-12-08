//! The native side of the wasm check: writes each part of `maple_wasm::sweep` to
//! `<dir>/native-<part>.txt`, then solves every 어빌리티 goal once and writes the slowest one
//! to `<dir>/slowest.txt`. `check.mjs` writes the wasm side, compares, and times that goal.

use std::time::Instant;

fn main() {
    let dir = std::env::args().nth(1).expect("usage: sweep <output dir>");
    for part in 0..maple_wasm::sweep_parts() {
        let text = maple_wasm::sweep(part);
        std::fs::write(format!("{dir}/native-{part}.txt"), &text).expect("write the sweep");
        println!("native part {part}: {} lines", text.lines().count());
    }

    let list = maple_wasm::ability_goal_list();
    let mut slowest = ("", 0.0);
    for goal in list.lines() {
        let (keys, grades) = goal.split_once(' ').expect("keys grades");
        let started = Instant::now();
        maple_wasm::ability_solve(keys, grades, false).expect("a valid goal");
        let elapsed = started.elapsed().as_secs_f64() * 1e3;
        if elapsed > slowest.1 {
            slowest = (goal, elapsed);
        }
    }
    std::fs::write(format!("{dir}/slowest.txt"), slowest.0).expect("write the slowest goal");
    println!("native ability solve, slowest of {} goals: {:.1} ms ({})", list.lines().count(), slowest.1, slowest.0);
}
