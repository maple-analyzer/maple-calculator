//! Scroll-trace optimal strategy calculator.
//!
//! Compute side: `data` -> `config` -> `solver` -> `report` -> `view`. It never touches the terminal:
//! the questions and the result screen are `apps/jh-tui`, built on `maple-tui`.

pub mod config;
pub mod data;
pub mod format;
pub mod report;
pub mod solver;
pub mod view;
