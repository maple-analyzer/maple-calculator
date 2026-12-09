//! Star force expected-cost and cost-distribution calculator.
//!
//! Compute side: `data` -> `game` (the Markov chain) -> `expect` (exact-in-`f64` expectations,
//! the expected-cost policy) -> `budget` (the cost distribution on a meso lattice) ->
//! `freedman` (the guaranteed range around it, refined where it is wide). The model was
//! checked in Python first (`verify/`); `tests/parity.rs` holds the port to its numbers.

pub mod budget;
pub mod data;
pub mod expect;
pub mod freedman;
pub mod game;
pub mod ratio;
