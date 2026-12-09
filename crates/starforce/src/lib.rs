//! Star force expected-cost and cost-distribution calculator.
//!
//! Compute side: `data` -> `game` (the Markov chain) -> `expect` (exact-in-`f64` expectations,
//! the expected-cost policy) -> `budget` (the cost distribution on a meso lattice). The model
//! was checked in Python first (`verify/`); `tests/parity.rs` holds the port to its numbers.

pub mod budget;
pub mod data;
pub mod expect;
pub mod game;
pub mod ratio;
