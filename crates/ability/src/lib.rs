//! Ability lock guide: the optimal locking strategy for three target options.
//!
//! Compute side: `data` -> `config` -> `chart` -> `strategy` -> `guide`. It never touches the
//! terminal. Display side: `theme`, `table`, `prompt`, `display`, `tui`. It may read the
//! compute side, never the other way round.

pub mod chart;
pub mod config;
pub mod data;
pub mod guide;
pub mod strategy;

pub mod display;
pub mod prompt;
pub mod table;
pub mod theme;
pub mod tui;
