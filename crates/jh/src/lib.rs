//! Scroll-trace optimal strategy calculator.
//!
//! Compute side: `data` -> `config` -> `solver` -> `report`. It never touches the terminal.
//! Display side: `theme`, `table`, `display`, `prompt`, `tui`. It may read the compute side,
//! never the other way round.

pub mod config;
pub mod data;
pub mod display;
pub mod prompt;
pub mod report;
pub mod solver;
pub mod table;
pub mod theme;
pub mod tui;
