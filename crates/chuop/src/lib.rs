//! Expected uses of a bonus-stat source (flame or reset) to reach a goal.
//!
//! Compute side: `data` -> `config` -> `model` -> `report`, plus `export`. It never touches
//! the terminal. Display side: `theme`, `table`, `display`, `prompt`, `tui`. It may read the
//! compute side, never the other way round.

pub mod config;
pub mod data;
pub mod display;
pub mod export;
pub mod fixed;
pub mod model;
pub mod prompt;
pub mod report;
pub mod table;
pub mod theme;
pub mod tui;
