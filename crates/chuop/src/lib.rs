//! Expected uses of a bonus-stat source (flame or reset) to reach a goal.
//!
//! Compute side: `data` -> `config` -> `model` -> `report`, plus `chart` and `export`. It never touches the terminal:
//! the questions and the result screen are `apps/chuop-tui`, built on `maple-tui`.

pub mod chart;
pub mod config;
pub mod data;
pub mod export;
pub mod fixed;
pub mod format;
pub mod model;
pub mod report;
pub mod view;
